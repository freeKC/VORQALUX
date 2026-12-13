//! Front de réception FF1 (ADR 0012 D1, D2) : marqueurs 0..3, AMORÇAGE sans connaître `L × H`,
//! bandeaux FF1, règles temporelles (état et pureté de chaque rangée), démodulation binaire
//! (recalage par pilotes, échantillonnage, égalisation : fonctions du front porté du labo,
//! [`crate::front`]). Aucune synchronisation avec l'émetteur : l'état d'une rangée vient de ses
//! règles, ancré par le compteur du bandeau de la même moitié d'image, sinon de l'autre, sinon
//! prédit depuis l'image précédente par la pente compteur / horodatage capteur.
//!
//! # Amorçage (récepteur qui ne connaît ni `L × H`, ni `M`, ni le code)
//!
//! Dans le repère des MODULES (`x / M`), la trame ne dépend que de `A = L/M` et `B = H/M` : carré
//! noir du marqueur 0 en `[2, 8)²`, du marqueur 1 en `[A − 8, A − 2) × [2, 8)`, etc., et le
//! bandeau haut ANCRÉ en `[10, 74) × [2, 6)` quel que soit l'écran (bas : `[10, 74) × [B − 6,
//! B − 2)`). L'amorçage :
//! 1. estime `(A, B)` depuis l'homographie d'un marqueur, puis l'affine en minimisant le résidu de
//!    l'homographie des 4 (ou 3) marqueurs ([`BootstrapMethod::Anchored`] si le bandeau se lit
//!    alors) ;
//! 2. sinon, balaie `A` puis `B` par pas de 0,3 % sur ±4,5 %, en lisant les deux bandeaux : la
//!    perspective rend `A` mal observable par les seuls marqueurs ([`BootstrapMethod::Scanned`]) ;
//! 3. en secours, énumère des écrans `(L, H, M)` courants proches de `(A, B)`, contrôlés par RS,
//!    CRC et égalité des champs `L`, `H`, `M` du bandeau lu ([`BootstrapMethod::Enumerated`]).
//!
//! Un bandeau lu n'est accepté que si `L/M` et `H/M` concordent à 5 % avec l'estimation tirée des
//! marqueurs ; sinon il est compté « géométrie incohérente » et ignoré.
//!
//! # Réamorçage et sessions
//!
//! Une session établie dont aucun bandeau n'a été lu depuis [`REBOOTSTRAP_AFTER`] images
//! verrouillées relance l'amorçage (puis toutes les [`REBOOTSTRAP_AFTER`] images) : un émetteur
//! redémarré avec un autre `M` ou sur un autre écran est ainsi retrouvé sans voie de retour.
//! Les rangées d'une moitié d'image dont le bandeau appartient à une autre session sont
//! écartées ; dans l'image même d'un changement de session, une moitié sans bandeau de la
//! nouvelle session l'est aussi (elle peut montrer l'ancienne).
//!
//! # Sessions à types mêlés (ADR 0012, révision FF1-H § 4 ; lot A5)
//!
//! Toutes les comparaisons de session passent par la clé de session
//! ([`Ff1Header::same_session_key`]) : en session mêlée, un bandeau d'un autre type de la même
//! session n'ouvre ni session ni époque, ancre ses rangées et compte comme un bandeau lu. Le type
//! de chaque état vient de la table `T` ([`TypeTable`], remplie par les bandeaux, remise à zéro
//! à chaque nouvelle session ou époque) ; un état sans type ou contesté n'est pas démodulé
//! (compté). Chaque observation porte la géométrie de SON type (grille, pilotes, format de
//! condition) ; la trame (marqueurs, bandeaux, règles, rampe) est commune. Géométries en cache :
//! [`MAX_TYPES`] pour la session (π partagée par cellule) et une « étrangère ». Le registre du
//! recalage amorti ne sert un champ qu'aux observations de la cellule qui l'a appris. Filtre de
//! types et politique de saut ([`super::types`]) s'appliquent avant démodulation. En session à
//! un type, rien ne change (test `two_single_type_sessions_lock_and_rows_as_before_a5`).
//!
//! # Trois temps par image (lot L8a, récepteur temps réel)
//!
//! [`Ff1Front::process`] enchaîne trois temps, séparables pour le pipeline temps réel
//! ([`super::realtime`]) sans changer un seul résultat :
//! 1. ANALYSE, séquentielle (état d'une image à l'autre) : marqueurs (détection complète ou
//!    suivi par région, [`super::track`]), amorçage, bandeaux, règles, attribution des rangées,
//!    plan de recalage ([`Ff1Front::analyze_head`] puis [`Ff1Front::analyze_tail`]) ;
//! 2. DÉMODULATION, sans état partagé hormis le registre des champs de recalage : recalage,
//!    échantillonnage, égalisation ([`Ff1FramePlan::demodulate`]), sur n'importe quel fil ;
//! 3. FINALISATION, séquentielle et dans l'ordre des images : identité de l'image retenue pour
//!    prédire les images sans bandeau ([`Ff1Front::finalize`]).
//!
//! Seule l'analyse d'une image SANS bandeau lu dépend de la finalisation de la précédente
//! ([`Ff1Analysis::needs_previous`]) ; le cumul des images perdues déclarées est tenu dans
//! l'analyse (aucune dépendance).
//!
//! # Recalage amorti (ADR 0012 D6)
//!
//! Avec [`FrontOptions::register_every`] = N > 1, le champ de décalages n'est recalculé que sur
//! les images « ancres » (une image démodulée sur N dont une observation couvre au moins la
//! moitié des rangées, [`ANCHOR_MIN_ROWS`], au plus tard après 2N ; plus toute image qui suit une détection
//! complète de repli, un changement de session ou un déplacement de l'écran de plus de la marge
//! de dérive) ; une autre image réutilise le champ de la dernière ancre antérieure d'au moins
//! [`REGISTER_LAG`] images (règle fixe : le résultat ne dépend ni du nombre de fils ni de leur
//! entrelacement), ou recalcule le sien s'il n'y en a pas. L'homographie reste recalculée à
//! chaque image à partir des marqueurs (coût négligeable, elle suit la dérive). N = 1 (défaut) :
//! comportement des lots L3 à L6.

use std::collections::{BTreeMap, VecDeque};
use std::sync::{Arc, Condvar, Mutex};
use std::time::Instant;

use vq_phy::detect::MarkerDetection;
use vq_phy::homography::{Homography, HomographyFit};

use super::banner::{BannerError, Ff1Header};
use super::geometry::{Ff1CodeSet, Ff1Format, Ff1Geometry, Ff1GeometryCache, FormatError};
use super::program::{most_robust_of, Ff1Type, MAX_TYPES};
use super::receiver::{counter_epoch, Ff1ReceiverConfig};
use super::track::{LocateMode, MarkerTracker, TrackingStats};
use super::types::{SkipPolicy, TypeEntry, TypeFilter, TypeReading, TypeTable};
use super::{pilot_levels, COUNTER_CYCLE, NOMINAL_STATES_PER_S};
use crate::chrono::Chrono;
use crate::front::{
    demodulate_binary_with, observation_offsets, read_band_bits, read_header_bits, read_rulers,
    resolve_row, FrameGeometry, FrameInput, FrontOptions, Locator, ObsMeta, OffsetField,
    RulerGains, Sensor, StageTimes, StateObservation,
};
use crate::layout::{FrameLayout, HeaderPlacement};
use crate::schedule::{previous_reference, temporal_order};

/// Tolérance relative de concordance entre `L/M`, `H/M` annoncés et l'estimation des marqueurs.
pub const RATIO_TOLERANCE: f64 = 0.05;
/// Écart maximal (états) entre l'état d'une rangée et le compteur du bandeau qui l'ancre : la
/// pose couvre au plus trois états (`FORMAT.md` §4.2).
pub const MAX_SPAN_FROM_BANNER: u32 = 3;
/// Idem quand la référence est prédite depuis l'image précédente (horodatage, pente).
pub const MAX_SPAN_FROM_PREDICTION: u32 = 8;
/// Images verrouillées (au moins 3 marqueurs) sans aucun bandeau de la session courante au-delà
/// desquelles l'amorçage est relancé (puis de nouveau toutes les `REBOOTSTRAP_AFTER` images) :
/// un émetteur qui redémarre avec un autre `M` ou un autre écran rend les bandeaux illisibles à
/// l'ancienne géométrie, et aucun canal de retour ne peut le signaler (≈ 0,27 s à 30 i/s).
pub const REBOOTSTRAP_AFTER: u32 = 8;
/// Pas relatif du balayage de `A` et de `B`.
const SCAN_STEP: f64 = 0.003;
/// Pas de balayage de chaque côté.
const SCAN_STEPS: i32 = 15;

/// Écrans essayés par l'énumération de secours (`L`, `H`).
pub const SCREEN_CANDIDATES: [(u16, u16); 24] = [
    (3840, 2160),
    (3840, 2400),
    (3200, 2000),
    (3200, 1800),
    (3000, 2000),
    (2880, 1800),
    (2560, 1600),
    (2560, 1440),
    (2560, 1080),
    (3440, 1440),
    (3456, 2234),
    (3024, 1964),
    (2736, 1824),
    (2256, 1504),
    (1920, 1200),
    (1920, 1080),
    (1680, 1050),
    (1600, 900),
    (1440, 900),
    (1366, 768),
    (1280, 800),
    (1280, 720),
    (5120, 2880),
    (5120, 2160),
];

/// Comment l'amorçage a lu le premier bandeau.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BootstrapMethod {
    /// Directement, à `(A, B)` estimés par les marqueurs.
    Anchored,
    /// Par balayage de `A` ou `B` (`tried` lectures).
    Scanned {
        /// Lectures de bandeau essayées.
        tried: usize,
    },
    /// Par énumération d'écrans courants (`tried` candidats).
    Enumerated {
        /// Candidats essayés.
        tried: usize,
    },
}

/// Compte rendu d'un amorçage réussi.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BootstrapInfo {
    /// Méthode.
    pub method: BootstrapMethod,
    /// `(A, B)` estimés par les marqueurs.
    pub ratio_estimate: (f64, f64),
    /// Durée (ms, mur), détection des marqueurs non comprise.
    pub ms: f64,
}

/// Bilan d'une image.
#[derive(Clone, Debug, Default)]
pub struct Ff1FrameOutput {
    /// Rang de l'image.
    pub index: u64,
    /// Image refusée (tampon trop court, dimensions nulles ou débordantes).
    pub invalid_image: bool,
    /// Verrouillée (marqueurs et géométrie FF1 connue).
    pub locked: bool,
    /// Marqueurs trouvés (bit `id`).
    pub markers: u8,
    /// Résidu de l'homographie (pixels capteur).
    pub rms_px: f64,
    /// Pixels capteur par pixel écran.
    pub scale: f64,
    /// Bandeaux lus et acceptés (haut, bas).
    pub headers: [Option<Ff1Header>; 2],
    /// Bandeaux refusés (haut, bas) et pourquoi.
    pub banner_errors: [Option<BannerError>; 2],
    /// Bandeaux valides dont la géométrie contredit les marqueurs (ignorés).
    pub rejected_geometry: u32,
    /// Nouvelle session (format, drapeaux ou étiquette) adoptée dans cette image.
    pub session_change: Option<Ff1Header>,
    /// Amorçage réussi dans cette image.
    pub bootstrap: Option<BootstrapInfo>,
    /// Amorçage relancé dans une session établie (aucun bandeau de la session depuis
    /// [`REBOOTSTRAP_AFTER`] images verrouillées), qu'il ait réussi ou non.
    pub rebootstrap_attempt: bool,
    /// Échantillons de règle écartés parce que le bandeau de leur moitié d'image appartient à
    /// une autre session, ou parce que la session vient de changer dans cette image et que leur
    /// moitié n'a pas de bandeau de la nouvelle (image à cheval sur un redémarrage).
    pub foreign_rows: u32,
    /// Échantillons de règle lus.
    pub ruler_rows: u32,
    /// Fraction d'échantillons propres.
    pub clean_row_fraction: f64,
    /// Identité tirée de l'image précédente (aucun bandeau lu).
    pub identified_by_previous: bool,
    /// Compteurs vus (au moins une rangée propre), dans l'ordre temporel.
    pub seen: Vec<u64>,
    /// Observations démodulées.
    pub observations: Vec<StateObservation>,
    /// Durées.
    pub times: StageTimes,
    /// Comment les marqueurs ont été trouvés (suivi ou détection complète, et pourquoi).
    pub locate_mode: LocateMode,
    /// Rang d'analyse (0, 1, 2… dans l'ordre des images traitées par ce front).
    pub seq: u64,
    /// Recalage amorti : rang d'analyse de l'image ancre dont le champ a été réutilisé (`None` :
    /// champ calculé pour cette image, ou aucune observation).
    pub offsets_from: Option<u64>,
    /// Image ancre du recalage amorti (son champ sert aux images suivantes).
    pub register_anchor: bool,
    /// Géométrie du front après cette image (celle du décodeur d'une époque ouverte par elle).
    pub geometry: Option<Arc<Ff1Geometry>>,
    /// Session du front après cette image.
    pub session: Option<Ff1Header>,
    /// Session mêlée (révision FF1-H § 4.3) : géométries des types de la session tenues par le
    /// front après cette image ([`MAX_TYPES`] au plus) ; vide en session à un type.
    pub type_geometries: Vec<Arc<Ff1Geometry>>,
    /// Bandeaux de la session lus dans cette image dont le type contredit la table `T`
    /// (`conflits_type`, révision FF1-H § 4.2).
    pub type_conflicts: u32,
    /// Bandeaux de la session ignorés par la table `T` : septième type distinct (`TypesEnTrop`).
    pub types_refused: u32,
    /// Échantillons de règle propres d'états dont l'entrée de `T` est vide
    /// (`rangees_sans_type`), écartés avant démodulation.
    pub untyped_rows: u32,
    /// Échantillons de règle propres d'états dont l'entrée de `T` est contestée, écartés avant
    /// démodulation.
    pub contested_rows: u32,
    /// États de cette image écartés avant démodulation par le filtre de types ou par la
    /// politique de saut, avec leur type.
    pub type_drops: Vec<TypeDrop>,
}

/// Cause d'un état écarté avant démodulation en raison de son type.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TypeDropCause {
    /// Type exclu par le filtre de types (`exclus`), ou filtre pas encore décidable (table `T`
    /// incomplète).
    Excluded,
    /// Type sauté par la politique de saut (`etats_sautes`).
    Skipped,
}

/// État écarté avant démodulation en raison de son type (révision FF1-H § 4.5, § 4.6).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TypeDrop {
    /// Position (compteur d'état).
    pub pos: u64,
    /// Type de l'état (table `T`).
    pub kind: Ff1Type,
    /// Cause.
    pub cause: TypeDropCause,
}

/// Retard minimal (en rangs d'analyse) entre une image ancre du recalage amorti et une image
/// qui réutilise son champ. L'ancre publie son champ dès son recalage, avant l'échantillonnage ;
/// avec deux fils de front et des images d'inégal coût (image propre, image de transition), un
/// retard de 2 laissait les images suivantes attendre l'ancre (13 ms en moyenne au rejeu cadencé
/// du lot L8a), 3 l'évite presque toujours.
pub const REGISTER_LAG: u64 = 3;

/// Ancres gardées (registre des champs de recalage).
const ANCHORS_KEPT: usize = 16;

/// Décisions de saut gardées (une par état récent ; un état est vu par quelques images).
const SKIP_DECISIONS_KEPT: usize = 16;

/// Recalage amorti : fraction minimale des rangées de cellules propres dans l'observation la
/// plus riche d'une image pour qu'elle serve d'ancre (sauf retard de 2N images ou saut).
pub const ANCHOR_MIN_ROWS: f64 = 0.5;

/// Registre des champs de recalage publiés par les images ancres (partagé entre les fils de
/// démodulation ; attente bloquante sans scrutation si l'ancre n'est pas encore démodulée).
#[derive(Default)]
pub struct FieldRegistry {
    inner: Mutex<Fields>,
    cv: Condvar,
}

/// Champ de recalage publié par une ancre, avec la cellule (pixels écran) de l'observation qui
/// l'a appris : une observation n'utilise qu'un champ de SA cellule (révision FF1-H § 4.3).
type CellField = (u8, Arc<OffsetField>);

#[derive(Default)]
struct Fields {
    map: BTreeMap<u64, Option<CellField>>,
    /// Ancres de rang inférieur oubliées.
    pruned_below: u64,
    /// Registre fermé (pipeline en échec) : plus aucune attente, champ absent.
    closed: bool,
}

impl FieldRegistry {
    /// Ferme le registre : toute attente en cours ou future rend aussitôt `None` (aucun champ :
    /// l'image recalcule le sien). Appelé par le pipeline temps réel quand un fil a paniqué, pour
    /// qu'aucun fil de front n'attende sans fin une ancre qui ne publiera jamais.
    pub fn close(&self) {
        let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        g.closed = true;
        drop(g);
        self.cv.notify_all();
    }

    fn publish(&self, seq: u64, field: Option<CellField>) {
        let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        if seq >= g.pruned_below {
            g.map.insert(seq, field);
        }
        drop(g);
        self.cv.notify_all();
    }

    /// Champ de l'ancre `seq` (attend sa publication) ; `None` si l'ancre n'en a pas produit ou
    /// a déjà été oubliée (ne se produit pas : au plus 8 images en vol pour 16 ancres gardées),
    /// ou si le registre a été fermé ([`Self::close`], pipeline en échec).
    fn wait(&self, seq: u64) -> Option<CellField> {
        let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        loop {
            if let Some(f) = g.map.get(&seq) {
                return f.clone();
            }
            if seq < g.pruned_below || g.closed {
                return None;
            }
            g = self.cv.wait(g).unwrap_or_else(|e| e.into_inner());
        }
    }

    fn prune_before(&self, seq: u64) {
        let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        g.pruned_below = g.pruned_below.max(seq);
        while g.map.first_key_value().is_some_and(|(&k, _)| k < seq) {
            g.map.pop_first();
        }
        drop(g);
        self.cv.notify_all();
    }
}

/// Identité de la dernière image dont un état a été retenu (prédiction des images sans
/// bandeau) : rang, position, horodatage, cumul des images perdues déclarées à cette image.
#[derive(Clone, Copy, Debug)]
struct PrevIdentity {
    index: u64,
    pos: u64,
    ts: Option<i64>,
    dropped_total: u64,
}

/// Image verrouillée après lecture des bandeaux.
struct Locked {
    geo: Arc<Ff1Geometry>,
    session: Ff1Header,
    fg: FrameGeometry,
    hdr: [Option<Ff1Header>; 2],
    hpos: [Option<u64>; 2],
    had_session: bool,
}

/// Analyse d'une image entre [`Ff1Front::analyze_head`] et [`Ff1Front::analyze_tail`].
pub struct Ff1Analysis {
    out: Ff1FrameOutput,
    locked: Option<Box<Locked>>,
}

impl Ff1Analysis {
    /// L'analyse restante a besoin de l'identité finalisée de l'image précédente (aucun
    /// bandeau lu dans cette image) : dans un pipeline, attendre [`Ff1Front::finalize`] de
    /// l'image précédente avant [`Ff1Front::analyze_tail`].
    pub fn needs_previous(&self) -> bool {
        self.locked
            .as_ref()
            .is_some_and(|l| l.hpos.iter().all(Option::is_none))
    }

    /// Bilan partiel.
    pub fn output(&self) -> &Ff1FrameOutput {
        &self.out
    }
}

/// Observation prévue : position, géométrie de son type (celle de la session en session à un
/// type), pureté et propreté des rangées de cellules (de SA grille).
struct ObsPlan {
    pos: u64,
    geo: Arc<Ff1Geometry>,
    row_purity: Vec<f32>,
    row_clean: Vec<bool>,
}

/// Recalage d'une image.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RegisterPlan {
    /// Chaque observation calcule son champ (N = 1, ou pas d'ancre utilisable).
    Own,
    /// Ancre : chaque observation calcule son champ, celui de l'observation aux rangées propres
    /// les plus nombreuses est publié.
    Anchor,
    /// Réutilise le champ de l'ancre de ce rang.
    Reuse(u64),
}

/// Image analysée, prête à démoduler ([`Self::demodulate`], sur n'importe quel fil).
pub struct Ff1FramePlan {
    out: Ff1FrameOutput,
    demod: Option<DemodPlan>,
}

struct DemodPlan {
    geo: Arc<Ff1Geometry>,
    fg: FrameGeometry,
    tag: [u8; 8],
    opts: FrontOptions,
    obs: Vec<ObsPlan>,
    register: RegisterPlan,
    registry: Arc<FieldRegistry>,
    dropped_total: u64,
}

/// Image démodulée, à finaliser dans l'ordre ([`Ff1Front::finalize`]).
pub struct Ff1Demodulated {
    /// Bilan complet de l'image.
    pub out: Ff1FrameOutput,
    dominant: Option<PrevIdentity>,
}

impl Ff1FramePlan {
    /// Bilan partiel (avant démodulation).
    pub fn output(&self) -> &Ff1FrameOutput {
        &self.out
    }

    /// Observations prévues : (position, rangées de cellules propres).
    pub fn planned(&self) -> Vec<(u64, &[bool])> {
        self.demod.as_ref().map_or_else(Vec::new, |d| {
            d.obs
                .iter()
                .map(|o| (o.pos, o.row_clean.as_slice()))
                .collect()
        })
    }

    /// Retire les observations prévues pour lesquelles `drop(position, rangées propres)` est
    /// vrai (dégradation graduée du pipeline temps réel) ; rend leur nombre. Une ancre du
    /// recalage amorti publie quand même (champ de l'observation restante, ou aucun).
    pub fn drop_observations(&mut self, mut drop: impl FnMut(u64, &[bool]) -> bool) -> usize {
        let Some(d) = self.demod.as_mut() else {
            return 0;
        };
        let before = d.obs.len();
        d.obs.retain(|o| !drop(o.pos, &o.row_clean));
        before - d.obs.len()
    }

    /// Démodule les observations prévues (recalage, échantillonnage, égalisation) sur l'image
    /// `input` (la même que celle de l'analyse).
    pub fn demodulate(self, input: &FrameInput<'_>) -> Ff1Demodulated {
        let mut out = self.out;
        let Some(d) = self.demod else {
            return Ff1Demodulated {
                out,
                dominant: None,
            };
        };
        let seq = out.seq;
        let (registry, anchor) = (Arc::clone(&d.registry), d.register == RegisterPlan::Anchor);
        let publish = |f: Option<CellField>| {
            if anchor {
                registry.publish(seq, f);
            }
        };
        let Some(sensor) = Sensor::new(input.luma, input.width, input.height) else {
            publish(None);
            return Ff1Demodulated {
                out,
                dominant: None,
            };
        };
        // Trame (marqueurs, bandeaux, rampe, zone de données) : celle de la session, commune aux
        // types ; grille, format de condition et pilotes : ceux du type de chaque observation.
        let layout = &d.geo.layout;
        let shared: Option<CellField> = match d.register {
            RegisterPlan::Reuse(a) => {
                let t = Chrono::start();
                let f = d.registry.wait(a);
                out.times.register_ms += t.elapsed_ms();
                if f.is_some() {
                    out.offsets_from = Some(a);
                }
                f
            }
            RegisterPlan::Own | RegisterPlan::Anchor => None,
        };
        // Observation dont le champ est publié par une ancre : la plus riche en rangées
        // propres (la première à égalité, ordre temporel).
        let rows = |o: &ObsPlan| o.row_clean.iter().filter(|&&c| c).count();
        let mut best_rows = 0usize;
        let mut publish_k = None;
        for (k, o) in d.obs.iter().enumerate() {
            let r = rows(o);
            if r > best_rows {
                best_rows = r;
                publish_k = Some(k);
            }
        }
        // Ancre : le champ publié est calculé d'abord et publié aussitôt (les images qui le
        // réutilisent n'attendent pas l'échantillonnage de l'ancre) ; son observation le reprend
        // tel quel (même calcul que `demodulate_binary`).
        let mut early: Option<Arc<OffsetField>> = None;
        if anchor {
            if let Some(k) = publish_k {
                let o = &d.obs[k];
                let grid = o.geo.grid;
                let t = Chrono::start();
                let f = observation_offsets(
                    &sensor,
                    &d.fg,
                    o.geo.cond(),
                    &d.opts,
                    &grid,
                    &pilot_levels(&d.tag, o.pos as u32, grid.pilot_count()),
                    &o.row_clean,
                );
                out.times.register_ms += t.elapsed_ms();
                let f = Arc::new(f);
                publish(Some((o.geo.format.cell_px, Arc::clone(&f))));
                early = Some(f);
            } else {
                publish(None);
            }
        }
        let mut dominant: Option<(u64, u64)> = None;
        out.observations.clear();
        for (k, o) in d.obs.into_iter().enumerate() {
            let counter = o.pos as u32;
            let pos = o.pos;
            let grid = o.geo.grid;
            let cell = o.geo.format.cell_px;
            // Champ d'une ancre : seulement s'il a été appris sur la même cellule.
            let preset = if Some(k) == publish_k && early.is_some() {
                early.as_deref()
            } else {
                shared
                    .as_ref()
                    .filter(|(c, _)| *c == cell)
                    .map(|(_, f)| f.as_ref())
            };
            let (mut obs, valid) = demodulate_binary_with(
                &sensor,
                &d.fg,
                layout,
                o.geo.cond(),
                &d.opts,
                ObsMeta {
                    cond: 0,
                    state: counter,
                    pos,
                    frame: input.index,
                    ts: input.ts,
                },
                grid,
                pilot_levels(&d.tag, counter, grid.pilot_count()),
                o.row_purity,
                o.row_clean,
                preset,
                &mut out.times,
            );
            obs.kind = Ff1Type::of(&o.geo.format).byte();
            out.observations.push(obs);
            if valid > 0 && dominant.is_none_or(|(_, v)| valid > v) {
                dominant = Some((pos, valid));
            }
        }
        let dominant = dominant.map(|(pos, _)| PrevIdentity {
            index: input.index,
            pos,
            ts: input.ts,
            dropped_total: d.dropped_total,
        });
        Ff1Demodulated { out, dominant }
    }
}

/// Estimation de la cadence (états par seconde) par la pente compteur / horodatage capteur des
/// images à bandeau lu.
#[derive(Clone, Copy, Debug, Default)]
struct RateTracker {
    last: Option<(i64, u32)>,
    rate: Option<f64>,
}

impl RateTracker {
    fn observe(&mut self, ts: Option<i64>, counter: u32) {
        let Some(t) = ts else { return };
        if let Some((t0, c0)) = self.last {
            // Horodatage hostile (débordement) ou qui recule : nouvelle origine de la pente.
            let Some(d) = t.checked_sub(t0).filter(|d| *d >= 0) else {
                self.last = Some((t, counter));
                return;
            };
            let dt = d as f64 * 1e-9;
            let dc = f64::from(counter.wrapping_sub(c0) as i32);
            if dt >= 0.1 {
                if dt <= 5.0 && dc > 0.0 {
                    let r = (dc / dt).clamp(1.0, 120.0);
                    self.rate = Some(self.rate.map_or(r, |o| 0.7 * o + 0.3 * r));
                }
                self.last = Some((t, counter));
            }
        } else {
            self.last = Some((t, counter));
        }
    }

    fn states_per_s(&self) -> f64 {
        self.rate.unwrap_or(NOMINAL_STATES_PER_S)
    }
}

/// Front de réception FF1 d'un flux d'images (état d'une image à l'autre : session, mémoire des
/// règles, dernière identité sûre, cadence).
pub struct Ff1Front {
    opts: FrontOptions,
    /// Identifiants de code admis dans un bandeau (décidés seulement par défaut).
    codes: Ff1CodeSet,
    locator: Locator,
    gains: RulerGains,
    geo: Option<Arc<Ff1Geometry>>,
    session: Option<Ff1Header>,
    /// Géométries de la session courante (une par type, [`MAX_TYPES`] au plus, π partagée par
    /// cellule ; révision FF1-H § 4.3, § 6).
    session_geos: Ff1GeometryCache,
    /// Géométrie « étrangère » : celle de la session précédente (demi-images d'une autre
    /// session, alternance de deux sessions), une seule.
    foreign_geo: Option<Arc<Ff1Geometry>>,
    /// Table `T` de la session mêlée courante (inactive en session à un type).
    table: TypeTable,
    /// Types décodés (`--types`).
    filter: TypeFilter,
    /// Politique de saut (révision FF1-H § 4.5), si elle est activée ; partagée avec qui rend
    /// les états décodés ([`Self::skip_policy`]).
    skip: Option<Arc<Mutex<SkipPolicy>>>,
    /// Décisions de saut des derniers états vus (une décision par état, pas par image).
    skip_decided: VecDeque<(u64, bool)>,
    /// Règle des époques sur les compteurs de bandeaux (recul toléré, saut en avant), celle de
    /// l'assemblage ([`super::Ff1Assembly`]) : la table `T` est remise à zéro à chaque époque.
    epoch_rule: (u32, u32),
    /// Dernier compteur de bandeau de l'époque courante (règle des époques).
    epoch_last: Option<u32>,
    prev: Option<PrevIdentity>,
    /// Cumul des images perdues déclarées (`dropped_before`) de toutes les images analysées.
    dropped_total: u64,
    rate: RateTracker,
    /// Images verrouillées consécutives sans bandeau de la session courante.
    without_banner: u32,
    tracker: MarkerTracker,
    /// Rang d'analyse de la prochaine image.
    seq: u64,
    registry: Arc<FieldRegistry>,
    /// Ancres du recalage amorti : (rang d'analyse, centre de la zone de données au capteur).
    anchors: VecDeque<(u64, (f64, f64))>,
    /// Rang de la dernière remise à zéro de la chaîne des ancres.
    chain_start: u64,
}

/// Coins (ordre OpenCV) du carré noir du marqueur `id`, en modules, pour `A = L/M`, `B = H/M`.
pub fn marker_corners_modules(id: usize, a: f64, b: f64) -> [(f64, f64); 4] {
    let (x0, y0) = match id {
        0 => (2.0, 2.0),
        1 => (a - 8.0, 2.0),
        2 => (a - 8.0, b - 8.0),
        _ => (2.0, b - 8.0),
    };
    [
        (x0, y0),
        (x0 + 6.0, y0),
        (x0 + 6.0, y0 + 6.0),
        (x0, y0 + 6.0),
    ]
}

fn present(best: &[Option<MarkerDetection>; 4]) -> usize {
    best.iter().filter(|m| m.is_some()).count()
}

/// Rapport du plus grand au plus petit côté d'une détection (1 pour un carré vu de face).
fn side_ratio(m: &MarkerDetection) -> f64 {
    let c = &m.corners;
    let s: Vec<f64> = (0..4)
        .map(|k| {
            let (a, b) = (c[k], c[(k + 1) % 4]);
            (a.0 - b.0).hypot(a.1 - b.1)
        })
        .collect();
    let (lo, hi) = s
        .iter()
        .fold((f64::INFINITY, 0.0f64), |(l, h), &x| (l.min(x), h.max(x)));
    if lo > 0.0 {
        hi / lo
    } else {
        f64::INFINITY
    }
}

/// Rapport maximal des côtés d'un marqueur accepté (perspective modérée).
pub const MAX_MARKER_SIDE_RATIO: f64 = 1.6;

/// Choix des marqueurs 0..3 parmi toutes les détections, plus strict que celui du labo (qui
/// garde la plus grande à distance de Hamming égale) : de faux candidats d'identifiant 0..3
/// naissent dans le bandeau FF1 à tout `M` (ses cellules mesurent `M × M`, comme les modules
/// des marqueurs), et la règle du labo peut en préférer un au vrai marqueur (TEST, lot L3 :
/// 3200 × 2000, M = 12, compteur 0xFFFFFF98 ; `ff1_bench markers`). Sont écartées les détections
/// dont un côté dépasse [`MAX_MARKER_SIDE_RATIO`] fois un autre, puis celles dont la taille
/// s'écarte de plus d'un facteur 2 de la médiane des meilleures ; ensuite, Hamming minimal, puis
/// côtés les plus réguliers.
pub fn select_markers(found: &[MarkerDetection]) -> [Option<MarkerDetection>; 4] {
    let ok: Vec<&MarkerDetection> = found
        .iter()
        .filter(|m| m.id < 4 && side_ratio(m) <= MAX_MARKER_SIDE_RATIO)
        .collect();
    let best_of = |cands: &[&MarkerDetection]| -> [Option<MarkerDetection>; 4] {
        let mut best: [Option<MarkerDetection>; 4] = [None; 4];
        for m in cands {
            let better = match &best[m.id] {
                None => true,
                Some(b) => {
                    (m.hamming, side_ratio(m)) < (b.hamming, side_ratio(b))
                        || (m.hamming == b.hamming && side_ratio(m) == side_ratio(b))
                            && m.side_px() > b.side_px()
                }
            };
            if better {
                best[m.id] = Some(**m);
            }
        }
        best
    };
    let first = best_of(&ok);
    let mut sides: Vec<f64> = first.iter().flatten().map(|m| m.side_px()).collect();
    if sides.is_empty() {
        return first;
    }
    sides.sort_by(|a, b| a.total_cmp(b));
    let med = sides[sides.len() / 2];
    let sized: Vec<&MarkerDetection> = ok
        .into_iter()
        .filter(|m| {
            let s = m.side_px();
            s >= med / 2.0 && s <= med * 2.0
        })
        .collect();
    best_of(&sized)
}

/// Homographie modules → capteur pour `(A, B)`.
fn fit_modules(best: &[Option<MarkerDetection>; 4], a: f64, b: f64) -> Option<HomographyFit> {
    let mut src = Vec::with_capacity(16);
    let mut dst = Vec::with_capacity(16);
    for (id, m) in best.iter().enumerate() {
        if let Some(m) = m {
            let c = marker_corners_modules(id, a, b);
            for k in 0..4 {
                src.push(c[k]);
                dst.push(m.corners[k]);
            }
        }
    }
    if src.len() < 12 {
        return None;
    }
    Homography::fit(&src, &dst).ok()
}

/// Estimation de `(A, B)` par les marqueurs : écarts des marqueurs dans le repère d'un marqueur
/// d'ancrage, puis minimisation du résidu de l'homographie des marqueurs (recherche par motifs).
pub fn estimate_ratios(best: &[Option<MarkerDetection>; 4]) -> Option<(f64, f64)> {
    if present(best) < 3 {
        return None;
    }
    let k = best.iter().position(|m| m.is_some())?;
    let anchor = best[k]?;
    let square = [(0.0, 0.0), (6.0, 0.0), (6.0, 6.0), (0.0, 6.0)];
    let hk = Homography::fit(&square, &anchor.corners)
        .ok()?
        .h
        .inverse()?;
    // Origine du marqueur id = (ax·A + bx, ay·B + by).
    let (ax, bx) = ([0.0, 1.0, 1.0, 0.0], [2.0, -8.0, -8.0, 2.0]);
    let (ay, by) = ([0.0, 0.0, 1.0, 1.0], [2.0, 2.0, -8.0, -8.0]);
    let (mut sa, mut na, mut sb, mut nb) = (0.0, 0, 0.0, 0);
    for (j, m) in best.iter().enumerate() {
        let Some(m) = m else { continue };
        if j == k {
            continue;
        }
        let (mut dx, mut dy) = (0.0, 0.0);
        for (c, s) in m.corners.iter().zip(square) {
            let (u, v) = hk.apply(c.0, c.1)?;
            dx += (u - s.0) / 4.0;
            dy += (v - s.1) / 4.0;
        }
        if ax[j] != ax[k] {
            sa += (dx - (bx[j] - bx[k])) / (ax[j] - ax[k]);
            na += 1;
        }
        if ay[j] != ay[k] {
            sb += (dy - (by[j] - by[k])) / (ay[j] - ay[k]);
            nb += 1;
        }
    }
    if na == 0 || nb == 0 {
        return None;
    }
    let (mut a, mut b) = (sa / f64::from(na), sb / f64::from(nb));
    if !(a.is_finite() && b.is_finite() && a > 20.0 && b > 20.0 && a < 4096.0 && b < 4096.0) {
        return None;
    }
    let rms = |a: f64, b: f64| fit_modules(best, a, b).map_or(f64::INFINITY, |f| f.rms_px);
    let mut best_rms = rms(a, b);
    let mut step = (0.02 * a.min(b)).max(0.5);
    let mut evals = 0;
    while step > 1e-3 && evals < 400 {
        let mut improved = false;
        for (da, db) in [(step, 0.0), (-step, 0.0), (0.0, step), (0.0, -step)] {
            evals += 1;
            let r = rms(a + da, b + db);
            if r < best_rms {
                best_rms = r;
                a += da;
                b += db;
                improved = true;
            }
        }
        if !improved {
            step /= 2.0;
        }
    }
    Some((a, b))
}

/// `L/M`, `H/M` du format concordent avec `(A, B)` à [`RATIO_TOLERANCE`] près.
pub fn ratios_agree(f: &Ff1Format, (a, b): (f64, f64)) -> bool {
    let m = f64::from(f.module.max(1));
    let (fa, fb) = (f64::from(f.width) / m, f64::from(f.height) / m);
    (fa - a).abs() <= RATIO_TOLERANCE * a && (fb - b).abs() <= RATIO_TOLERANCE * b
}

/// Lit le bandeau `band` dans le repère des modules pour `(A, B)`.
fn read_modules(
    sensor: &Sensor<'_>,
    best: &[Option<MarkerDetection>; 4],
    a: f64,
    b: f64,
    band: usize,
    codes: Ff1CodeSet,
) -> Option<Result<Ff1Header, BannerError>> {
    let h = fit_modules(best, a, b)?.h;
    let y0 = if band == 0 { 2.0 } else { b - 6.0 };
    let bits = read_band_bits(sensor, &|x, y| h.apply(x, y), 10.0, y0, 1.0)?;
    Some(Ff1Header::decode_bits_in(&bits, codes))
}

/// Amorçage (voir la documentation du module) ; `Err` porte le nombre de bandeaux valides
/// refusés pour incohérence géométrique. `codes` : identifiants de code admis dans un bandeau
/// ([`Ff1CodeSet::Decided`] pour le produit).
pub fn bootstrap(
    sensor: &Sensor<'_>,
    best: &[Option<MarkerDetection>; 4],
    codes: Ff1CodeSet,
) -> Result<(Ff1Header, BootstrapInfo), u32> {
    let t0 = Chrono::start();
    let Some(est) = estimate_ratios(best) else {
        return Err(0);
    };
    bootstrap_at(sensor, best, est, t0, codes)
}

/// Amorçage à partir d'une estimation `(A, B)` donnée (celle de [`estimate_ratios`] en
/// fonctionnement normal ; une estimation biaisée exerce le balayage de secours, voir
/// `tests/ff1_bootstrap.rs`). La durée rapportée part de `t0` (nulle sans la feature `timing` ;
/// la fonction ne lit jamais l'horloge elle-même hors de cette feature).
pub fn bootstrap_from(
    sensor: &Sensor<'_>,
    best: &[Option<MarkerDetection>; 4],
    est: (f64, f64),
    t0: Instant,
    codes: Ff1CodeSet,
) -> Result<(Ff1Header, BootstrapInfo), u32> {
    bootstrap_at(sensor, best, est, Chrono::at(t0), codes)
}

/// Corps de [`bootstrap`] et de [`bootstrap_from`] ; la durée rapportée part de `t0`.
fn bootstrap_at(
    sensor: &Sensor<'_>,
    best: &[Option<MarkerDetection>; 4],
    (a, b): (f64, f64),
    t0: Chrono,
    codes: Ff1CodeSet,
) -> Result<(Ff1Header, BootstrapInfo), u32> {
    if present(best) < 3 || !(a.is_finite() && b.is_finite() && a > 0.0 && b > 0.0) {
        return Err(0);
    }
    let mut rejected = 0u32;
    let mut accept = |r: Option<Result<Ff1Header, BannerError>>| -> Option<Ff1Header> {
        match r {
            Some(Ok(h)) if ratios_agree(&h.format, (a, b)) => Some(h),
            Some(Ok(_)) => {
                rejected += 1;
                None
            }
            _ => None,
        }
    };
    let done = |h: Ff1Header, method| {
        Ok((
            h,
            BootstrapInfo {
                method,
                ratio_estimate: (a, b),
                ms: t0.elapsed_ms(),
            },
        ))
    };
    for band in 0..2 {
        if let Some(h) = accept(read_modules(sensor, best, a, b, band, codes)) {
            return done(h, BootstrapMethod::Anchored);
        }
    }
    // Balayage : `A` (bandeau haut puis bas), puis `B` (bandeau bas puis haut) ; les deux
    // bandeaux, pour qu'un bandeau masqué (reflet, doigt) ne renvoie pas à l'énumération.
    let mut tried = 0;
    for k in 1..=SCAN_STEPS {
        for sign in [1.0, -1.0] {
            let f = 1.0 + sign * f64::from(k) * SCAN_STEP;
            for (fa, fb, band) in [(f, 1.0, 0), (f, 1.0, 1), (1.0, f, 1), (1.0, f, 0)] {
                tried += 1;
                if let Some(h) = accept(read_modules(sensor, best, a * fa, b * fb, band, codes)) {
                    return done(h, BootstrapMethod::Scanned { tried });
                }
            }
        }
    }
    match bootstrap_enumerate(sensor, best, (a, b), codes) {
        (Some((h, tried)), _) => done(h, BootstrapMethod::Enumerated { tried }),
        (None, rej) => Err(rejected + rej),
    }
}

/// Énumération de secours de l'amorçage seule : écrans de [`SCREEN_CANDIDATES`] × modules
/// {20, 12, `min(L, H)/100`, défaut FF1} dont `L/M`, `H/M` concordent avec `(a, b)`, du plus
/// proche au plus lointain ; chacun est lu à sa géométrie exacte (`Locator::fit`), les deux
/// bandeaux, et retenu si le bandeau annonce les mêmes `L`, `H`, `M`. Rend le bandeau et le rang
/// du candidat retenu, et le nombre de bandeaux valides refusés. Le balayage de
/// [`bootstrap_from`] (±4,5 %, plus la tolérance de lecture) couvre presque toute la fenêtre de
/// concordance (5 %) : l'énumération n'y est atteinte que dans une bande étroite ; elle est
/// exercée directement par `tests/ff1_bootstrap.rs`.
pub fn bootstrap_enumerate(
    sensor: &Sensor<'_>,
    best: &[Option<MarkerDetection>; 4],
    (a, b): (f64, f64),
    codes: Ff1CodeSet,
) -> (Option<(Ff1Header, usize)>, u32) {
    let mut rejected = 0u32;
    let mut cands: Vec<(f64, Ff1Format)> = Vec::new();
    for &(w, h) in &SCREEN_CANDIDATES {
        let mut mods = vec![20u8, 12, (w.min(h) / 100).clamp(6, 64) as u8];
        mods.push(Ff1Format::default_for(w, h).module);
        mods.sort_unstable();
        mods.dedup();
        for m in mods {
            let f = Ff1Format {
                width: w,
                height: h,
                module: m,
                cell_px: 2,
                code: 0,
            };
            let d = (f64::from(w) / f64::from(m) - a).abs() / a
                + (f64::from(h) / f64::from(m) - b).abs() / b;
            if ratios_agree(&f, (a, b)) {
                cands.push((d, f));
            }
        }
    }
    cands.sort_by(|x, y| x.0.total_cmp(&y.0));
    for (i, (_, f)) in cands.iter().enumerate() {
        let Some(layout) = FrameLayout::with_module(
            u32::from(f.width),
            u32::from(f.height),
            u32::from(f.module),
            HeaderPlacement::Anchored,
        ) else {
            continue;
        };
        let Some(geo) = Locator::fit(best, &layout) else {
            continue;
        };
        for band in 0..2 {
            let r = read_header_bits(sensor, &geo, &layout, band)
                .map(|b| Ff1Header::decode_bits_in(&b, codes));
            if let Some(Ok(h)) = r {
                let same = (h.format.width, h.format.height, h.format.module)
                    == (f.width, f.height, f.module);
                if same && ratios_agree(&h.format, (a, b)) {
                    return (Some((h, i + 1)), rejected);
                } else {
                    rejected += 1;
                }
            }
        }
    }
    (None, rejected)
}

impl Ff1Front {
    /// Front sans aucune connaissance de l'écran (amorçage à la première image lisible) ; codes
    /// décidés seulement.
    pub fn new(opts: FrontOptions) -> Ff1Front {
        Ff1Front::with_codes(opts, Ff1CodeSet::Decided)
    }

    /// [`Self::new`] avec le jeu de codes `codes` admis dans un bandeau (`WithExperimental` :
    /// outils de labo, bancs, tests).
    pub fn with_codes(opts: FrontOptions, codes: Ff1CodeSet) -> Ff1Front {
        let rx = Ff1ReceiverConfig::default();
        Ff1Front {
            opts,
            codes,
            locator: Locator::default(),
            gains: RulerGains::default(),
            geo: None,
            session: None,
            session_geos: Ff1GeometryCache::new(codes, MAX_TYPES),
            foreign_geo: None,
            table: TypeTable::new(),
            filter: TypeFilter::All,
            skip: None,
            skip_decided: VecDeque::new(),
            epoch_rule: (rx.back_tolerance, rx.forward_jump),
            epoch_last: None,
            prev: None,
            dropped_total: 0,
            rate: RateTracker::default(),
            without_banner: 0,
            tracker: MarkerTracker::new(opts.tracking),
            seq: 0,
            registry: Arc::new(FieldRegistry::default()),
            anchors: VecDeque::new(),
            chain_start: 0,
        }
    }

    /// Front aux réglages du récepteur `cfg` : front, codes admis, règle des époques, filtre de
    /// types et politique de saut (révision FF1-H § 4.5, § 4.6).
    pub fn from_config(cfg: &Ff1ReceiverConfig) -> Ff1Front {
        let mut f = Ff1Front::with_codes(cfg.front, cfg.codes);
        f.epoch_rule = (cfg.back_tolerance, cfg.forward_jump);
        f.filter = cfg.types;
        f.skip = cfg
            .skip_policy
            .then(|| Arc::new(Mutex::new(SkipPolicy::new())));
        f
    }

    /// Réglages du front.
    pub fn options(&self) -> &FrontOptions {
        &self.opts
    }

    /// Table `T` de la session courante (inactive en session à un type).
    pub fn type_table(&self) -> &TypeTable {
        &self.table
    }

    /// Filtre de types.
    pub fn type_filter(&self) -> TypeFilter {
        self.filter
    }

    /// Politique de saut partagée (`None` : coupée). Les états décodés lui sont rendus
    /// ([`SkipPolicy::report`]) par le récepteur ou par le pipeline temps réel.
    pub fn skip_policy(&self) -> Option<Arc<Mutex<SkipPolicy>>> {
        self.skip.clone()
    }

    /// Octets des permutations (π et π⁻¹) DISTINCTES tenues par le front : géométries de la
    /// session en cache, géométrie adoptée (même évincée du cache) et géométrie étrangère
    /// (révision FF1-H § 6 : au plus `SESSION_PERM_BYTES_BOUND + GEOMETRY_PERM_BYTES_BOUND`).
    pub fn geometry_cache_bytes(&self) -> usize {
        let mut seen: Vec<&Arc<super::geometry::Ff1Permutation>> = Vec::new();
        let held = self
            .session_geos
            .geometries()
            .iter()
            .chain(self.geo.as_ref())
            .chain(self.foreign_geo.as_ref());
        for g in held {
            let p = g.permutation();
            if !seen.iter().any(|q| Arc::ptr_eq(q, p)) {
                seen.push(p);
            }
        }
        seen.iter().map(|p| p.bytes()).sum()
    }

    /// Octets des permutations DISTINCTES encore vivantes construites par le front, où qu'elles
    /// soient tenues (front, décodeurs de l'étage, travaux en vol) : une π par `D` au plus.
    pub fn live_permutation_bytes(&self) -> usize {
        self.session_geos.live_permutation_bytes()
    }

    /// Compteurs du suivi des marqueurs.
    pub fn tracking_stats(&self) -> TrackingStats {
        self.tracker.stats()
    }

    /// Registre des champs du recalage amorti (partagé par les démodulations de ce front) :
    /// le pipeline temps réel le garde pour pouvoir le fermer ([`FieldRegistry::close`]) sans
    /// prendre le verrou du front.
    pub fn field_registry(&self) -> Arc<FieldRegistry> {
        Arc::clone(&self.registry)
    }

    /// Géométrie courante.
    pub fn geometry(&self) -> Option<&Arc<Ff1Geometry>> {
        self.geo.as_ref()
    }

    /// Session courante (dernier bandeau adopté).
    pub fn session(&self) -> Option<&Ff1Header> {
        self.session.as_ref()
    }

    /// Cadence estimée (états par seconde).
    pub fn states_per_s(&self) -> f64 {
        self.rate.states_per_s()
    }

    /// Adopte la session du bandeau `h` (clé de session différente de la courante, ou aucune
    /// session) : géométrie servie par les caches (session courante, géométrie étrangère) ou
    /// construite (format validé avant toute allocation) ; la session quittée devient la
    /// géométrie étrangère. Table `T`, politique de saut et règle des époques repartent de zéro.
    fn adopt(&mut self, h: Ff1Header) -> bool {
        let cached = self
            .session_geos
            .peek(&h.format)
            .cloned()
            .or_else(|| self.foreign_geo.clone().filter(|g| g.format == h.format));
        let geo = match cached {
            Some(g) => g,
            // π reprise d'une géométrie encore vivante de même `D` (relecture A5).
            None => match self.session_geos.build(h.format) {
                Ok(g) => g,
                Err(_) => return false,
            },
        };
        // Gains des règles (révision FF1-H § 4.1) : en session à un type, remis à zéro sur tout
        // changement de format, comme avant le lot A5 ; en session mêlée, seulement sur un
        // changement de (L, H, M).
        let screen = |f: &Ff1Format| (f.width, f.height, f.module);
        let reset = self.geo.as_ref().is_none_or(|g| {
            if h.mixed() {
                screen(&g.format) != screen(&h.format)
            } else {
                g.format != h.format
            }
        });
        if reset {
            self.gains = RulerGains::default();
        }
        if let Some(old) = self.geo.take() {
            self.foreign_geo = Some(old);
        }
        self.session_geos.clear();
        self.session_geos.insert(Arc::clone(&geo));
        self.geo = Some(geo);
        self.session = Some(h);
        self.prev = None;
        self.rate = RateTracker::default();
        self.without_banner = 0;
        self.epoch_last = None;
        self.reset_types(&h);
        true
    }

    /// Nouvelle session ou nouvelle époque : table `T` vidée (période de `session`), décisions
    /// et politique de saut remises à zéro.
    fn reset_types(&mut self, session: &Ff1Header) {
        self.table.reset(session.period());
        self.skip_decided.clear();
        if let Some(p) = &self.skip {
            p.lock()
                .unwrap_or_else(|e| e.into_inner())
                .reset(Some(session.session_key()));
        }
    }

    /// Bandeaux de la session lus dans cette image (`out.headers`) : règle des époques (celle
    /// de l'assemblage : la table `T` est remise à zéro à chaque nouvelle époque), puis, en
    /// session mêlée, table `T` et géométrie de chaque type lu (révision FF1-H § 4.2, § 4.3).
    fn note_types(&mut self, out: &mut Ff1FrameOutput) {
        let mut counters: Vec<u32> = out.headers.iter().flatten().map(|h| h.counter).collect();
        counters.sort_unstable();
        let (back, forward) = self.epoch_rule;
        let opened = counter_epoch(&mut self.epoch_last, &counters, back, forward);
        let Some(session) = self.session else {
            return;
        };
        if opened.is_some() {
            self.reset_types(&session);
        }
        if !session.mixed() {
            return;
        }
        let far = |a: u32, b: u32| (a.wrapping_sub(b) as i32).unsigned_abs() > back;
        let (conflicts, refused) = (self.table.conflicts(), self.table.refused());
        for h in out.headers.iter().flatten() {
            // Image à cheval sur un redémarrage : l'ancien passage ne renseigne pas la table.
            if opened.is_some_and(|o| far(h.counter, o)) {
                continue;
            }
            if self.table.observe(h.counter, h.kind()) != TypeReading::TooMany {
                // Format déjà validé par la lecture du bandeau ; construit une fois par type.
                let _ = self.session_geos.get(h.format);
            }
        }
        out.type_conflicts = (self.table.conflicts() - conflicts).min(u64::from(u32::MAX)) as u32;
        out.types_refused = (self.table.refused() - refused).min(u64::from(u32::MAX)) as u32;
    }

    /// Géométrie du type `kind` de la session (servie par le cache de la session).
    fn type_geometry(&mut self, kind: Ff1Type) -> Result<Arc<Ff1Geometry>, FormatError> {
        let f = self.geo.as_ref().ok_or(FormatError::ScreenTooSmall)?.format;
        self.session_geos
            .get(kind.format(f.width, f.height, f.module))
    }

    /// Décision de la politique de saut pour l'état `pos` du type `kind` (une décision par
    /// état, gardée pour ses autres images).
    fn skip_state(&mut self, pos: u64, kind: Ff1Type, robust: bool, now: i64) -> bool {
        let Some(p) = &self.skip else {
            return false;
        };
        if let Some(&(_, d)) = self.skip_decided.iter().find(|(q, _)| *q == pos) {
            return d;
        }
        let d = p
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .decide(kind, robust, now);
        if self.skip_decided.len() >= SKIP_DECISIONS_KEPT {
            self.skip_decided.pop_front();
        }
        self.skip_decided.push_back((pos, d));
        d
    }

    /// Traite une image : analyse, démodulation, finalisation (voir la documentation du
    /// module).
    pub fn process(&mut self, input: &FrameInput<'_>) -> Ff1FrameOutput {
        let a = self.analyze_head(input);
        let plan = self.analyze_tail(a, input);
        let done = plan.demodulate(input);
        self.finalize(&done);
        done.out
    }

    /// Finalise une image démodulée (dans l'ordre des images) : identité retenue pour prédire
    /// l'état des images sans bandeau.
    pub fn finalize(&mut self, d: &Ff1Demodulated) {
        if let Some(p) = d.dominant {
            self.prev = Some(p);
        }
    }

    /// Première partie de l'analyse (séquentielle) : marqueurs, amorçage, bandeaux.
    pub fn analyze_head(&mut self, input: &FrameInput<'_>) -> Ff1Analysis {
        let mut out = Ff1FrameOutput {
            index: input.index,
            seq: self.seq,
            ..Default::default()
        };
        self.seq += 1;
        self.dropped_total = self.dropped_total.saturating_add(input.dropped_before);
        let Some(sensor) = Sensor::new(input.luma, input.width, input.height) else {
            out.invalid_image = true;
            return self.analysis(out, None);
        };
        let t = Chrono::start();
        let (best, mode) = self.tracker.locate(&mut self.locator, &sensor);
        out.locate_mode = mode;
        out.markers = best
            .iter()
            .enumerate()
            .filter(|(_, m)| m.is_some())
            .fold(0u8, |a, (i, _)| a | (1 << i));
        if present(&best) < 3 {
            out.times.locate_ms = t.elapsed_ms();
            return self.analysis(out, None);
        }
        let prior = self.session;
        // Réamorçage : session établie mais aucun de ses bandeaux lu depuis REBOOTSTRAP_AFTER
        // images verrouillées (autre M, autre écran : illisibles à l'ancienne géométrie).
        let stale = self.geo.is_some()
            && self.without_banner >= REBOOTSTRAP_AFTER
            && self.without_banner % REBOOTSTRAP_AFTER == 0;
        if self.geo.is_none() || stale {
            out.rebootstrap_attempt = stale;
            match bootstrap(&sensor, &best, self.codes) {
                Ok((h, _)) if prior.is_some_and(|s| s.same_session_key(&h)) => {}
                Ok((h, info)) => {
                    out.bootstrap = Some(info);
                    if self.adopt(h) {
                        out.session_change = Some(h);
                    } else {
                        out.rejected_geometry += 1;
                    }
                }
                Err(rej) => out.rejected_geometry += rej,
            }
        }
        out.times.locate_ms = t.elapsed_ms();
        // Deux lectures au plus : une nouvelle session vue dans cette image est adoptée, puis
        // l'image est relue avec sa géométrie (sans nouveau changement : au plus un par image,
        // l'autre moitié d'une image à cheval sur un redémarrage montre l'ancienne session).
        let first = out.session_change.is_none();
        let had = prior.is_some();
        let locked = match self.read_banners(&sensor, &best, input, &mut out, first, had) {
            Banners::Switched => {
                match self.read_banners(&sensor, &best, input, &mut out, false, had) {
                    Banners::Locked(l) => Some(l),
                    _ => None,
                }
            }
            Banners::Locked(l) => Some(l),
            Banners::NotLocked => None,
        };
        self.note_types(&mut out);
        if out.session_change.is_some() || out.headers.iter().any(Option::is_some) {
            self.without_banner = 0;
        } else {
            self.without_banner = self.without_banner.saturating_add(1);
        }
        self.analysis(out, locked)
    }

    /// Fin de l'analyse de tête : géométrie et session du front après cette image.
    fn analysis(&self, mut out: Ff1FrameOutput, locked: Option<Box<Locked>>) -> Ff1Analysis {
        out.geometry = self.geo.clone();
        out.session = self.session;
        if self.session.is_some_and(|s| s.mixed()) {
            out.type_geometries = self.session_geos.geometries().to_vec();
        }
        Ff1Analysis { out, locked }
    }

    /// Lecture des bandeaux d'une image dont les marqueurs sont trouvés.
    /// `had_session` : une session était établie avant cette image.
    fn read_banners(
        &mut self,
        sensor: &Sensor<'_>,
        best: &[Option<MarkerDetection>; 4],
        input: &FrameInput<'_>,
        out: &mut Ff1FrameOutput,
        allow_switch: bool,
        had_session: bool,
    ) -> Banners {
        let (Some(geo), Some(session)) = (self.geo.clone(), self.session) else {
            return Banners::NotLocked;
        };
        let layout = &geo.layout;
        let Some(fg) = Locator::fit(best, layout) else {
            return Banners::NotLocked;
        };
        out.locked = true;
        out.rms_px = fg.rms_px;
        out.scale = fg.scale;
        out.headers = [None, None];
        out.banner_errors = [None, None];
        let t = Chrono::start();
        let mut hdr: [Option<Ff1Header>; 2] = [None, None];
        for (band, h) in hdr.iter_mut().enumerate() {
            match read_header_bits(sensor, &fg, layout, band)
                .map(|b| Ff1Header::decode_bits_in(&b, self.codes))
            {
                Some(Ok(x)) => *h = Some(x),
                Some(Err(e)) => out.banner_errors[band] = Some(e),
                None => out.banner_errors[band] = Some(BannerError::Unreadable),
            }
        }
        // Nouvelle session : adoptée si sa géométrie concorde avec les marqueurs.
        for h in hdr.iter().flatten() {
            if h.same_session_key(&session) {
                continue;
            }
            if !allow_switch {
                // Autre session dans l'image même où l'on vient d'en changer : ignorée.
                continue;
            }
            let ok = estimate_ratios(best).is_some_and(|r| ratios_agree(&h.format, r));
            if ok && self.adopt(*h) {
                out.session_change = Some(*h);
                out.times.header_ms += t.elapsed_ms();
                return Banners::Switched;
            }
            out.rejected_geometry += 1;
        }
        let mut hpos: [Option<u64>; 2] = [None, None];
        for (band, h) in hdr.iter().enumerate() {
            if let Some(h) = h.filter(|h| h.same_session_key(&session)) {
                out.headers[band] = Some(h);
                hpos[band] = Some(u64::from(h.counter));
                self.rate.observe(input.ts, h.counter);
            }
        }
        out.times.header_ms += t.elapsed_ms();
        Banners::Locked(Box::new(Locked {
            geo,
            session,
            fg,
            hdr,
            hpos,
            had_session,
        }))
    }

    /// Seconde partie de l'analyse (séquentielle) : règles, attribution des rangées, plan des
    /// observations et du recalage. Voir [`Ff1Analysis::needs_previous`].
    pub fn analyze_tail(&mut self, a: Ff1Analysis, input: &FrameInput<'_>) -> Ff1FramePlan {
        let Ff1Analysis { mut out, locked } = a;
        let (Some(l), Some(sensor)) = (locked, Sensor::new(input.luma, input.width, input.height))
        else {
            return Ff1FramePlan { out, demod: None };
        };
        let layout = &l.geo.layout;
        let fg = l.fg;
        let session = l.session;
        let hdr = l.hdr;
        let hpos = l.hpos;
        let t = Chrono::start();
        let total = COUNTER_CYCLE;
        let mid_y = f64::from(layout.height) / 2.0;
        let sps = self.rate.states_per_s();
        let dropped_total = self.dropped_total;
        let prev_ref = self.prev.and_then(|p| {
            previous_reference(
                p.pos,
                p.ts,
                input.ts,
                input
                    .index
                    .saturating_sub(p.index)
                    .saturating_add(dropped_total.saturating_sub(p.dropped_total)),
                sps,
                total,
            )
        });
        let step = (0.5 / fg.scale).floor().max(1.0);
        let mut ys = Vec::new();
        let mut y = f64::from(layout.data.y0) + 0.5;
        while y < f64::from(layout.data.y1) {
            ys.push(y);
            y += step;
        }
        let samples = read_rulers(&sensor, &fg, layout, &ys, &mut self.gains);
        let mut used_prev = false;
        let mut row_state: Vec<Option<(u64, bool, f32)>> = Vec::with_capacity(samples.len());
        let (mut ruler_rows, mut clean_rows) = (0u32, 0u32);
        // Moitié d'image dont le bandeau appartient à une autre session (ancienne session d'une
        // image à cheval, ou bandeau menteur) : ses rangées ne sont pas de la session courante.
        let foreign = [0, 1].map(|band| hdr[band].is_some_and(|h| !h.same_session_key(&session)));
        // Session changée dans cette image alors qu'une autre était établie : une moitié sans
        // bandeau de la nouvelle peut montrer l'ancienne ; ni l'autre bandeau ni la prédiction
        // ne l'identifient (état fantôme sinon).
        let switched = l.had_session && out.session_change.is_some();
        for s in &samples {
            let half = usize::from(s.y >= mid_y);
            if foreign[half] || (switched && hpos[half].is_none()) {
                out.foreign_rows += 1;
                if s.side.iter().any(|x| x.is_some()) {
                    ruler_rows += 1;
                }
                row_state.push(None);
                continue;
            }
            let (a, b) = (hpos[half], hpos[1 - half]);
            let (reference, span) = match a.or(b) {
                Some(r) => (Some(r), MAX_SPAN_FROM_BANNER),
                None => {
                    used_prev |= prev_ref.is_some();
                    (prev_ref, MAX_SPAN_FROM_PREDICTION)
                }
            };
            let mut st = resolve_row(s, reference, total, self.opts.purity);
            // Une image ne couvre que quelques états : une rangée résolue loin de sa référence
            // vient d'une lecture de règle aberrante (géométrie fausse), pas d'un état réel.
            if let (Some((p, _, _)), Some(r)) = (st, reference) {
                let d = (p.wrapping_sub(r) as u32 as i32).unsigned_abs();
                if d > span {
                    st = None;
                }
            }
            if s.side.iter().any(|x| x.is_some()) {
                ruler_rows += 1;
            }
            if matches!(st, Some((_, true, _))) {
                clean_rows += 1;
            }
            row_state.push(st);
        }
        out.identified_by_previous = used_prev && hpos.iter().all(|h| h.is_none());
        out.ruler_rows = ruler_rows;
        out.clean_row_fraction = if row_state.is_empty() {
            0.0
        } else {
            f64::from(clean_rows) / row_state.len() as f64
        };
        let mut counts: BTreeMap<u64, usize> = BTreeMap::new();
        for (p, clean, _) in row_state.iter().flatten() {
            if *clean {
                *counts.entry(*p).or_insert(0) += 1;
            }
        }
        out.times.ruler_ms += t.elapsed_ms();
        let y0 = ys.first().copied().unwrap_or(0.0);
        let lookup = |y: f64| -> Option<(u64, bool, f32)> {
            if row_state.is_empty() {
                return None;
            }
            let k = ((y - y0) / step)
                .round()
                .clamp(0.0, (row_state.len() - 1) as f64) as usize;
            row_state[k]
        };
        out.seen = temporal_order(counts.keys().copied().collect(), total);
        out.observations.clear();
        // Session mêlée (révision FF1-H § 4.2 à § 4.6) : type de chaque état par la table `T`
        // (état sans type ou contesté : écarté), géométrie de SON type, filtre de types et
        // politique de saut, le tout avant démodulation. Session à un type : la géométrie de
        // la session, comme avant le lot A5.
        let mixed = session.mixed();
        let screen = (
            session.format.width,
            session.format.height,
            session.format.module,
        );
        let known = if mixed {
            self.table.known_kinds()
        } else {
            vec![session.kind()]
        };
        let complete = !mixed || self.table.is_complete();
        let robust = (!known.is_empty()).then(|| known[most_robust_of(&known, self.codes)]);
        let seen = out.seen.clone();
        let mut obs = Vec::new();
        for pos in seen {
            let clean_samples = counts.get(&pos).map_or(0, |&n| n as u32);
            let geo = if mixed {
                match self.table.lookup(pos as u32) {
                    TypeEntry::Known(k) => match self.type_geometry(k) {
                        Ok(g) => g,
                        Err(_) => {
                            out.untyped_rows += clean_samples;
                            continue;
                        }
                    },
                    TypeEntry::Empty => {
                        out.untyped_rows += clean_samples;
                        continue;
                    }
                    TypeEntry::Contested => {
                        out.contested_rows += clean_samples;
                        continue;
                    }
                }
            } else {
                Arc::clone(&l.geo)
            };
            let grid = geo.grid;
            let mut row_purity = vec![f32::NAN; grid.rows as usize];
            let mut row_clean = vec![false; grid.rows as usize];
            let mut rows_ok = 0u32;
            for cy in 0..grid.rows as usize {
                let (_, yc) = grid.cell_center(0, cy as u32);
                if let Some((p, clean, pur)) = lookup(yc) {
                    if p == pos {
                        row_purity[cy] = pur;
                        if clean {
                            row_clean[cy] = true;
                            rows_ok += 1;
                        }
                    }
                }
            }
            if rows_ok == 0 {
                continue;
            }
            let kind = Ff1Type::of(&geo.format);
            if self
                .filter
                .admits(kind, &known, complete, screen, self.codes)
                != Some(true)
            {
                out.type_drops.push(TypeDrop {
                    pos,
                    kind,
                    cause: TypeDropCause::Excluded,
                });
                continue;
            }
            if mixed {
                let now = input
                    .ts
                    .unwrap_or_else(|| (pos as f64 * 1e9 / sps.max(1.0)) as i64);
                if self.skip_state(pos, kind, robust == Some(kind), now) {
                    out.type_drops.push(TypeDrop {
                        pos,
                        kind,
                        cause: TypeDropCause::Skipped,
                    });
                    continue;
                }
            }
            obs.push(ObsPlan {
                pos,
                geo,
                row_purity,
                row_clean,
            });
        }
        if obs.is_empty() {
            return Ff1FramePlan { out, demod: None };
        }
        // Observation la plus riche : fraction de rangées de cellules propres (de sa grille).
        let rich = obs
            .iter()
            .map(|o| {
                o.row_clean.iter().filter(|&&c| c).count() as f64
                    / f64::from((o.row_clean.len() as u32).max(1))
            })
            .fold(0.0, f64::max);
        let register = self.plan_register(&out, &l.geo, &fg, rich);
        out.register_anchor = register == RegisterPlan::Anchor;
        Ff1FramePlan {
            demod: Some(DemodPlan {
                tag: session.tag,
                geo: l.geo,
                fg,
                opts: self.opts,
                obs,
                register,
                registry: Arc::clone(&self.registry),
                dropped_total,
            }),
            out,
        }
    }

    /// Plan du recalage amorti d'une image qui a des observations (séquentiel).
    fn plan_register(
        &mut self,
        out: &Ff1FrameOutput,
        geo: &Ff1Geometry,
        fg: &FrameGeometry,
        rich: f64,
    ) -> RegisterPlan {
        let n = u64::from(self.opts.register_every.max(1));
        if n == 1 || !self.opts.align {
            return RegisterPlan::Own;
        }
        let seq = out.seq;
        let d = &geo.layout.data;
        let center = fg
            .map(f64::from(d.x0 + d.x1) / 2.0, f64::from(d.y0 + d.y1) / 2.0)
            .unwrap_or((f64::NAN, f64::NAN));
        // Remise à zéro de la chaîne : la géométrie a pu sauter (repli de la détection,
        // nouvelle session, déplacement de l'écran au-delà de la marge de dérive).
        let moved = self.anchors.back().is_none_or(|&(_, c)| {
            let m = (center.0 - c.0).hypot(center.1 - c.1);
            // NaN (géométrie dégénérée) compte comme un déplacement.
            m.partial_cmp(&self.opts.tracking.drift_margin_px)
                .is_none_or(|o| o == std::cmp::Ordering::Greater)
        });
        let jump = matches!(
            out.locate_mode,
            LocateMode::FullNotLocked | LocateMode::FullLost | LocateMode::FullIncoherent
        ) || out.session_change.is_some()
            || moved;
        if jump {
            self.chain_start = seq;
        }
        // Ancre due toutes les N images ; elle attend une image dont une observation couvre au
        // moins la moitié des rangées ([`ANCHOR_MIN_ROWS`] : un champ appris sur une bande
        // étroite est extrapolé ailleurs), au plus 2N images.
        let due = self
            .anchors
            .back()
            .is_none_or(|&(a, _)| (seq >= a + n && rich >= ANCHOR_MIN_ROWS) || seq >= a + 2 * n);
        if jump || due {
            self.anchors.push_back((seq, center));
            while self.anchors.len() > ANCHORS_KEPT {
                self.anchors.pop_front();
            }
            if let Some(&(oldest, _)) = self.anchors.front() {
                self.registry.prune_before(oldest);
            }
            return RegisterPlan::Anchor;
        }
        let usable = self
            .anchors
            .iter()
            .rev()
            .map(|&(a, _)| a)
            .find(|&a| a + REGISTER_LAG <= seq && a >= self.chain_start);
        match usable {
            Some(a) => RegisterPlan::Reuse(a),
            None => RegisterPlan::Own,
        }
    }
}

/// Issue de la lecture des bandeaux.
enum Banners {
    /// Pas de géométrie FF1 (aucune session) ou homographie impossible.
    NotLocked,
    /// Nouvelle session adoptée : relire l'image avec sa géométrie.
    Switched,
    /// Image verrouillée.
    Locked(Box<Locked>),
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ff1::geometry::{GEOMETRY_PERM_BYTES_BOUND, SESSION_PERM_BYTES_BOUND};
    use crate::ff1::mixed_flags;

    /// Révision FF1-H § 6 (test hostile de la mémoire des caches) : bandeaux qui alternent des
    /// sessions mêlées (formats `(L, H, M, cellule)` concordants avec l'écran) et demandent
    /// toutes les cellules admises à deux codes : la mémoire des permutations tenues par le
    /// front reste sous la borne écrite (session + géométrie étrangère), au pire écran admis.
    #[test]
    fn geometry_caches_stay_under_the_written_bound_under_hostile_alternation() {
        let bound = SESSION_PERM_BYTES_BOUND + GEOMETRY_PERM_BYTES_BOUND;
        let mut fe = Ff1Front::new(FrontOptions::default());
        let flags = mixed_flags(16).unwrap();
        let mut peak = 0usize;
        // 3200 × 2000 (registre) ; 5592 × 7224 au module 8 (pire cas du balayage : 3 px au
        // plafond, 2 px refusé).
        for (width, height, module) in [(3200u16, 2000u16, 20u8), (5592, 7224, 8)] {
            for round in 0..2u32 {
                for (k, tag) in [*b"SESSIONA", *b"SESSIONB"].into_iter().enumerate() {
                    let first = [2u8, 3][(round as usize + k) % 2];
                    let h = Ff1Header {
                        format: Ff1Format {
                            width,
                            height,
                            module,
                            cell_px: first,
                            code: 3,
                        },
                        flags,
                        counter: round,
                        tag,
                    };
                    if !fe.adopt(h) {
                        // 2 px refusé au pire écran (trop de cellules) : l'autre session reste.
                        continue;
                    }
                    for cell_px in [2u8, 3, 4, 6, 8, 12] {
                        for code in [0u8, 3] {
                            let _ = fe.type_geometry(Ff1Type { cell_px, code });
                            let b = fe.geometry_cache_bytes();
                            peak = peak.max(b);
                            assert!(b <= bound, "{width} × {height} : {b} octets");
                            assert!(fe.session_geos.len() <= MAX_TYPES);
                        }
                    }
                }
            }
        }
        // Le pire écran remplit bien les caches au-delà d'une seule géométrie (relevé : 94,5 Mio
        // au pic, sous la borne de 97 Mio).
        assert!(peak > GEOMETRY_PERM_BYTES_BOUND, "{peak}");
    }
}
