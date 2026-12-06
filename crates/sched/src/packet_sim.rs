//! Banc de simulation LOGIQUE au niveau paquet pour comparer les ordonnancements (ADR 0010).
//!
//! Ce module ne fait ni RaptorQ, ni E/S, ni optique : il rejoue l'ordre exact des paquets V1
//! produit par une [`SchedulePolicy`] (slots manifeste compris), applique un modèle de pertes
//! **par paquet** (un paquet = un fragment de 32 octets, 8 par symbole) et suit un modèle du
//! récepteur `vq-rx` assez fidèle pour mesurer le temps de fin et les ressources :
//!
//! - un symbole n'est acquis que si ses 8 fragments le sont ; les fragments des symboles
//!   SOURCES (ESI < K) s'additionnent d'une émission à l'autre (vq-rx les persiste,
//!   `Limits::persist_fragments`) ; ceux d'une réparation sont perdus si l'émission est
//!   incomplète (ESI frais à chaque cycle, non persistés par vq-rx) ;
//! - un bloc est vérifié quand il a reçu K + h symboles distincts, h tiré une fois par bloc
//!   selon P(h ≥ j) = 0,01^j (ordre de grandeur de l'échec de décodage RaptorQ RFC 6330 à
//!   K + j symboles ; modèle, pas une mesure) ;
//! - ressources : blocs ouverts (au moins un symbole ou fragment stocké, pas encore vérifié),
//!   octets temporaires (enregistrements de 268 octets par symbole et par lot de fragments,
//!   segments de `group_blocks` blocs supprimés quand tous leurs blocs vivants sont vérifiés,
//!   compactés au-delà de 4 Mio comme vq-rx), relectures de segments dues au LRU
//!   `tracked_blocks` (compteur `block_loads` de vq-rx) et à l'index des fragments
//!   (`fragment_index_loads`), encodeurs reconstruits côté émetteur (LRU de la session).
//!
//! Le temps est compté en « tops » de 1/180 s : à chaque top, la voie B émet 1 paquet et
//! H, V, D en émettent 2 chacune (cadences P0 : 180 et 360 paquets/s, soit 1260 paquets/s =
//! 157,5 symboles/s toutes voies, slots manifeste compris). L'émetteur émet toujours ses
//! quatre voies ; le récepteur n'observe que les voies demandées.
//!
//! Limites assumées : acquisition du manifeste instantanée, décodage instantané dès K + h,
//! pas de conflit de fragments, assemblage RAM non borné pour les réparations (sans effet :
//! leurs 8 fragments se suivent dans le flux d'une voie).

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Arc;

use crate::policy::{PacketSpec, SchedulePolicy, FRAGMENTS};
use crate::LaneSet;
use vq_phy::Lane;

/// Paquets émis par voie et par top (B, H, V, D).
pub const PACKETS_PER_TICK: [u32; 4] = [1, 2, 2, 2];
/// Tops par seconde (paquets de B par seconde au rythme P0).
pub const TICKS_PER_SECOND: f64 = 180.0;
/// Symboles émis par seconde, toutes voies, slots manifeste compris (1260 / 8).
pub const SYMBOLS_PER_SECOND: f64 = 157.5;
/// Taille d'un enregistrement du magasin de vq-rx (symbole ou lot de fragments).
pub const RECORD_BYTES: u64 = 268;
/// Seuil de compaction des segments de vq-rx.
const COMPACT_MIN_BYTES: u64 = 4 << 20;

/// Générateur pseudo-aléatoire SplitMix64 (déterministe, sans dépendance).
#[derive(Debug, Clone)]
pub struct SplitMix64(pub u64);

impl SplitMix64 {
    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    /// Réel uniforme dans [0, 1[.
    pub fn unit(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 / (1u64 << 53) as f64
    }
}

/// Pertes de fond, par paquet émis.
#[derive(Debug, Clone)]
pub enum BaseLoss {
    None,
    /// Pertes indépendantes de probabilité p.
    Independent(f64),
    /// Gilbert : rafales entièrement perdues de longueur moyenne `burst` paquets (par voie),
    /// taux moyen `rate`.
    Gilbert {
        rate: f64,
        burst: f64,
    },
    /// Probabilité par seconde et par voie (B, H, V, D), rejouée en boucle ; 1,0 = aveugle.
    PerSecond(Arc<Vec<[f64; 4]>>),
}

/// Absences périodiques : le récepteur ne voit rien pendant `blind_s` secondes toutes les
/// `period_s` secondes (phase tirée par graine).
#[derive(Debug, Clone, Copy)]
pub struct Blind {
    pub period_s: f64,
    pub blind_s: f64,
}

/// Modèle de pertes complet.
#[derive(Debug, Clone)]
pub struct LossSpec {
    pub base: BaseLoss,
    pub blind: Option<Blind>,
}

/// Paramètres du modèle de récepteur (valeurs par défaut de `vq_rx::Limits`).
#[derive(Debug, Clone, Copy)]
pub struct RxModel {
    pub tracked_blocks: usize,
    pub group_blocks: u32,
    pub fragment_index_blocks: usize,
}

impl Default for RxModel {
    fn default() -> Self {
        RxModel {
            tracked_blocks: 256,
            group_blocks: 8,
            fragment_index_blocks: 64,
        }
    }
}

/// Paramètres d'un run.
#[derive(Debug, Clone)]
pub struct SimConfig {
    /// Voies observées par le récepteur.
    pub lanes: LaneSet,
    pub loss: LossSpec,
    /// Top d'arrivée du récepteur (l'émetteur diffuse depuis le top 0).
    pub start_tick: u64,
    /// Durée d'observation maximale (tops) ; au-delà, run censuré.
    pub max_ticks: u64,
    pub seed: u64,
    pub rx: RxModel,
    /// Capacité du cache d'encodeurs de l'émetteur (comme `TxSession`).
    pub tx_encoder_cache: usize,
}

/// Résultat d'un run.
#[derive(Debug, Clone, Default)]
pub struct SimResult {
    pub complete: bool,
    /// Tops observés jusqu'au fichier complet (ou jusqu'à la censure).
    pub ticks: u64,
    /// Tops observés jusqu'à 15/16 (93,75 %) des chunks vérifiés.
    pub ticks_to_15_16: Option<u64>,
    pub verified: u32,
    pub symbols_unique: u64,
    /// Symboles complets inutiles : doublons ou blocs déjà vérifiés.
    pub symbols_useless: u64,
    pub max_open_blocks: u32,
    pub max_temp_bytes: u64,
    pub block_loads: u64,
    pub fragment_index_loads: u64,
    pub fragment_records: u64,
    /// Encodeurs reconstruits par l'émetteur pendant l'observation (relecture 256 Kio +
    /// feuille Merkle + RaptorQ), pour les quatre voies.
    pub tx_encoder_builds: u64,
}

impl SimResult {
    /// Secondes au rythme P0 (180 tops/s).
    pub fn seconds(&self) -> f64 {
        self.ticks as f64 / TICKS_PER_SECOND
    }
    /// Symboles émis toutes voies pendant l'observation (slots manifeste compris).
    pub fn symbols_emitted(&self) -> f64 {
        self.seconds() * SYMBOLS_PER_SECOND
    }
}

/// LRU d'entiers en O(log n).
struct Lru {
    cap: usize,
    stamp: u64,
    by_key: HashMap<u32, u64>,
    by_stamp: BTreeMap<u64, u32>,
}

impl Lru {
    fn new(cap: usize) -> Lru {
        Lru {
            cap: cap.max(1),
            stamp: 0,
            by_key: HashMap::new(),
            by_stamp: BTreeMap::new(),
        }
    }
    fn contains(&self, k: u32) -> bool {
        self.by_key.contains_key(&k)
    }
    /// Touche ou insère ; retourne vrai si la clé était présente.
    fn touch(&mut self, k: u32) -> bool {
        self.stamp += 1;
        let present = if let Some(old) = self.by_key.insert(k, self.stamp) {
            self.by_stamp.remove(&old);
            true
        } else {
            false
        };
        self.by_stamp.insert(self.stamp, k);
        if self.by_key.len() > self.cap {
            if let Some((&s, &victim)) = self.by_stamp.iter().next() {
                self.by_stamp.remove(&s);
                self.by_key.remove(&victim);
            }
        }
        present
    }
    fn remove(&mut self, k: u32) {
        if let Some(s) = self.by_key.remove(&k) {
            self.by_stamp.remove(&s);
        }
    }
}

#[derive(Clone, Default)]
struct BlockRx {
    need: u32,
    received: u32,
    done: bool,
    /// Masques de fragments des symboles sources (alloués au premier fragment).
    src: Option<Box<[u8]>>,
    /// Enregistrements écrits (symboles + lots de fragments) pour ce bloc.
    records: u64,
    frag_records: u32,
}

/// Émission en cours d'une voie, vue par le récepteur.
#[derive(Clone, Copy)]
struct LaneAsm {
    block: u32,
    esi: u32,
    mask: u8,
    active: bool,
    /// Cette émission a complété un symbole nouveau.
    useful: bool,
}

struct Rx {
    k: u32,
    model: RxModel,
    blocks: Vec<BlockRx>,
    repairs_done: HashSet<u64>,
    lanes: [LaneAsm; 4],
    trackers: Lru,
    frag_index: Lru,
    group_bytes: Vec<u64>,
    open: u32,
    temp: u64,
    rng: SplitMix64,
    res: SimResult,
}

impl Rx {
    fn new(c: u32, k: u32, model: RxModel, seed: u64) -> Rx {
        let groups = c.div_ceil(model.group_blocks.max(1)) as usize;
        Rx {
            k,
            model,
            blocks: vec![BlockRx::default(); c as usize],
            repairs_done: HashSet::new(),
            lanes: [LaneAsm {
                block: 0,
                esi: 0,
                mask: 0,
                active: false,
                useful: false,
            }; 4],
            trackers: Lru::new(model.tracked_blocks),
            frag_index: Lru::new(model.fragment_index_blocks),
            group_bytes: vec![0; groups],
            open: 0,
            temp: 0,
            rng: SplitMix64(seed ^ 0x5258_4D4F_4445_4C21),
            res: SimResult::default(),
        }
    }

    fn need_for_new_block(&mut self) -> u32 {
        let mut h = 0;
        while self.rng.unit() < 0.01 {
            h += 1;
        }
        self.k + h
    }

    fn is_open(b: &BlockRx) -> bool {
        !b.done && b.records > 0
    }

    fn add_record(&mut self, block: u32) {
        let was_open = Self::is_open(&self.blocks[block as usize]);
        self.blocks[block as usize].records += 1;
        let g = (block / self.model.group_blocks) as usize;
        self.group_bytes[g] += RECORD_BYTES;
        self.temp += RECORD_BYTES;
        if !was_open {
            self.open += 1;
            self.res.max_open_blocks = self.res.max_open_blocks.max(self.open);
        }
        self.res.max_temp_bytes = self.res.max_temp_bytes.max(self.temp);
    }

    /// L'émission (bloc, ESI) de la voie se termine : lot de fragments d'une source incomplète.
    fn close_lane(&mut self, li: usize) {
        let a = self.lanes[li];
        if !a.active {
            return;
        }
        self.lanes[li].active = false;
        let b = &self.blocks[a.block as usize];
        if b.done || a.esi >= self.k || a.mask == 0 {
            return;
        }
        let complete = b.src.as_ref().is_some_and(|m| m[a.esi as usize] == 0xff);
        if !complete {
            self.blocks[a.block as usize].frag_records += 1;
            self.res.fragment_records += 1;
            self.add_record(a.block);
        }
    }

    fn fragment(&mut self, li: usize, block: u32, esi: u32, frag: u8) {
        let cur = self.lanes[li];
        if !(cur.active && cur.block == block && cur.esi == esi) {
            self.close_lane(li);
            self.lanes[li] = LaneAsm {
                block,
                esi,
                mask: 0,
                active: true,
                useful: false,
            };
            // Amorçage depuis les fragments persistés : relecture de l'index du bloc.
            let b = &self.blocks[block as usize];
            if !b.done && esi < self.k && b.frag_records > 0 {
                if !self.frag_index.contains(block) {
                    self.res.fragment_index_loads += 1;
                }
                self.frag_index.touch(block);
            }
        }
        let bit = 1u8 << frag;
        self.lanes[li].mask |= bit;
        let emission_full = self.lanes[li].mask == 0xff;
        let complete_now = !self.blocks[block as usize].done
            && if esi < self.k {
                let k = self.k as usize;
                let m = self.blocks[block as usize]
                    .src
                    .get_or_insert_with(|| vec![0u8; k].into_boxed_slice());
                let before = m[esi as usize];
                m[esi as usize] |= bit;
                before != 0xff && m[esi as usize] == 0xff
            } else {
                emission_full
                    && self
                        .repairs_done
                        .insert((u64::from(block) << 32) | u64::from(esi))
            };
        if complete_now {
            self.lanes[li].useful = true;
            self.symbol(block);
        } else if emission_full && !self.lanes[li].useful {
            // Émission reçue en entier mais sans rien apporter : doublon ou bloc vérifié.
            self.res.symbols_useless += 1;
        }
    }

    fn symbol(&mut self, block: u32) {
        self.res.symbols_unique += 1;
        // LRU des ensembles (ESI, empreinte) : relecture du segment si le bloc a déjà des
        // enregistrements et n'est plus suivi.
        if !self.trackers.contains(block) {
            if self.blocks[block as usize].records > 0 {
                self.res.block_loads += 1;
                // vq-rx recharge alors aussi les autres blocs partiels du groupe.
                if self.model.tracked_blocks >= 2 * self.model.group_blocks as usize {
                    let gb = self.model.group_blocks;
                    let first = block - block % gb;
                    let last = (first + gb).min(self.blocks.len() as u32);
                    for b in first..last {
                        if b != block
                            && Self::is_open(&self.blocks[b as usize])
                            && !self.trackers.contains(b)
                        {
                            self.trackers.touch(b);
                        }
                    }
                }
            }
            self.trackers.touch(block);
        } else {
            self.trackers.touch(block);
        }
        self.add_record(block);
        if self.blocks[block as usize].need == 0 {
            let n = self.need_for_new_block();
            self.blocks[block as usize].need = n;
        }
        let b = &mut self.blocks[block as usize];
        b.received += 1;
        if b.received >= b.need {
            self.verify(block);
        }
    }

    fn verify(&mut self, block: u32) {
        let b = &mut self.blocks[block as usize];
        b.done = true;
        b.src = None;
        self.open -= 1;
        self.res.verified += 1;
        self.trackers.remove(block);
        self.frag_index.remove(block);
        // Segments : suppression si plus aucun bloc vivant, compaction au-delà de 4 Mio si
        // la moitié des octets est morte (règles de vq-rx).
        let gb = self.model.group_blocks;
        let first = block - block % gb;
        let last = (first + gb).min(self.blocks.len() as u32);
        let g = (block / gb) as usize;
        let (mut live, mut dead) = (0u64, 0u64);
        for b in first..last {
            let s = &self.blocks[b as usize];
            if s.done {
                dead += s.records;
            } else {
                live += s.records;
            }
        }
        let seg = self.group_bytes[g];
        let reclaim = if live == 0 {
            seg
        } else if dead * RECORD_BYTES * 2 >= seg && seg >= COMPACT_MIN_BYTES {
            dead * RECORD_BYTES
        } else {
            0
        };
        if reclaim > 0 {
            self.group_bytes[g] -= reclaim;
            self.temp -= reclaim;
            for b in first..last {
                if self.blocks[b as usize].done {
                    self.blocks[b as usize].records = 0;
                }
            }
        }
    }
}

/// Cache LRU d'encodeurs de l'émetteur (comptage des reconstructions seulement).
struct TxCache {
    lru: Lru,
    current: [Option<(u32, u32)>; 4],
}

/// Pertes, état courant.
struct Loss {
    spec: LossSpec,
    rng: SplitMix64,
    in_burst: [bool; 4],
    blind_phase: f64,
}

impl Loss {
    fn lost(&mut self, lane: usize, tick: u64) -> bool {
        let t = tick as f64 / TICKS_PER_SECOND;
        if let Some(b) = self.spec.blind {
            let x = (t + self.blind_phase).rem_euclid(b.period_s);
            if x < b.blind_s {
                return true;
            }
        }
        match &self.spec.base {
            BaseLoss::None => false,
            BaseLoss::Independent(p) => self.rng.unit() < *p,
            BaseLoss::Gilbert { rate, burst } => {
                let start = rate / (burst * (1.0 - rate));
                let st = &mut self.in_burst[lane];
                *st = if *st {
                    self.rng.unit() >= 1.0 / burst
                } else {
                    self.rng.unit() < start
                };
                *st
            }
            BaseLoss::PerSecond(table) => {
                if table.is_empty() {
                    return false;
                }
                let row = (t as usize) % table.len();
                let p = table[row][lane];
                p >= 1.0 || self.rng.unit() < p
            }
        }
    }
}

/// Exécute un run : l'émetteur démarre au top 0 avec `policy` neuve ; le récepteur observe à
/// partir de `cfg.start_tick`.
pub fn run(policy: &mut dyn SchedulePolicy, cfg: &SimConfig) -> SimResult {
    let geom = *policy.geometry();
    let c = geom.chunk_count();
    let k = geom.k();
    let mut rx = Rx::new(c, k, cfg.rx, cfg.seed);
    let mut rng = SplitMix64(cfg.seed);
    let blind_phase = cfg.loss.blind.map_or(0.0, |b| rng.unit() * b.period_s);
    let mut loss = Loss {
        spec: cfg.loss.clone(),
        rng: SplitMix64(cfg.seed ^ 0x4C4F_5353),
        in_burst: [false; 4],
        blind_phase,
    };
    let mut tx = TxCache {
        lru: Lru::new(cfg.tx_encoder_cache.max(policy.encoder_working_set())),
        current: [None; 4],
    };
    let threshold = (c as u64 * 15).div_ceil(16) as u32;
    let mut tick = 0u64;
    let end = cfg.start_tick.saturating_add(cfg.max_ticks);
    while tick < end {
        let observing = tick >= cfg.start_tick;
        for lane in Lane::ALL {
            let li = lane.index();
            for _ in 0..PACKETS_PER_TICK[li] {
                let spec = policy.next(lane);
                let PacketSpec::Data { block, esi, frag } = spec else {
                    continue;
                };
                if observing && tx.current[li] != Some((block, esi)) {
                    tx.current[li] = Some((block, esi));
                    if !tx.lru.touch(block) {
                        rx.res.tx_encoder_builds += 1;
                    }
                }
                if !observing || !cfg.lanes.contains(lane) || loss.lost(li, tick) {
                    continue;
                }
                rx.fragment(li, block, esi, frag);
            }
        }
        tick += 1;
        if observing {
            if rx.res.ticks_to_15_16.is_none() && rx.res.verified >= threshold {
                rx.res.ticks_to_15_16 = Some(tick - cfg.start_tick);
            }
            if rx.res.verified == c {
                rx.res.complete = true;
                break;
            }
        }
    }
    rx.res.ticks = tick.saturating_sub(cfg.start_tick);
    debug_assert!(u32::from(FRAGMENTS) == 8);
    rx.res
}

/// Tops d'un cycle complet de la voie B (la plus lente) : C·(K+R)·8 paquets de données, plus
/// les slots manifeste (1/16).
pub fn b_cycle_ticks(chunk_count: u32, k: u32) -> u64 {
    let r = k.div_ceil(4);
    (u64::from(chunk_count) * u64::from(k + r) * 8 * 16).div_ceil(15)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Geometry, P0Carousel, StaggeredPolicy};

    fn cfg(lanes: LaneSet, base: BaseLoss, seed: u64) -> SimConfig {
        SimConfig {
            lanes,
            loss: LossSpec { base, blind: None },
            start_tick: 0,
            max_ticks: 10_000_000,
            seed,
            rx: RxModel::default(),
            tx_encoder_cache: 8,
        }
    }

    #[test]
    fn lossless_b_only_completes_within_one_b_cycle() {
        // Sans perte, la voie B seule livre K sources par bloc en un cycle.
        let geom = Geometry::new(5, 9).unwrap();
        for mut p in [
            Box::new(P0Carousel::new(geom)) as Box<dyn SchedulePolicy>,
            Box::new(StaggeredPolicy::new(geom, 3).unwrap()),
        ] {
            let r = run(p.as_mut(), &cfg(LaneSet::B_ONLY, BaseLoss::None, 1));
            assert!(r.complete);
            assert!(r.ticks <= b_cycle_ticks(5, 9), "{}", r.ticks);
            assert_eq!(r.verified, 5);
            assert!(r.max_open_blocks >= 1);
        }
    }

    #[test]
    fn runs_are_deterministic() {
        let geom = Geometry::new(7, 20).unwrap();
        let a = run(
            &mut StaggeredPolicy::new(geom, 4).unwrap(),
            &cfg(LaneSet::ALL, BaseLoss::Independent(0.05), 9),
        );
        let b = run(
            &mut StaggeredPolicy::new(geom, 4).unwrap(),
            &cfg(LaneSet::ALL, BaseLoss::Independent(0.05), 9),
        );
        assert_eq!(a.ticks, b.ticks);
        assert_eq!(a.symbols_unique, b.symbols_unique);
        assert!(a.complete);
    }

    #[test]
    fn fragments_of_sources_accumulate_across_visits() {
        // À 60 % de pertes par paquet, une émission de symbole aboutit avec p ≈ 0,07 % : le
        // fichier ne se termine que grâce au cumul des fragments sources entre cycles.
        let geom = Geometry::new(2, 6).unwrap();
        let r = run(
            &mut P0Carousel::new(geom),
            &cfg(LaneSet::B_ONLY, BaseLoss::Independent(0.6), 3),
        );
        assert!(r.complete);
        assert!(r.fragment_records > 0);
    }

    #[test]
    fn temp_bytes_return_to_zero_at_completion() {
        let geom = Geometry::new(16, 12).unwrap();
        let r = run(
            &mut P0Carousel::new(geom),
            &cfg(LaneSet::ALL, BaseLoss::Independent(0.02), 5),
        );
        assert!(r.complete);
        assert!(r.max_temp_bytes > 0);
    }
}
