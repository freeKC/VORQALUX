//! Politiques d'ordonnancement : carrousel P0 normatif et variantes expérimentales R1.
//!
//! Toutes les politiques partagent la même mécanique de flux par voie (DOSSIER §7.1) :
//!
//! - compteur de slots **indépendant par voie** ; le slot `s` tel que `s mod 16 == 0` porte le
//!   fragment `floor(s/16) mod 8` du manifeste, les autres slots portent le fragment de données
//!   suivant, sans jamais en sauter ;
//! - chaque symbole de 256 octets est émis en 8 fragments consécutifs (0..7) dans le flux de
//!   la voie, seulement interrompus par les slots manifeste ;
//! - une visite de bloc émet K symboles sources puis R = ceil(K/4) réparations ; la réparation
//!   j de la visite d'époque e sur la voie `lane` a l'ESI `K + (4e + lane)·R + j` ;
//! - e est le numéro de cycle de la voie (un cycle = une visite de chacun des C blocs) ; à la
//!   frontière de cycle, si la plage de l'époque suivante dépasserait la borne d'ESI
//!   (0xffffff), la voie revient à e = 0 : les réparations répétées restent valides mais ne
//!   sont plus nouvelles.
//!
//! Les politiques diffèrent seulement par l'ordre des blocs dans un cycle et par l'ordre des
//! symboles entre blocs. Seul [`P0Carousel`] est le profil de référence ; les autres
//! s'annoncent expérimentales via [`SchedulePolicy::is_reference_p0`].

use sha2::{Digest, Sha256};
use vq_p0::Lane;
use vq_wire::MAX_ESI;

use crate::error::SchedError;

/// Nombre de fragments d'un symbole ou du manifeste V1.
pub const FRAGMENTS: u8 = 8;
/// Période des slots manifeste dans le flux d'une voie.
pub const MANIFEST_PERIOD: u64 = 16;
/// Nombre de voies P0.
pub const LANES: usize = 4;

/// Paquet à émettre, avant toute génération d'octets.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PacketSpec {
    /// Fragment `frag` du manifeste.
    Manifest { frag: u8 },
    /// Fragment `frag` du symbole (`block`, `esi`).
    Data { block: u32, esi: u32, frag: u8 },
    /// Bourrage (aucune politique actuelle n'en produit ; prévu par le contrat §3.4).
    Idle,
}

/// Dimensions d'une session vues par l'ordonnanceur : C blocs de K symboles sources.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Geometry {
    chunk_count: u32,
    k: u32,
    r: u32,
    esi_limit: u32,
}

impl Geometry {
    /// Géométrie avec la borne d'ESI du fil (0xffffff).
    pub fn new(chunk_count: u32, k: u32) -> Result<Geometry, SchedError> {
        Self::with_esi_limit(chunk_count, k, MAX_ESI)
    }

    /// Géométrie avec une borne d'ESI plus basse, pour éprouver le retour à e = 0 sans
    /// émettre des millions de symboles. La borne est inclusive.
    pub fn with_esi_limit(
        chunk_count: u32,
        k: u32,
        esi_limit: u32,
    ) -> Result<Geometry, SchedError> {
        if chunk_count == 0 || chunk_count == u32::MAX {
            return Err(SchedError::ChunkCount(chunk_count));
        }
        if k == 0 || k > MAX_ESI {
            return Err(SchedError::SourceSymbols(k));
        }
        if esi_limit > MAX_ESI {
            return Err(SchedError::EsiLimit(esi_limit));
        }
        let geom = Geometry {
            chunk_count,
            k,
            r: k.div_ceil(4),
            esi_limit,
        };
        // La voie D (lane 3) a la plage la plus haute à e = 0 : si elle tient, toutes tiennent.
        if !geom.epoch_fits(Lane::D, 0) {
            return Err(SchedError::EsiSpace {
                k,
                r: geom.r,
                limit: esi_limit,
            });
        }
        Ok(geom)
    }

    /// C : nombre de blocs.
    pub fn chunk_count(&self) -> u32 {
        self.chunk_count
    }

    /// K : symboles sources par bloc.
    pub fn k(&self) -> u32 {
        self.k
    }

    /// R = ceil(K/4) : réparations par visite.
    pub fn repair_count(&self) -> u32 {
        self.r
    }

    /// K + R : symboles par visite de bloc.
    pub fn symbols_per_visit(&self) -> u32 {
        // K ≤ 2^24 : la somme tient largement dans un u32.
        self.k + self.r
    }

    /// Borne inclusive d'ESI.
    pub fn esi_limit(&self) -> u32 {
        self.esi_limit
    }

    /// Décalage de départ P0 de la voie : floor(lane·C/4).
    pub fn lane_offset(&self, lane: Lane) -> u32 {
        // lane·C < 4·2^32 : calcul en u64 puis division par 4, le résultat est < C.
        (lane.index() as u64 * u64::from(self.chunk_count) / 4) as u32
    }

    /// Décalage de départ pondéré par les cadences P0 (politique [`StaggeredPolicy`]).
    ///
    /// Les voies P0 émettent dans le rapport 1:2:2:2 (B tenue deux fois plus longtemps que
    /// H, V, D). Chaque voie démarre au début de la part du fichier proportionnelle à sa
    /// cadence : B à 0, H à C/7, V à 3C/7, D à 5C/7 (parties entières). Pendant le premier tour,
    /// les quatre voies parcourent ainsi des blocs disjoints au lieu de se rattraper comme
    /// avec les quarts du P0.
    pub fn staggered_offset(&self, lane: Lane) -> u32 {
        const CUMULATIVE: [u64; LANES] = [0, 1, 3, 5];
        // 5·C < 2^35 : pas de débordement en u64 ; le quotient est < C.
        (CUMULATIVE[lane.index()] * u64::from(self.chunk_count) / 7) as u32
    }

    /// Rotation de rang pondérée par les cadences (politique [`StaggeredPolicy`]) : la voie
    /// commence chaque visite au rang floor((K+R)·{0, 1, 3, 5}/7). Quand plusieurs voies
    /// visitent les mêmes blocs en même temps (C ≤ W ou fenêtres qui se recouvrent), leurs
    /// symboles sont disjoints jusqu'à ce que K+R symboles distincts par bloc aient été émis
    /// au total, au lieu de répéter tous les mêmes sources dans le même ordre.
    pub fn staggered_rank_phase(&self, lane: Lane) -> u32 {
        const CUMULATIVE: [u64; LANES] = [0, 1, 3, 5];
        (CUMULATIVE[lane.index()] * u64::from(self.symbols_per_visit()) / 7) as u32
    }

    /// Premier ESI de réparation de l'époque `epoch` pour `lane`, en u64 pour ne jamais
    /// déborder.
    fn repair_base(&self, lane: Lane, epoch: u32) -> u64 {
        let slot = 4 * u64::from(epoch) + lane.index() as u64;
        u64::from(self.k) + slot * u64::from(self.r)
    }

    /// Vrai si toute la plage de réparation de (`lane`, `epoch`) tient sous la borne d'ESI.
    pub fn epoch_fits(&self, lane: Lane, epoch: u32) -> bool {
        self.repair_base(lane, epoch) + u64::from(self.r) - 1 <= u64::from(self.esi_limit)
    }

    /// Plus grande époque utilisable par `lane` avant retour à 0.
    pub fn max_epoch(&self, lane: Lane) -> u32 {
        // (limite - K - lane·R - (R-1)) / (4R), borné : epoch_fits(lane, 0) est garanti.
        let room = u64::from(self.esi_limit) + 1 - u64::from(self.k) - u64::from(self.r);
        let room = room - lane.index() as u64 * u64::from(self.r);
        (room / (4 * u64::from(self.r))) as u32
    }

    /// ESI du `symbol`-ième symbole (0..K+R) d'une visite d'époque `epoch` sur `lane`.
    ///
    /// `None` si `symbol` ou l'époque sortent du domaine ; les politiques ne produisent que des
    /// états pour lesquels le résultat existe.
    pub fn esi(&self, lane: Lane, epoch: u32, symbol: u32) -> Option<u32> {
        if symbol < self.k {
            return Some(symbol);
        }
        let j = symbol - self.k;
        if j >= self.r || !self.epoch_fits(lane, epoch) {
            return None;
        }
        u32::try_from(self.repair_base(lane, epoch) + u64::from(j)).ok()
    }

    /// Époque qui suit `epoch` à une frontière de cycle de `lane` (retour à 0 si la plage
    /// suivante dépasserait la borne).
    pub fn next_epoch(&self, lane: Lane, epoch: u32) -> u32 {
        match epoch.checked_add(1) {
            Some(next) if self.epoch_fits(lane, next) => next,
            _ => 0,
        }
    }
}

/// Curseur d'une voie : tout ce qu'il faut pour reprendre l'émission exactement.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct LaneState {
    /// Nombre de cycles complets déjà émis par cette voie (ne revient jamais à 0).
    pub cycle: u64,
    /// Époque de réparation e du cycle en cours.
    pub epoch: u32,
    /// Position dans l'ordre des blocs du cycle (0..C) ; le bloc réel dépend de la politique.
    pub block_pos: u32,
    /// Rang du symbole dans la visite (0..K+R) ; l'ESI s'en déduit par [`Geometry::esi`].
    pub symbol: u32,
    /// Prochain fragment de données (0..8).
    pub frag: u8,
    /// Prochain slot de la voie (compte aussi les slots manifeste).
    pub slot: u64,
}

/// Ordre des symboles à l'intérieur d'un cycle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SymbolOrder {
    /// K + R symboles consécutifs par bloc, puis bloc suivant (P0).
    BlockMajor,
    /// Fenêtres de `window` blocs consécutifs (en position) ; dans une fenêtre, symbole s de
    /// chaque bloc, puis symbole s+1 de chaque bloc, etc.
    Interleaved { window: u32 },
    /// Comme `Interleaved`, mais une visite ne compte que `Core::slice[lane]` rangs et le rang
    /// émis dépend du tour (voir [`JointPolicy`]).
    Joint { window: u32 },
}

/// Mécanique commune : slots, fragments, symboles, cycles, époques.
#[derive(Debug, Clone)]
struct Core {
    geom: Geometry,
    order: SymbolOrder,
    lanes: [LaneState; LANES],
    /// Rotation du rang de symbole par voie : le rang r d'une visite émet le symbole
    /// `(r + rank_phase[lane]) mod (K+R)`. Nulle pour P0, R1-S et l'entrelacement simple.
    rank_phase: [u32; LANES],
    /// Rangs par visite et par voie : K+R, sauf pour [`JointPolicy`].
    slice: [u32; LANES],
    /// Réparations par passage de [`JointPolicy`] (R, ou plus pour la variante de
    /// laboratoire [`JointPolicy::with_pass_repairs`]) : un tour couvre K + `joint_repairs`
    /// rangs par bloc.
    joint_repairs: u32,
}

impl Core {
    fn new(geom: Geometry, order: SymbolOrder) -> Core {
        Core {
            geom,
            order,
            lanes: [LaneState::default(); LANES],
            rank_phase: [0; LANES],
            slice: [geom.symbols_per_visit(); LANES],
            joint_repairs: geom.r,
        }
    }

    /// (époque, rang dans 0..K+R) du rang de visite `symbol` au tour `cycle` d'une politique
    /// conjointe (voir [`JointPolicy`]) : les K+R rangs sont découpés en 7 unités de
    /// n_B = ceil((K+R)/7) rangs ; au tour r, la voie commence à l'unité
    /// `(r + rank_phase[lane]) mod 7` et en couvre `slice / n_B` (1 pour B, 2 pour H, V, D) ;
    /// les rangs au-delà de K+R (au plus 6) reviennent au début. L'époque est r ramené dans le
    /// domaine d'ESI de la voie : les réparations sont fraîches à chaque tour.
    fn joint_epoch_rank(&self, lane: Lane, cycle: u64, symbol: u32) -> (u32, u32) {
        let li = lane.index();
        let nb = u64::from(self.slice[Lane::B.index()]);
        let unit = (cycle % 7 + u64::from(self.rank_phase[li])) % 7;
        let visit = u64::from(self.geom.k) + u64::from(self.joint_repairs);
        // unit·n_B + symbol < 9·n_B ≤ 9·(K+4R) < 2^29 : pas de débordement en u64.
        let rank = ((unit * nb + u64::from(symbol)) % (7 * nb)) % visit;
        // Variante élargie : la plage d'ESI d'un tour est celle des quatre voies réunies, dont
        // la voie D atteint la borne la première.
        let domain = if self.joint_repairs == self.geom.r {
            lane
        } else {
            Lane::D
        };
        let epochs = u64::from(self.geom.max_epoch(domain)) + 1;
        ((cycle % epochs) as u32, rank as u32)
    }

    /// ESI du rang `rank` (0..K+`joint_repairs`) au tour d'époque `epoch` de la variante
    /// élargie : réparation j → `K + 4e·R + j`, j < 4R. Les quatre tranches d'un tour forment
    /// une partition des rangs : aucune collision entre voies.
    fn wide_joint_esi(&self, epoch: u32, rank: u32) -> Option<u32> {
        let g = &self.geom;
        if rank < g.k {
            return Some(rank);
        }
        let j = rank - g.k;
        if j >= self.joint_repairs || !g.epoch_fits(Lane::D, epoch) {
            return None;
        }
        u32::try_from(g.repair_base(Lane::B, epoch) + u64::from(j)).ok()
    }

    /// Produit le paquet du slot courant de `lane` ; `block_of(position)` donne le bloc réel.
    fn next(&mut self, lane: Lane, block_of: impl Fn(u32) -> u32) -> PacketSpec {
        let geom = self.geom;
        let order = self.order;
        let st = &mut self.lanes[lane.index()];
        let slot = st.slot;
        // 2^64 est multiple de 16·8 : même au bouclage du compteur le motif des slots
        // manifeste et de leurs fragments reste régulier.
        st.slot = slot.wrapping_add(1);
        if slot % MANIFEST_PERIOD == 0 {
            return PacketSpec::Manifest {
                frag: ((slot / MANIFEST_PERIOD) % u64::from(FRAGMENTS)) as u8,
            };
        }
        let block = block_of(st.block_pos);
        let li = lane.index();
        let (epoch, rank) = if let SymbolOrder::Joint { .. } = order {
            let (cycle, symbol) = (st.cycle, st.symbol);
            self.joint_epoch_rank(lane, cycle, symbol)
        } else {
            // rank_phase < K+R et symbol < K+R : la somme tient en u64, le modulo ramène
            // sous K+R.
            let rank = ((u64::from(st.symbol) + u64::from(self.rank_phase[li]))
                % u64::from(geom.symbols_per_visit())) as u32;
            (st.epoch, rank)
        };
        // Les états sont validés à la construction et à la restauration : l'ESI existe.
        // Par défense, un état impossible retombe sur le symbole source 0 plutôt que de paniquer.
        let esi = if matches!(order, SymbolOrder::Joint { .. }) && self.joint_repairs != geom.r {
            self.wide_joint_esi(epoch, rank)
        } else {
            geom.esi(lane, epoch, rank)
        }
        .unwrap_or(0);
        let visit = self.slice[li];
        let st = &mut self.lanes[li];
        let frag = st.frag;
        advance(&geom, order, visit, lane, st);
        if let SymbolOrder::Joint { .. } = order {
            let (cycle, symbol) = (self.lanes[li].cycle, self.lanes[li].symbol);
            self.lanes[li].epoch = self.joint_epoch_rank(lane, cycle, symbol).0;
        }
        PacketSpec::Data { block, esi, frag }
    }

    fn validate_lane(&self, lane: Lane, st: &LaneState) -> Result<(), SchedError> {
        if st.block_pos >= self.geom.chunk_count {
            return Err(SchedError::State("position de bloc hors de 0..C"));
        }
        if st.symbol >= self.slice[lane.index()] {
            return Err(SchedError::State("rang de symbole hors de la visite"));
        }
        if st.frag >= FRAGMENTS {
            return Err(SchedError::State("fragment hors de 0..8"));
        }
        if !self.geom.epoch_fits(lane, st.epoch) {
            return Err(SchedError::State("époque hors du domaine d'ESI"));
        }
        if let SymbolOrder::Joint { .. } = self.order {
            if self.joint_epoch_rank(lane, st.cycle, st.symbol).0 != st.epoch {
                return Err(SchedError::State("époque incohérente avec le tour"));
            }
        }
        Ok(())
    }
}

/// Avance d'un fragment de données.
fn advance(geom: &Geometry, order: SymbolOrder, visit: u32, lane: Lane, st: &mut LaneState) {
    st.frag += 1;
    if st.frag < FRAGMENTS {
        return;
    }
    st.frag = 0;
    let c = geom.chunk_count;
    match order {
        SymbolOrder::BlockMajor => {
            st.symbol += 1;
            if st.symbol < visit {
                return;
            }
            st.symbol = 0;
            st.block_pos += 1;
            if st.block_pos < c {
                return;
            }
        }
        SymbolOrder::Interleaved { window } | SymbolOrder::Joint { window } => {
            let base = st.block_pos - st.block_pos % window;
            // Dernière fenêtre éventuellement partielle : C - base < window.
            let width = window.min(c - base);
            let j = st.block_pos - base + 1;
            if j < width {
                st.block_pos = base + j;
                return;
            }
            st.symbol += 1;
            if st.symbol < visit {
                st.block_pos = base;
                return;
            }
            st.symbol = 0;
            // base + width ≤ C ≤ 0xfffffffe : pas de débordement.
            st.block_pos = base + width;
            if st.block_pos < c {
                return;
            }
        }
    }
    st.block_pos = 0;
    st.cycle = st.cycle.wrapping_add(1);
    st.epoch = geom.next_epoch(lane, st.epoch);
}

/// Identifiant de politique, inscrit dans l'état sérialisé.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PolicyKind {
    /// Carrousel P0 de référence (DOSSIER §7.1).
    P0Carousel,
    /// Expérimental : permutation affine par tour R1-S (RECHERCHE_V2 §3.2).
    R1sAffine,
    /// Expérimental : entrelacement des symboles entre `window` blocs.
    Interleaved { window: u32 },
    /// Hors P0 : fenêtre conjointe des quatre voies, tranches de rangs pondérées (ADR 0010).
    Joint { window: u32 },
    /// LABORATOIRE (banc seulement) : fenêtre conjointe dont chaque tour émet
    /// K + ceil(`repair_quarters`·R/4) rangs par bloc au lieu de K + R
    /// ([`JointPolicy::with_pass_repairs`]).
    JointRedundant { window: u32, repair_quarters: u32 },
    /// Hors P0 : entrelacement par fenêtres de `window` blocs, départs des voies pondérés
    /// par leurs cadences et, si `rank_rotation`, rotation des rangs de symbole par voie
    /// (ADR 0010).
    Staggered { window: u32, rank_rotation: bool },
}

impl PolicyKind {
    fn code(self) -> (u8, u32) {
        match self {
            PolicyKind::P0Carousel => (0, 0),
            PolicyKind::R1sAffine => (1, 0),
            PolicyKind::Interleaved { window } => (2, window),
            PolicyKind::Staggered {
                window,
                rank_rotation: true,
            } => (3, window),
            PolicyKind::Staggered {
                window,
                rank_rotation: false,
            } => (4, window),
            PolicyKind::Joint { window } => (5, window),
            // window < 2^27 et repair_quarters ≤ 16 (contrôlés à la construction).
            PolicyKind::JointRedundant {
                window,
                repair_quarters,
            } => (6, (window << 4) | (repair_quarters - 1)),
        }
    }
}

/// Ordonnanceur de paquets par voie.
pub trait SchedulePolicy: Send + std::fmt::Debug {
    /// Prochain paquet de la voie (un appel = un slot de cette voie).
    fn next(&mut self, lane: Lane) -> PacketSpec;

    /// Politique et paramètres.
    fn kind(&self) -> PolicyKind;

    /// Vrai uniquement pour le carrousel P0 normatif.
    fn is_reference_p0(&self) -> bool {
        self.kind() == PolicyKind::P0Carousel
    }

    /// Géométrie de la session.
    fn geometry(&self) -> &Geometry;

    /// Curseur courant d'une voie.
    fn lane_state(&self, lane: Lane) -> LaneState;

    /// Bloc du prochain fragment de données de la voie.
    fn current_block(&self, lane: Lane) -> u32;

    /// Nombre d'encodeurs de blocs utilisés simultanément par une voie (taille minimale utile
    /// du cache d'encodeurs, par voie active).
    fn blocks_in_flight(&self) -> usize {
        1
    }

    /// Encodeurs distincts utilisés simultanément par les quatre voies (taille minimale utile
    /// du cache d'encodeurs de l'émetteur). Par défaut, les voies travaillent sur des blocs
    /// différents.
    fn encoder_working_set(&self) -> usize {
        LANES.saturating_mul(self.blocks_in_flight())
    }

    /// État complet sérialisé (format fixe, CRC32C) pour reprise du TX.
    fn save_state(&self) -> Vec<u8>;

    /// Restaure un état produit par [`SchedulePolicy::save_state`] de la même politique avec
    /// les mêmes paramètres ; l'état courant n'est pas modifié en cas d'erreur.
    fn restore_state(&mut self, bytes: &[u8]) -> Result<(), SchedError>;
}

// --- Sérialisation -------------------------------------------------------------------------

const STATE_MAGIC: [u8; 8] = *b"VQSCHED1";
const LANE_STATE_LEN: usize = 8 + 4 + 4 + 4 + 1 + 8;
/// Longueur fixe d'un état sérialisé de politique.
pub const POLICY_STATE_LEN: usize = 8 + 1 + 4 + 4 + 4 + 4 + LANES * LANE_STATE_LEN + 4;

/// Sérialise un état de politique. Les trois politiques de la crate se résument entièrement
/// à (politique, géométrie, curseurs des voies) : la session s'en sert aussi pour composer un
/// état de reprise à partir de curseurs pris à des instants différents selon la voie.
pub(crate) fn encode_state(
    kind: PolicyKind,
    geom: &Geometry,
    lanes: &[LaneState; LANES],
) -> Vec<u8> {
    let (code, window) = kind.code();
    let mut out = Vec::with_capacity(POLICY_STATE_LEN);
    out.extend_from_slice(&STATE_MAGIC);
    out.push(code);
    out.extend_from_slice(&window.to_be_bytes());
    out.extend_from_slice(&geom.chunk_count.to_be_bytes());
    out.extend_from_slice(&geom.k.to_be_bytes());
    out.extend_from_slice(&geom.esi_limit.to_be_bytes());
    for st in lanes {
        out.extend_from_slice(&st.cycle.to_be_bytes());
        out.extend_from_slice(&st.epoch.to_be_bytes());
        out.extend_from_slice(&st.block_pos.to_be_bytes());
        out.extend_from_slice(&st.symbol.to_be_bytes());
        out.push(st.frag);
        out.extend_from_slice(&st.slot.to_be_bytes());
    }
    let crc = vq_wire::crc32c(&out);
    out.extend_from_slice(&crc.to_be_bytes());
    out
}

/// Lecteur big-endian sur un tampon dont la longueur a déjà été vérifiée.
struct Reader<'a> {
    buf: &'a [u8],
    pos: usize,
}

impl Reader<'_> {
    fn take<const N: usize>(&mut self) -> Result<[u8; N], SchedError> {
        let end = self
            .pos
            .checked_add(N)
            .filter(|&e| e <= self.buf.len())
            .ok_or(SchedError::State("état tronqué"))?;
        let mut out = [0u8; N];
        out.copy_from_slice(&self.buf[self.pos..end]);
        self.pos = end;
        Ok(out)
    }
    fn u8(&mut self) -> Result<u8, SchedError> {
        Ok(self.take::<1>()?[0])
    }
    fn u32(&mut self) -> Result<u32, SchedError> {
        Ok(u32::from_be_bytes(self.take()?))
    }
    fn u64(&mut self) -> Result<u64, SchedError> {
        Ok(u64::from_be_bytes(self.take()?))
    }
}

fn decode_state(
    core: &Core,
    kind: PolicyKind,
    bytes: &[u8],
) -> Result<[LaneState; LANES], SchedError> {
    if bytes.len() != POLICY_STATE_LEN {
        return Err(SchedError::State("longueur d'état inattendue"));
    }
    let (body, crc) = bytes.split_at(POLICY_STATE_LEN - 4);
    let mut stored = [0u8; 4];
    stored.copy_from_slice(crc);
    if vq_wire::crc32c(body) != u32::from_be_bytes(stored) {
        return Err(SchedError::State("CRC32C de l'état invalide"));
    }
    let mut r = Reader { buf: body, pos: 0 };
    if r.take::<8>()? != STATE_MAGIC {
        return Err(SchedError::State("magic d'état invalide"));
    }
    let (code, window) = kind.code();
    if r.u8()? != code || r.u32()? != window {
        return Err(SchedError::StateMismatch);
    }
    let g = &core.geom;
    if r.u32()? != g.chunk_count || r.u32()? != g.k || r.u32()? != g.esi_limit {
        return Err(SchedError::StateMismatch);
    }
    let mut lanes = [LaneState::default(); LANES];
    for (lane, st) in Lane::ALL.iter().zip(lanes.iter_mut()) {
        *st = LaneState {
            cycle: r.u64()?,
            epoch: r.u32()?,
            block_pos: r.u32()?,
            symbol: r.u32()?,
            frag: r.u8()?,
            slot: r.u64()?,
        };
        core.validate_lane(*lane, st)?;
    }
    Ok(lanes)
}

// --- P0 ------------------------------------------------------------------------------------

/// Carrousel P0 de référence, ordre exact du DOSSIER §7.1.
///
/// Pour la voie `lane` : décalage `o = floor(lane·C/4)` ; le cycle visite les blocs
/// `(o + i) mod C` pour i = 0..C ; chaque visite émet les ESI 0..K-1 puis
/// `K + (4e + lane)·R + j` pour j = 0..R-1 ; chaque symbole en 8 fragments consécutifs ;
/// slot `s ≡ 0 (mod 16)` = fragment `floor(s/16) mod 8` du manifeste. Mémoire constante,
/// indépendante de C.
#[derive(Debug, Clone)]
pub struct P0Carousel {
    core: Core,
}

impl P0Carousel {
    pub fn new(geom: Geometry) -> P0Carousel {
        P0Carousel {
            core: Core::new(geom, SymbolOrder::BlockMajor),
        }
    }

    fn block_of(geom: &Geometry, lane: Lane, pos: u32) -> u32 {
        // offset < C et pos < C : la somme tient en u64, le modulo ramène sous C.
        ((u64::from(geom.lane_offset(lane)) + u64::from(pos)) % u64::from(geom.chunk_count)) as u32
    }
}

impl SchedulePolicy for P0Carousel {
    fn next(&mut self, lane: Lane) -> PacketSpec {
        let geom = self.core.geom;
        self.core.next(lane, |pos| Self::block_of(&geom, lane, pos))
    }
    fn kind(&self) -> PolicyKind {
        PolicyKind::P0Carousel
    }
    fn geometry(&self) -> &Geometry {
        &self.core.geom
    }
    fn lane_state(&self, lane: Lane) -> LaneState {
        self.core.lanes[lane.index()]
    }
    fn current_block(&self, lane: Lane) -> u32 {
        Self::block_of(
            &self.core.geom,
            lane,
            self.core.lanes[lane.index()].block_pos,
        )
    }
    fn save_state(&self) -> Vec<u8> {
        encode_state(self.kind(), &self.core.geom, &self.core.lanes)
    }
    fn restore_state(&mut self, bytes: &[u8]) -> Result<(), SchedError> {
        self.core.lanes = decode_state(&self.core, self.kind(), bytes)?;
        Ok(())
    }
}

// --- R1-S : permutation affine par tour ----------------------------------------------------

/// Domaine ASCII de la dérivation R1-S (version 1 de cette méthode de tirage).
pub const R1S_DOMAIN: &[u8] = b"VQ-R1S-AFFINE-v1";

/// Au-delà de ce nombre de tirages rejetés (probabilité négligeable : la proportion d'entiers
/// premiers avec C dépasse 0,2 pour tout C < 2^32), `a = 1` est retenu afin que la boucle
/// termine toujours. Le repli est déterministe, donc identique chez tous les émetteurs.
const MAX_DRAWS: u32 = 1 << 16;

/// Flux d'entiers 64 bits dérivé d'une graine par SHA-256 en mode compteur.
struct WordStream {
    seed: [u8; 32],
    counter: u64,
    block: [u8; 32],
    used: usize,
}

impl WordStream {
    fn new(seed: [u8; 32]) -> WordStream {
        WordStream {
            seed,
            counter: 0,
            block: [0; 32],
            used: 4,
        }
    }

    fn next_word(&mut self) -> u64 {
        if self.used == 4 {
            let mut h = Sha256::new();
            h.update(self.seed);
            h.update(self.counter.to_be_bytes());
            self.block.copy_from_slice(&h.finalize());
            self.counter = self.counter.wrapping_add(1);
            self.used = 0;
        }
        let mut w = [0u8; 8];
        w.copy_from_slice(&self.block[self.used * 8..self.used * 8 + 8]);
        self.used += 1;
        u64::from_be_bytes(w)
    }

    /// Entier uniforme dans [0, n) par rejet des mots ≥ floor(2^64/n)·n ; `n ≥ 1`.
    fn uniform(&mut self, n: u32) -> u32 {
        let n = u128::from(n.max(1));
        let zone = ((1u128 << 64) / n) * n;
        loop {
            let w = u128::from(self.next_word());
            if w < zone {
                return (w % n) as u32;
            }
        }
    }
}

fn gcd(mut a: u64, mut b: u64) -> u64 {
    while b != 0 {
        (a, b) = (b, a % b);
    }
    a
}

/// Coefficients (a, c) de la permutation `b = (a·i + c) mod C` du tour `round` de `lane`.
///
/// Méthode (documentée pour interopérer en laboratoire) :
/// 1. `s = SHA-256(manifest_id || "VQ-R1S-AFFINE-v1" || u64be(round) || u8(lane))` ;
/// 2. flux de mots : `SHA-256(s || u64be(compteur))` pour compteur = 0, 1, …, chaque condensé
///    donnant quatre u64 big-endian consommés de gauche à droite, jamais réutilisés ;
/// 3. tirage uniforme dans [0, n) par rejet des mots ≥ floor(2^64/n)·n ;
/// 4. `a` : tirages successifs dans [0, C) jusqu'au premier x tel que gcd(x, C) = 1
///    (uniforme sur les inversibles de Z/CZ) ; puis `c` : un tirage dans [0, C) ;
/// 5. C = 1 : aucun tirage, (a, c) = (1, 0) donc b = 0.
pub fn r1s_affine_params(
    manifest_id: &[u8; 32],
    round: u64,
    lane: Lane,
    chunk_count: u32,
) -> (u32, u32) {
    if chunk_count <= 1 {
        return (1, 0);
    }
    let mut h = Sha256::new();
    h.update(manifest_id);
    h.update(R1S_DOMAIN);
    h.update(round.to_be_bytes());
    h.update([lane.index() as u8]);
    let mut seed = [0u8; 32];
    seed.copy_from_slice(&h.finalize());
    let mut stream = WordStream::new(seed);
    let c64 = u64::from(chunk_count);
    let mut a = 1;
    for _ in 0..MAX_DRAWS {
        let x = stream.uniform(chunk_count);
        if gcd(u64::from(x), c64) == 1 {
            a = x;
            break;
        }
    }
    let c = stream.uniform(chunk_count);
    (a, c)
}

/// EXPÉRIMENTAL (R1-S, RECHERCHE_V2 §3.2) : n'est pas le profil P0.
///
/// Même flux que P0 (slots manifeste, K sources puis R réparations par visite, ESI
/// `K + (4e + lane)·R + j`, 8 fragments consécutifs) ; seul l'ordre des blocs change : au
/// cycle r de la voie `lane`, la position i visite le bloc `(a·i + c) mod C` avec (a, c) de
/// [`r1s_affine_params`] pour `round = r` (le compteur de cycles, qui ne revient jamais à 0,
/// contrairement à l'époque e). Chaque cycle reste une bijection des C blocs.
#[derive(Debug, Clone)]
pub struct R1sAffinePolicy {
    core: Core,
    manifest_id: [u8; 32],
    /// (tour, a, c) en cache par voie : recalculés seulement au changement de cycle.
    params: [(u64, u32, u32); LANES],
}

impl R1sAffinePolicy {
    pub fn new(geom: Geometry, manifest_id: [u8; 32]) -> R1sAffinePolicy {
        let mut p = R1sAffinePolicy {
            core: Core::new(geom, SymbolOrder::BlockMajor),
            manifest_id,
            params: [(0, 1, 0); LANES],
        };
        p.refresh_all();
        p
    }

    fn refresh(&mut self, lane: Lane) {
        let round = self.core.lanes[lane.index()].cycle;
        let (a, c) = r1s_affine_params(&self.manifest_id, round, lane, self.core.geom.chunk_count);
        self.params[lane.index()] = (round, a, c);
    }

    fn refresh_all(&mut self) {
        for lane in Lane::ALL {
            self.refresh(lane);
        }
    }

    fn block_of(chunk_count: u32, (_, a, c): (u64, u32, u32), pos: u32) -> u32 {
        let n = u64::from(chunk_count);
        ((u64::from(a) * u64::from(pos) + u64::from(c)) % n) as u32
    }
}

impl SchedulePolicy for R1sAffinePolicy {
    fn next(&mut self, lane: Lane) -> PacketSpec {
        if self.params[lane.index()].0 != self.core.lanes[lane.index()].cycle {
            self.refresh(lane);
        }
        let params = self.params[lane.index()];
        let c = self.core.geom.chunk_count;
        self.core.next(lane, |pos| Self::block_of(c, params, pos))
    }
    fn kind(&self) -> PolicyKind {
        PolicyKind::R1sAffine
    }
    fn geometry(&self) -> &Geometry {
        &self.core.geom
    }
    fn lane_state(&self, lane: Lane) -> LaneState {
        self.core.lanes[lane.index()]
    }
    fn current_block(&self, lane: Lane) -> u32 {
        let st = self.core.lanes[lane.index()];
        let params = if self.params[lane.index()].0 == st.cycle {
            self.params[lane.index()]
        } else {
            let (a, c) = r1s_affine_params(
                &self.manifest_id,
                st.cycle,
                lane,
                self.core.geom.chunk_count,
            );
            (st.cycle, a, c)
        };
        Self::block_of(self.core.geom.chunk_count, params, st.block_pos)
    }
    fn save_state(&self) -> Vec<u8> {
        encode_state(self.kind(), &self.core.geom, &self.core.lanes)
    }
    fn restore_state(&mut self, bytes: &[u8]) -> Result<(), SchedError> {
        self.core.lanes = decode_state(&self.core, self.kind(), bytes)?;
        self.refresh_all();
        Ok(())
    }
}

// --- Entrelacement entre blocs -------------------------------------------------------------

/// EXPÉRIMENTAL : entrelacement des symboles entre blocs, n'est pas le profil P0.
///
/// Ordre des blocs identique à P0 (position i → bloc `(floor(lane·C/4) + i) mod C`). Les
/// positions sont groupées en fenêtres alignées de W positions consécutives
/// ([0, W), [W, 2W), …, la dernière éventuellement partielle de largeur `C mod W`). Dans une
/// fenêtre de largeur w, l'ordre est : rang de symbole s = 0 pour les w blocs (dans l'ordre
/// des positions), puis s = 1 pour les w blocs, … jusqu'à s = K+R-1 ; puis fenêtre suivante.
/// Le rang s se traduit en ESI comme en P0 (s < K : source s ; sinon réparation
/// `K + (4e + lane)·R + (s - K)`), chaque symbole restant émis en 8 fragments consécutifs.
///
/// Motivation : une rafale de pertes de L slots consécutifs retire ~L/8 symboles répartis sur w
/// blocs au lieu de les concentrer sur un seul bloc (qui ne dispose que de R réparations par
/// visite). Coût : w encodeurs actifs par voie, et un bloc n'est complet qu'à la fin de sa
/// fenêtre. W = 1 redonne exactement l'ordre P0.
#[derive(Debug, Clone)]
pub struct InterleavedPolicy {
    core: Core,
    window: u32,
}

impl InterleavedPolicy {
    pub fn new(geom: Geometry, window: u32) -> Result<InterleavedPolicy, SchedError> {
        if window == 0 {
            return Err(SchedError::Window);
        }
        Ok(InterleavedPolicy {
            core: Core::new(geom, SymbolOrder::Interleaved { window }),
            window,
        })
    }

    /// Largeur W des fenêtres.
    pub fn window(&self) -> u32 {
        self.window
    }
}

impl SchedulePolicy for InterleavedPolicy {
    fn next(&mut self, lane: Lane) -> PacketSpec {
        let geom = self.core.geom;
        self.core
            .next(lane, |pos| P0Carousel::block_of(&geom, lane, pos))
    }
    fn kind(&self) -> PolicyKind {
        PolicyKind::Interleaved {
            window: self.window,
        }
    }
    fn geometry(&self) -> &Geometry {
        &self.core.geom
    }
    fn lane_state(&self, lane: Lane) -> LaneState {
        self.core.lanes[lane.index()]
    }
    fn current_block(&self, lane: Lane) -> u32 {
        P0Carousel::block_of(
            &self.core.geom,
            lane,
            self.core.lanes[lane.index()].block_pos,
        )
    }
    fn blocks_in_flight(&self) -> usize {
        self.window.min(self.core.geom.chunk_count) as usize
    }
    fn save_state(&self) -> Vec<u8> {
        encode_state(self.kind(), &self.core.geom, &self.core.lanes)
    }
    fn restore_state(&mut self, bytes: &[u8]) -> Result<(), SchedError> {
        self.core.lanes = decode_state(&self.core, self.kind(), bytes)?;
        Ok(())
    }
}

// --- Fenêtres entrelacées décalées (expérimental, ablation de l'ADR 0010) ------------------

/// Fenêtre par défaut de [`StaggeredPolicy`] : 32 blocs par voie (choix chiffré dans
/// `research/reports/M4_ordonnancement.md`). Elle borne à 4 × 32 = 128 les encodeurs de
/// l'émetteur et, côté récepteur, les blocs ouverts simultanément par une voie.
pub const DEFAULT_STAGGERED_WINDOW: u32 = 32;

/// Fenêtre par défaut de [`JointPolicy`], ordonnancement par défaut de l'émetteur (ADR 0010) :
/// 64 blocs (16 Mio de données) partagés par les quatre voies. Côté émetteur, 64 + 4
/// encodeurs en cache. Côté récepteur, environ 64 blocs ouverts SEULEMENT si chaque bloc
/// aboutit pendant le passage de sa fenêtre (pertes faibles, aucune absence), sous les LRU
/// par défaut de vq-rx (`tracked_blocks` = 256, index des fragments = 64) ; sinon voir
/// [`JointPolicy`].
pub const DEFAULT_JOINT_WINDOW: u32 = 64;

/// HORS P0, EXPÉRIMENTAL : ablation de l'ADR 0010 (l'ordonnancement par défaut de l'émetteur
/// est [`JointPolicy`]).
///
/// Même flux par voie que P0 (slot manifeste 1/16, 8 fragments consécutifs par symbole,
/// K sources puis R = ceil(K/4) réparations par bloc et par cycle, ESI de réparation
/// `K + (4e + lane)·R + j` frais à chaque cycle). Trois différences, toutes limitées à
/// l'ORDRE d'émission (le format des paquets et l'identité des symboles ne changent pas) :
///
/// 1. **Départs pondérés par les cadences** : la voie `lane` démarre au bloc
///    [`Geometry::staggered_offset`] (0, C/7, 3C/7, 5C/7) au lieu de floor(lane·C/4) ;
///    position i → bloc `(o + i) mod C`.
/// 2. **Entrelacement par fenêtres** de W positions consécutives (la dernière éventuellement
///    partielle) : rang de symbole r pour les w blocs de la fenêtre, puis r+1, etc. Une
///    perte en rafale ou une absence du récepteur se répartit sur W blocs au lieu de vider
///    un seul bloc ; pour C ≤ W, tout le fichier est entrelacé.
/// 3. **Rotation des rangs** ([`Geometry::staggered_rank_phase`]) : le rang r d'une visite de
///    la voie émet le symbole `(r + φ_lane) mod (K+R)` (s < K : source s ; sinon réparation
///    `K + (4e + lane)·R + (s - K)`). Sans elle, des voies qui parcourent les mêmes blocs en
///    même temps émettent toutes les mêmes sources dans le même ordre.
///
/// Chaque voie, seule, parcourt toujours les C blocs à chaque cycle avec K + R symboles par
/// bloc : la voie B couvre tout le fichier et un récepteur arrivant à n'importe quel moment
/// finit par tout recevoir. Mémoire constante, indépendante de C ; W encodeurs en vol par voie.
#[derive(Debug, Clone)]
pub struct StaggeredPolicy {
    core: Core,
    window: u32,
    rank_rotation: bool,
}

impl StaggeredPolicy {
    /// Politique complète : fenêtres de `window` blocs, départs pondérés, rotation des rangs.
    pub fn new(geom: Geometry, window: u32) -> Result<StaggeredPolicy, SchedError> {
        Self::with_rank_rotation(geom, window, true)
    }

    /// Variante d'ablation : `rank_rotation = false` garde l'ordre des rangs du P0 (K sources
    /// puis R réparations) dans chaque visite.
    pub fn with_rank_rotation(
        geom: Geometry,
        window: u32,
        rank_rotation: bool,
    ) -> Result<StaggeredPolicy, SchedError> {
        if window == 0 {
            return Err(SchedError::Window);
        }
        let mut core = Core::new(geom, SymbolOrder::Interleaved { window });
        if rank_rotation {
            for lane in Lane::ALL {
                core.rank_phase[lane.index()] = geom.staggered_rank_phase(lane);
            }
        }
        Ok(StaggeredPolicy {
            core,
            window,
            rank_rotation,
        })
    }

    /// Largeur W des fenêtres.
    pub fn window(&self) -> u32 {
        self.window
    }

    fn block_of(geom: &Geometry, lane: Lane, pos: u32) -> u32 {
        // offset < C et pos < C : la somme tient en u64, le modulo ramène sous C.
        ((u64::from(geom.staggered_offset(lane)) + u64::from(pos)) % u64::from(geom.chunk_count))
            as u32
    }
}

impl SchedulePolicy for StaggeredPolicy {
    fn next(&mut self, lane: Lane) -> PacketSpec {
        let geom = self.core.geom;
        self.core.next(lane, |pos| Self::block_of(&geom, lane, pos))
    }
    fn kind(&self) -> PolicyKind {
        PolicyKind::Staggered {
            window: self.window,
            rank_rotation: self.rank_rotation,
        }
    }
    fn geometry(&self) -> &Geometry {
        &self.core.geom
    }
    fn lane_state(&self, lane: Lane) -> LaneState {
        self.core.lanes[lane.index()]
    }
    fn current_block(&self, lane: Lane) -> u32 {
        Self::block_of(
            &self.core.geom,
            lane,
            self.core.lanes[lane.index()].block_pos,
        )
    }
    fn blocks_in_flight(&self) -> usize {
        self.window.min(self.core.geom.chunk_count) as usize
    }
    fn save_state(&self) -> Vec<u8> {
        encode_state(self.kind(), &self.core.geom, &self.core.lanes)
    }
    fn restore_state(&mut self, bytes: &[u8]) -> Result<(), SchedError> {
        self.core.lanes = decode_state(&self.core, self.kind(), bytes)?;
        Ok(())
    }
}

// --- Fenêtre conjointe des quatre voies ------------------------------------------------------

/// Tranche de rangs par visite de [`JointPolicy`] : ceil((K+R)/7) pour B, le double pour H,
/// V, D (deux fois plus rapides). Une visite des quatre voies couvre ainsi
/// 7·ceil((K+R)/7) ≥ K+R rangs par bloc, dans le même temps pour chaque voie.
pub fn joint_slice(geom: &Geometry, lane: Lane) -> u32 {
    let b = geom.symbols_per_visit().div_ceil(7);
    if lane == Lane::B {
        b
    } else {
        // K+R ≤ 1,25·2^24 : 2·ceil((K+R)/7) tient dans un u32.
        2 * b
    }
}

/// HORS P0 : fenêtre conjointe des quatre voies (ADR 0010).
///
/// Les quatre voies parcourent les MÊMES fenêtres de W blocs, dans le même ordre (position i
/// → bloc i), au même rythme : à chaque tour (passage sur les C blocs), une voie émet pour
/// chaque bloc d'une fenêtre une tranche de `n_lane` rangs ([`joint_slice`] : n_B pour B,
/// 2·n_B pour H, V, D), entrelacée sur les blocs de la fenêtre (rang t pour les w blocs,
/// puis t+1…). Grâce aux cadences 1:2:2:2, les quatre voies quittent la fenêtre ensemble.
///
/// Rangs : les K+R rangs d'un bloc sont découpés en 7 unités de n_B rangs (la dernière
/// déborde d'au plus 6 rangs, ramenés au début). Au tour r, B émet l'unité `r mod 7`, H les
/// unités `r+1, r+2`, V `r+3, r+4`, D `r+5, r+6` (mod 7), rang t de la tranche = rang de
/// symbole s (s < K : source s ; sinon réparation `K + (4e + lane)·R + (s - K)`) avec
/// l'époque e = r (ramenée dans le domaine d'ESI) : à CHAQUE tour, les tranches des quatre
/// voies forment une partition des K+R rangs (un récepteur qui voit tout reçoit K+R symboles
/// distincts par bloc pendant le seul passage de la fenêtre) et les réparations sont
/// fraîches ; les sources reviennent à chaque tour (cumul des fragments côté récepteur).
///
/// Chaque voie, seule, couvre tous les rangs de tous les blocs en au plus 7 tours (B : une
/// unité par tour) : la voie B couvre tout le fichier. Mémoire de l'émetteur : W + 4
/// encodeurs partagés par les voies, quel que soit C.
///
/// Récepteur : environ W blocs ouverts à la fois SEULEMENT si chaque bloc aboutit pendant le
/// passage de sa fenêtre (pertes faibles, aucune absence). Dès qu'un passage ne suffit pas
/// (absence du récepteur, pertes fortes, voie B seule qui n'apporte qu'une unité de rangs
/// par tour), les blocs incomplets restent ouverts jusqu'au tour suivant : O(C) blocs
/// ouverts et un disque temporaire de l'ordre de la taille du fichier, PLUS qu'avec P0 en
/// voie B seule (1 bloc ouvert) ou avec des absences (simulation, C = 4096, aveugle 30 s
/// toutes les 3 min : 4096 blocs contre 1103 ; `research/reports/M4_ordonnancement.md`).
#[derive(Debug, Clone)]
pub struct JointPolicy {
    core: Core,
    window: u32,
    /// R' = ceil(q·R/4) réparations par tour ; q = 4 pour la politique de l'ADR 0010.
    repair_quarters: u32,
}

impl JointPolicy {
    pub fn new(geom: Geometry, window: u32) -> Result<JointPolicy, SchedError> {
        Self::build(geom, window, 4)
    }

    /// LABORATOIRE (banc de simulation seulement, absent de `PolicyChoice`) : redondance
    /// accrue par passage. Chaque tour émet K + R' rangs par bloc, R' = ceil(q·R/4) pour
    /// `repair_quarters` = q dans 4..=16 (q = 4 : exactement [`JointPolicy::new`]). Les sept
    /// unités grossissent d'autant : un tour dure (K+R')/(K+R) fois plus longtemps. Pour
    /// q > 4, la réparation j d'un tour d'époque e a l'ESI `K + 4e·R + j` (plage des quatre
    /// voies réunies ; les tranches d'un tour étant disjointes, aucune collision).
    pub fn with_pass_repairs(
        geom: Geometry,
        window: u32,
        repair_quarters: u32,
    ) -> Result<JointPolicy, SchedError> {
        if !(4..=16).contains(&repair_quarters) || window >= 1 << 27 {
            return Err(SchedError::Window);
        }
        Self::build(geom, window, repair_quarters)
    }

    fn build(geom: Geometry, window: u32, repair_quarters: u32) -> Result<JointPolicy, SchedError> {
        if window == 0 {
            return Err(SchedError::Window);
        }
        let mut core = Core::new(geom, SymbolOrder::Joint { window });
        // q·R ≤ 16·2^22 : pas de débordement ; R' ≤ 4R.
        core.joint_repairs = (repair_quarters * geom.r).div_ceil(4);
        let nb = (geom.k + core.joint_repairs).div_ceil(7);
        // Unité de départ au tour 0 : B 0, H 1-2, V 3-4, D 5-6.
        let phases = [0u32, 1, 3, 5];
        for lane in Lane::ALL {
            core.slice[lane.index()] = if lane == Lane::B { nb } else { 2 * nb };
            core.rank_phase[lane.index()] = phases[lane.index()];
        }
        Ok(JointPolicy {
            core,
            window,
            repair_quarters,
        })
    }

    /// Réparations émises par bloc et par tour (R, ou R' de la variante de laboratoire).
    pub fn pass_repairs(&self) -> u32 {
        self.core.joint_repairs
    }

    /// Largeur W des fenêtres.
    pub fn window(&self) -> u32 {
        self.window
    }
}

impl SchedulePolicy for JointPolicy {
    fn next(&mut self, lane: Lane) -> PacketSpec {
        self.core.next(lane, |pos| pos)
    }
    fn kind(&self) -> PolicyKind {
        if self.repair_quarters == 4 {
            PolicyKind::Joint {
                window: self.window,
            }
        } else {
            PolicyKind::JointRedundant {
                window: self.window,
                repair_quarters: self.repair_quarters,
            }
        }
    }
    fn geometry(&self) -> &Geometry {
        &self.core.geom
    }
    fn lane_state(&self, lane: Lane) -> LaneState {
        self.core.lanes[lane.index()]
    }
    fn current_block(&self, lane: Lane) -> u32 {
        self.core.lanes[lane.index()].block_pos
    }
    fn blocks_in_flight(&self) -> usize {
        self.window.min(self.core.geom.chunk_count) as usize
    }
    fn encoder_working_set(&self) -> usize {
        // Fenêtre partagée, plus quelques blocs de la fenêtre suivante entamée par une voie en
        // avance de quelques slots au changement de fenêtre.
        self.blocks_in_flight().saturating_add(LANES)
    }
    fn save_state(&self) -> Vec<u8> {
        encode_state(self.kind(), &self.core.geom, &self.core.lanes)
    }
    fn restore_state(&mut self, bytes: &[u8]) -> Result<(), SchedError> {
        self.core.lanes = decode_state(&self.core, self.kind(), bytes)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn geometry_limits() {
        assert!(Geometry::new(0, 10).is_err());
        assert!(Geometry::new(u32::MAX, 10).is_err());
        assert!(Geometry::new(0xffff_fffe, 1026).is_ok());
        assert!(Geometry::new(1, 0).is_err());
        assert!(Geometry::with_esi_limit(1, 4, MAX_ESI + 1).is_err());
        // K=8, R=2 : e=0 voie D = ESI 8+3·2+1 = 15.
        assert!(Geometry::with_esi_limit(1, 8, 15).is_ok());
        assert_eq!(
            Geometry::with_esi_limit(1, 8, 14),
            Err(SchedError::EsiSpace {
                k: 8,
                r: 2,
                limit: 14
            })
        );
    }

    #[test]
    fn max_epoch_matches_fits() {
        // (1, 4) : K=1, R=1, la voie D à e=0 occupe exactement l'ESI 4.
        for (k, limit) in [(1026u32, MAX_ESI), (8, 100), (5, 37), (1, 4)] {
            let g = Geometry::with_esi_limit(7, k, limit).unwrap();
            for lane in Lane::ALL {
                let m = g.max_epoch(lane);
                assert!(g.epoch_fits(lane, m));
                assert!(!g.epoch_fits(lane, m + 1));
                assert_eq!(g.next_epoch(lane, m), 0);
            }
        }
    }

    #[test]
    fn gcd_and_uniform() {
        assert_eq!(gcd(12, 18), 6);
        assert_eq!(gcd(7, 0), 7);
        let mut s = WordStream::new([0; 32]);
        for n in [1u32, 2, 3, 1000, u32::MAX] {
            for _ in 0..50 {
                assert!(s.uniform(n) < n);
            }
        }
    }

    #[test]
    fn corrupted_state_is_rejected_without_panic() {
        let geom = Geometry::new(5, 9).unwrap();
        let mut p = P0Carousel::new(geom);
        for _ in 0..1000 {
            p.next(Lane::H);
        }
        let saved = p.save_state();
        assert_eq!(saved.len(), POLICY_STATE_LEN);
        for i in 0..saved.len() {
            let mut bad = saved.clone();
            bad[i] ^= 0x40;
            assert!(p.clone().restore_state(&bad).is_err(), "octet {i}");
        }
        assert!(p.restore_state(&saved[..10]).is_err());
        assert!(p.restore_state(&[]).is_err());
        // Mêmes octets, autre politique : refusé.
        let mut other = InterleavedPolicy::new(geom, 2).unwrap();
        assert_eq!(other.restore_state(&saved), Err(SchedError::StateMismatch));
    }
}
