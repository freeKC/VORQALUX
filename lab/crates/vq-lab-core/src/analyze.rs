//! Analyse (rejeu) d'un jeu de captures contre une campagne (METRIQUES.md).
//!
//! Chaque image passe par le front-end commun ([`crate::frontend`]) puis, pour chaque état
//! qu'elle contient (l'obturateur déroulant peut en montrer plusieurs), par le démodulateur de
//! la condition (ou celui imposé au rejeu), et les métriques sont accumulées par condition.
//! Aucune information de l'émetteur n'est utilisée hors de la campagne : l'identité des états
//! est lue dans l'image, la vérité terrain est recalculée.

use std::collections::BTreeMap;
use std::sync::Arc;

use rayon::prelude::*;
use serde::Serialize;

use crate::calib::{self, CalibKind, FREQ_WIDTHS};
use crate::campaign::{Campaign, Channels, Condition};
use crate::capture::{CaptureSet, FrameRecord};
use crate::coded::BlockOutcome;
use crate::equalize::{EqMode, Equalizer, PilotObs};
use crate::error::{LabError, LabResult};
use crate::frontend::{
    read_header, read_rulers_with, register, AlignRef, CellSampler, FrameGeometry, Located,
    Locator, ObsMode, OffsetField, RulerSample, Sensor, MAX_FIT_RMS_SCREEN_PX,
};
use crate::header::FrameHeader;
use crate::layout::{CellGrid, LabLayout, LAB_FRAME_VERSION};
use crate::levels::rgb_to_y;
use crate::metrics::{discernible_levels, median, MiHistogram, Running};
use crate::modulation::{CellObs, DataModulation, Decision, ModulationRegistry, SymbolClass};
use crate::prng::gray_inverse;
use crate::render::{CondKind, FrameRenderer};

/// Début de la remarque d'une image dont le recalage est rejeté (`frames.csv`, colonne `note`).
pub const NOTE_FIT_REJECTED: &str = "recalage rejeté";
/// Début de la remarque d'une image recalée en écartant un faux marqueur.
pub const NOTE_MARKER_DROPPED: &str = "faux marqueur";

/// Recalage fin.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum AlignMode {
    /// Homographie des marqueurs seule.
    None,
    /// Aveugle : corrélation sur les pilotes.
    Pilots,
    /// Assisté par la vérité terrain (borne haute du canal, jamais disponible à un vrai récepteur).
    Truth,
}

impl AlignMode {
    /// Analyse d'un nom (`none`, `pilots`, `truth`).
    pub fn parse(s: &str) -> Option<AlignMode> {
        match s {
            "none" => Some(AlignMode::None),
            "pilots" => Some(AlignMode::Pilots),
            "truth" => Some(AlignMode::Truth),
            _ => None,
        }
    }
}

/// Paramètres du rejeu.
#[derive(Clone, Debug)]
pub struct AnalyzeOptions {
    /// Résolution de l'écran émetteur (sinon `campaign.display`).
    pub screen: Option<(u32, u32)>,
    /// Cadence de l'écran (sinon `campaign.display`, sinon lue dans les en-têtes).
    pub refresh_hz: Option<f64>,
    /// Recalage fin.
    pub align: AlignMode,
    /// Égalisation.
    pub eq: EqMode,
    /// Pureté minimale d'une rangée (fraction de pose dans un seul état).
    pub purity: f32,
    /// Fenêtre d'échantillonnage (fraction de cellule).
    pub window: f64,
    /// Démodulateur imposé par condition : (étiquette ou indice, nom de modulation enregistrée).
    pub decoders: Vec<(String, String)>,
    /// Première image analysée.
    pub first_frame: usize,
    /// Nombre maximal d'images.
    pub max_frames: Option<usize>,
    /// Références de recalage par tuile au plus.
    pub max_align_refs: usize,
    /// Lignes de `rows.csv` conservées au plus (échelons temporels).
    pub max_step_rows: usize,
    /// Bilan du journal de l'émetteur (`--txlog`) : corrige la base de temps des prolongations
    /// d'états (banc de mesure, jamais une entrée du protocole).
    pub tx_log: Option<TxLogStats>,
    /// Exclut les images dont la pose ou l'ISO effectifs s'écartent de la consigne de
    /// `meta.json` (`--exclude-off-target`).
    pub exclude_off_target: bool,
}

impl Default for AnalyzeOptions {
    fn default() -> Self {
        AnalyzeOptions {
            screen: None,
            refresh_hz: None,
            align: AlignMode::Pilots,
            eq: EqMode::Local,
            purity: 0.95,
            window: 0.0,
            decoders: Vec::new(),
            first_frame: 0,
            max_frames: None,
            max_align_refs: 256,
            max_step_rows: 200_000,
            tx_log: None,
            exclude_off_target: false,
        }
    }
}

/// Bilan d'une image.
#[derive(Clone, Debug, Default, Serialize)]
pub struct FrameReport {
    /// Rang dans le jeu.
    pub index: u64,
    /// Horodatage capteur (ns).
    pub sensor_timestamp_ns: Option<i64>,
    /// Pose (ns).
    pub exposure_ns: Option<i64>,
    /// Sensibilité effective.
    pub iso: Option<i64>,
    /// Images perdues avant.
    pub dropped_before: Option<u64>,
    /// Écran localisé.
    pub locked: bool,
    /// Marqueurs trouvés.
    pub markers: u8,
    /// Résidu de l'homographie (pixels capteur).
    pub rms_px: f64,
    /// Pixels capteur par pixel écran.
    pub scale: f64,
    /// En-tête haut (condition, état).
    pub header_top: Option<(u16, u32)>,
    /// En-tête bas.
    pub header_bottom: Option<(u16, u32)>,
    /// En-têtes rejetés (autre campagne, autre écran, autre version).
    pub foreign_headers: u8,
    /// Échantillons de règle lus (au moins un côté).
    pub ruler_rows: u32,
    /// Fraction des échantillons de règle propres (pureté ≥ seuil, côtés concordants).
    pub clean_row_fraction: f64,
    /// Identité tirée de la seule règle et de l'image précédente (en-têtes illisibles).
    pub identified_by_previous: bool,
    /// États vus : (condition, état, cellules valides).
    pub groups: Vec<(u16, u32, u64)>,
    /// Remarque.
    pub note: String,
}

#[derive(Clone, Debug, Default)]
struct StateAgg {
    observations: u32,
    best_valid_syms: u64,
    best_valid_bits: u64,
    best_correct_bits: u64,
    clean: bool,
    /// Par classe de symboles, pour la meilleure observation : (symboles valides, bits justes).
    best_class: Vec<(u64, u64)>,
}

/// Accumulateur d'une classe de symboles (étage).
#[derive(Clone, Debug)]
struct ClassAccum {
    class: SymbolClass,
    sym_obs: u64,
    sym_err: u64,
    bit_obs: u64,
    bit_err: u64,
    mi: MiHistogram,
    /// Valeur souple signée par le bit émis (symboles d'un bit) : amplitude reçue et bruit.
    signed: Running,
}

#[derive(Clone, Debug)]
struct DataAccum {
    bits: u32,
    nch: usize,
    levels: usize,
    alphabet: usize,
    sym_obs: u64,
    sym_err: u64,
    bit_obs: u64,
    bit_err: u64,
    confusion: Vec<u64>,
    level_raw: Vec<Running>,
    level_resid: Vec<Running>,
    pilot_raw: Vec<Running>,
    mi: Option<MiHistogram>,
    errmap: Vec<(u64, u64)>,
    /// Blocs vérifiés par (visite, état, bloc) : nombre de vérifications.
    blocks_seen: BTreeMap<(u32, u32, u32), u32>,
    /// Blocs à CRC valide (vérifiés ou faux positifs) par (visite, état, bloc).
    blocks_crc_ok: std::collections::BTreeSet<(u32, u32, u32)>,
    outcomes: [u64; 6],
    rs_corrected: u64,
    classes: Vec<ClassAccum>,
}

const EMX: usize = 16;
const EMY: usize = 10;

#[derive(Clone, Debug, Default)]
struct FlatLevel {
    raw: Running,
    resid: Running,
    frame_means: Running,
    bins: Vec<Running>,
}

#[derive(Clone, Debug, Default)]
struct CalibAccum {
    flat: Vec<FlatLevel>,
    checker_contrast: Running,
    checker_err: Running,
    checker_err_blind: Running,
    freq: Vec<Running>,
    step_mixed_rows: u64,
    step_rows: u64,
    step_abs_dev: Running,
    step_pure_dev: Running,
    step_table: Vec<StepRow>,
}

/// Ligne du tableau des échelons temporels.
#[derive(Clone, Copy, Debug, Serialize)]
pub struct StepRow {
    /// Image.
    pub frame: u64,
    /// Rangée de cellules.
    pub cy: u32,
    /// Ligne capteur (côté gauche).
    pub sensor_row: f32,
    /// État majoritaire lu sur la règle (indice dans la condition).
    pub state: u32,
    /// Pureté lue sur la règle.
    pub purity: f32,
    /// Niveau normalisé prédit par la règle (0 = bas, 1 = haut).
    pub predicted: f32,
    /// Niveau normalisé mesuré sur la zone de données.
    pub measured: f32,
}

/// Visite : suite d'observations consécutives d'une condition (METRIQUES.md §1).
#[derive(Clone, Copy, Debug)]
struct Visit {
    first: u32,
    last: u32,
    /// Horodatages capteur de la première et de la dernière image de la visite.
    first_ts: Option<i64>,
    last_ts: Option<i64>,
}

/// Image en cours de traitement.
#[derive(Clone, Copy, Debug, Default)]
struct FrameInfo {
    ts: Option<i64>,
    exposure: Option<i64>,
    iso: Option<i64>,
}

/// Bilan du journal de l'émetteur `lab-tx` (`vqlab-txlog-1`, lignes `state`) par condition.
///
/// Le journal et la capture n'ont pas d'horloge commune (aucun canal de retour) : la correction
/// est statistique, le taux de prolongation de la condition sur toute l'émission étant appliqué
/// à la durée nominale des états vus dans la capture.
#[derive(Clone, Debug, Default, Serialize)]
pub struct TxLogStats {
    /// Bilan par indice de condition.
    pub per_cond: BTreeMap<u16, TxCondStats>,
    /// Lignes `state` lues.
    pub states: u64,
    /// États exclus car coupés par l'arrêt de l'émission (`--seconds`, Échap) : drapeau
    /// `truncated`, ou dernière ligne `state` du journal avec `presents < hold`. Leur durée n'est
    /// pas une prolongation (ni un raccourcissement) : les compter faussait le rapport de leur
    /// condition (séance 1, `pam8-c4` : 0,985 au lieu de 1,023).
    pub truncated_excluded: u64,
}

/// Bilan d'une condition dans le journal de l'émetteur.
#[derive(Clone, Copy, Debug, Default, Serialize)]
pub struct TxCondStats {
    /// États journalisés.
    pub states: u64,
    /// États affichés plus longtemps que leur tenue (`prolonged`).
    pub prolonged: u64,
    /// Σ tenues demandées (rafraîchissements).
    pub hold_refreshes: u64,
    /// Σ rafraîchissements estimés (`refreshes_est`, gel de l'auto-test exclu).
    pub refreshes_est: u64,
}

impl TxCondStats {
    /// Rapport durée réelle / durée nominale (≥ 1 si des états ont été prolongés).
    pub fn ratio(&self) -> f64 {
        ratio(self.refreshes_est as f64, self.hold_refreshes as f64)
    }
}

/// Lit le journal JSONL de `lab-tx` (EMETTEUR.md) : seules les lignes `state` servent. Les
/// présentations figées par l'auto-test (`frozen_presents`) sont retirées de l'estimation, et
/// l'état coupé par l'arrêt de l'émission est exclu ([`TxLogStats::truncated_excluded`]) : drapeau
/// `truncated` des journaux récents, ou, pour les journaux antérieurs, dernière ligne `state` dont
/// `presents < hold` (seul l'arrêt peut couper un état avant sa tenue : l'émetteur ne passe à
/// l'état suivant qu'après `hold` présentations).
pub fn read_txlog(path: &std::path::Path) -> LabResult<TxLogStats> {
    use std::io::BufRead;
    let f = std::fs::File::open(path)?;
    let mut out = TxLogStats::default();
    let mut lines: Vec<(usize, serde_json::Value)> = Vec::new();
    for (n, line) in std::io::BufReader::new(f).lines().enumerate() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }
        let v: serde_json::Value = serde_json::from_str(&line)
            .map_err(|e| LabError::Capture(format!("journal ligne {} : {e}", n + 1)))?;
        if v.get("type").and_then(|t| t.as_str()) == Some("state") {
            lines.push((n, v));
        }
    }
    let last = lines.len().checked_sub(1);
    for (i, (n, v)) in lines.iter().enumerate() {
        let g = |k: &str| v.get(k).and_then(|x| x.as_u64());
        let (Some(cond), Some(hold), Some(est)) = (g("cond"), g("hold"), g("refreshes_est")) else {
            return Err(LabError::Capture(format!(
                "journal ligne {} : état sans cond/hold/refreshes_est",
                n + 1
            )));
        };
        let flagged = v.get("truncated").and_then(|x| x.as_bool()) == Some(true);
        let cut_last = Some(i) == last && g("presents").is_some_and(|p| p < hold);
        if flagged || cut_last {
            out.truncated_excluded += 1;
            continue;
        }
        let frozen = g("frozen_presents").unwrap_or(0);
        let e = out.per_cond.entry(cond as u16).or_default();
        e.states += 1;
        e.prolonged += u64::from(v.get("prolonged").and_then(|x| x.as_bool()) == Some(true));
        e.hold_refreshes += hold;
        e.refreshes_est += est.saturating_sub(frozen).max(hold.min(est));
        out.states += 1;
    }
    Ok(out)
}

#[derive(Clone, Debug)]
struct CondAccum {
    frames: u64,
    groups: u64,
    rows_seen: u64,
    rows_clean: u64,
    visits: Vec<Visit>,
    /// Par occurrence d'affichage (visite, état).
    states: BTreeMap<(u32, u32), StateAgg>,
    /// Pose et ISO effectifs des images où la condition apparaît.
    exposures: Vec<i64>,
    isos: Vec<i64>,
    data: Option<DataAccum>,
    calib: Option<CalibAccum>,
    align_scores: Vec<f64>,
    align_shifts: Vec<f64>,
    ramp: Vec<Running>,
    notes: BTreeMap<String, u64>,
    last_frame: Option<u64>,
}

/// Débits d'une condition (METRIQUES.md §2 ; mêmes noms partout).
#[derive(Clone, Debug, Default, Serialize)]
pub struct Throughput {
    /// Bits de données affichés par seconde.
    pub brut_affiche_bit_s: f64,
    /// Bits correctement décidés par seconde (meilleure capture de chaque état).
    pub brut_recu_correct_bit_s: f64,
    /// Information mutuelle estimée × symboles observés, par seconde.
    pub information_bit_s: f64,
    /// Octets utiles sortant du code (blocs RS + CRC valides), chaque (visite, état, bloc)
    /// compté une fois, par seconde.
    pub corrige_octet_s: Option<f64>,
    /// Comme `corrige_octet_s`, toutes captures comptées (doublons compris) : mesure du
    /// suréchantillonnage de la caméra, pas du canal.
    pub corrige_avec_doublons_octet_s: Option<f64>,
    /// États (non codé) ou blocs (codé) décodés pour la première fois dans leur visite.
    pub nouveaux: u64,
    /// États ou blocs déjà vus.
    pub doublons: u64,
    /// Nouveaux par seconde.
    pub nouveaux_par_s: f64,
    /// Doublons par seconde.
    pub doublons_par_s: f64,
    /// Octets uniques (par visite) reconstruits ET vérifiés contre la vérité terrain, par
    /// seconde.
    pub utile_final_octet_s: Option<f64>,
}

/// Courbe de transfert et bruit par niveau.
#[derive(Clone, Debug, Serialize)]
pub struct LevelStat {
    /// Canal observé.
    pub ch: usize,
    /// Niveau.
    pub level: usize,
    /// Code sRGB émis.
    pub code: u8,
    /// Moyenne observée sur les données (codes caméra).
    pub data_mean: f64,
    /// Écart-type observé sur les données (spatial + temporel).
    pub data_std: f64,
    /// Écart-type du résidu après égalisation locale.
    pub resid_std: f64,
    /// Moyenne sur les pilotes.
    pub pilot_mean: f64,
    /// Écart-type sur les pilotes.
    pub pilot_std: f64,
    /// Cellules.
    pub n: u64,
}

/// Bilan d'une classe de symboles (étage d'une modulation hiérarchique, MODULATIONS.md §4).
#[derive(Clone, Debug, Serialize)]
pub struct StageReport {
    /// Nom de la classe (`B`, `E1`…).
    pub name: String,
    /// Symboles de la classe par état.
    pub symbols_per_state: u64,
    /// Côté des blocs comparés (cellules).
    pub feature_cells: u32,
    /// Côté des blocs comparés (pixels écran).
    pub feature_px: u32,
    /// Amplitude nominale émise (unité de la valeur souple ; luminance linéaire pour Haar).
    pub nominal_amplitude: Option<f64>,
    /// Symboles observés.
    pub symbols_observed: u64,
    /// Symboles faux.
    pub symbol_errors: u64,
    /// Taux d'erreur symbole.
    pub ser: f64,
    /// Bits observés.
    pub bits_observed: u64,
    /// Bits faux.
    pub bit_errors: u64,
    /// Taux d'erreur binaire.
    pub ber: f64,
    /// Information mutuelle plug-in (bits/symbole).
    pub mi_plugin_bits: f64,
    /// Information mutuelle Miller-Madow (bits/symbole).
    pub mi_bits: f64,
    /// Moyenne de la valeur souple signée par le bit émis : amplitude reçue.
    pub amplitude: f64,
    /// Écart-type de la valeur souple signée : bruit (et interférences).
    pub noise_std: f64,
    /// `20 log10(amplitude / noise_std)` (dB).
    pub snr_db: f64,
    /// `amplitude / nominal_amplitude` : transfert de contraste à l'échelle de la classe.
    pub gain: f64,
    /// Bits de la classe affichés par seconde.
    pub brut_affiche_bit_s: f64,
    /// Bits de la classe correctement décidés par seconde (meilleure observation de chaque état).
    pub brut_recu_correct_bit_s: f64,
    /// Information mutuelle de la classe × symboles observés (meilleure observation), par seconde.
    pub information_bit_s: f64,
}

/// Bilan du mode codé.
#[derive(Clone, Debug, Default, Serialize)]
pub struct CodedReport {
    /// RS(n, k).
    pub rs_n: usize,
    /// RS(n, k).
    pub rs_k: usize,
    /// Blocs par état.
    pub blocks_per_state: usize,
    /// Octets utiles par bloc.
    pub payload_per_block: usize,
    /// Blocs non observés.
    pub unobserved: u64,
    /// Trop d'effacements.
    pub too_many_erasures: u64,
    /// Échecs RS.
    pub rs_failed: u64,
    /// CRC faux après RS.
    pub crc_failed: u64,
    /// Blocs vérifiés (doublons compris).
    pub verified: u64,
    /// Faux positifs (CRC valide, charge fausse).
    pub false_positive: u64,
    /// Octets corrigés par RS.
    pub rs_corrected_bytes: u64,
    /// Blocs uniques vérifiés : (visite, état, bloc) distincts.
    pub unique_verified: u64,
    /// Blocs (état, bloc) distincts vérifiés sur toute la capture, tours confondus.
    pub unique_verified_capture: u64,
    /// Blocs affichés pendant la capture (`états affichés × blocs par état`).
    pub blocks_displayed: u64,
    /// Intervalle de Wilson à 95 % de la fraction `unique_verified / blocks_displayed`, blocs
    /// supposés indépendants (règle 6 de MODULATIONS.md §6 ; trop étroit quand les blocs d'un
    /// même état réussissent ou échouent ensemble).
    pub verified_fraction_ci95: (f64, f64),
    /// Grappes de l'intervalle par grappes : états distincts affichés (tours confondus).
    pub state_clusters: u64,
    /// Effectif efficace de l'intervalle par grappes (entre `state_clusters` et
    /// `blocks_displayed`, [`cluster_wilson95`]).
    pub n_eff: f64,
    /// Intervalle à 95 % de la même fraction, par grappes d'états et effectif de Kish
    /// (MODULATIONS.md §6.1, amendement 1). NON CONSERVATEUR : retombe sur l'intervalle par
    /// blocs quand aucune hétérogénéité n'est observée ; publié pour information depuis
    /// l'amendement 3.
    pub verified_fraction_cluster_ci95: (f64, f64),
    /// Effectif de l'intervalle conservateur par états : `(Σn)² / Σn²` (= nombre d'états à
    /// blocs égaux par état, [`states_wilson95`]).
    pub m_eff: f64,
    /// Intervalle CONSERVATEUR à 95 % de la même fraction, Wilson sur `m_eff` états
    /// ([`states_wilson95`]) : critère de signification des verdicts multirésolution
    /// (MODULATIONS.md §6.1, amendement 3).
    pub verified_fraction_states_ci95: (f64, f64),
    /// Grappes : `(état, blocs uniques vérifiés, blocs affichés)` par état distinct (visites
    /// confondues), pour cumuler exactement plusieurs jeux (répétitions d'une étape).
    pub state_blocks: Vec<(u32, u64, u64)>,
}

/// Bilan d'une condition.
#[derive(Clone, Debug, Serialize)]
pub struct CondReport {
    /// Indice.
    pub index: u16,
    /// Étiquette.
    pub label: String,
    /// Modulation de la campagne.
    pub modulation: String,
    /// Démodulateur utilisé au rejeu.
    pub decoder: String,
    /// Côté de cellule (pixels écran).
    pub cell_px: u32,
    /// Niveaux.
    pub levels: usize,
    /// Canaux.
    pub channels: Channels,
    /// Tenue (rafraîchissements).
    pub hold: u32,
    /// États par seconde (nominal).
    pub states_per_s: f64,
    /// Cellules de la grille.
    pub grid_cells: u64,
    /// Pilotes.
    pub pilots: u64,
    /// Bits de données par état.
    pub bits_per_state: u64,
    /// Images où la condition apparaît.
    pub frames: u64,
    /// Observations (état, image).
    pub observations: u64,
    /// États de l'ordonnancement.
    pub states_in_schedule: u32,
    /// États affichés pendant la capture (somme des visites).
    pub states_displayed: u64,
    /// Visites (tours de campagne couverts, entiers ou partiels).
    pub tours: u64,
    /// Occurrences d'affichage (visite, état) observées au moins une fois.
    pub states_seen: u64,
    /// États distincts observés, tours confondus.
    pub states_unique_seen: u64,
    /// Occurrences (visite, état) captées proprement (≥ 99 % des symboles valides dans une image).
    pub states_clean: u64,
    /// `states_clean / states_displayed`.
    pub fraction_states_clean: f64,
    /// Durée d'affichage couverte (s) : base de temps des débits (nominale, ou corrigée par le
    /// journal de l'émetteur si `--txlog`).
    pub duration_s: f64,
    /// Durée nominale `N_aff / e` (s).
    pub duration_nominal_s: f64,
    /// Durée observée par les horodatages capteur : Σ_visites (dernière − première image +
    /// période image) ; `None` sans horodatages.
    pub duration_obs_s: Option<f64>,
    /// Écart `duration_obs_s` / `duration_nominal_s` au-delà de la tolérance (± 1,5 période
    /// image par visite + 5 %) : prolongations d'états, pertes d'images ou visites mal comptées.
    pub duration_suspect: bool,
    /// Journal de l'émetteur : rapport durée réelle / nominale de la condition.
    pub tx_refresh_ratio: Option<f64>,
    /// Journal de l'émetteur : (états prolongés, états journalisés) de la condition.
    pub tx_prolonged: Option<(u64, u64)>,
    /// Pose effective (ns) des images de la condition : (min, médiane, max).
    pub exposure_ns: Option<(i64, i64, i64)>,
    /// ISO effectif des images de la condition : (min, max).
    pub iso: Option<(i64, i64)>,
    /// Fraction des rangées de cellules propres parmi celles vues.
    pub clean_row_fraction: f64,
    /// Symboles observés.
    pub symbols_observed: u64,
    /// Symboles faux.
    pub symbol_errors: u64,
    /// Taux d'erreur symbole.
    pub ser: f64,
    /// Bits observés.
    pub bits_observed: u64,
    /// Bits faux.
    pub bit_errors: u64,
    /// Taux d'erreur binaire.
    pub ber: f64,
    /// Information mutuelle plug-in (bits/symbole).
    pub mi_plugin_bits: f64,
    /// Information mutuelle corrigée Miller-Madow (bits/symbole).
    pub mi_bits: f64,
    /// Niveaux discernables (données, canal 0).
    pub discernible_levels: f64,
    /// Débits.
    pub throughput: Throughput,
    /// Mode codé.
    pub coded: Option<CodedReport>,
    /// Métriques par étage (modulations hiérarchiques ; vide sinon). Quand elles existent,
    /// `mi_bits`, `mi_plugin_bits` et `information_bit_s` de la condition sont la moyenne
    /// pondérée et la somme des étages (MODULATIONS.md §4).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub stages: Vec<StageReport>,
    /// Courbe de transfert par niveau.
    pub transfer: Vec<LevelStat>,
    /// Matrice de confusion `[émis][décidé]` (niveaux, tous canaux).
    pub confusion: Vec<Vec<u64>>,
    /// Carte spatiale du taux d'erreur symbole (16 × 10 cases, ligne-major ; NaN = vide).
    pub error_map: Vec<f64>,
    /// Rampe : (code R, V, B, moyenne Y, écart-type Y).
    pub ramp: Vec<(u8, u8, u8, f64, f64)>,
    /// Recalage : score de corrélation médian.
    pub align_score: f64,
    /// Recalage : décalage médian (pixels écran).
    pub align_shift_px: f64,
    /// Résultats d'étalonnage.
    pub calibration: Option<serde_json::Value>,
    /// Remarques (comptées).
    pub notes: BTreeMap<String, u64>,
}

/// Rapport complet.
#[derive(Clone, Debug, Serialize)]
pub struct AnalysisReport {
    /// Version de l'outil.
    pub tool: String,
    /// Nom de la campagne.
    pub campaign: String,
    /// Écran.
    pub screen: (u32, u32),
    /// Cadence utilisée.
    pub refresh_hz: f64,
    /// Recalage.
    pub align: AlignMode,
    /// Égalisation.
    pub eq: String,
    /// Pureté minimale.
    pub purity: f32,
    /// Fenêtre d'échantillonnage.
    pub window: f64,
    /// Étiquette de campagne (`Campaign::tag`, hexadécimal) vérifiée dans chaque en-tête.
    pub campaign_tag: String,
    /// Journal de l'émetteur utilisé pour la base de temps.
    pub tx_log_used: bool,
    /// Anomalies du jeu de captures et de l'analyse (à lire avant tout chiffre).
    pub warnings: Vec<String>,
    /// Images analysées.
    pub frames_analyzed: u64,
    /// Images verrouillées.
    pub frames_locked: u64,
    /// Images identifiées (au moins un état).
    pub frames_identified: u64,
    /// Durée couverte par les horodatages (s).
    pub capture_span_s: Option<f64>,
    /// Images perdues déclarées.
    pub dropped_frames: u64,
    /// Conditions.
    pub conditions: Vec<CondReport>,
    /// Images.
    pub frames: Vec<FrameReport>,
    /// Tableau des échelons temporels.
    pub step_rows: Vec<StepRow>,
}

/// (condition, état).
type StateKey = (u16, u32);

/// Décisions d'une observation de données (un état vu dans une image) et symboles émis,
/// exportées vers un observateur : évaluation hors ligne des codes (`crate::softcode`).
pub struct SoftObservation<'a> {
    /// Condition.
    pub cond: u16,
    /// Visite de la condition (METRIQUES.md §1).
    pub visit: u32,
    /// État.
    pub state: u32,
    /// Image.
    pub frame: u64,
    /// Bits par symbole.
    pub bits: u32,
    /// Condition codée (symboles = mots RS) plutôt que flux pseudo-aléatoire.
    pub coded: bool,
    /// Décisions du démodulateur, dans l'ordre des symboles.
    pub decisions: &'a [Decision],
    /// Symboles émis (vérité terrain recalculée).
    pub truth: &'a [u16],
    /// Classes de symboles du démodulateur (vide : une seule classe).
    pub classes: &'a [SymbolClass],
    /// Plage de la valeur souple du démodulateur.
    pub soft_range: (f32, f32),
}

/// Observateur des décisions de chaque observation de données ([`Analyzer::set_soft_sink`]).
pub type SoftSink = Box<dyn FnMut(&SoftObservation<'_>) + Send>;

/// Moteur de rejeu.
pub struct Analyzer {
    campaign: Campaign,
    registry: ModulationRegistry,
    opts: AnalyzeOptions,
    layout: LabLayout,
    renderer: Option<Arc<FrameRenderer>>,
    locator: Locator,
    conds: Vec<CondAccum>,
    frames: Vec<FrameReport>,
    truth_cache: Vec<(StateKey, Arc<Vec<u16>>)>,
    plane_cache: Vec<(StateKey, Arc<Vec<[u8; 3]>>)>,
    symcell: Vec<Option<Arc<Vec<u32>>>>,
    decoders: Vec<Option<Arc<dyn DataModulation>>>,
    /// Dernière identité sûre : (rang, position dominante, horodatage capteur).
    prev: Option<(u64, u64, Option<i64>)>,
    /// Images perdues déclarées depuis `prev`.
    dropped_since_prev: u64,
    current_visit: Option<u16>,
    cur: FrameInfo,
    ruler_gains: crate::frontend::RulerGains,
    warnings: Vec<String>,
    step_rows_total: usize,
    soft_sink: Option<SoftSink>,
}

fn new_cond_accum() -> CondAccum {
    CondAccum {
        frames: 0,
        groups: 0,
        rows_seen: 0,
        rows_clean: 0,
        visits: Vec::new(),
        states: BTreeMap::new(),
        exposures: Vec::new(),
        isos: Vec::new(),
        data: None,
        calib: None,
        align_scores: Vec::new(),
        align_shifts: Vec::new(),
        ramp: Vec::new(),
        notes: BTreeMap::new(),
        last_frame: None,
    }
}

fn note(acc: &mut CondAccum, s: &str) {
    *acc.notes.entry(s.to_string()).or_insert(0) += 1;
}

impl Analyzer {
    /// Prépare le rejeu de `campaign`.
    pub fn new(
        campaign: &Campaign,
        registry: &ModulationRegistry,
        opts: AnalyzeOptions,
    ) -> LabResult<Analyzer> {
        campaign.validate()?;
        registry.check_campaign(campaign)?;
        let (w, h) = opts
            .screen
            .or(campaign.display.as_ref().map(|d| (d.width, d.height)))
            .ok_or_else(|| {
                LabError::Campaign(
                    "résolution de l'écran inconnue : --screen LxH ou champ display de la campagne"
                        .into(),
                )
            })?;
        let layout = LabLayout::new(w, h)?;
        let mut decoders: Vec<Option<Arc<dyn DataModulation>>> =
            vec![None; campaign.conditions.len()];
        for (key, name) in &opts.decoders {
            let m = registry
                .get(name)
                .ok_or_else(|| LabError::Modulation(format!("démodulateur « {name} » inconnu")))?;
            let mut hit = false;
            for (i, c) in campaign.conditions.iter().enumerate() {
                let named = c.label == *key || key.parse::<usize>().ok() == Some(i) || key == "*";
                if named && calib::CalibKind::parse(&c.modulation).is_none() {
                    decoders[i] = Some(m.clone());
                    hit = true;
                }
            }
            if !hit {
                return Err(LabError::Campaign(format!(
                    "aucune condition de données « {key} »"
                )));
            }
        }
        let n = campaign.conditions.len();
        let mut a = Analyzer {
            campaign: campaign.clone(),
            registry: registry.clone(),
            layout,
            renderer: None,
            locator: Locator::default(),
            conds: (0..n).map(|_| new_cond_accum()).collect(),
            frames: Vec::new(),
            truth_cache: Vec::new(),
            plane_cache: Vec::new(),
            symcell: vec![None; n],
            decoders,
            prev: None,
            dropped_since_prev: 0,
            current_visit: None,
            cur: FrameInfo::default(),
            ruler_gains: Default::default(),
            warnings: Vec::new(),
            step_rows_total: 0,
            soft_sink: None,
            opts,
        };
        if let Some(r) = a
            .opts
            .refresh_hz
            .or(campaign.display.as_ref().map(|d| d.refresh_hz))
        {
            a.build_renderer(r)?;
        }
        Ok(a)
    }

    fn build_renderer(&mut self, refresh: f64) -> LabResult<()> {
        let r = FrameRenderer::new(
            &self.campaign,
            &self.registry,
            self.layout.width,
            self.layout.height,
            refresh,
        )?;
        for (i, p) in r.plans.iter().enumerate() {
            let acc = &mut self.conds[i];
            acc.ramp = vec![Running::default(); p.ramp.len()];
            match &p.kind {
                CondKind::Data { layout, .. } => {
                    let c = &self.campaign.conditions[i];
                    let nch = c.channels.symbols_per_cell();
                    let alphabet = 1usize << layout.bits.min(16);
                    let levels = p.levels.len();
                    let dec = self.decoders[i]
                        .clone()
                        .or_else(|| self.registry.get(&c.modulation));
                    let ctx = r.mod_context(i as u16);
                    let nbins = (16 * alphabet).clamp(64, 256);
                    let mi = (layout.bits <= 8).then(|| {
                        let (lo, hi) = dec
                            .as_ref()
                            .map(|m| m.soft_range(&ctx))
                            .unwrap_or((0.0, 1.0));
                        MiHistogram::new(alphabet, nbins, lo, hi)
                    });
                    let classes: Vec<ClassAccum> = if layout.bits <= 8 {
                        dec.as_ref()
                            .map(|m| m.symbol_classes(&ctx))
                            .unwrap_or_default()
                    } else {
                        Vec::new()
                    }
                    .into_iter()
                    .map(|class| ClassAccum {
                        mi: MiHistogram::new(
                            alphabet,
                            nbins,
                            class.soft_range.0,
                            class.soft_range.1,
                        ),
                        class,
                        sym_obs: 0,
                        sym_err: 0,
                        bit_obs: 0,
                        bit_err: 0,
                        signed: Running::default(),
                    })
                    .collect();
                    acc.data = Some(DataAccum {
                        bits: layout.bits,
                        nch,
                        levels,
                        alphabet,
                        sym_obs: 0,
                        sym_err: 0,
                        bit_obs: 0,
                        bit_err: 0,
                        confusion: if levels <= 32 {
                            vec![0; levels * levels]
                        } else {
                            Vec::new()
                        },
                        level_raw: vec![Running::default(); levels * nch],
                        level_resid: vec![Running::default(); levels * nch],
                        pilot_raw: vec![Running::default(); levels * nch],
                        mi,
                        errmap: vec![(0, 0); EMX * EMY],
                        blocks_seen: BTreeMap::new(),
                        blocks_crc_ok: Default::default(),
                        outcomes: [0; 6],
                        rs_corrected: 0,
                        classes,
                    });
                }
                CondKind::Calib(kind) => {
                    let mut c = CalibAccum::default();
                    if *kind == CalibKind::Flat {
                        c.flat = vec![
                            FlatLevel {
                                bins: vec![Running::default(); EMX * EMY],
                                ..Default::default()
                            };
                            p.levels.len()
                        ];
                    }
                    if *kind == CalibKind::SpatialFreq {
                        c.freq = vec![Running::default(); 2 * FREQ_WIDTHS.len()];
                    }
                    acc.calib = Some(c);
                }
            }
        }
        self.renderer = Some(Arc::new(r));
        Ok(())
    }

    fn truth(&mut self, r: &FrameRenderer, cond: u16, state: u32) -> Arc<Vec<u16>> {
        if let Some((_, v)) = self.truth_cache.iter().find(|(k, _)| *k == (cond, state)) {
            return v.clone();
        }
        let v = Arc::new(r.symbols(cond, state));
        self.truth_cache.push(((cond, state), v.clone()));
        if self.truth_cache.len() > 6 {
            self.truth_cache.remove(0);
        }
        v
    }

    fn plane(&mut self, r: &FrameRenderer, cond: u16, state: u32) -> Arc<Vec<[u8; 3]>> {
        if let Some((_, v)) = self.plane_cache.iter().find(|(k, _)| *k == (cond, state)) {
            return v.clone();
        }
        let v = Arc::new(r.cell_plane(cond, state).rgb);
        self.plane_cache.push(((cond, state), v.clone()));
        if self.plane_cache.len() > 4 {
            self.plane_cache.remove(0);
        }
        v
    }

    fn decoder(&self, cond: u16) -> Option<Arc<dyn DataModulation>> {
        self.decoders[usize::from(cond)].clone().or_else(|| {
            self.registry
                .get(&self.campaign.conditions[usize::from(cond)].modulation)
        })
    }

    fn check_header(&self, h: &FrameHeader) -> bool {
        h.version == LAB_FRAME_VERSION
            && h.campaign_tag == self.campaign.tag()
            && u32::from(h.screen_w) == self.layout.width
            && u32::from(h.screen_h) == self.layout.height
            && usize::from(h.cond) < self.campaign.conditions.len()
    }

    /// Installe un observateur des décisions de chaque observation de données.
    pub fn set_soft_sink(&mut self, sink: SoftSink) {
        self.soft_sink = Some(sink);
    }

    /// Ajoute une anomalie au rapport (jeu de captures, consigne…).
    pub fn warn(&mut self, w: impl Into<String>) {
        self.warnings.push(w.into());
    }

    /// Enregistre une image écartée sans l'analyser (hors consigne de pose ou d'ISO).
    pub fn skip(&mut self, rec: &FrameRecord, note: &str) {
        self.dropped_since_prev += rec.dropped_before.unwrap_or(0);
        self.frames.push(FrameReport {
            index: rec.index,
            sensor_timestamp_ns: rec.sensor_timestamp_ns,
            exposure_ns: rec.exposure_ns,
            iso: rec.iso,
            dropped_before: rec.dropped_before,
            note: note.into(),
            ..Default::default()
        });
    }

    /// Analyse une image.
    pub fn process(
        &mut self,
        rec: &FrameRecord,
        luma: &[u8],
        width: usize,
        height: usize,
        chroma: Option<&[u8]>,
    ) -> LabResult<()> {
        let mut fr = FrameReport {
            index: rec.index,
            sensor_timestamp_ns: rec.sensor_timestamp_ns,
            exposure_ns: rec.exposure_ns,
            iso: rec.iso,
            dropped_before: rec.dropped_before,
            ..Default::default()
        };
        self.cur = FrameInfo {
            ts: rec.sensor_timestamp_ns,
            exposure: rec.exposure_ns,
            iso: rec.iso,
        };
        self.dropped_since_prev += rec.dropped_before.unwrap_or(0);
        let Some(sensor) = Sensor::new(luma, width, height, chroma) else {
            fr.note = "image invalide".into();
            self.frames.push(fr);
            return Ok(());
        };
        let layout = self.layout.clone();
        let geo = match self.locator.locate_checked(&sensor, &layout) {
            Located::Ok { geo, dropped } => {
                if let Some((id, rms)) = dropped {
                    fr.note = format!(
                        "{NOTE_MARKER_DROPPED} {id} écarté (résidu sur 4 marqueurs {rms:.1} px écran)"
                    );
                }
                geo
            }
            Located::NotFound => {
                fr.note = "écran non localisé".into();
                self.frames.push(fr);
                return Ok(());
            }
            Located::Rejected { geo } => {
                // Faux recalage (marqueur détecté hors de sa place) : l'image ne doit ni
                // verrouiller ni être identifiée, sinon ses rangées lues au hasard ajoutent des
                // états, des visites et des tours fictifs (relecture « 4080 × 3060 à 95 % »).
                fr.markers = geo.markers;
                fr.rms_px = geo.rms_px;
                fr.scale = geo.scale;
                fr.note = format!(
                    "{NOTE_FIT_REJECTED} (résidu {:.1} px écran > {MAX_FIT_RMS_SCREEN_PX})",
                    geo.rms_screen_px()
                );
                self.frames.push(fr);
                return Ok(());
            }
        };
        fr.locked = true;
        fr.markers = geo.markers;
        fr.rms_px = geo.rms_px;
        fr.scale = geo.scale;
        let mut headers: [Option<FrameHeader>; 2] = [None, None];
        for (band, slot) in headers.iter_mut().enumerate() {
            if let Some(d) = read_header(&sensor, &geo, &layout, band).decoded {
                if self.check_header(&d.header) {
                    *slot = Some(d.header);
                } else {
                    fr.foreign_headers += 1;
                }
            }
        }
        fr.header_top = headers[0].map(|h| (h.cond, h.state));
        fr.header_bottom = headers[1].map(|h| (h.cond, h.state));
        if self.renderer.is_none() {
            if let Some(hz) = headers.iter().flatten().find_map(|h| h.refresh_hz()) {
                self.build_renderer(hz)?;
            }
        }
        let Some(r) = self.renderer.clone() else {
            fr.note = "cadence inconnue (aucun en-tête lisible)".into();
            self.frames.push(fr);
            return Ok(());
        };
        let sched = &r.schedule;
        let hpos: [Option<u64>; 2] =
            headers.map(|h| h.and_then(|h| sched.position(h.cond, h.state)));
        let mid_y = f64::from(layout.height) / 2.0;
        let prev_ref = self.prev.and_then(|(i, p, ts)| {
            let (c, _) = sched.locate(p);
            let n = self.campaign.conditions.len();
            let sps = self.campaign.conditions[usize::from(c)]
                .states_per_s(r.refresh_hz)
                .max(self.campaign.conditions[(usize::from(c) + 1) % n].states_per_s(r.refresh_hz));
            previous_reference(
                p,
                ts,
                rec.sensor_timestamp_ns,
                rec.index.saturating_sub(i) + self.dropped_since_prev,
                sps,
                sched.total,
            )
        });
        let reference = |y: f64| -> Option<u64> {
            let (a, b) = if y < mid_y {
                (hpos[0], hpos[1])
            } else {
                (hpos[1], hpos[0])
            };
            a.or(b)
        };
        // Règles : un échantillon environ toutes les demi-lignes capteur.
        let step = (0.5 / geo.scale).floor().max(1.0);
        let mut ys = Vec::new();
        let mut y = f64::from(layout.data.y0) + 0.5;
        while y < f64::from(layout.data.y1) {
            ys.push(y);
            y += step;
        }
        let samples = read_rulers_with(&sensor, &geo, &layout, &ys, &mut self.ruler_gains);
        let mut used_prev = false;
        let mut row_state: Vec<Option<(u64, bool)>> = Vec::with_capacity(samples.len());
        let mut ruler_rows = 0u32;
        let mut clean_rows = 0u32;
        for s in &samples {
            let reference = reference(s.y).or_else(|| {
                used_prev |= prev_ref.is_some();
                prev_ref
            });
            let st = resolve_row(s, reference, sched, self.opts.purity);
            if s.side.iter().any(|x| x.is_some()) {
                ruler_rows += 1;
            }
            if matches!(st, Some((_, true))) {
                clean_rows += 1;
            }
            row_state.push(st);
        }
        if ruler_rows == 0 {
            // Règles invisibles : repli sur des en-têtes concordants (pureté inconnue).
            if let (Some(a), Some(b)) = (hpos[0], hpos[1]) {
                if a == b {
                    row_state.iter_mut().for_each(|x| *x = Some((a, true)));
                    fr.note = "règles illisibles : état des en-têtes".into();
                    clean_rows = row_state.len() as u32;
                }
            }
        }
        fr.identified_by_previous = used_prev && hpos.iter().all(|h| h.is_none());
        fr.ruler_rows = ruler_rows;
        fr.clean_row_fraction = if row_state.is_empty() {
            0.0
        } else {
            f64::from(clean_rows) / row_state.len() as f64
        };
        // Groupes : positions ayant des rangées propres. Les échelons temporels sont aussi
        // traités sur leurs seules rangées mélangées : le mélange est l'objet de leur mesure.
        let is_step = |p: u64| {
            let (c, _) = sched.locate(p);
            matches!(
                r.plans[usize::from(c)].kind,
                CondKind::Calib(CalibKind::TemporalStep)
            )
        };
        let mut counts: BTreeMap<u64, usize> = BTreeMap::new();
        for (p, clean) in row_state.iter().flatten() {
            if *clean || is_step(*p) {
                *counts.entry(*p).or_insert(0) += 1;
            }
        }
        let y0 = ys.first().copied().unwrap_or(0.0);
        let lookup = |y: f64| -> Option<(u64, bool)> {
            if row_state.is_empty() {
                return None;
            }
            let k = ((y - y0) / step)
                .round()
                .clamp(0.0, (row_state.len() - 1) as f64) as usize;
            row_state[k]
        };
        let mut dominant: Option<(u64, u64)> = None;
        // Ordre TEMPOREL des états de l'image (positions croissantes sur le cycle de campagne,
        // bouclage compris) : une image à cheval sur deux conditions doit clore la visite de la
        // précédente avant d'ouvrir celle de la suivante (comptage des visites, METRIQUES §1).
        let ordered = temporal_order(counts.keys().copied().collect(), sched.total);
        for pos in ordered {
            let (cond, state) = sched.locate(pos);
            let valid = self.process_group(&r, &sensor, &geo, &samples, &lookup, pos, rec.index)?;
            fr.groups.push((cond, state, valid));
            if valid > 0 && dominant.is_none_or(|(_, v)| valid > v) {
                dominant = Some((pos, valid));
            }
        }
        if let Some((pos, _)) = dominant {
            self.prev = Some((rec.index, pos, rec.sensor_timestamp_ns));
            self.dropped_since_prev = 0;
        }
        self.frames.push(fr);
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    fn process_group(
        &mut self,
        r: &FrameRenderer,
        sensor: &Sensor<'_>,
        geo: &FrameGeometry,
        samples: &[RulerSample],
        lookup: &dyn Fn(f64) -> Option<(u64, bool)>,
        pos: u64,
        frame: u64,
    ) -> LabResult<u64> {
        let (cond, state) = r.schedule.locate(pos);
        let ci = usize::from(cond);
        let plan = r.plans[ci].clone();
        let grid = plan.grid;
        let c = self.campaign.conditions[ci].clone();
        // Rangées de cellules propres pour cet état.
        let mut row_ok = vec![false; grid.rows as usize];
        let mut row_in = vec![false; grid.rows as usize];
        let mut rows_ok = 0u64;
        let mut rows_seen = 0u64;
        for cy in 0..grid.rows as usize {
            let (_, y) = grid.cell_center(0, cy as u32);
            if let Some((p, clean)) = lookup(y) {
                if p == pos {
                    rows_seen += 1;
                    row_in[cy] = true;
                    if clean {
                        row_ok[cy] = true;
                        rows_ok += 1;
                    }
                }
            }
        }
        let visit = {
            let fi = self.cur;
            let acc = &mut self.conds[ci];
            acc.groups += 1;
            if acc.last_frame != Some(frame) {
                acc.frames += 1;
                acc.last_frame = Some(frame);
                if let Some(e) = fi.exposure {
                    acc.exposures.push(e);
                }
                if let Some(i) = fi.iso {
                    acc.isos.push(i);
                }
            }
            acc.rows_seen += rows_seen;
            acc.rows_clean += rows_ok;
            // Visites (base de temps).
            let same_visit = self.current_visit == Some(cond)
                && acc
                    .visits
                    .last()
                    .is_some_and(|v| state + 2 >= v.first && state + 2 >= v.last);
            if same_visit {
                let v = acc.visits.last_mut().expect("visite ouverte");
                v.first = v.first.min(state);
                v.last = v.last.max(state);
                v.first_ts = v.first_ts.or(fi.ts);
                if fi.ts.is_some() {
                    v.last_ts = fi.ts;
                }
            } else {
                acc.visits.push(Visit {
                    first: state,
                    last: state,
                    first_ts: fi.ts,
                    last_ts: fi.ts,
                });
                self.current_visit = Some(cond);
            }
            (acc.visits.len() - 1) as u32
        };
        let step_only = matches!(plan.kind, CondKind::Calib(CalibKind::TemporalStep));
        if rows_ok == 0 && !(step_only && rows_seen > 0) {
            return Ok(0);
        }
        let mode = match c.channels {
            Channels::Luma => ObsMode::Luma,
            Channels::R => ObsMode::One(0),
            Channels::G => ObsMode::One(1),
            Channels::B => ObsMode::One(2),
            Channels::Rgb => {
                if !sensor.has_chroma() {
                    note(
                        &mut self.conds[ci],
                        "chroma absente : condition RVB non analysable",
                    );
                    return Ok(0);
                }
                ObsMode::Rgb
            }
        };
        if c.channels != Channels::Luma && c.channels != Channels::Rgb && !sensor.has_chroma() {
            note(
                &mut self.conds[ci],
                "chroma absente : canal seul lu sur la luma",
            );
        }
        let nch = mode.channels();
        // Rampe (bandeaux dont l'en-tête désigne cette condition, sinon les deux).
        let ramp = read_ramp(sensor, geo, &self.layout, plan.ramp.len());
        for (k, v) in ramp.iter().enumerate() {
            if let Some(v) = v {
                if let Some(run) = self.conds[ci].ramp.get_mut(k) {
                    run.add(f64::from(*v));
                }
            }
        }
        // Recalage fin.
        let offsets = match self.opts.align {
            AlignMode::None => OffsetField::zero(),
            AlignMode::Pilots => {
                let refs = pilot_refs(r, cond, state, &grid, &row_ok, &plan.levels.codes, nch, &c);
                let tile = (12 * grid.pilot_spacing.max(1) * grid.granule * grid.cell_px).max(128);
                register(
                    sensor,
                    geo,
                    &grid,
                    &refs,
                    f64::from(tile),
                    self.opts.max_align_refs,
                )
            }
            AlignMode::Truth => {
                let plane = self.plane(r, cond, state);
                let mut refs = Vec::new();
                let target = 4096usize;
                let total = grid.cells();
                let stride = (total / (target * 64)).max(1);
                let mut k = 0usize;
                for cy in 0..grid.rows {
                    if !row_ok[cy as usize] {
                        continue;
                    }
                    for cx in 0..grid.cols {
                        k += 1;
                        if k % stride != 0 {
                            continue;
                        }
                        let rgb = plane[(cy * grid.cols + cx) as usize];
                        refs.push(AlignRef {
                            cx,
                            cy,
                            expected: f32::from(rgb_to_y(rgb[0], rgb[1], rgb[2])),
                        });
                    }
                }
                let tile = (16 * grid.cell_px).max(128);
                register(
                    sensor,
                    geo,
                    &grid,
                    &refs,
                    f64::from(tile),
                    self.opts.max_align_refs,
                )
            }
        };
        {
            let acc = &mut self.conds[ci];
            let s = offsets.median_score();
            if s.is_finite() {
                acc.align_scores.push(s);
                acc.align_shifts.push(offsets.median_shift());
            }
        }
        let sampler = CellSampler::new(sensor, geo, &grid, &offsets, mode, self.opts.window);
        match &plan.kind {
            CondKind::Calib(kind) => {
                let rows_ok_for = if *kind == CalibKind::TemporalStep {
                    &row_in
                } else {
                    &row_ok
                };
                self.calib_group(
                    ci,
                    r,
                    &sampler,
                    &grid,
                    *kind,
                    &c,
                    state,
                    rows_ok_for,
                    samples,
                    frame,
                    &ramp,
                    &plan,
                );
                let st = self.conds[ci].states.entry((visit, state)).or_default();
                st.observations += 1;
                if rows_ok == u64::from(grid.rows) {
                    st.clean = true;
                }
                Ok(rows_ok * u64::from(grid.cols))
            }
            CondKind::Data { coded, .. } => {
                let cells = grid.cells();
                let mut values = vec![0f32; cells * nch];
                let mut valid = vec![false; cells];
                let cols = grid.cols as usize;
                values
                    .par_chunks_mut(cols * nch)
                    .zip(valid.par_chunks_mut(cols))
                    .enumerate()
                    .for_each(|(cy, (vrow, okrow))| {
                        if !row_ok[cy] {
                            return;
                        }
                        for cx in 0..cols {
                            okrow[cx] = sampler.sample(
                                cx as u32,
                                cy as u32,
                                &mut vrow[cx * nch..(cx + 1) * nch],
                            );
                        }
                    });
                let nvalid = valid.iter().filter(|&&v| v).count() as u64;
                // Pilotes.
                let mut pilots = Vec::with_capacity(grid.pilot_count() * nch);
                let g = grid.granule;
                for idx in 0..grid.pilot_count() as u32 {
                    let (ox, oy) = grid.pilot_origin(idx);
                    let (px, py) = (ox + g / 2, oy + g / 2);
                    let cell = (py * grid.cols + px) as usize;
                    if !valid[cell] {
                        continue;
                    }
                    for ch in 0..nch {
                        pilots.push(PilotObs {
                            cx: px,
                            cy: py,
                            ch: ch as u8,
                            level: r.pilot_level(cond, state, idx, ch),
                            value: values[cell * nch + ch],
                        });
                    }
                }
                let ramp_cent = ramp_centroids(&plan.ramp, &ramp, nch, plan.levels.len());
                let eq = Equalizer::fit(
                    &grid,
                    nch,
                    plan.levels.len(),
                    &pilots,
                    Some(&ramp_cent),
                    self.opts.eq,
                );
                let Some(dec) = self.decoder(cond) else {
                    return Err(LabError::Modulation(c.modulation.clone()));
                };
                let ctx = r.mod_context(cond);
                let mut decisions = Vec::new();
                dec.demodulate(
                    &ctx,
                    &CellObs {
                        values: &values,
                        nch,
                        valid: &valid,
                    },
                    &eq,
                    &mut decisions,
                );
                let truth = self.truth(r, cond, state);
                if decisions.len() != truth.len() {
                    return Err(LabError::Modulation(format!(
                        "{} : {} décisions pour {} symboles (démodulateur incompatible)",
                        c.label,
                        decisions.len(),
                        truth.len()
                    )));
                }
                if self.symcell[ci].is_none() {
                    let m = self
                        .registry
                        .get(&c.modulation)
                        .expect("modulation vérifiée");
                    self.symcell[ci] = Some(Arc::new(m.symbol_cells(&ctx)));
                }
                let symcell = self.symcell[ci].clone().expect("calculé");
                let bits = self.conds[ci].data.as_ref().map_or(1, |d| d.bits);
                if let Some(sink) = self.soft_sink.as_mut() {
                    sink(&SoftObservation {
                        cond,
                        visit,
                        state,
                        frame,
                        bits,
                        coded: coded.is_some(),
                        decisions: &decisions,
                        truth: &truth,
                        classes: &dec.symbol_classes(&ctx),
                        soft_range: dec.soft_range(&ctx),
                    });
                }
                let seed = self.campaign.seed;
                let acc = &mut self.conds[ci];
                let d = acc.data.as_mut().expect("condition de données");
                // Pilotes : statistiques brutes par niveau.
                for p in &pilots {
                    if let Some(run) = d
                        .pilot_raw
                        .get_mut(usize::from(p.level) * d.nch + usize::from(p.ch))
                    {
                        run.add(f64::from(p.value));
                    }
                }
                let cell_value = dec.symbol_is_cell_value();
                let mask = if d.bits >= 16 {
                    u16::MAX
                } else {
                    (1u16 << d.bits) - 1
                };
                let (mut vs, mut vb, mut cb) = (0u64, 0u64, 0u64);
                let mut cent = vec![0f32; d.levels];
                for (i, (dc, &t)) in decisions.iter().zip(truth.iter()).enumerate() {
                    if !dc.valid {
                        continue;
                    }
                    let errbits = ((dc.symbol ^ t) & mask).count_ones() as u64;
                    let wrong = dc.symbol != t;
                    vs += 1;
                    vb += u64::from(d.bits);
                    cb += u64::from(d.bits) - errbits;
                    d.sym_err += u64::from(wrong);
                    d.bit_err += errbits;
                    let lt = usize::from(dec.level_of_symbol(t));
                    let ld = usize::from(dec.level_of_symbol(dc.symbol));
                    if !d.confusion.is_empty() && lt < d.levels && ld < d.levels {
                        d.confusion[lt * d.levels + ld] += 1;
                    }
                    if let Some(mi) = d.mi.as_mut() {
                        mi.add(usize::from(t), dc.soft);
                    }
                    let cell = symcell.get(i).copied().unwrap_or(0) as usize;
                    let (cx, cy) = ((cell % cols) as u32, (cell / cols) as u32);
                    let bx = (cx as usize * EMX / cols).min(EMX - 1);
                    let by = (cy as usize * EMY / grid.rows as usize).min(EMY - 1);
                    let e = &mut d.errmap[by * EMX + bx];
                    e.0 += 1;
                    e.1 += u64::from(wrong);
                    if cell_value && lt < d.levels {
                        let ch = i % nch;
                        let y = f64::from(values[cell * nch + ch]);
                        d.level_raw[lt * d.nch + ch].add(y);
                        eq.centroids(ch, cx, cy, &mut cent);
                        d.level_resid[lt * d.nch + ch].add(y - f64::from(cent[lt]));
                    }
                }
                d.sym_obs += vs;
                d.bit_obs += vb;
                // Métriques par classe de symboles (étages).
                let mut class_counts = Vec::with_capacity(d.classes.len());
                for ca in d.classes.iter_mut() {
                    let (mut v, mut ok) = (0u64, 0u64);
                    let end = ca.class.end.min(decisions.len());
                    let start = ca.class.start.min(end);
                    for (dc, &t) in decisions[start..end].iter().zip(&truth[start..end]) {
                        if !dc.valid {
                            continue;
                        }
                        let eb = u64::from(((dc.symbol ^ t) & mask).count_ones());
                        v += 1;
                        ok += u64::from(d.bits) - eb;
                        ca.sym_err += u64::from(dc.symbol != t);
                        ca.bit_err += eb;
                        ca.mi.add(usize::from(t), dc.soft);
                        if d.bits == 1 {
                            let sign = if t & 1 == 1 { 1.0 } else { -1.0 };
                            ca.signed.add(sign * f64::from(dc.soft));
                        }
                    }
                    ca.sym_obs += v;
                    ca.bit_obs += v * u64::from(d.bits);
                    class_counts.push((v, ok));
                }
                let st = acc.states.entry((visit, state)).or_default();
                st.observations += 1;
                if vs > st.best_valid_syms {
                    st.best_valid_syms = vs;
                    st.best_valid_bits = vb;
                    st.best_correct_bits = cb;
                    st.best_class = class_counts;
                }
                if vs as f64 >= 0.99 * truth.len() as f64 {
                    st.clean = true;
                }
                if let Some(plan) = coded {
                    let res = plan.decode_state(seed, cond, state, &decisions);
                    for b in res {
                        let k = match b.outcome {
                            BlockOutcome::Unobserved => 0,
                            BlockOutcome::TooManyErasures => 1,
                            BlockOutcome::RsFailed => 2,
                            BlockOutcome::CrcFailed => 3,
                            BlockOutcome::Verified => 4,
                            BlockOutcome::FalsePositive => 5,
                        };
                        d.outcomes[k] += 1;
                        if matches!(
                            b.outcome,
                            BlockOutcome::Verified | BlockOutcome::FalsePositive
                        ) {
                            d.blocks_crc_ok.insert((visit, state, b.block));
                        }
                        if b.outcome == BlockOutcome::Verified {
                            d.rs_corrected += u64::from(b.corrected);
                            *d.blocks_seen.entry((visit, state, b.block)).or_insert(0) += 1;
                        }
                    }
                }
                Ok(nvalid)
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn calib_group(
        &mut self,
        ci: usize,
        r: &FrameRenderer,
        sampler: &CellSampler<'_>,
        grid: &CellGrid,
        kind: CalibKind,
        c: &Condition,
        state: u32,
        row_ok: &[bool],
        samples: &[RulerSample],
        frame: u64,
        ramp: &[Option<f32>],
        plan: &crate::render::CondPlan,
    ) {
        let codes = &plan.levels.codes;
        let ramp_entries = &plan.ramp;
        let n_levels = codes.len();
        // Sous-échantillonnage par rangées entières (au plus ~100 000 cellules par image) : toutes
        // les colonnes d'une rangée retenue sont lues, ce qui préserve les deux phases du damier
        // et les centres de barres de la mire.
        let row_step = (grid.cells() as f64 / 100_000.0).ceil().max(1.0) as usize;
        let ch_of = |v: &[f32]| v[0];
        let mut buf = [0f32; 3];
        // Conversion code → valeur observée sur la rampe de référence (17 paliers).
        let ramp_obs = |code: u8| -> Option<f64> {
            let pts: Vec<(f64, f64)> = ramp_entries
                .iter()
                .zip(ramp)
                .filter_map(|(e, v)| v.map(|v| (f64::from(e.rgb[0]), f64::from(v))))
                .collect();
            interp(&pts, f64::from(code))
        };
        let lo_ref = ramp_obs(c.level_range[0]);
        let hi_ref = ramp_obs(c.level_range[1]);
        let acc = &mut self.conds[ci];
        let cal = acc.calib.as_mut().expect("étalonnage");
        match kind {
            CalibKind::Flat => {
                let l = calib::truth_level(kind, n_levels, grid, state, 0, 0) as usize;
                let mut bins = vec![Running::default(); EMX * EMY];
                let mut vals = Vec::new();
                for cy in (0..grid.rows).step_by(row_step) {
                    if !row_ok[cy as usize] {
                        continue;
                    }
                    for cx in 0..grid.cols {
                        if sampler.sample(cx, cy, &mut buf) {
                            let v = f64::from(ch_of(&buf));
                            let b = (cy as usize * EMY / grid.rows as usize).min(EMY - 1) * EMX
                                + (cx as usize * EMX / grid.cols as usize).min(EMX - 1);
                            bins[b].add(v);
                            vals.push((b, v));
                        }
                    }
                }
                if let Some(fl) = cal.flat.get_mut(l) {
                    let mut fm = Running::default();
                    for &(b, v) in &vals {
                        fl.raw.add(v);
                        fl.resid.add(v - bins[b].mean());
                        fm.add(v);
                    }
                    if fm.n > 0 {
                        fl.frame_means.add(fm.mean());
                    }
                    for (dst, b) in fl.bins.iter_mut().zip(&bins) {
                        if b.n > 0 {
                            dst.add(b.mean());
                        }
                    }
                }
            }
            CalibKind::Checker | CalibKind::SpatialFreq => {
                let mut hi = vec![Running::default(); 2 * FREQ_WIDTHS.len().max(1)];
                let mut lo = vec![Running::default(); 2 * FREQ_WIDTHS.len().max(1)];
                let mut all = Vec::new();
                for cy in (0..grid.rows).step_by(row_step) {
                    if !row_ok[cy as usize] {
                        continue;
                    }
                    for cx in 0..grid.cols {
                        let slot = if kind == CalibKind::SpatialFreq {
                            if !calib::freq_bar_center(grid, cx, cy) {
                                continue;
                            }
                            let (o, b, _) = calib::freq_band(grid, cx, cy);
                            usize::from(o) * FREQ_WIDTHS.len() + b
                        } else {
                            0
                        };
                        if sampler.sample(cx, cy, &mut buf) {
                            let t = calib::truth_level(kind, n_levels, grid, state, cx, cy);
                            let v = f64::from(ch_of(&buf));
                            if t == 1 {
                                hi[slot].add(v);
                            } else {
                                lo[slot].add(v);
                            }
                            all.push((t, v));
                        }
                    }
                }
                let span = match (lo_ref, hi_ref) {
                    (Some(a), Some(b)) if b - a > 4.0 => Some(b - a),
                    _ => None,
                };
                if let Some(span) = span {
                    if kind == CalibKind::Checker {
                        if hi[0].n > 0 && lo[0].n > 0 {
                            cal.checker_contrast
                                .add((hi[0].mean() - lo[0].mean()) / span);
                            // Seuil ORACLE : milieu des classes séparées par la vérité terrain
                            // (borne optimiste) ; seuil AVEUGLE : k-moyennes à deux classes sur
                            // les seules valeurs, comme le ferait un récepteur.
                            let thr = (hi[0].mean() + lo[0].mean()) / 2.0;
                            let errs = all.iter().filter(|(t, v)| (*v >= thr) != (*t == 1)).count();
                            cal.checker_err.add(errs as f64 / all.len().max(1) as f64);
                            let vals: Vec<f64> = all.iter().map(|&(_, v)| v).collect();
                            let thr_b = two_means_f64(&vals);
                            let errs_b = all
                                .iter()
                                .filter(|(t, v)| (*v >= thr_b) != (*t == 1))
                                .count();
                            cal.checker_err_blind
                                .add(errs_b as f64 / all.len().max(1) as f64);
                        }
                    } else {
                        for k in 0..2 * FREQ_WIDTHS.len() {
                            if hi[k].n > 0 && lo[k].n > 0 {
                                cal.freq[k].add((hi[k].mean() - lo[k].mean()) / span);
                            }
                        }
                    }
                } else {
                    note(acc, "rampe illisible : contraste non normalisable");
                }
            }
            CalibKind::TemporalStep => {
                // Toutes les rangées (y compris mélangées) : c'est l'objet de la mesure.
                let (Some(lo), Some(hi)) = (lo_ref, hi_ref) else {
                    note(acc, "rampe illisible : échelon non normalisable");
                    return;
                };
                if hi - lo < 4.0 {
                    return;
                }
                let step_y =
                    samples.get(1).map_or(1.0, |s| s.y) - samples.first().map_or(0.0, |s| s.y);
                for cy in 0..grid.rows {
                    if !row_ok[cy as usize] {
                        continue;
                    }
                    let (_, y) = grid.cell_center(0, cy);
                    let Some(s) = nearest_sample(samples, y, step_y.max(1e-6)) else {
                        continue;
                    };
                    let Some((code, purity)) = s.side[0].or(s.side[1]) else {
                        continue;
                    };
                    let mut m = Running::default();
                    for cx in (0..grid.cols).step_by(row_step) {
                        if sampler.sample(cx, cy, &mut buf) {
                            m.add(f64::from(ch_of(&buf)));
                        }
                    }
                    if m.n == 0 {
                        continue;
                    }
                    let measured = ((m.mean() - lo) / (hi - lo)) as f32;
                    let pos_low = gray_inverse(u32::from(code));
                    // Parité de la position majoritaire → niveau haut ou bas de l'échelon. Les
                    // positions de la condition ont la parité de (offset + état).
                    let offset = r.schedule.offsets[ci];
                    let st = (u64::from(pos_low) + 64 - offset % 64) % 2;
                    let predicted = if st == 1 { purity } else { 1.0 - purity };
                    cal.step_rows += 1;
                    if purity < self.opts.purity {
                        cal.step_mixed_rows += 1;
                    } else {
                        cal.step_pure_dev
                            .add(f64::from((measured - predicted).abs()));
                    }
                    cal.step_abs_dev
                        .add(f64::from((measured - predicted).abs()));
                    if self.step_rows_total < self.opts.max_step_rows {
                        self.step_rows_total += 1;
                        cal.step_table.push(StepRow {
                            frame,
                            cy,
                            sensor_row: s.sensor_row[0],
                            state: st as u32,
                            purity,
                            predicted,
                            measured,
                        });
                    }
                }
            }
        }
    }

    /// Termine l'analyse.
    pub fn finish(mut self) -> AnalysisReport {
        let refresh = self.renderer.as_ref().map_or(f64::NAN, |r| r.refresh_hz);
        let mut conditions = Vec::new();
        let mut step_rows = Vec::new();
        // Période image : médiane des intervalles entre images consécutives, pertes déclarées
        // déduites.
        let mut periods: Vec<f64> = self
            .frames
            .windows(2)
            .filter_map(
                |w| match (w[0].sensor_timestamp_ns, w[1].sensor_timestamp_ns) {
                    (Some(a), Some(b)) if b > a => {
                        Some((b - a) as f64 * 1e-9 / (1 + w[1].dropped_before.unwrap_or(0)) as f64)
                    }
                    _ => None,
                },
            )
            .collect();
        let frame_period = median(&mut periods);
        let mut warnings = std::mem::take(&mut self.warnings);
        let count_notes = |prefix: &str| {
            self.frames
                .iter()
                .filter(|f| f.note.starts_with(prefix))
                .count()
        };
        let (rejected, dropped) = (
            count_notes(NOTE_FIT_REJECTED),
            count_notes(NOTE_MARKER_DROPPED),
        );
        if rejected > 0 {
            warnings.push(format!(
                "{rejected} image(s) écartée(s) : recalage incohérent (résidu des marqueurs > \
                 {MAX_FIT_RMS_SCREEN_PX} px écran, faux marqueur probable ; un marqueur hors \
                 champ ?) — vérifier le cadrage"
            ));
        }
        if dropped > 0 {
            warnings.push(format!(
                "{dropped} image(s) recalée(s) sur 3 marqueurs après avoir écarté un faux \
                 marqueur — un marqueur est probablement hors champ : vérifier le cadrage"
            ));
        }
        let three = self
            .frames
            .iter()
            .filter(|f| f.locked && f.markers.count_ones() < 4)
            .count();
        if three > 0 {
            warnings.push(format!(
                "{three} image(s) verrouillée(s) sur 3 marqueurs seulement (colonne markers de \
                 frames.csv ≠ 15) : marqueur hors champ ou masqué — cadrage à revoir"
            ));
        }
        for (i, acc) in self.conds.iter().enumerate() {
            let c = &self.campaign.conditions[i];
            let Some(r) = self.renderer.as_ref() else {
                break;
            };
            let plan = &r.plans[i];
            let sps = c.states_per_s(refresh);
            let states_displayed: u64 = acc
                .visits
                .iter()
                .map(|v| u64::from(v.last - v.first + 1))
                .sum();
            let duration_nominal = states_displayed as f64 / sps;
            // Durée observée par les horodatages capteur.
            let duration_obs = (frame_period.is_finite() && !acc.visits.is_empty())
                .then(|| {
                    acc.visits
                        .iter()
                        .map(|v| match (v.first_ts, v.last_ts) {
                            (Some(a), Some(b)) => Some((b - a) as f64 * 1e-9 + frame_period),
                            _ => None,
                        })
                        .sum::<Option<f64>>()
                })
                .flatten();
            let duration_suspect = duration_obs.is_some_and(|t| {
                let tol = 1.5 * frame_period * acc.visits.len() as f64 + 0.05 * duration_nominal;
                (t - duration_nominal).abs() > tol
            });
            let tx = self
                .opts
                .tx_log
                .as_ref()
                .and_then(|l| l.per_cond.get(&(i as u16)).copied());
            let tx_ratio = tx.map(|t| t.ratio()).filter(|x| x.is_finite());
            let duration = duration_nominal * tx_ratio.unwrap_or(1.0);
            if duration_suspect {
                warnings.push(format!(
                    "{} : durée observée {:.3} s pour {:.3} s nominales ({} visite(s)) : \
                     prolongations d'états, pertes d'images ou visites mal comptées",
                    c.label,
                    duration_obs.unwrap_or(f64::NAN),
                    duration_nominal,
                    acc.visits.len()
                ));
            }
            if let Some(t) = tx.filter(|t| t.prolonged > 0) {
                warnings.push(format!(
                    "{} : {} état(s) prolongé(s) sur {} selon le journal de l'émetteur \
                     (durée × {:.4})",
                    c.label,
                    t.prolonged,
                    t.states,
                    t.ratio()
                ));
            }
            let states_seen = acc.states.len() as u64;
            let states_unique_seen = acc
                .states
                .keys()
                .map(|&(_, s)| s)
                .collect::<std::collections::BTreeSet<u32>>()
                .len() as u64;
            let states_clean = acc.states.values().filter(|s| s.clean).count() as u64;
            let mut exposures = acc.exposures.clone();
            exposures.sort_unstable();
            let exposure_ns = (!exposures.is_empty()).then(|| {
                (
                    exposures[0],
                    exposures[exposures.len() / 2],
                    exposures[exposures.len() - 1],
                )
            });
            let iso = (!acc.isos.is_empty()).then(|| {
                (
                    *acc.isos.iter().min().expect("non vide"),
                    *acc.isos.iter().max().expect("non vide"),
                )
            });
            let decoder = self
                .decoders
                .get(i)
                .cloned()
                .flatten()
                .map_or(c.modulation.clone(), |m| m.name().to_string());
            let mut rep = CondReport {
                index: i as u16,
                label: c.label.clone(),
                modulation: c.modulation.clone(),
                decoder,
                cell_px: c.cell_px,
                levels: plan.levels.len(),
                channels: c.channels,
                hold: c.hold,
                states_per_s: sps,
                grid_cells: plan.grid.cells() as u64,
                pilots: plan.grid.pilot_count() as u64,
                bits_per_state: 0,
                frames: acc.frames,
                observations: acc.groups,
                states_in_schedule: r.schedule.states[i],
                states_displayed,
                tours: acc.visits.len() as u64,
                states_seen,
                states_unique_seen,
                states_clean,
                fraction_states_clean: ratio(states_clean as f64, states_displayed as f64),
                duration_s: duration,
                duration_nominal_s: duration_nominal,
                duration_obs_s: duration_obs,
                duration_suspect,
                tx_refresh_ratio: tx_ratio,
                tx_prolonged: tx.map(|t| (t.prolonged, t.states)),
                exposure_ns,
                iso,
                clean_row_fraction: ratio(acc.rows_clean as f64, acc.rows_seen as f64),
                symbols_observed: 0,
                symbol_errors: 0,
                ser: f64::NAN,
                bits_observed: 0,
                bit_errors: 0,
                ber: f64::NAN,
                mi_plugin_bits: f64::NAN,
                mi_bits: f64::NAN,
                discernible_levels: f64::NAN,
                throughput: Throughput::default(),
                coded: None,
                stages: Vec::new(),
                transfer: Vec::new(),
                confusion: Vec::new(),
                error_map: Vec::new(),
                ramp: plan
                    .ramp
                    .iter()
                    .zip(&acc.ramp)
                    .map(|(e, run)| (e.rgb[0], e.rgb[1], e.rgb[2], run.mean(), run.std()))
                    .collect(),
                align_score: median(&mut acc.align_scores.clone()),
                align_shift_px: median(&mut acc.align_shifts.clone()),
                calibration: None,
                notes: acc.notes.clone(),
            };
            if let (Some(d), CondKind::Data { layout, coded, .. }) = (&acc.data, &plan.kind) {
                let bits_state = layout.count as u64 * u64::from(layout.bits);
                rep.bits_per_state = bits_state;
                rep.symbols_observed = d.sym_obs;
                rep.symbol_errors = d.sym_err;
                rep.ser = ratio(d.sym_err as f64, d.sym_obs as f64);
                rep.bits_observed = d.bit_obs;
                rep.bit_errors = d.bit_err;
                rep.ber = ratio(d.bit_err as f64, d.bit_obs as f64);
                if let Some(mi) = &d.mi {
                    let (p, mm) = mi.mutual_information();
                    rep.mi_plugin_bits = p;
                    rep.mi_bits = mm.max(0.0);
                }
                let best_correct: u64 = acc.states.values().map(|s| s.best_correct_bits).sum();
                let best_syms: u64 = acc.states.values().map(|s| s.best_valid_syms).sum();
                rep.stages = stage_reports(
                    &d.classes,
                    &acc.states,
                    layout.bits,
                    c.cell_px,
                    sps,
                    duration,
                );
                if !rep.stages.is_empty() {
                    // Pas d'échelle commune de la valeur souple entre étages : I de la condition =
                    // moyenne des I d'étages pondérée par les symboles observés.
                    let n: u64 = d.classes.iter().map(|ca| ca.mi.n()).sum();
                    if n > 0 {
                        let weighted = |f: fn(&StageReport) -> f64| -> f64 {
                            rep.stages
                                .iter()
                                .zip(&d.classes)
                                .filter(|(_, ca)| ca.mi.n() > 0)
                                .map(|(s, ca)| f(s) * ca.mi.n() as f64)
                                .sum::<f64>()
                                / n as f64
                        };
                        rep.mi_plugin_bits = weighted(|s| s.mi_plugin_bits);
                        rep.mi_bits = weighted(|s| s.mi_bits);
                    }
                }
                let mut t = Throughput {
                    brut_affiche_bit_s: bits_state as f64 * sps,
                    brut_recu_correct_bit_s: ratio(best_correct as f64, duration),
                    information_bit_s: if !rep.stages.is_empty() {
                        rep.stages.iter().map(|s| s.information_bit_s).sum()
                    } else if rep.mi_bits.is_finite() {
                        ratio(rep.mi_bits * best_syms as f64, duration)
                    } else {
                        f64::NAN
                    },
                    ..Default::default()
                };
                if let Some(plan) = coded {
                    let pl = plan.payload_len() as u64;
                    let verified = d.outcomes[4];
                    let crc_ok = verified + d.outcomes[5];
                    // Une occurrence (visite, état, bloc) compte une fois : les tours d'une
                    // campagne affichent des données identiques, et la caméra filme chaque état
                    // plusieurs fois (METRIQUES §2).
                    let unique = d.blocks_seen.len() as u64;
                    let crc_ok_unique = d.blocks_crc_ok.len() as u64;
                    let unique_capture = d
                        .blocks_seen
                        .keys()
                        .map(|&(_, s, b)| (s, b))
                        .collect::<std::collections::BTreeSet<_>>()
                        .len() as u64;
                    let displayed = states_displayed * plan.blocks as u64;
                    // Grappes : un état distinct (ses visites confondues : même image affichée).
                    let mut per_state: BTreeMap<u32, (u64, u64)> = BTreeMap::new();
                    for v in &acc.visits {
                        for s in v.first..=v.last {
                            per_state.entry(s).or_default().1 += plan.blocks as u64;
                        }
                    }
                    for &(_, s, _) in d.blocks_seen.keys() {
                        per_state.entry(s).or_default().0 += 1;
                    }
                    let state_blocks: Vec<(u32, u64, u64)> =
                        per_state.into_iter().map(|(s, (k, n))| (s, k, n)).collect();
                    let clusters: Vec<(u64, u64)> =
                        state_blocks.iter().map(|&(_, k, n)| (k, n)).collect();
                    let cci = cluster_wilson95(&clusters);
                    let (slo, shi, m_eff) = states_wilson95(&clusters);
                    t.corrige_octet_s = Some(ratio((crc_ok_unique * pl) as f64, duration));
                    t.corrige_avec_doublons_octet_s = Some(ratio((crc_ok * pl) as f64, duration));
                    t.nouveaux = unique;
                    t.doublons = verified - unique;
                    t.utile_final_octet_s = Some(ratio((unique * pl) as f64, duration));
                    rep.coded = Some(CodedReport {
                        rs_n: plan.codec.n(),
                        rs_k: plan.codec.k(),
                        blocks_per_state: plan.blocks,
                        payload_per_block: pl as usize,
                        unobserved: d.outcomes[0],
                        too_many_erasures: d.outcomes[1],
                        rs_failed: d.outcomes[2],
                        crc_failed: d.outcomes[3],
                        verified,
                        false_positive: d.outcomes[5],
                        rs_corrected_bytes: d.rs_corrected,
                        unique_verified: unique,
                        unique_verified_capture: unique_capture,
                        blocks_displayed: displayed,
                        verified_fraction_ci95: wilson95(unique, displayed),
                        state_clusters: clusters.len() as u64,
                        n_eff: cci.n_eff,
                        verified_fraction_cluster_ci95: (cci.lo, cci.hi),
                        m_eff,
                        verified_fraction_states_ci95: (slo, shi),
                        state_blocks,
                    });
                } else {
                    // Occurrences (visite, état) observées pour la première fois.
                    t.nouveaux = states_seen;
                    t.doublons = acc
                        .states
                        .values()
                        .map(|s| u64::from(s.observations))
                        .sum::<u64>()
                        - states_seen;
                }
                t.nouveaux_par_s = ratio(t.nouveaux as f64, duration);
                t.doublons_par_s = ratio(t.doublons as f64, duration);
                rep.throughput = t;
                for ch in 0..d.nch {
                    for (l, &code) in plan.levels.codes.iter().enumerate().take(d.levels) {
                        let k = l * d.nch + ch;
                        rep.transfer.push(LevelStat {
                            ch,
                            level: l,
                            code,
                            data_mean: d.level_raw[k].mean(),
                            data_std: d.level_raw[k].std(),
                            resid_std: d.level_resid[k].std(),
                            pilot_mean: d.pilot_raw[k].mean(),
                            pilot_std: d.pilot_raw[k].std(),
                            n: d.level_raw[k].n,
                        });
                    }
                }
                let (means, stds): (Vec<f64>, Vec<f64>) = rep
                    .transfer
                    .iter()
                    .filter(|s| s.ch == 0)
                    .map(|s| {
                        if s.n > 0 {
                            (s.data_mean, s.resid_std)
                        } else {
                            (s.pilot_mean, s.pilot_std)
                        }
                    })
                    .unzip();
                rep.discernible_levels = discernible_levels(&means, &stds);
                if !d.confusion.is_empty() {
                    rep.confusion = d.confusion.chunks(d.levels).map(|r| r.to_vec()).collect();
                }
                rep.error_map = d
                    .errmap
                    .iter()
                    .map(|&(n, e)| ratio(e as f64, n as f64))
                    .collect();
                let _ = d.alphabet;
            }
            if let (Some(cal), CondKind::Calib(kind)) = (&acc.calib, &plan.kind) {
                rep.calibration = Some(calib_json(*kind, cal, &plan.levels.codes, c, refresh));
                if *kind == CalibKind::Flat {
                    let means: Vec<f64> = cal.flat.iter().map(|f| f.raw.mean()).collect();
                    let stds: Vec<f64> = cal.flat.iter().map(|f| f.resid.std()).collect();
                    rep.discernible_levels = discernible_levels(&means, &stds);
                }
                step_rows.extend(cal.step_table.iter().copied());
            }
            conditions.push(rep);
        }
        let ts: Vec<i64> = self
            .frames
            .iter()
            .filter_map(|f| f.sensor_timestamp_ns)
            .collect();
        let span = match (ts.iter().min(), ts.iter().max()) {
            (Some(a), Some(b)) if b > a => Some((b - a) as f64 * 1e-9),
            _ => None,
        };
        AnalysisReport {
            tool: format!("vqlab {}", env!("CARGO_PKG_VERSION")),
            campaign: self.campaign.name.clone(),
            screen: (self.layout.width, self.layout.height),
            refresh_hz: refresh,
            align: self.opts.align,
            eq: self.opts.eq.name().into(),
            purity: self.opts.purity,
            window: self.opts.window,
            campaign_tag: format!("{:08X}", self.campaign.tag()),
            tx_log_used: self.opts.tx_log.is_some(),
            warnings,
            frames_analyzed: self.frames.len() as u64,
            frames_locked: self.frames.iter().filter(|f| f.locked).count() as u64,
            frames_identified: self.frames.iter().filter(|f| !f.groups.is_empty()).count() as u64,
            capture_span_s: span,
            dropped_frames: self.frames.iter().filter_map(|f| f.dropped_before).sum(),
            conditions,
            frames: self.frames,
            step_rows,
        }
    }
}

/// Bilans par classe de symboles (étages) d'une condition.
fn stage_reports(
    classes: &[ClassAccum],
    states: &BTreeMap<(u32, u32), StateAgg>,
    bits: u32,
    cell_px: u32,
    states_per_s: f64,
    duration: f64,
) -> Vec<StageReport> {
    classes
        .iter()
        .enumerate()
        .map(|(k, ca)| {
            let has = ca.mi.n() > 0;
            let (p, mm) = ca.mi.mutual_information();
            let mm = mm.max(0.0);
            let (bv, bc) = states
                .values()
                .filter_map(|s| s.best_class.get(k))
                .fold((0u64, 0u64), |a, &(v, c)| (a.0 + v, a.1 + c));
            let count = (ca.class.end - ca.class.start) as u64;
            let amp = ca.signed.mean();
            let noise = ca.signed.std();
            let nominal = ca.class.nominal_amplitude.map(f64::from);
            StageReport {
                name: ca.class.name.clone(),
                symbols_per_state: count,
                feature_cells: ca.class.feature_cells,
                feature_px: ca.class.feature_cells * cell_px,
                nominal_amplitude: nominal,
                symbols_observed: ca.sym_obs,
                symbol_errors: ca.sym_err,
                ser: ratio(ca.sym_err as f64, ca.sym_obs as f64),
                bits_observed: ca.bit_obs,
                bit_errors: ca.bit_err,
                ber: ratio(ca.bit_err as f64, ca.bit_obs as f64),
                mi_plugin_bits: if has { p } else { f64::NAN },
                mi_bits: if has { mm } else { f64::NAN },
                amplitude: amp,
                noise_std: noise,
                snr_db: if amp > 0.0 && noise > 0.0 {
                    20.0 * (amp / noise).log10()
                } else {
                    f64::NAN
                },
                gain: nominal.map_or(f64::NAN, |n| ratio(amp, n)),
                brut_affiche_bit_s: count as f64 * f64::from(bits) * states_per_s,
                brut_recu_correct_bit_s: ratio(bc as f64, duration),
                information_bit_s: if has {
                    ratio(mm * bv as f64, duration)
                } else {
                    0.0
                },
            }
        })
        .collect()
}

/// Intervalle de Wilson à 95 % d'une proportion `k / n` (`(NaN, NaN)` si `n = 0`).
pub fn wilson95(k: u64, n: u64) -> (f64, f64) {
    if n == 0 {
        return (f64::NAN, f64::NAN);
    }
    let (k, n) = (k.min(n) as f64, n as f64);
    let z = 1.959_963_984_540_054_f64;
    let p = k / n;
    let den = 1.0 + z * z / n;
    let mid = (p + z * z / (2.0 * n)) / den;
    let half = z * (p * (1.0 - p) / n + z * z / (4.0 * n * n)).sqrt() / den;
    ((mid - half).max(0.0), (mid + half).min(1.0))
}

/// Intervalle de Wilson à 95 % d'une proportion `p` estimée sur un effectif (éventuellement
/// non entier) `n`.
fn wilson95_eff(p: f64, n: f64) -> (f64, f64) {
    if !(n > 0.0 && p.is_finite()) {
        return (f64::NAN, f64::NAN);
    }
    let p = p.clamp(0.0, 1.0);
    let z = 1.959_963_984_540_054_f64;
    let den = 1.0 + z * z / n;
    let mid = (p + z * z / (2.0 * n)) / den;
    let half = z * (p * (1.0 - p) / n + z * z / (4.0 * n * n)).sqrt() / den;
    ((mid - half).max(0.0), (mid + half).min(1.0))
}

/// Intervalle par grappes de [`cluster_wilson95`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ClusterCi {
    /// Fraction estimée `Σk / Σn`.
    pub p: f64,
    /// Effectif efficace.
    pub n_eff: f64,
    /// Borne basse à 95 %.
    pub lo: f64,
    /// Borne haute à 95 %.
    pub hi: f64,
}

/// Intervalle à 95 % d'une fraction de blocs vérifiés quand les blocs sont groupés en grappes
/// corrélées (`(vérifiés, affichés)` par état : les blocs d'un même état partagent l'image, le
/// flou, le seuil et l'instant de capture ; MODULATIONS.md §6.1, amendement 1).
///
/// Wilson sur un effectif efficace `n_eff = p(1 − p) / V` (effet de plan de Kish), où `V` est la
/// variance de l'estimateur par quotient `p = Σk / Σn` entre grappes
/// (`m / (m − 1) · Σ (k_i − p n_i)² / (Σn)²`). `n_eff` est borné à `[m, Σn]` : `m` (grappes
/// en tout ou rien : Wilson sur les états) car la variance d'une moyenne de grandeurs dans
/// [0, 1] ne dépasse pas celle de Bernoulli ; `Σn` (blocs indépendants : Wilson par blocs)
/// quand la dispersion entre grappes ne dépasse pas la dispersion binomiale — y compris quand
/// toutes les grappes sont identiques (`p` = 0 ou 1, résultat structurel « B passe, E1 non ») :
/// aucune hétérogénéité n'est alors observée. Une seule grappe : `n_eff = 1`.
pub fn cluster_wilson95(clusters: &[(u64, u64)]) -> ClusterCi {
    let clusters: Vec<(f64, f64)> = clusters
        .iter()
        .filter(|&&(_, n)| n > 0)
        .map(|&(k, n)| (k.min(n) as f64, n as f64))
        .collect();
    let m = clusters.len() as f64;
    let big_n: f64 = clusters.iter().map(|c| c.1).sum();
    if big_n <= 0.0 {
        return ClusterCi {
            p: f64::NAN,
            n_eff: 0.0,
            lo: f64::NAN,
            hi: f64::NAN,
        };
    }
    let p = clusters.iter().map(|c| c.0).sum::<f64>() / big_n;
    let n_eff = if clusters.len() < 2 {
        1.0
    } else {
        let v = m / (m - 1.0)
            * clusters
                .iter()
                .map(|&(k, n)| (k - p * n).powi(2))
                .sum::<f64>()
            / (big_n * big_n);
        let vb = p * (1.0 - p) / big_n;
        if v <= vb {
            big_n
        } else {
            (p * (1.0 - p) / v).clamp(m, big_n)
        }
    };
    let (lo, hi) = wilson95_eff(p, n_eff);
    ClusterCi { p, n_eff, lo, hi }
}

/// Intervalle CONSERVATEUR à 95 % d'une fraction de blocs groupés en grappes (états) :
/// Wilson sur l'effectif `m_eff = (Σn)² / Σn²` (= nombre de grappes `m` si elles ont la même
/// taille), c'est-à-dire comme si chaque grappe réussissait ou échouait en bloc. La variance d'une
/// moyenne pondérée de grandeurs dans [0, 1] de moyenne `p` ne dépasse pas `p(1 − p) Σw²` : cet
/// intervalle reste valide quelle que soit la corrélation des blocs d'un même état, au contraire
/// de [`cluster_wilson95`] qui retombe sur l'effectif `Σn` (blocs indépendants) quand toutes
/// les grappes sont à 0 ou à 1, ou que la dispersion observée est binomiale — or, avec 2 ou 6
/// grappes, ne pas OBSERVER d'hétérogénéité ne prouve pas l'indépendance (CODES.md §2.7,
/// MODULATIONS.md §6.1, amendement 3). Il ne dépend que de `Σk`, `Σn` et `Σn²` : des jeux
/// distincts (répétitions d'une étape) se cumulent exactement en sommant ces trois grandeurs.
/// Partagé par `vqlab analyze` (mode codé : critère des verdicts multirésolution) et
/// `vqlab codes` (`softcode`). Rend `(bas, haut, m_eff)` ; `(NaN, NaN, 0)` sans bloc.
pub fn states_wilson95(clusters: &[(u64, u64)]) -> (f64, f64, f64) {
    let (mut k, mut n, mut n2) = (0f64, 0f64, 0f64);
    for &(a, b) in clusters {
        if b > 0 {
            k += a.min(b) as f64;
            n += b as f64;
            n2 += (b as f64) * (b as f64);
        }
    }
    if n <= 0.0 {
        return (f64::NAN, f64::NAN, 0.0);
    }
    let m_eff = n * n / n2;
    let (lo, hi) = wilson95_eff(k / n, m_eff);
    (lo, hi, m_eff)
}

/// Positions d'une image dans l'ordre temporel : croissantes sur le cycle de campagne, en
/// déroulant le bouclage (une image peut montrer la fin d'un tour et le début du suivant).
pub fn temporal_order(mut pos: Vec<u64>, total: u64) -> Vec<u64> {
    pos.sort_unstable();
    if let (Some(&lo), Some(&hi)) = (pos.first(), pos.last()) {
        if total > 0 && hi - lo > total / 2 {
            // Bouclage : les petites positions (début du tour suivant) viennent après les
            // grandes (fin du tour).
            let mut unwrapped: Vec<(u64, u64)> = pos
                .iter()
                .map(|&p| (if p - lo <= total / 2 { p + total } else { p }, p))
                .collect();
            unwrapped.sort_unstable();
            return unwrapped.into_iter().map(|(_, p)| p).collect();
        }
    }
    pos
}

/// Référence de position tirée de la dernière image identifiée, quand les deux en-têtes sont
/// illisibles. Avec horodatages : position prédite `p + Δt × e` (e = états par seconde le plus
/// élevé de la condition et de la suivante), refusée si l'écart attendu dépasse ±16 positions
/// (la résolution d'un code de règle porte sur ±32). Sans horodatage : au plus 3 rangs d'images,
/// pertes déclarées comprises.
pub fn previous_reference(
    prev_pos: u64,
    prev_ts: Option<i64>,
    ts: Option<i64>,
    frame_gap: u64,
    states_per_s: f64,
    total: u64,
) -> Option<u64> {
    match (prev_ts, ts) {
        (Some(a), Some(b)) => {
            if b < a {
                return None;
            }
            let shift = (b - a) as f64 * 1e-9 * states_per_s;
            if !(shift.is_finite() && shift <= 16.0) {
                return None;
            }
            Some((prev_pos + shift.round() as u64) % total.max(1))
        }
        _ => (frame_gap <= 3).then_some(prev_pos),
    }
}

/// Seuil à deux classes (k-moyennes 1D, initialisé au milieu de l'étendue).
fn two_means_f64(v: &[f64]) -> f64 {
    let (mut lo, mut hi) = v
        .iter()
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), &x| {
            (a.min(x), b.max(x))
        });
    if !(lo.is_finite() && hi.is_finite()) || hi <= lo {
        return lo;
    }
    let mut t = (lo + hi) / 2.0;
    for _ in 0..50 {
        let (mut s0, mut n0, mut s1, mut n1) = (0.0, 0u64, 0.0, 0u64);
        for &x in v {
            if x >= t {
                s1 += x;
                n1 += 1;
            } else {
                s0 += x;
                n0 += 1;
            }
        }
        if n0 == 0 || n1 == 0 {
            break;
        }
        lo = s0 / n0 as f64;
        hi = s1 / n1 as f64;
        let nt = (lo + hi) / 2.0;
        if (nt - t).abs() < 1e-9 {
            break;
        }
        t = nt;
    }
    t
}

fn ratio(a: f64, b: f64) -> f64 {
    if b > 0.0 {
        a / b
    } else {
        f64::NAN
    }
}

fn interp(pts: &[(f64, f64)], x: f64) -> Option<f64> {
    if pts.len() < 2 {
        return None;
    }
    let mut p = pts.to_vec();
    p.sort_by(|a, b| a.0.total_cmp(&b.0));
    p.dedup_by(|a, b| a.0 == b.0);
    if p.len() < 2 {
        return None;
    }
    let k = p
        .iter()
        .position(|q| q.0 >= x)
        .unwrap_or(p.len() - 1)
        .clamp(1, p.len() - 1);
    let (a, b) = (p[k - 1], p[k]);
    Some(a.1 + (b.1 - a.1) * (x - a.0) / (b.0 - a.0))
}

fn nearest_sample(samples: &[RulerSample], y: f64, step: f64) -> Option<&RulerSample> {
    let y0 = samples.first()?.y;
    let k = ((y - y0) / step)
        .round()
        .clamp(0.0, (samples.len() - 1) as f64) as usize;
    samples.get(k)
}

/// Position de campagne d'un code de règle, au plus près de la référence.
pub fn resolve_code(code: u8, reference: u64, sched: &crate::campaign::Schedule) -> Option<u64> {
    let low = u64::from(gray_inverse(u32::from(code)));
    let total = sched.total.max(1);
    for d in 0..=32u64 {
        for p in [
            (reference + d) % total,
            (reference + total - d % total) % total,
        ] {
            if p % 64 == low {
                return Some(p);
            }
        }
    }
    None
}

fn resolve_row(
    s: &RulerSample,
    reference: Option<u64>,
    sched: &crate::campaign::Schedule,
    purity: f32,
) -> Option<(u64, bool)> {
    let reference = reference?;
    let mut res: [Option<(u64, f32)>; 2] = [None, None];
    for (side, out) in res.iter_mut().enumerate() {
        if let Some((code, p)) = s.side[side] {
            *out = resolve_code(code, reference, sched).map(|pos| (pos, p));
        }
    }
    match res {
        [Some((a, pa)), Some((b, pb))] => {
            if a == b {
                Some((a, pa.min(pb) >= purity))
            } else {
                Some((if pa >= pb { a } else { b }, false))
            }
        }
        [Some((a, pa)), None] | [None, Some((a, pa))] => Some((a, pa >= purity)),
        [None, None] => None,
    }
}

fn read_ramp(
    sensor: &Sensor<'_>,
    geo: &FrameGeometry,
    layout: &LabLayout,
    n: usize,
) -> Vec<Option<f32>> {
    (0..n)
        .map(|j| {
            let mut acc = Running::default();
            for band in 0..2 {
                let r = layout.ramp_patch(band, n as u32, j as u32);
                let (w, h) = (f64::from(r.w()), f64::from(r.h()));
                for fy in [0.3, 0.5, 0.7] {
                    for fx in [0.3, 0.4, 0.5, 0.6, 0.7] {
                        let (x, y) = (f64::from(r.x0) + fx * w, f64::from(r.y0) + fy * h);
                        if let Some(v) = geo.map(x, y).and_then(|(u, v)| sensor.y(u, v)) {
                            acc.add(f64::from(v));
                        }
                    }
                }
            }
            (acc.n > 0).then(|| acc.mean() as f32)
        })
        .collect()
}

fn ramp_centroids(
    entries: &[crate::render::RampEntry],
    ramp: &[Option<f32>],
    nch: usize,
    levels: usize,
) -> Vec<Vec<f32>> {
    let mut out = vec![vec![f32::NAN; levels]; nch];
    for (e, v) in entries.iter().zip(ramp) {
        if let (Some(ch), Some(l), Some(v)) = (e.ch, e.level, v) {
            if usize::from(ch) < nch && usize::from(l) < levels {
                out[usize::from(ch)][usize::from(l)] = *v;
            }
        }
    }
    out
}

#[allow(clippy::too_many_arguments)]
fn pilot_refs(
    r: &FrameRenderer,
    cond: u16,
    state: u32,
    grid: &CellGrid,
    row_ok: &[bool],
    codes: &[u8],
    nch: usize,
    c: &Condition,
) -> Vec<AlignRef> {
    let g = grid.granule;
    // Un pilote couvre un granule de g × g cellules de même niveau : le plateau de corrélation
    // d'une seule cellule de référence serait centré sur le GRANULE, pas sur la cellule (biais
    // d'une demi-cellule si g est pair). Les quatre cellules d'angle du granule bornent le
    // plateau symétriquement à ±½ cellule. Ordre « angle majeur » : le sous-échantillonnage par
    // tuile de `register` garde les quatre angles en proportions égales. g = 1 : une référence.
    let corners: &[(u32, u32)] = if g == 1 {
        &[(0, 0)]
    } else {
        &[(0, 0), (1, 0), (0, 1), (1, 1)]
    };
    let mut refs = Vec::with_capacity(grid.pilot_count() * corners.len());
    for &(kx, ky) in corners {
        for idx in 0..grid.pilot_count() as u32 {
            let (ox, oy) = grid.pilot_origin(idx);
            let (px, py) = (ox + kx * (g - 1), oy + ky * (g - 1));
            if !row_ok[py as usize] {
                continue;
            }
            let mut rgb = [0u8; 3];
            for (ch, v) in rgb.iter_mut().enumerate().take(nch) {
                *v = codes[usize::from(r.pilot_level(cond, state, idx, ch))];
            }
            let rgb = crate::modulation::channel_rgb(c.channels, rgb);
            refs.push(AlignRef {
                cx: px,
                cy: py,
                expected: f32::from(rgb_to_y(rgb[0], rgb[1], rgb[2])),
            });
        }
    }
    refs
}

fn calib_json(
    kind: CalibKind,
    cal: &CalibAccum,
    codes: &[u8],
    c: &Condition,
    _refresh: f64,
) -> serde_json::Value {
    use serde_json::json;
    let f = |x: f64| {
        if x.is_finite() {
            json!(x)
        } else {
            serde_json::Value::Null
        }
    };
    match kind {
        CalibKind::Flat => {
            let levels: Vec<serde_json::Value> = cal
                .flat
                .iter()
                .enumerate()
                .map(|(l, fl)| {
                    let means: Vec<f64> = fl
                        .bins
                        .iter()
                        .filter(|b| b.n > 0)
                        .map(|b| b.mean())
                        .collect();
                    let (mn, mx) = means
                        .iter()
                        .fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), &x| {
                            (a.min(x), b.max(x))
                        });
                    let temporal: Vec<f64> = fl
                        .bins
                        .iter()
                        .filter(|b| b.n > 1)
                        .map(|b| b.std())
                        .collect();
                    let temporal = if temporal.is_empty() {
                        f64::NAN
                    } else {
                        temporal.iter().sum::<f64>() / temporal.len() as f64
                    };
                    json!({
                        "level": l, "code": codes.get(l),
                        "mean": f(fl.raw.mean()), "std_total": f(fl.raw.std()),
                        "noise_std": f(fl.resid.std()),
                        "uniformity_min_over_max": f(if mx > 0.0 { mn / mx } else { f64::NAN }),
                        "temporal_std_of_bin_means": f(temporal),
                        "frames": fl.frame_means.n,
                        "bin_means": fl.bins.iter().map(|b| f(b.mean())).collect::<Vec<_>>(),
                    })
                })
                .collect();
            json!({"kind": "flat", "levels": levels})
        }
        CalibKind::Checker => json!({
            "kind": "checker", "cell_px": c.cell_px,
            "contrast_mean": f(cal.checker_contrast.mean()), "contrast_std": f(cal.checker_contrast.std()),
            "frames": cal.checker_contrast.n,
            "threshold_error_rate_oracle": f(cal.checker_err.mean()),
            "threshold_error_rate_blind": f(cal.checker_err_blind.mean()),
        }),
        CalibKind::SpatialFreq => {
            let bands: Vec<serde_json::Value> = (0..2 * FREQ_WIDTHS.len())
                .map(|k| {
                    let (o, b) = (k / FREQ_WIDTHS.len(), k % FREQ_WIDTHS.len());
                    json!({
                        "orientation": if o == 0 { "barres_verticales" } else { "barres_horizontales" },
                        "bar_width_cells": FREQ_WIDTHS[b],
                        "bar_width_px": FREQ_WIDTHS[b] * c.cell_px,
                        "contrast_mean": f(cal.freq[k].mean()), "contrast_std": f(cal.freq[k].std()),
                        "frames": cal.freq[k].n,
                    })
                })
                .collect();
            json!({"kind": "spatial_freq", "bands": bands})
        }
        CalibKind::TemporalStep => json!({
            "kind": "temporal_step",
            "rows": cal.step_rows,
            "mixed_row_fraction": f(ratio(cal.step_mixed_rows as f64, cal.step_rows as f64)),
            "mean_abs_measured_minus_predicted": f(cal.step_abs_dev.mean()),
            "mean_abs_dev_pure_rows": f(cal.step_pure_dev.mean()),
        }),
    }
}

/// Rejoue tout un jeu de captures.
pub fn analyze_capture(
    set: &mut CaptureSet,
    campaign: &Campaign,
    registry: &ModulationRegistry,
    opts: AnalyzeOptions,
    progress: impl FnMut(usize, usize),
) -> LabResult<AnalysisReport> {
    analyze_capture_with(set, campaign, registry, opts, None, progress)
}

/// Comme [`analyze_capture`], avec un observateur des décisions souples (`crate::softcode`).
pub fn analyze_capture_with(
    set: &mut CaptureSet,
    campaign: &Campaign,
    registry: &ModulationRegistry,
    opts: AnalyzeOptions,
    sink: Option<SoftSink>,
    mut progress: impl FnMut(usize, usize),
) -> LabResult<AnalysisReport> {
    let first = opts.first_frame;
    let last = opts
        .max_frames
        .map_or(set.frames.len(), |m| (first + m).min(set.frames.len()));
    let exclude = opts.exclude_off_target;
    let mut a = Analyzer::new(campaign, registry, opts)?;
    if let Some(s) = sink {
        a.set_soft_sink(s);
    }
    for w in &set.warnings {
        a.warn(format!("jeu de captures : {w}"));
    }
    let (w, h) = (set.meta.width as usize, set.meta.height as usize);
    let (req_e, req_iso) = (set.meta.exposure_ns_requested, set.meta.iso_requested);
    let mut luma = Vec::new();
    let mut chroma = Vec::new();
    let mut off_target = 0u64;
    for i in first..last {
        let rec = set.frames[i].clone();
        let off = off_target_reason(&rec, req_e, req_iso);
        if let Some(why) = &off {
            off_target += 1;
            if exclude {
                a.skip(&rec, &format!("écartée : {why}"));
                progress(i + 1 - first, last - first);
                continue;
            }
        }
        set.read_luma(i, &mut luma)?;
        let has = set.read_chroma(i, &mut chroma)?;
        a.process(&rec, &luma, w, h, has.then_some(chroma.as_slice()))?;
        progress(i + 1 - first, last - first);
    }
    if off_target > 0 {
        a.warn(format!(
            "{off_target} image(s) hors consigne de pose ou d'ISO (meta.json : pose {:?} ns, \
             ISO {:?}) : {}",
            req_e,
            req_iso,
            if exclude {
                "écartées (--exclude-off-target)"
            } else {
                "ANALYSÉES ; --exclude-off-target pour les écarter"
            }
        ));
    }
    Ok(a.finish())
}

/// Tolérance relative sur la pose effective (le HAL arrondit la pose à la ligne capteur).
pub const EXPOSURE_TOLERANCE: f64 = 0.02;

/// Raison pour laquelle une image s'écarte de la consigne manuelle de `meta.json` (pose à
/// ± 2 %, ISO exact), `None` si conforme ou si la consigne est automatique ou inconnue.
pub fn off_target_reason(
    rec: &FrameRecord,
    exposure_requested: Option<i64>,
    iso_requested: Option<i64>,
) -> Option<String> {
    let mut why = Vec::new();
    if let (Some(req), Some(e)) = (exposure_requested, rec.exposure_ns) {
        if req > 0 && ((e - req) as f64).abs() > EXPOSURE_TOLERANCE * req as f64 {
            why.push(format!("pose {e} ns ≠ {req} ns"));
        }
    }
    if let (Some(req), Some(i)) = (iso_requested, rec.iso) {
        if req > 0 && i != req {
            why.push(format!("ISO {i} ≠ {req}"));
        }
    }
    (!why.is_empty()).then(|| why.join(", "))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn previous_reference_is_bounded_by_time_and_drops() {
        // Défaut de relecture : référence tirée de l'image précédente « à moins de 3 rangs »,
        // pertes et horodatages ignorés. 120 états/s, 30 i/s, 6 images perdues : 9 intervalles
        // de 4 positions = 36 > 32 → la référence doit être refusée.
        let period = 33_333_333i64;
        assert_eq!(
            previous_reference(100, Some(0), Some(7 * period), 1 + 6, 120.0, 1000),
            None
        );
        // Sans perte : prédiction p + Δt·e.
        assert_eq!(
            previous_reference(100, Some(0), Some(period), 1, 120.0, 1000),
            Some(104)
        );
        // Au plus ±16 positions.
        assert_eq!(
            previous_reference(10, Some(0), Some(4 * period), 4, 120.0, 1000),
            Some(26)
        );
        assert_eq!(
            previous_reference(10, Some(0), Some(5 * period), 5, 120.0, 1000),
            None
        );
        // Bouclage du cycle de campagne.
        assert_eq!(
            previous_reference(998, Some(0), Some(period), 1, 120.0, 1000),
            Some(2)
        );
        // Sans horodatage : rangs + pertes déclarées ≤ 3.
        assert_eq!(previous_reference(7, None, None, 2, 120.0, 1000), Some(7));
        assert_eq!(previous_reference(7, None, None, 1 + 6, 120.0, 1000), None);
        // Horodatage qui recule : refus.
        assert_eq!(
            previous_reference(7, Some(period), Some(0), 1, 120.0, 1000),
            None
        );
    }

    #[test]
    fn temporal_order_unwraps_campaign_cycle() {
        assert_eq!(temporal_order(vec![12, 10, 11], 100), vec![10, 11, 12]);
        // Fin de tour (98, 99) puis début du suivant (0, 1).
        assert_eq!(temporal_order(vec![1, 99, 0, 98], 100), vec![98, 99, 0, 1]);
    }

    #[test]
    fn wilson_interval_brackets_the_proportion() {
        let (lo, hi) = wilson95(65, 66);
        assert!(lo < 65.0 / 66.0 && hi > 65.0 / 66.0 && hi <= 1.0);
        assert!(lo > 0.9 && lo < 0.95, "{lo}");
        let (lo, hi) = wilson95(0, 10);
        assert_eq!(lo, 0.0);
        assert!(hi > 0.25 && hi < 0.35, "{hi}");
        assert!(wilson95(0, 0).0.is_nan());
    }

    #[test]
    fn cluster_interval_counts_states_not_blocks() {
        // Défaut de relecture (MODULATIONS.md §6.1, amendement 1) : `bin-c4-rs` à ÷1,5 en
        // SIMULATION, 3 états décodés entiers sur 6 (135 blocs chacun). Wilson par blocs
        // (405/810) donne [0,47 ; 0,53] ; l'unité réelle est l'état : Wilson sur 3/6.
        let all_or_nothing = [
            (135, 135),
            (0, 135),
            (135, 135),
            (0, 135),
            (135, 135),
            (0, 135),
        ];
        let c = cluster_wilson95(&all_or_nothing);
        let (blo, bhi) = wilson95(405, 810);
        assert!(blo > 0.46 && bhi < 0.54, "{blo} {bhi}");
        assert_eq!(c.n_eff, 6.0);
        let (slo, shi) = wilson95(3, 6);
        assert!((c.lo - slo).abs() < 1e-12 && (c.hi - shi).abs() < 1e-12);
        assert!(c.lo < 0.19 && c.hi > 0.81, "{c:?}");
        // Résultat structurel identique dans chaque état (33 blocs sur 540, deux visites) :
        // aucune hétérogénéité observée, l'intervalle par blocs est gardé.
        let structural = [(66, 1080); 6];
        let c = cluster_wilson95(&structural);
        assert_eq!(c.n_eff, 6480.0);
        assert_eq!((c.lo, c.hi), wilson95(396, 6480));
        // Rien de vérifié, ou tout : idem (pas de dispersion observable).
        assert_eq!(cluster_wilson95(&[(0, 135); 6]).n_eff, 810.0);
        assert_eq!(cluster_wilson95(&[(135, 135); 6]).n_eff, 810.0);
        // Dispersion intermédiaire : effectif efficace strictement entre m et Σn, intervalle
        // plus large que par blocs.
        let mixed = [
            (100, 135),
            (60, 135),
            (120, 135),
            (80, 135),
            (135, 135),
            (40, 135),
        ];
        let c = cluster_wilson95(&mixed);
        assert!(c.n_eff > 6.0 && c.n_eff < 810.0, "{c:?}");
        let (blo, bhi) = wilson95(535, 810);
        assert!(c.lo < blo && c.hi > bhi);
        assert!((c.p - 535.0 / 810.0).abs() < 1e-12);
        // Une seule grappe : n_eff = 1 ; aucune : NaN.
        assert_eq!(cluster_wilson95(&[(10, 20)]).n_eff, 1.0);
        assert!(cluster_wilson95(&[]).lo.is_nan());
        assert!(cluster_wilson95(&[(0, 0)]).lo.is_nan());
    }

    #[test]
    fn states_interval_is_conservative_and_cumulates_exactly() {
        // Amendement 3 de MODULATIONS.md §6.1 : 6 états tout ou rien, ou rien du tout (0/3240,
        // SIMULATION §8.7), ne donnent PAS l'intervalle des blocs indépendants.
        let (lo, hi, m) = states_wilson95(&[(0, 540); 6]);
        assert_eq!(m, 6.0);
        assert!(lo.abs() < 1e-12, "{lo}");
        assert!((hi - 0.3903).abs() < 1e-3, "{hi}");
        assert!(cluster_wilson95(&[(0, 540); 6]).hi < 0.002);
        // Résultat structurel identique dans chaque état : Wilson sur 6 états, pas sur 6 480 blocs.
        let (lo, hi, _) = states_wilson95(&[(66, 1080); 6]);
        let (klo, khi) = (
            cluster_wilson95(&[(66, 1080); 6]).lo,
            cluster_wilson95(&[(66, 1080); 6]).hi,
        );
        assert!(lo < klo && hi > khi && hi - lo > 0.3, "{lo} {hi}");
        // Toujours au moins aussi large que l'intervalle de Kish.
        for cl in [
            vec![
                (100u64, 135u64),
                (60, 135),
                (120, 135),
                (80, 135),
                (135, 135),
                (40, 135),
            ],
            vec![(135, 135), (0, 135), (135, 135)],
            vec![(13, 215); 19],
        ] {
            let k = cluster_wilson95(&cl);
            let (lo, hi, _) = states_wilson95(&cl);
            assert!(lo <= k.lo + 1e-12 && hi >= k.hi - 1e-12, "{cl:?}");
        }
        // Cumul de deux répétitions : ne dépend que de Σk, Σn, Σn² (ordre et découpage
        // indifférents) ; deux fois plus d'états resserrent l'intervalle.
        let a = vec![(13u64, 215u64); 19];
        let b: Vec<(u64, u64)> = (0..19)
            .map(|i| (if i < 15 { 26 } else { 13 }, 430))
            .collect();
        let ab: Vec<(u64, u64)> = a.iter().chain(&b).copied().collect();
        let (lo, hi, m) = states_wilson95(&ab);
        let (k, n, n2) = ab.iter().fold((0f64, 0f64, 0f64), |s, &(k, n)| {
            (s.0 + k as f64, s.1 + n as f64, s.2 + (n * n) as f64)
        });
        assert!((m - n * n / n2).abs() < 1e-9);
        let (wlo, whi) = wilson95_eff(k / n, m);
        assert_eq!((lo, hi), (wlo, whi));
        let (alo, ahi, _) = states_wilson95(&a);
        assert!(hi - lo < ahi - alo);
        assert!(states_wilson95(&[]).0.is_nan());
    }

    #[test]
    fn off_target_frames_are_detected() {
        let rec = |e: Option<i64>, iso: Option<i64>| FrameRecord {
            exposure_ns: e,
            iso,
            ..Default::default()
        };
        // Jeu d'émulateur de la relecture : 7 006 415 ns / ISO 100 pour 8 000 000 / 200.
        assert!(
            off_target_reason(&rec(Some(7_006_415), Some(100)), Some(8_000_000), Some(200))
                .is_some()
        );
        assert!(
            off_target_reason(&rec(Some(8_000_000), Some(200)), Some(8_000_000), Some(200))
                .is_none()
        );
        // Arrondi du HAL (< 2 %) toléré ; consigne automatique : rien à vérifier.
        assert!(
            off_target_reason(&rec(Some(7_950_000), Some(200)), Some(8_000_000), Some(200))
                .is_none()
        );
        assert!(off_target_reason(&rec(Some(1), Some(50)), None, None).is_none());
    }

    #[test]
    fn txlog_prolongations_scale_the_time_base() {
        let dir = std::env::temp_dir().join(format!("vqlab-txlog-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("tx_log.jsonl");
        std::fs::write(
            &path,
            concat!(
                "{\"type\":\"start\",\"format\":\"vqlab-txlog-1\"}\n",
                "{\"type\":\"present\",\"present\":0}\n",
                "{\"type\":\"state\",\"cond\":0,\"state\":0,\"hold\":1,\"refreshes_est\":1,\"prolonged\":false,\"frozen_presents\":0}\n",
                "{\"type\":\"state\",\"cond\":0,\"state\":1,\"hold\":1,\"refreshes_est\":2,\"prolonged\":true,\"frozen_presents\":0}\n",
                "{\"type\":\"state\",\"cond\":1,\"state\":0,\"hold\":4,\"refreshes_est\":9,\"prolonged\":false,\"frozen_presents\":5}\n",
            ),
        )
        .unwrap();
        let t = read_txlog(&path).unwrap();
        assert_eq!(t.states, 3);
        let c0 = t.per_cond[&0];
        assert_eq!((c0.states, c0.prolonged), (2, 1));
        assert!((c0.ratio() - 1.5).abs() < 1e-12);
        // Gel de l'auto-test retiré : 9 − 5 = 4 rafraîchissements pour une tenue de 4.
        assert!((t.per_cond[&1].ratio() - 1.0).abs() < 1e-12);
        assert_eq!(t.truncated_excluded, 0);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Relecture de la séance 1 (rapport §4 note ¹, §7) : le dernier état, coupé par `--seconds`
    /// après 3 présentations sur 8, entrait dans le rapport de sa condition et faisait passer
    /// `pam8-c4` sous 1 (0,985 au lieu de 1,023), gonflant ses débits de 3,9 %.
    #[test]
    fn txlog_excludes_the_state_cut_by_the_end_of_emission() {
        let dir = std::env::temp_dir().join(format!("vqlab-txlog-cut-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let state = |cond: u32, s: u32, presents: u32, est: u32, prolonged: bool, extra: &str| {
            format!(
                "{{\"type\":\"state\",\"cond\":{cond},\"state\":{s},\"hold\":8,\"presents\":{presents},\
                 \"refreshes_est\":{est},\"prolonged\":{prolonged},\"frozen_presents\":0{extra}}}\n"
            )
        };
        // Condition 6 : 4 états complets (dont un prolongé d'un rafraîchissement), puis l'état
        // coupé (3 présentations sur 8). Condition 5 : deux états, inchangés.
        let mut text = String::from("{\"type\":\"start\",\"format\":\"vqlab-txlog-1\"}\n");
        text += &state(5, 0, 8, 8, false, "");
        text += &state(5, 1, 9, 9, true, "");
        for s in 0..4 {
            text += &state(6, s, 8, 8 + u32::from(s == 2), s == 2, "");
        }
        let cut = state(6, 4, 3, 3, false, "");
        // Ancien journal (sans drapeau) : seule la position (dernier état, presents < hold) compte.
        let path = dir.join("ancien.jsonl");
        std::fs::write(&path, format!("{text}{cut}{{\"type\":\"end\"}}\n")).unwrap();
        let t = read_txlog(&path).unwrap();
        assert_eq!(t.truncated_excluded, 1);
        assert_eq!(t.states, 6);
        let c6 = t.per_cond[&6];
        assert_eq!((c6.states, c6.prolonged), (4, 1));
        assert!((c6.ratio() - 33.0 / 32.0).abs() < 1e-12, "{}", c6.ratio());
        assert!((t.per_cond[&5].ratio() - 17.0 / 16.0).abs() < 1e-12);
        // Sans la correction : (8 + 8 + 9 + 8 + 3) / (5 × 8) = 0,9 < 1 (durée sous-estimée).
        // Journal récent : drapeau `truncated` (même si l'état n'est pas sur la dernière ligne `state`).
        let path = dir.join("recent.jsonl");
        let flagged = state(6, 4, 3, 3, false, ",\"truncated\":true");
        std::fs::write(&path, format!("{flagged}{text}")).unwrap();
        let t = read_txlog(&path).unwrap();
        assert_eq!((t.truncated_excluded, t.per_cond[&6].states), (1, 4));
        // Un dernier état complet (presents = hold) n'est jamais exclu.
        let path = dir.join("complet.jsonl");
        std::fs::write(&path, &text).unwrap();
        let t = read_txlog(&path).unwrap();
        assert_eq!((t.truncated_excluded, t.per_cond[&6].states), (0, 4));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn blind_two_class_threshold() {
        let mut v: Vec<f64> = (0..100).map(|i| 30.0 + f64::from(i % 7)).collect();
        v.extend((0..50).map(|i| 200.0 + f64::from(i % 5)));
        let t = two_means_f64(&v);
        assert!(t > 40.0 && t < 195.0, "{t}");
    }
}
