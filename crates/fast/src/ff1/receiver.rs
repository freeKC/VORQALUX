//! Récepteur FF1 complet, en bibliothèque (ADR 0012 D2 à D4) : images de caméra → charges utiles
//! vérifiées par CRC, en aveugle et sans aucune synchronisation avec l'émetteur.
//!
//! Enchaînement par image : [`Ff1Front`] (amorçage, bandeaux, règles, démodulation) →
//! [`StateAssembler`] (positions = compteur d'état, comparées modulo 2³² ; clôture D2) → pour
//! chaque état clos : [`combine`] (moyenne des observations par défaut) → [`Ff1StateDecoder`]
//! (LLR a-hist64x2-w8 sur pilotes ET bourrage, π⁻¹, débrouillage, `BlockCodec` par lots de 16).
//!
//! Époques (D2) : un compteur qui recule de plus de `back_tolerance` états ou saute de plus de
//! `forward_jump`, ou une nouvelle session (format, drapeaux, étiquette), ouvre une nouvelle
//! époque : les états ouverts sont abandonnés (comptés), l'historique de l'étalonnage repart de
//! zéro. Une image à cheval sur un redémarrage de l'émetteur (même session, nouveau compteur)
//! n'ouvre qu'UNE époque : les compteurs de cette image éloignés de plus de `back_tolerance` de
//! celui qui l'a ouverte (ancien passage) sont ignorés, ainsi que leurs observations. Chaque état
//! décodé porte la session (format, drapeaux, étiquette) de son décodeur
//! ([`StateDecoded::session`]). Bornes (aucune croissance sans limite, même devant un écran
//! figé ou hostile) : au plus `max_open_states` états ouverts (le plus ancien est clos et décodé au-delà), au plus
//! `max_observations_per_state` observations par état (les suivantes sont comptées et ignorées),
//! états récemment clos ignorés (une image tardive d'un état déjà décodé ne le rouvre pas).
//!
//! Session à types mêlés (ADR 0012, révision FF1-H § 4) : un état d'un autre type n'ouvre
//! AUCUNE époque (seuls un changement de clé de session et un saut de compteur en ouvrent) ; un
//! état ne mêle jamais deux types (observation d'un autre type refusée et comptée) ; chaque état
//! clos est décodé avec la géométrie de SON type, par le décodeur de SA cellule (étalonnage et
//! égaliseur à voisinage par cellule, communs aux codes d'une cellule). Le filtre de types et la
//! politique de saut ([`super::types`]) s'appliquent avant démodulation, dans le front.

use std::collections::VecDeque;
use std::sync::Arc;

use super::banner::Ff1Header;
use super::decode::{l1_pilot_config, Ff1StateDecoder, PreparedState, StateDecoded};
use super::front::{Ff1FrameOutput, Ff1Front};
use super::geometry::{Ff1CodeSet, Ff1Geometry};
use super::neighbor::NeighborEqConfig;
use super::program::{Ff1Type, MAX_TYPES};
use super::types::TypeFilter;
use super::COUNTER_CYCLE;
use crate::assemble::{combine, Combine, StateAssembler};
use crate::calib::pilots::PilotConfig;
use crate::front::{FrameInput, FrontOptions, StateObservation};

/// Pureté minimale par défaut des règles latérales d'une rangée propre dans le front du
/// récepteur FF1 ([`Ff1ReceiverConfig::default`], donc aussi le temps réel et la session native).
/// Décision du 2026-12-12 (REC-H-01, `research/reports/REC_H_01_reglage_purete.md`) : 0.70 au lieu de
/// 0.95 ; 0.95 reste réglable (`FrontOptions::purity`). Le front du labo ([`crate::FrontEnd`])
/// garde `FrontOptions::default()` (0.95).
pub const FF1_RULER_PURITY: f32 = 0.70;

/// Réglages du récepteur.
#[derive(Clone, Copy, Debug)]
pub struct Ff1ReceiverConfig {
    /// Front (pureté [`FF1_RULER_PURITY`] par défaut, recalage…).
    pub front: FrontOptions,
    /// Étalonnage (a-hist64x2-w8 par défaut, lot L1).
    pub pilot: PilotConfig,
    /// Règle d'assemblage (moyenne par défaut, lot L1).
    pub combine: Combine,
    /// États ouverts au plus (ADR 0012 D2 : 4).
    pub max_open_states: usize,
    /// Observations retenues par état au plus.
    pub max_observations_per_state: usize,
    /// Recul toléré du compteur (images hors d'ordre) avant une nouvelle époque.
    pub back_tolerance: u32,
    /// Saut en avant du compteur au-delà duquel une nouvelle époque commence (D2 : 2¹⁶).
    pub forward_jump: u32,
    /// Identifiants de code admis dans un bandeau : décidés seulement par défaut (ADR 0012 D4 et
    /// décisions du 2026-12-03 : 0 à 3) ; `WithExperimental` (codes 4 à 6) pour les outils de
    /// labo, bancs, tests et l'option `--experimental-codes` seulement.
    pub codes: Ff1CodeSet,
    /// Égaliseur à voisinage aveugle avant l'étalonnage (lot L8c, EXPÉRIMENTAL,
    /// [`super::neighbor`]) ; `None` par défaut : décodage inchangé au bit près.
    pub neighbor_eq: Option<NeighborEqConfig>,
    /// Types décodés (révision FF1-H § 4.6, `fast-decode --types`) : tous par défaut.
    pub types: TypeFilter,
    /// Politique de saut d'une session mêlée (révision FF1-H § 4.5) : coupée par défaut (hors
    /// ligne, pour un rapport par type complet), activée par défaut en temps réel
    /// ([`super::RealtimeConfig`]). Sans effet en session à un type.
    pub skip_policy: bool,
}

impl Ff1ReceiverConfig {
    /// Réglages utilisables (aujourd'hui : égaliseur à voisinage, s'il est demandé, aux
    /// réglages valides). Un réglage refusé ici serait coupé par [`Ff1Receiver::new`].
    pub fn validate(&self) -> Result<(), String> {
        match self.neighbor_eq {
            Some(n) if !n.is_valid() => {
                Err(format!("égaliseur à voisinage : réglages invalides {n:?}"))
            }
            _ => Ok(()),
        }
    }
}

impl Default for Ff1ReceiverConfig {
    fn default() -> Self {
        Ff1ReceiverConfig {
            front: FrontOptions {
                purity: FF1_RULER_PURITY,
                ..FrontOptions::default()
            },
            pilot: l1_pilot_config(),
            combine: Combine::Mean,
            max_open_states: 4,
            max_observations_per_state: 8,
            back_tolerance: 16,
            forward_jump: 1 << 16,
            codes: Ff1CodeSet::Decided,
            neighbor_eq: None,
            types: TypeFilter::All,
            skip_policy: false,
        }
    }
}

/// Règle des époques sur les compteurs de bandeaux d'une image (D2), commune à l'assemblage et
/// au front (table `T`, révision FF1-H § 4.2) : `counters` triés ; `last` : dernier compteur de
/// l'époque ; un compteur qui recule de plus de `back` ou avance de plus de `forward` ouvre une
/// époque (une au plus par image). Rend le compteur qui l'a ouverte : un autre compteur de la
/// même image loin de lui (plus de `back`) vient de l'ancien passage (image à cheval sur un
/// redémarrage de l'émetteur) et n'est pas pris en compte.
pub(crate) fn counter_epoch(
    last: &mut Option<u32>,
    counters: &[u32],
    back: u32,
    forward: u32,
) -> Option<u32> {
    let far = |a: u32, b: u32| (a.wrapping_sub(b) as i32).unsigned_abs() > back;
    let mut opened: Option<u32> = None;
    for &c in counters {
        if opened.is_some_and(|o| far(c, o)) {
            continue;
        }
        match *last {
            None => *last = Some(c),
            Some(l) => {
                let d = i64::from(c.wrapping_sub(l) as i32);
                if d < -i64::from(back) || d > i64::from(forward) {
                    *last = Some(c);
                    opened = Some(c);
                } else if d > 0 {
                    *last = Some(c);
                }
            }
        }
    }
    opened
}

/// Compteurs d'une image (en plus du bilan du front).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FrameReport {
    /// Époque après cette image.
    pub epoch: u32,
    /// Nouvelle époque ouverte par cette image.
    pub new_epoch: bool,
    /// États ouverts abandonnés par le changement d'époque.
    pub abandoned_states: usize,
    /// États clos (et décodés) par cette image.
    pub closed_states: usize,
    /// États clos d'office (plus de `max_open_states` ouverts).
    pub forced_closes: usize,
    /// Observations ignorées (état déjà au plafond d'observations).
    pub capped_observations: usize,
    /// Observations ignorées (état déjà clos).
    pub late_observations: usize,
    /// Observations refusées : leur état est ouvert avec un autre type ou une autre grille
    /// (révision FF1-H § 4.3 : un état ne mêle jamais deux types).
    pub mixed_type_observations: usize,
    /// Session mêlée : états clos dont la géométrie du type n'est plus connue de l'assemblage
    /// (non décodés ; relecture A5 : ils ne doivent plus disparaître sans compte).
    pub states_without_geometry: usize,
}

/// Résultat d'une image.
#[derive(Clone, Debug)]
pub struct Ff1Step {
    /// Bilan du front (les observations ont été transmises à l'assemblage : vide ici).
    pub frame: Ff1FrameOutput,
    /// Compteurs du récepteur.
    pub report: FrameReport,
    /// Observations de cette image retenues pour l'assemblage : (compteur, cellules de
    /// données observées).
    pub observed: Vec<(u64, u64)>,
    /// Session courante du récepteur après cette image. L'ingestion (lot L4) doit lire la
    /// session de chaque état décodé ([`StateDecoded::session`]), fixée par le décodeur qui
    /// l'a traité, et non celle-ci (décodage sur d'autres fils, lot L6).
    pub session: Option<Ff1Header>,
    /// États clos et décodés par cette image.
    pub states: Vec<StateDecoded>,
}

/// Travail de décodage produit par l'assemblage, à exécuter dans l'ordre.
#[derive(Debug)]
pub enum DecodeJob {
    /// Nouvelle époque : (re)créer le décodeur pour cette géométrie et cette session (`None` :
    /// aucune session, les états suivants ne sont pas décodés jusqu'au prochain).
    NewDecoder(Option<(Arc<Ff1Geometry>, Ff1Header)>),
    /// État clos : groupe d'observations (non vide) et époque.
    Decode {
        /// Observations de l'état.
        group: Vec<StateObservation>,
        /// Époque.
        epoch: u32,
        /// Session mêlée : géométrie du type de l'état (`None` en session à un type, ou si le
        /// front ne la tient plus : l'état n'est alors pas décodé).
        geo: Option<Arc<Ff1Geometry>>,
    },
}

/// Résultat de l'assemblage d'une image.
#[derive(Debug, Default)]
pub struct AssemblyStep {
    /// Compteurs.
    pub report: FrameReport,
    /// Observations retenues : (compteur, cellules de données observées).
    pub observed: Vec<(u64, u64)>,
    /// Travail de décodage (dans l'ordre).
    pub jobs: Vec<DecodeJob>,
}

/// Assemblage (séquentiel) des observations d'un flux d'images en états clos : époques,
/// clôtures, bornes (voir la documentation du module). Partie de [`Ff1Receiver`] qui suit le
/// front ; réutilisée telle quelle par le pipeline temps réel ([`super::realtime`]).
pub struct Ff1Assembly {
    cfg: Ff1ReceiverConfig,
    assembler: StateAssembler,
    epoch: u32,
    last_counter: Option<u32>,
    recently_closed: VecDeque<u64>,
    /// Session mêlée de l'époque courante.
    mixed: bool,
    /// Géométries des types de l'époque, cumulées d'un relevé du front à l'autre (la plus
    /// récemment relevée en dernier, [`MAX_TYPES`] au plus).
    types: Vec<Arc<Ff1Geometry>>,
    /// États abandonnés depuis le début (changements d'époque).
    pub abandoned_total: usize,
}

impl Ff1Assembly {
    /// Assemblage neuf.
    pub fn new(cfg: Ff1ReceiverConfig) -> Ff1Assembly {
        Ff1Assembly {
            cfg,
            assembler: StateAssembler::new(COUNTER_CYCLE),
            epoch: 0,
            last_counter: None,
            recently_closed: VecDeque::new(),
            mixed: false,
            types: Vec::new(),
            abandoned_total: 0,
        }
    }

    /// Époque courante.
    pub fn epoch(&self) -> u32 {
        self.epoch
    }

    /// États ouverts.
    pub fn open_count(&self) -> usize {
        self.assembler.open_count()
    }

    fn new_epoch(&mut self, frame: &Ff1FrameOutput, step: &mut AssemblyStep) {
        let abandoned = self.assembler.flush().len();
        step.report.abandoned_states += abandoned;
        self.abandoned_total += abandoned;
        self.epoch = self.epoch.wrapping_add(1);
        step.report.new_epoch = true;
        self.last_counter = None;
        self.recently_closed.clear();
        let dec = match (&frame.geometry, frame.session) {
            (Some(g), Some(s)) => Some((Arc::clone(g), s)),
            _ => None,
        };
        self.mixed = frame.session.is_some_and(|s| s.mixed());
        self.types.clear();
        step.jobs.push(DecodeJob::NewDecoder(dec));
    }

    fn close(&mut self, closed: Vec<Vec<StateObservation>>, step: &mut AssemblyStep) {
        for obs in closed {
            let Some(first) = obs.first() else { continue };
            self.recently_closed.push_back(first.pos);
            while self.recently_closed.len() > 4 * self.cfg.max_open_states.max(1) {
                self.recently_closed.pop_front();
            }
            let geo = if self.mixed {
                let kind = Ff1Type::from_byte(first.kind);
                self.types
                    .iter()
                    .find(|g| Ff1Type::of(&g.format) == kind)
                    .cloned()
            } else {
                None
            };
            if self.mixed && geo.is_none() {
                step.report.states_without_geometry += 1;
            }
            step.jobs.push(DecodeJob::Decode {
                group: obs,
                epoch: self.epoch,
                geo,
            });
        }
    }

    /// Assemble les observations de l'image `frame` (bilan du front ; ses observations lui
    /// sont retirées), d'horodatage capteur `ts`.
    pub fn push_frame(&mut self, frame: &mut Ff1FrameOutput, ts: Option<i64>) -> AssemblyStep {
        let mut step = AssemblyStep::default();
        if frame.session_change.is_some() {
            self.new_epoch(frame, &mut step);
        }
        // Compteur du bandeau : recul ou grand saut → nouvelle époque. Compteur qui a ouvert une
        // époque dans cette image : un autre compteur de la même image loin de lui vient de
        // l'ancien passage (image à cheval sur un redémarrage de l'émetteur, même session) ; il
        // ne doit ni remonter `last_counter` ni rouvrir une époque à l'image suivante.
        let mut counters: Vec<u32> = frame.headers.iter().flatten().map(|h| h.counter).collect();
        counters.sort_unstable();
        let back = self.cfg.back_tolerance;
        let far = |a: u32, b: u32| (a.wrapping_sub(b) as i32).unsigned_abs() > back;
        let mut last = self.last_counter;
        let opened = counter_epoch(&mut last, &counters, back, self.cfg.forward_jump);
        if opened.is_some() {
            self.new_epoch(frame, &mut step);
        }
        self.last_counter = last;
        // Session mêlée : géométries des types tenues par le front après cette image, cumulées
        // sur l'époque (un type évincé du cache du front garde la sienne ici, au plus
        // MAX_TYPES : la plus anciennement relevée sort d'abord).
        if self.mixed {
            for g in &frame.type_geometries {
                self.types.retain(|x| x.format != g.format);
                self.types.push(Arc::clone(g));
            }
            let n = self.types.len().saturating_sub(MAX_TYPES);
            self.types.drain(..n);
        }
        let mut obs = std::mem::take(&mut frame.observations);
        let last = self.last_counter;
        let report = &mut step.report;
        let (recently_closed, assembler, cap) = (
            &self.recently_closed,
            &self.assembler,
            self.cfg.max_observations_per_state,
        );
        obs.retain(|o| {
            // Déjà clos, ou bien plus ancien que le compteur courant (au-delà du recul toléré),
            // ou de l'ancien passage d'une image qui ouvre une époque : une image tardive ne
            // rouvre pas un état déjà traité.
            let p = o.pos as u32;
            let stale = last
                .is_some_and(|l| i64::from(p.wrapping_sub(l) as i32) < -i64::from(back))
                || opened.is_some_and(|c| far(p, c));
            if stale || recently_closed.contains(&o.pos) {
                report.late_observations += 1;
                return false;
            }
            if assembler.observations_of(o.pos) >= cap {
                report.capped_observations += 1;
                return false;
            }
            if !assembler.admits(o) {
                report.mixed_type_observations += 1;
                return false;
            }
            true
        });
        if let Some(c) = opened {
            // Positions de l'ancien passage : ni clôture, ni référence de l'assemblage.
            frame.seen.retain(|&p| !far(p as u32, c));
        }
        step.observed = obs.iter().map(|o| (o.pos, o.data_valid)).collect();
        let mut closed = self.assembler.push_frame(&frame.seen, ts, obs);
        let reference = frame
            .seen
            .last()
            .copied()
            .or(self.last_counter.map(u64::from))
            .unwrap_or(0);
        while self.assembler.open_count() > self.cfg.max_open_states {
            match self.assembler.close_oldest(reference) {
                Some(v) => {
                    step.report.forced_closes += 1;
                    closed.push(v);
                }
                None => break,
            }
        }
        step.report.closed_states = closed.len();
        self.close(closed, &mut step);
        step.report.epoch = self.epoch;
        step
    }

    /// Clôt tous les états ouverts (fin de flux).
    pub fn flush(&mut self) -> Vec<DecodeJob> {
        let closed = self.assembler.flush();
        let mut step = AssemblyStep::default();
        self.close(closed, &mut step);
        step.jobs
    }
}

/// Étage d'étalonnage (séquentiel : décodeur de l'époque courante, fenêtre d'étalonnage) :
/// travail de décodage → état prêt pour le LDPC.
pub struct Ff1DecodeStage {
    pilot: PilotConfig,
    combine: Combine,
    neighbor_eq: Option<NeighborEqConfig>,
    decoder: Option<Ff1StateDecoder>,
    /// Session mêlée de l'époque courante (drapeaux, étiquette).
    mixed: Option<Ff1Header>,
    /// Session mêlée : un décodeur par cellule (étalonnage et égaliseur à voisinage communs
    /// aux codes d'une cellule, révision FF1-H § 4.3), [`MAX_TYPES`] au plus.
    cells: Vec<Ff1StateDecoder>,
}

impl Ff1DecodeStage {
    /// Étage neuf (aucun décodeur avant la première époque), sans égaliseur à voisinage.
    pub fn new(pilot: PilotConfig, combine: Combine) -> Ff1DecodeStage {
        Ff1DecodeStage {
            pilot,
            combine,
            neighbor_eq: None,
            decoder: None,
            mixed: None,
            cells: Vec::new(),
        }
    }

    /// Étage aux réglages du récepteur `cfg` (étalonnage, assemblage, égaliseur à voisinage).
    pub fn from_config(cfg: &Ff1ReceiverConfig) -> Ff1DecodeStage {
        Ff1DecodeStage::new(cfg.pilot, cfg.combine).with_neighbor_eq(cfg.neighbor_eq)
    }

    /// Active (ou coupe, `None`) l'égaliseur à voisinage des décodeurs créés ensuite
    /// ([`Ff1StateDecoder::with_neighbor_eq`]). Des réglages invalides
    /// ([`NeighborEqConfig::is_valid`] faux) COUPENT l'égaliseur sans toucher au décodeur (le
    /// décodage est alors celui de l'option coupée) ; ils déclenchent une assertion dans les
    /// compilations de mise au point. Les points d'entrée les refusent avant d'arriver ici
    /// ([`Ff1ReceiverConfig::validate`], `RealtimeConfig`, `vorqalux-lab fast-decode`) ; l'égaliseur
    /// effectif se lit par [`Self::neighbor_eq`].
    pub fn with_neighbor_eq(mut self, neighbor_eq: Option<NeighborEqConfig>) -> Ff1DecodeStage {
        debug_assert!(
            neighbor_eq.is_none_or(|c| c.is_valid()),
            "égaliseur à voisinage : réglages invalides {neighbor_eq:?}"
        );
        self.neighbor_eq = neighbor_eq.filter(NeighborEqConfig::is_valid);
        self
    }

    /// Égaliseur à voisinage effectif des décodeurs créés par l'étage (`None` : coupé).
    pub fn neighbor_eq(&self) -> Option<NeighborEqConfig> {
        self.neighbor_eq
    }

    /// Décodeur de l'époque courante (session à un type ; `None` en session mêlée, voir
    /// [`Self::cell_decoder`]).
    pub fn decoder(&self) -> Option<&Ff1StateDecoder> {
        self.decoder.as_ref()
    }

    /// Octets des positions de cellules tenues par les décodeurs de l'étage (au plus
    /// [`SESSION_POSITIONS_BYTES_BOUND`]).
    pub fn positions_bytes(&self) -> usize {
        self.decoder
            .iter()
            .chain(&self.cells)
            .map(Ff1StateDecoder::positions_bytes)
            .sum()
    }

    /// Session mêlée : décodeur de la cellule `cell_px` (créé au premier état de la cellule).
    pub fn cell_decoder(&self, cell_px: u8) -> Option<&Ff1StateDecoder> {
        self.cells
            .iter()
            .find(|d| d.geometry().format.cell_px == cell_px)
    }

    /// Session mêlée : décodeur de la cellule de `geo` (même grille), créé au besoin. Un
    /// décodeur dont la π n'est pas celle de `geo` est remplacé (il ne garde jamais une π que le
    /// front a quittée ; relecture A5).
    fn cell_decoder_for(&mut self, geo: &Arc<Ff1Geometry>) -> Option<&mut Ff1StateDecoder> {
        let s = self.mixed?;
        let found = self
            .cells
            .iter()
            .position(|d| d.geometry().grid == geo.grid);
        if let Some(i) = found {
            if !Arc::ptr_eq(self.cells[i].geometry().permutation(), geo.permutation()) {
                self.cells.remove(i);
            }
        }
        let i = match self
            .cells
            .iter()
            .position(|d| d.geometry().grid == geo.grid)
        {
            Some(i) => i,
            None => {
                if self.cells.len() >= MAX_TYPES {
                    return None;
                }
                let d = Ff1StateDecoder::new(Arc::clone(geo), s.flags, s.tag, self.pilot)?
                    .with_neighbor_eq(self.neighbor_eq)?;
                self.cells.push(d);
                self.cells.len() - 1
            }
        };
        self.cells.get_mut(i)
    }

    /// Exécute un travail : `None` pour un changement de décodeur ou un état non décodable
    /// (aucun décodeur, observations incompatibles), sinon l'état combiné, étalonné et
    /// désentrelacé, prêt pour le LDPC.
    pub fn prepare(&mut self, job: &DecodeJob) -> Option<PreparedState> {
        match job {
            DecodeJob::NewDecoder(d) => {
                self.cells.clear();
                self.mixed = d.as_ref().map(|(_, s)| *s).filter(Ff1Header::mixed);
                self.decoder = match d {
                    Some((g, s)) if !s.mixed() => {
                        Ff1StateDecoder::new(Arc::clone(g), s.flags, s.tag, self.pilot)
                            .and_then(|x| x.with_neighbor_eq(self.neighbor_eq))
                    }
                    _ => None,
                };
                None
            }
            DecodeJob::Decode { group, epoch, geo } => {
                let refs: Vec<&StateObservation> = group.iter().collect();
                if self.mixed.is_some() {
                    let geo = geo.as_ref()?;
                    let st = combine(&refs, self.combine)?;
                    let dec = self.cell_decoder_for(geo)?;
                    return Some(dec.prepare_in(geo, &st, *epoch));
                }
                let st = combine(&refs, self.combine)?;
                Some(self.decoder.as_mut()?.prepare(&st, *epoch))
            }
        }
    }
}

/// Borne écrite de la mémoire des positions de cellules des décodeurs d'un étage (relecture
/// A5) : chaque décodeur garde `8·D` octets de positions, autant que sa π ; un décodeur par
/// cellule au plus, tous du même écran (l'étage est vidé à chaque époque), donc au plus la
/// somme des `8·D` des cellules admises à `(L, H, M)` fixés, la même que celle des π
/// ([`super::geometry::SESSION_PERM_BYTES_BOUND`], balayée par
/// `permutation_memory_stays_under_the_written_bound`). Elle s'ajoute à celle des π.
pub const SESSION_POSITIONS_BYTES_BOUND: usize = super::geometry::SESSION_PERM_BYTES_BOUND;

/// Récepteur FF1.
pub struct Ff1Receiver {
    cfg: Ff1ReceiverConfig,
    front: Ff1Front,
    assembly: Ff1Assembly,
    stage: Ff1DecodeStage,
    /// Groupes d'observations des états décodés, gardés pour un outil de rejeu
    /// ([`Ff1Receiver::keep_observations`]) ; `None` (défaut) : rien n'est gardé.
    kept: Option<Vec<Vec<StateObservation>>>,
    /// États abandonnés depuis le début.
    pub abandoned_total: usize,
}

impl Ff1Receiver {
    /// Récepteur sans aucune connaissance de l'émetteur.
    pub fn new(cfg: Ff1ReceiverConfig) -> Ff1Receiver {
        Ff1Receiver {
            front: Ff1Front::from_config(&cfg),
            assembly: Ff1Assembly::new(cfg),
            stage: Ff1DecodeStage::from_config(&cfg),
            kept: None,
            abandoned_total: 0,
            cfg,
        }
    }

    /// Réglages.
    pub fn config(&self) -> &Ff1ReceiverConfig {
        &self.cfg
    }

    /// Égaliseur à voisinage effectif (`None` : coupé, y compris pour des réglages invalides,
    /// voir [`Ff1DecodeStage::with_neighbor_eq`]).
    pub fn neighbor_eq(&self) -> Option<NeighborEqConfig> {
        self.stage.neighbor_eq()
    }

    /// Outils de rejeu et de diagnostic seulement (hors chaîne de réception) : avec `true`,
    /// chaque état décodé garde le groupe d'observations remis à son décodeur (celles dont la
    /// combinaison a été décodée), à reprendre par [`Self::take_observations`] ; `false`
    /// (défaut) : rien n'est gardé. Sans effet sur le décodage ni sur les états rendus.
    pub fn keep_observations(&mut self, on: bool) {
        self.kept = on.then(Vec::new);
    }

    /// Groupes gardés depuis le dernier appel, un par état décodé, dans l'ordre des états
    /// rendus par [`Self::push_frame`] et [`Self::flush`] (vide si
    /// [`Self::keep_observations`] n'est pas activé).
    pub fn take_observations(&mut self) -> Vec<Vec<StateObservation>> {
        self.kept.as_mut().map(std::mem::take).unwrap_or_default()
    }

    /// Géométrie courante.
    pub fn geometry(&self) -> Option<&Arc<Ff1Geometry>> {
        self.front.geometry()
    }

    /// Session courante.
    pub fn session(&self) -> Option<&Ff1Header> {
        self.front.session()
    }

    /// Époque courante.
    pub fn epoch(&self) -> u32 {
        self.assembly.epoch()
    }

    /// Front (réglages, compteurs du suivi des marqueurs).
    pub fn front(&self) -> &Ff1Front {
        &self.front
    }

    fn run_jobs(&mut self, jobs: Vec<DecodeJob>) -> Vec<StateDecoded> {
        let mut out = Vec::new();
        for job in jobs {
            let Some(p) = self.stage.prepare(&job) else {
                continue;
            };
            out.push(p.finish());
            if let (Some(k), DecodeJob::Decode { group, .. }) = (self.kept.as_mut(), job) {
                k.push(group);
            }
        }
        // Politique de saut (session mêlée) : chaque état décodé lui est rendu.
        if let Some(p) = self.front.skip_policy() {
            let mut p = p.lock().unwrap_or_else(|e| e.into_inner());
            for s in &out {
                p.report(&s.session, s.report.decoded > 0);
            }
        }
        out
    }

    /// Traite une image ; rend les états clos par elle, décodés.
    pub fn push_frame(&mut self, input: &FrameInput<'_>) -> Ff1Step {
        let mut frame = self.front.process(input);
        let step = self.assembly.push_frame(&mut frame, input.ts);
        self.abandoned_total = self.assembly.abandoned_total;
        let states = self.run_jobs(step.jobs);
        Ff1Step {
            frame,
            report: step.report,
            observed: step.observed,
            session: self.front.session().copied(),
            states,
        }
    }

    /// Clôt et décode tous les états ouverts (fin de flux).
    pub fn flush(&mut self) -> Vec<StateDecoded> {
        let jobs = self.assembly.flush();
        self.run_jobs(jobs)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// REC-H-01, décision du 2026-12-12 : le récepteur FF1 (hors ligne et temps réel) prend la
    /// constante [`FF1_RULER_PURITY`] ; seule la pureté diffère de `FrontOptions::default()`, qui
    /// garde 0.95 (front du labo).
    #[test]
    fn ff1_default_purity_is_the_constant_and_front_options_keep_0_95() {
        assert_eq!(FF1_RULER_PURITY.to_bits(), 0.70f32.to_bits());
        let rx = Ff1ReceiverConfig::default();
        assert_eq!(rx.front.purity.to_bits(), FF1_RULER_PURITY.to_bits());
        // Pipeline temps réel : feature `threads` (MIG-9d).
        #[cfg(feature = "threads")]
        {
            let rt = super::super::RealtimeConfig::default();
            assert_eq!(
                rt.receiver.front.purity.to_bits(),
                FF1_RULER_PURITY.to_bits()
            );
        }
        assert_eq!(FrontOptions::default().purity.to_bits(), 0.95f32.to_bits());
        let mut front = rx.front;
        front.purity = FrontOptions::default().purity;
        assert_eq!(
            format!("{front:?}"),
            format!("{:?}", FrontOptions::default())
        );
    }

    /// Empreinte FNV-1a 64 bits (contrôle d'égalité, sans dépendance).
    fn fnv(h: &mut u64, bytes: &[u8]) {
        for &b in bytes {
            *h ^= u64::from(b);
            *h = h.wrapping_mul(0x0100_0000_01b3);
        }
    }

    type Sent = std::collections::BTreeMap<(u32, usize), Vec<u8>>;

    /// Ajoute à `h` un état décodé hors champs de durée ; contrôle que chaque bloc est la charge
    /// émise (et, sans la feature `timing`, que les durées sont nulles).
    fn digest_state(h: &mut u64, s: &StateDecoded, sent: &Sent) {
        #[cfg(not(feature = "timing"))]
        assert_eq!(
            [
                s.report.calib_ms,
                s.report.neighbor_ms,
                s.report.deinterleave_ms,
                s.report.decode_ms
            ],
            [0.0; 4]
        );
        let mut r = s.report;
        (r.calib_ms, r.neighbor_ms, r.deinterleave_ms, r.decode_ms) = (0.0, 0.0, 0.0, 0.0);
        fnv(h, format!("{:?}|{r:?}|{:?}", s.session, s.calib).as_bytes());
        for b in &s.blocks {
            assert_eq!(&b.payload, &sent[&(r.counter, b.index)], "bloc {}", b.index);
            fnv(
                h,
                format!("{}|{:?}|{}", b.index, b.header, b.iterations).as_bytes(),
            );
            fnv(h, &b.payload);
        }
    }

    /// Boucle sans canal (rendu → [`Ff1Receiver`], caméra identité) de quelques états ; rend
    /// l'empreinte de tout ce que le récepteur rend, HORS champs de durée (`*_ms`, durée de
    /// l'amorçage), et contrôle que chaque bloc décodé est la charge émise.
    fn identity_loop_digest() -> u64 {
        use super::super::packet::{build_payload, BlockHeader, BlockKind, SYMBOL_LEN};
        use super::super::Ff1Renderer;
        use crate::ff1::Ff1Format;
        use vq_softfec::prng::SplitMix;

        let format = Ff1Format {
            width: 1280,
            height: 800,
            module: 8,
            cell_px: 3,
            code: 0,
        };
        let geo = Arc::new(Ff1Geometry::new(format).expect("format valide"));
        let tag = *b"MIG-9d!!";
        let mut tx = Ff1Renderer::new(Arc::clone(&geo), 0, tag).expect("rendu");
        let mut rx = Ff1Receiver::new(Ff1ReceiverConfig::default());
        let cap = geo.capacity;
        let m = cap.symbols_per_block;
        let mut rng = SplitMix::new(0x9D);
        let mut sent = Sent::new();
        let mut h = 0xcbf2_9ce4_8422_2325u64;
        let mut decoded = 0usize;
        for i in 0..4u32 {
            let counter = 1000 + i;
            let payloads: Vec<Vec<u8>> = (0..cap.blocks)
                .map(|j| {
                    let hd = BlockHeader {
                        kind: if j == 0 {
                            BlockKind::ManifestAndData
                        } else {
                            BlockKind::Data
                        },
                        first_esi: (counter * cap.blocks as u32 + j as u32) * m as u32,
                        chunk: j as u32,
                    };
                    let mut sym = || {
                        let mut x = [0u8; SYMBOL_LEN];
                        for c in x.chunks_mut(8) {
                            c.copy_from_slice(&rng.next_u64().to_le_bytes());
                        }
                        x
                    };
                    let manifest = (j == 0).then(&mut sym);
                    let syms: Vec<[u8; SYMBOL_LEN]> =
                        (0..hd.data_symbols(m)).map(|_| sym()).collect();
                    let mut out = vec![0u8; geo.payload_len()];
                    build_payload(&hd, manifest.as_ref(), &syms, m, &mut out).expect("charge");
                    out
                })
                .collect();
            let refs: Vec<&[u8]> = payloads.iter().map(Vec::as_slice).collect();
            let img = tx.render_state(counter, &refs).expect("rendu").to_vec();
            for (j, p) in payloads.into_iter().enumerate() {
                sent.insert((counter, j), p);
            }
            let step = rx.push_frame(&FrameInput {
                index: u64::from(i),
                ts: Some(i64::from(i) * 66_666_667),
                dropped_before: 0,
                luma: &img,
                width: usize::from(format.width),
                height: usize::from(format.height),
            });
            let f = &step.frame;
            assert!(f.locked, "image {i} non verrouillée");
            #[cfg(not(feature = "timing"))]
            {
                let t = f.times;
                assert_eq!(
                    [
                        t.locate_ms,
                        t.header_ms,
                        t.ruler_ms,
                        t.register_ms,
                        t.sample_ms,
                        t.equalize_ms
                    ],
                    [0.0; 6]
                );
                assert!(f.bootstrap.is_none_or(|b| b.ms == 0.0));
            }
            let boot = f.bootstrap.map(|b| (b.method, b.ratio_estimate));
            fnv(
                &mut h,
                format!(
                    "{}|{}|{}|{}|{:?}|{:?}|{:?}|{:?}|{boot:?}|{}|{}|{}|{:?}|{:?}|{:?}|{:?}|{:?}|{:?}|{:?}",
                    f.index,
                    f.markers,
                    f.rms_px,
                    f.scale,
                    f.headers,
                    f.banner_errors,
                    f.session_change,
                    f.seen,
                    f.foreign_rows,
                    f.ruler_rows,
                    f.clean_row_fraction,
                    f.locate_mode,
                    f.offsets_from,
                    f.session,
                    f.type_drops,
                    step.report,
                    step.observed,
                    step.session,
                )
                .as_bytes(),
            );
            for st in &step.states {
                digest_state(&mut h, st, &sent);
                decoded += st.blocks.len();
            }
        }
        for st in rx.flush() {
            digest_state(&mut h, &st, &sent);
            decoded += st.blocks.len();
        }
        assert_eq!(decoded, 4 * cap.blocks, "tous les blocs décodés");
        h
    }

    /// MIG-9d : les features `rayon` et `timing` ne changent aucun résultat du récepteur hors
    /// ligne (mêmes états décodés, mêmes blocs, mêmes comptes rendus hors champs de durée).
    /// L'empreinte est comparée à une valeur fixe : le même test lancé avec et sans chaque
    /// feature (`cargo test -p vq-fast --lib`, `--no-default-features`, `--features …`) démontre
    /// l'égalité entre constructions ; avec `rayon`, le mode séquentiel (`par::serial_scope`)
    /// rend aussi la même empreinte.
    #[test]
    fn features_do_not_change_offline_reception() {
        let d = identity_loop_digest();
        #[cfg(feature = "rayon")]
        assert_eq!(crate::par::serial_scope(identity_loop_digest), d);
        assert_eq!(d, IDENTITY_LOOP_DIGEST, "empreinte {d:#018x}");
    }

    /// Empreinte de [`identity_loop_digest`] (relevée avec les features par défaut).
    const IDENTITY_LOOP_DIGEST: u64 = 0xa829_dcba_fb62_4b04;
}
