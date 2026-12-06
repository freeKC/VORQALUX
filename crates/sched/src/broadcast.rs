//! Horloge de présentation : affecte les paquets des voies aux tuiles selon les cadences.
//!
//! DOSSIER §4.3 : à 60 Hz, B est tenue 6 présentations (10 états/s par tuile), H/V/D 3
//! présentations (20 états/s). Le compteur `n` fourni par l'appelant est celui des images
//! **réellement présentées** (VSync), jamais un minuteur. Une voie due reçoit 18 paquets
//! consécutifs de son flux, affectés aux tuiles 0..17 en ordre ligne-major. Si l'appelant
//! saute des présentations, la voie est mise à jour une seule fois et l'état précédent a
//! simplement duré plus longtemps : aucun paquet n'est sauté.
//!
//! La voie B couvre seule tout l'objet (DOSSIER §1) : [`Broadcaster::new`] l'exige ; une
//! diffusion sans B n'existe qu'en mode laboratoire explicite ([`Broadcaster::new_laboratory`]).
//!
//! L'émetteur est aveugle : aucun compteur ne reflète la progression d'un récepteur.
//!
//! Instrumentation (docs/TRACE_FUNNEL.md §6.2) : chaque mise à jour de voie classe ses 18
//! paquets par type (manifeste, données, bourrage), sépare les fragments sources (ESI < K) des
//! réparations et compte un symbole quand son dernier fragment (`frag = 7`) est émis. Les
//! compteurs sont ceux de la [`TickFrame`] : pour l'image effectivement présentée, ils décrivent
//! exactement ce qui a été affiché jusqu'à elle comprise (états de toutes les voies). Le
//! classement réutilise le [`PacketV1`] déjà produit : aucun paquet de plus, ordre inchangé.

use std::sync::Arc;

use vq_phy::profile::{TILE_COUNT, WORD_BYTES};
use vq_phy::{FrameState, Lane};
use vq_wire::{ManifestV1, PacketType, PacketV1};

use crate::error::TxError;
use crate::policy::{LaneState, FRAGMENTS, LANES, MANIFEST_PERIOD};
use crate::session::TxSession;

/// Ensemble de voies actives.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct LaneSet(u8);

impl LaneSet {
    /// Voie fondamentale seule.
    pub const B_ONLY: LaneSet = LaneSet(0b0001);
    /// B, H, V et D.
    pub const ALL: LaneSet = LaneSet(0b1111);

    pub fn from_lanes(lanes: &[Lane]) -> LaneSet {
        LaneSet(lanes.iter().fold(0, |m, l| m | (1 << l.index())))
    }

    pub fn contains(self, lane: Lane) -> bool {
        self.0 & (1 << lane.index()) != 0
    }

    pub fn is_empty(self) -> bool {
        self.0 == 0
    }

    /// Voies actives dans l'ordre normatif.
    pub fn iter(self) -> impl Iterator<Item = Lane> {
        Lane::ALL.into_iter().filter(move |&l| self.contains(l))
    }
}

/// Cadences et voies actives.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BroadcastConfig {
    /// Présentations pendant lesquelles un état de la voie B est tenu.
    pub hold_b: u32,
    /// Présentations pendant lesquelles un état des voies H, V, D est tenu.
    pub hold_detail: u32,
    /// Voies émises ; les autres restent inactives (coefficient nul) dans toutes les tuiles.
    pub lanes: LaneSet,
    /// Fréquence nominale de présentation (Hz), pour le débit théorique uniquement.
    pub nominal_hz: f64,
}

impl BroadcastConfig {
    /// P0 à 60 Hz : B 6 présentations (10 Hz), H/V/D 3 présentations (20 Hz).
    pub fn p0_60hz(lanes: LaneSet) -> BroadcastConfig {
        BroadcastConfig {
            hold_b: 6,
            hold_detail: 3,
            lanes,
            nominal_hz: 60.0,
        }
    }

    /// Mêmes cadences par seconde à 120 Hz : tenues 12 et 6.
    pub fn p0_120hz(lanes: LaneSet) -> BroadcastConfig {
        BroadcastConfig {
            hold_b: 12,
            hold_detail: 6,
            lanes,
            nominal_hz: 120.0,
        }
    }

    /// Tenue de la voie.
    pub fn hold(&self, lane: Lane) -> u32 {
        if lane == Lane::B {
            self.hold_b
        } else {
            self.hold_detail
        }
    }

    /// Vrai si la voie fondamentale B est émise. Elle seule couvre tout l'objet pour un
    /// récepteur qui ne lit qu'elle (DOSSIER §1, RECHERCHE_V3 §1) : sans elle, un récepteur
    /// « B seul » ne reçoit jamais le manifeste et ne peut pas finir.
    pub fn carries_fundamental(&self) -> bool {
        self.lanes.contains(Lane::B)
    }

    fn validate(&self) -> Result<(), TxError> {
        if self.hold_b == 0 || self.hold_detail == 0 {
            return Err(TxError::Config("tenue nulle"));
        }
        if self.lanes.is_empty() {
            return Err(TxError::Config("aucune voie active"));
        }
        if !(self.nominal_hz.is_finite() && self.nominal_hz > 0.0) {
            return Err(TxError::Config("fréquence nominale invalide"));
        }
        Ok(())
    }
}

/// Compteurs d'émission (côté TX uniquement).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct BroadcastCounters {
    /// Présentations traitées par ce diffuseur.
    pub presentations: u64,
    /// Mises à jour (lots de 18 paquets) par voie.
    pub lane_updates: [u64; LANES],
    /// Paquets affectés aux tuiles par voie depuis la création de ce diffuseur.
    pub packets: [u64; LANES],
    /// Présentations supplémentaires pendant lesquelles un état a été prolongé parce que
    /// l'appelant a sauté la présentation où la voie était due.
    pub prolonged: [u64; LANES],
    /// Slots émis par voie depuis le début de la session (reprise comprise).
    pub slots: [u64; LANES],
    /// Cycles complets par voie depuis le début de la session.
    pub cycles: [u64; LANES],
    /// Bloc du prochain fragment de données par voie (`None` si voie inactive).
    pub current_block: [Option<u32>; LANES],
    /// Paquets manifeste affectés aux tuiles par voie (partition de `packets`).
    pub packets_manifest: [u64; LANES],
    /// Paquets de données affectés aux tuiles par voie (partition de `packets`).
    pub packets_data: [u64; LANES],
    /// Paquets de bourrage affectés aux tuiles par voie (partition de `packets`).
    pub packets_idle: [u64; LANES],
    /// Fragments de symboles sources (ESI < K), partition de `packets_data`.
    pub fragments_source: [u64; LANES],
    /// Fragments de symboles de réparation (ESI ≥ K), partition de `packets_data`.
    pub fragments_repair: [u64; LANES],
    /// Symboles sources dont le dernier fragment (`frag = 7`) a été émis.
    pub symbols_source: [u64; LANES],
    /// Symboles de réparation dont le dernier fragment (`frag = 7`) a été émis.
    pub symbols_repair: [u64; LANES],
    /// Symboles sources **distincts** (couples bloc, ESI < K) dont le dernier fragment a été
    /// émis au moins une fois par ce diffuseur, toutes voies confondues. `symbols_source`
    /// compte des émissions (cycles du carrousel, même symbole sur plusieurs voies) ; celui-ci
    /// plafonne à C × K. Remis à zéro à la création du diffuseur (reprise comprise).
    pub symbols_source_distinct: u64,
}

/// Ensemble des symboles sources déjà émis : un bit par couple (bloc, ESI < K), C × K bits
/// alloués une fois à la création du diffuseur (2 Mio pour 4 Gio), jamais dans le chemin chaud.
struct SourceSeen {
    k: u64,
    bits: Vec<u64>,
}

impl SourceSeen {
    fn new(chunk_count: u32, k: u32) -> SourceSeen {
        let total = u64::from(chunk_count) * u64::from(k);
        SourceSeen {
            k: u64::from(k),
            bits: vec![0; total.div_ceil(64) as usize],
        }
    }

    /// Marque (bloc, ESI) ; vrai si c'est la première fois. Hors bornes : faux.
    fn insert(&mut self, block: u32, esi: u32) -> bool {
        if u64::from(esi) >= self.k {
            return false;
        }
        let i = u64::from(block) * self.k + u64::from(esi);
        let Some(word) = self.bits.get_mut((i / 64) as usize) else {
            return false;
        };
        let mask = 1u64 << (i % 64);
        let new = *word & mask == 0;
        *word |= mask;
        new
    }
}

impl std::fmt::Debug for SourceSeen {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SourceSeen")
            .field("k", &self.k)
            .field("words", &self.bits.len())
            .finish()
    }
}

/// Octets d'un mot de code affiché (message + parité RS) : `PacketV1::WIRE_LEN`.
pub const CODEWORD_BYTES: u64 = PacketV1::WIRE_LEN as u64;
/// Octets d'un paquet sorti de RS (en-tête, charge, CRC32C) : `PacketV1::MESSAGE_LEN`.
pub const PACKET_BYTES: u64 = PacketV1::MESSAGE_LEN as u64;
/// Charge utile d'un fragment : `PacketV1::PAYLOAD_LEN`.
pub const FRAGMENT_PAYLOAD_BYTES: u64 = PacketV1::PAYLOAD_LEN as u64;
/// Fragments par symbole : `PacketV1::FRAGMENTS`.
pub const FRAGMENTS_PER_SYMBOL: u64 = PacketV1::FRAGMENTS as u64;
/// Octets d'un symbole RaptorQ : `ManifestV1::SYMBOL_SIZE`.
pub const SYMBOL_BYTES: u64 = ManifestV1::SYMBOL_SIZE as u64;
/// Paquets par état d'une voie (une tuile par paquet).
pub const TILES_PER_STATE: u64 = TILE_COUNT as u64;

impl BroadcastCounters {
    /// Octets de mots de code affichés par la voie : `packets × 96` (parité RS, manifeste et
    /// bourrage compris).
    pub fn codeword_bytes(&self, lane: Lane) -> u64 {
        self.packets[lane.index()].saturating_mul(CODEWORD_BYTES)
    }

    /// Octets de paquets (message de 60 octets, CRC32C compris) : `packets × 60`.
    pub fn packet_bytes(&self, lane: Lane) -> u64 {
        self.packets[lane.index()].saturating_mul(PACKET_BYTES)
    }

    /// Charge utile émise (manifeste et données, bourrage exclu) : `(manifeste + données) × 32`.
    pub fn payload_bytes(&self, lane: Lane) -> u64 {
        let i = lane.index();
        (self.packets_manifest[i].saturating_add(self.packets_data[i]))
            .saturating_mul(FRAGMENT_PAYLOAD_BYTES)
    }
}

/// Identité d'un paquet de données : (bloc, ESI, fragment).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct DataId {
    pub block: u32,
    pub esi: u32,
    pub frag: u8,
}

/// Résumé borné de l'état d'une voie (ses 18 paquets), sans allocation. `slot_first` situe
/// l'état dans le flux de la voie : l'identité de chaque paquet se recalcule hors ligne à partir
/// de (voie, slot) et des paramètres de session ; le résumé n'en garde que le premier et le
/// dernier paquet de données.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct StateSummary {
    /// Slot (position dans le flux de la voie) du premier paquet de l'état.
    pub slot_first: u64,
    /// Paquets de l'état (18, ou 0 pour une voie inactive).
    pub packets: u32,
    pub manifest: u32,
    pub data: u32,
    pub idle: u32,
    /// Fragments sources (ESI < K) et de réparation parmi `data`.
    pub fragments_source: u32,
    pub fragments_repair: u32,
    /// Symboles dont le dernier fragment est dans cet état.
    pub symbols_source: u32,
    pub symbols_repair: u32,
    /// Premier et dernier paquet de données de l'état.
    pub first_data: Option<DataId>,
    pub last_data: Option<DataId>,
}

impl StateSummary {
    fn note(&mut self, p: &PacketV1, k: u32) {
        self.packets += 1;
        match p.ptype {
            PacketType::Manifest => self.manifest += 1,
            PacketType::Idle => self.idle += 1,
            PacketType::Data => {
                self.data += 1;
                let id = DataId {
                    block: p.block,
                    esi: p.esi,
                    frag: p.frag,
                };
                self.first_data.get_or_insert(id);
                self.last_data = Some(id);
                let last_frag = p.frag == PacketV1::FRAGMENTS - 1;
                if p.esi < k {
                    self.fragments_source += 1;
                    self.symbols_source += u32::from(last_frag);
                } else {
                    self.fragments_repair += 1;
                    self.symbols_repair += u32::from(last_frag);
                }
            }
        }
    }
}

/// Débit émis théorique (aucune perte, aucun récepteur supposé).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ThroughputEstimate {
    /// Paquets par seconde par voie (0 si inactive).
    pub packets_per_s: [f64; LANES],
    /// Octets de payload par seconde, toutes voies actives (32 octets par paquet).
    pub payload_bytes_per_s: f64,
    /// Après retrait des slots manifeste (15/16).
    pub data_bytes_per_s: f64,
    /// Part des symboles sources, K/(K+R), du débit de données.
    pub source_bytes_per_s: f64,
}

/// Résultat d'une présentation.
#[derive(Debug, Clone)]
pub struct TickFrame {
    /// Compteur de présentation `n`.
    pub presentation: u64,
    /// État optique à afficher (partagé : inchangé entre deux mises à jour).
    pub state: Arc<FrameState>,
    /// Voies mises à jour à cette présentation.
    pub updated: [bool; LANES],
    /// Compteurs après cette présentation.
    pub counters: BroadcastCounters,
    /// État de session à partir duquel reprendre après cette image : pour **chaque** voie,
    /// son curseur juste avant sa dernière mise à jour encore affichée (les voies ont des
    /// tenues différentes : à 60 Hz, l'image n = 21 montre le lot B de n = 18 et les détails
    /// de n = 21). Reprendre depuis lui réémet tous les paquets visibles, avec leur tenue
    /// complète (rejouer est sûr, sauter ne l'est pas).
    pub resume_state: Arc<Vec<u8>>,
    /// Résumé de l'état affiché par chaque voie dans cette image (mis à jour ou tenu) ;
    /// `StateSummary::default()` pour une voie inactive ou pas encore émise.
    pub states: [StateSummary; LANES],
}

/// Diffuseur : session d'émission + horloge de présentation.
#[derive(Debug)]
pub struct Broadcaster {
    session: TxSession,
    config: BroadcastConfig,
    state: Arc<FrameState>,
    next_due: [Option<u64>; LANES],
    last: Option<u64>,
    counters: BroadcastCounters,
    states: [StateSummary; LANES],
    /// Curseur de chaque voie juste avant sa dernière mise à jour (base de `resume_state`).
    lane_resume: [LaneState; LANES],
    resume_state: Arc<Vec<u8>>,
    /// Symboles sources déjà émis (base de `symbols_source_distinct`).
    source_seen: SourceSeen,
}

impl Broadcaster {
    /// Diffuseur ordinaire : la voie fondamentale B doit être active (sinon
    /// [`TxError::Config`]). Pour une diffusion de laboratoire sans B, voir
    /// [`Broadcaster::new_laboratory`].
    pub fn new(session: TxSession, config: BroadcastConfig) -> Result<Broadcaster, TxError> {
        config.validate()?;
        if !config.carries_fundamental() {
            return Err(TxError::Config(
                "voie B absente : un récepteur B seul ne pourrait jamais finir \
                 (réservé au mode laboratoire)",
            ));
        }
        Self::build(session, config)
    }

    /// EXPÉRIMENTAL — diffuseur de laboratoire qui accepte un ensemble de voies sans la voie
    /// fondamentale B (mesure isolée d'une voie de détail). Une telle diffusion n'est pas le
    /// profil P0 : un récepteur B seul n'y reçoit ni manifeste ni données. Elle s'annonce par
    /// [`Broadcaster::is_laboratory`]. Pour reprendre : `session.restore_state(..)` puis
    /// cette fonction.
    pub fn new_laboratory(
        session: TxSession,
        config: BroadcastConfig,
    ) -> Result<Broadcaster, TxError> {
        config.validate()?;
        Self::build(session, config)
    }

    fn build(session: TxSession, config: BroadcastConfig) -> Result<Broadcaster, TxError> {
        let lane_resume = Lane::ALL.map(|lane| session.lane_state(lane));
        let resume_state = Arc::new(session.save_state());
        let g = session.geometry();
        let source_seen = SourceSeen::new(g.chunk_count(), g.k());
        let mut b = Broadcaster {
            session,
            config,
            state: Arc::new(FrameState::inactive()),
            next_due: [None; LANES],
            last: None,
            counters: BroadcastCounters::default(),
            states: [StateSummary::default(); LANES],
            lane_resume,
            resume_state,
            source_seen,
        };
        b.refresh_counters();
        Ok(b)
    }

    /// Vrai si la diffusion n'émet pas la voie fondamentale B (mode laboratoire, jamais P0).
    pub fn is_laboratory(&self) -> bool {
        !self.config.carries_fundamental()
    }

    /// Reprend une diffusion depuis un état sauvegardé (même fichier, même politique). Mêmes
    /// exigences que [`Broadcaster::new`] (voie B active).
    pub fn resume(
        mut session: TxSession,
        config: BroadcastConfig,
        saved: &[u8],
    ) -> Result<Broadcaster, TxError> {
        session.restore_state(saved)?;
        Self::new(session, config)
    }

    pub fn session(&self) -> &TxSession {
        &self.session
    }

    pub fn config(&self) -> &BroadcastConfig {
        &self.config
    }

    pub fn counters(&self) -> BroadcastCounters {
        self.counters
    }

    /// État courant de la session (pour reprise ultérieure).
    pub fn save_state(&self) -> Vec<u8> {
        self.session.save_state()
    }

    pub fn into_session(self) -> TxSession {
        self.session
    }

    /// Débit émis théorique à la fréquence nominale.
    pub fn theoretical_rate(&self) -> ThroughputEstimate {
        let mut packets_per_s = [0.0; LANES];
        for lane in self.config.lanes.iter() {
            packets_per_s[lane.index()] =
                TILE_COUNT as f64 * self.config.nominal_hz / f64::from(self.config.hold(lane));
        }
        let payload: f64 = packets_per_s.iter().sum::<f64>() * 32.0;
        let manifest_share = 1.0 / MANIFEST_PERIOD as f64;
        let data = payload * (1.0 - manifest_share);
        let g = self.session.geometry();
        let source = data * f64::from(g.k()) / f64::from(g.symbols_per_visit());
        ThroughputEstimate {
            packets_per_s,
            payload_bytes_per_s: payload,
            data_bytes_per_s: data,
            source_bytes_per_s: source,
        }
    }

    /// Présentation suivante (n = précédent + 1, ou 0 au départ).
    pub fn step(&mut self) -> Result<TickFrame, TxError> {
        let n = self.last.map_or(0, |l| l.saturating_add(1));
        self.present(n)
    }

    /// État à afficher pour la présentation réelle `n` (compteur monotone fourni par
    /// l'appelant). Un même `n` redonne le même état sans consommer de paquet.
    pub fn present(&mut self, n: u64) -> Result<TickFrame, TxError> {
        if let Some(last) = self.last {
            if n < last {
                return Err(TxError::PresentationOrder { last, got: n });
            }
            if n == last {
                return Ok(self.frame(n, [false; LANES]));
            }
        }
        let mut updated = [false; LANES];
        let k = self.session.geometry().k();
        for lane in self.config.lanes.iter() {
            let i = lane.index();
            let due = self.next_due[i];
            if due.is_some_and(|d| n < d) {
                continue;
            }
            // Instantané propre à la voie : son curseur avant ce lot. Les voies non dues
            // gardent le leur, pris avant le lot qu'elles affichent encore.
            let before = self.session.lane_state(lane);
            // Le lot est construit à part : en cas d'erreur, l'état affiché et les compteurs
            // restent intacts.
            let mut words = [[0u8; WORD_BYTES]; TILE_COUNT];
            let mut summary = StateSummary {
                slot_first: before.slot,
                ..StateSummary::default()
            };
            // Symboles sources achevés dans ce lot (au plus un par paquet), marqués seulement
            // si tout le lot est construit.
            let mut completed = [(0u32, 0u32); TILE_COUNT];
            let mut n_completed = 0;
            for word in words.iter_mut() {
                let packet = self.session.next_packet(lane)?;
                *word = packet.try_to_wire()?;
                summary.note(&packet, k);
                if packet.ptype == PacketType::Data
                    && packet.esi < k
                    && packet.frag == PacketV1::FRAGMENTS - 1
                {
                    completed[n_completed] = (packet.block, packet.esi);
                    n_completed += 1;
                }
            }
            for &(block, esi) in &completed[..n_completed] {
                if self.source_seen.insert(block, esi) {
                    self.counters.symbols_source_distinct += 1;
                }
            }
            let state = Arc::make_mut(&mut self.state);
            for (tile, word) in words.into_iter().enumerate() {
                state.set(tile, lane, Some(word));
            }
            if let Some(d) = due {
                self.counters.prolonged[i] += n - d;
            }
            self.next_due[i] = Some(n.saturating_add(u64::from(self.config.hold(lane))));
            self.counters.lane_updates[i] += 1;
            self.counters.packets[i] += TILE_COUNT as u64;
            let c = &mut self.counters;
            c.packets_manifest[i] += u64::from(summary.manifest);
            c.packets_data[i] += u64::from(summary.data);
            c.packets_idle[i] += u64::from(summary.idle);
            c.fragments_source[i] += u64::from(summary.fragments_source);
            c.fragments_repair[i] += u64::from(summary.fragments_repair);
            c.symbols_source[i] += u64::from(summary.symbols_source);
            c.symbols_repair[i] += u64::from(summary.symbols_repair);
            self.states[i] = summary;
            self.lane_resume[i] = before;
            updated[i] = true;
        }
        if updated.contains(&true) {
            self.resume_state = Arc::new(self.session.save_state_with_lanes(&self.lane_resume));
        }
        self.last = Some(n);
        self.counters.presentations += 1;
        self.refresh_counters();
        Ok(self.frame(n, updated))
    }

    fn refresh_counters(&mut self) {
        for lane in Lane::ALL {
            let i = lane.index();
            let st = self.session.lane_state(lane);
            self.counters.slots[i] = st.slot;
            self.counters.cycles[i] = st.cycle;
            self.counters.current_block[i] = self
                .config
                .lanes
                .contains(lane)
                .then(|| self.session.current_block(lane));
        }
    }

    fn frame(&self, n: u64, updated: [bool; LANES]) -> TickFrame {
        TickFrame {
            presentation: n,
            state: Arc::clone(&self.state),
            updated,
            counters: self.counters,
            resume_state: Arc::clone(&self.resume_state),
            states: self.states,
        }
    }
}

/// Le manifeste complet revient sur chaque voie tous les 8·16 = 128 slots.
pub const MANIFEST_CYCLE_SLOTS: u64 = MANIFEST_PERIOD * FRAGMENTS as u64;
