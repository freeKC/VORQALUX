//! `vorqalux-lab fast-decode` (ADR 0012, lot L6) : récepteur HORS LIGNE du profil rapide FF1 sur un
//! jeu `vqlab-capture-1` (application de labo, ou caméra synthétique `fast-synth`).
//!
//! Chaîne : lecture en flux du jeu ([`crate::capture`], une image à la fois, mémoire bornée) →
//! `vq_fast::ff1::Ff1Receiver` (front, assemblage, étalonnage aveugle, LDPC) → états décodés →
//! `vq_rx::ff1::Ff1Ingest` (lot L4) → `vq-rx` (manifeste, fontaine, Merkle, SHA-256) → fichier
//! reconstruit, SHA-256 recalculé en relisant le fichier publié et comparé à celui du manifeste
//! (et à `--expect-sha256` s'il est donné).
//!
//! Accord : lancer la commande vaut accord pour écrire dans `--out`, pour UNE session : celle dont
//! le manifeste porte le SHA-256 de `--expect-sha256`, ou l'étiquette de `--tag`, et à défaut de
//! l'une et l'autre le PREMIER manifeste valide rencontré (limite connue : une capture qui commence
//! par une autre émission s'attache alors à celle-ci ; relecture adverse du lot L6). Aucune bascule
//! vers une autre session ; les autres manifestes sont listés (`foreign_manifest_list` : étiquette,
//! SHA-256 du fichier, chunks). L'outil ne fait que LIRE des fichiers : aucune information ne
//! remonte vers l'émetteur, aucun accès réseau.
//!
//! Horodatages : un `sensor_timestamp_ns` qui recule ou saute de plus de [`MAX_TS_JUMP_NS`] par
//! rapport au précédent est remplacé par une estimation (précédent + période) et compté ; toutes
//! les durées sont des différences saturées (aucun débordement, même sur une entrée hostile).
//!
//! Mesures (pour comparer au rejeu du labo et au journal de l'émetteur) : par image
//! (`images.csv` : verrouillage, bandeaux, états attribués, coût du front), par état
//! (`etats.csv` : compteur, observations, blocs décodés / affichés, itérations, coût du LDPC),
//! par code (`codes.csv`), progression du fichier en temps capteur (`progression.csv`),
//! résumé (`summary.txt`, `summary.json`). Débit UTILE de fichier (décision 5 de l'ADR 0012) =
//! octets du fichier ÷ (instant capteur du décodage complet − instant capteur de la première
//! image utile, c'est-à-dire de la première image dont un bandeau porte l'étiquette du fichier).
//! Les durées de calcul sont des durées murales de CE PC (machine éventuellement chargée).
//!
//! Option EXPÉRIMENTALE `--neighbor-eq` (lot L8c, coupée par défaut) : égaliseur à voisinage
//! aveugle avant l'étalonnage (`vq_fast::ff1::neighbor`, réglages du prototype : zones 8 × 5,
//! fenêtre de 8 états) ; valable hors ligne ([`run_with`]) et avec `--realtime`. Option coupée :
//! décodage inchangé au bit près.

use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};
use std::time::Instant;

use serde::Serialize;
use vorqalux_rx::ff1::{
    ff1_limits, BannerError, Ff1CodeSet, Ff1Format, Ff1Header, Ff1Ingest, Ff1IngestStats,
    Ff1Receiver, Ff1ReceiverConfig, FrameInput, NeighborEqConfig, StateDecoded, MAX_RX_WINDOW,
};
use vorqalux_rx::runtime::fast::config::{check_ruler_purity, default_ruler_purity};
use vorqalux_rx::runtime::util::{parse_hex32, parse_tag_hex, TagHexError};
use vq_rx::{ManifestInfo, RxError, RxState};

use crate::capture::{CaptureReader, FrameIssue};
use crate::common::{hex, peak_rss, sha256_file, CliError, IoCtx};
use crate::fasttypes::{parse_on_off, types_csv, TypeLedger, TypeStats, TypesArg};

/// Réserve ε supposée pour le débit NET CALCULÉ (défaut du produit, ADR 0012 décision 4).
pub const NET_EPSILON: f64 = 0.10;

/// Fraction utile d'un symbole (Merkle et arrondi de K, ADR 0012 « Débits visés »).
pub const NET_USEFUL_FRACTION: f64 = 0.998;

/// Saut maximal admis entre deux horodatages capteur successifs (60 s) : au-delà, ou s'il recule,
/// l'horodatage est remplacé par une estimation.
pub const MAX_TS_JUMP_NS: i64 = 60_000_000_000;

/// Durée `b − a` en secondes, sans débordement (différence saturée).
pub(crate) fn secs_between(a: i64, b: i64) -> f64 {
    b.saturating_sub(a) as f64 * 1e-9
}

/// Analyse une étiquette de session (16 chiffres hexadécimaux, 8 octets).
pub fn parse_tag(s: &str) -> Result<[u8; 8], String> {
    let s = s.trim();
    parse_tag_hex(s).map_err(|e| match e {
        TagHexError::Length => format!("étiquette « {s} » : 16 chiffres hexadécimaux attendus"),
        TagHexError::Digit => format!("étiquette « {s} » : caractère non hexadécimal"),
    })
}

/// Verdict final sur le fichier publié (fonction pure, testée) : `sha_out` relu sur disque,
/// `manifest` annoncé par le manifeste confirmé, `expected` donné par `--expect-sha256`. Rend
/// (concordance avec le manifeste, concordance avec l'attendu, statut, motif).
pub fn sha_verdict(
    sha_out: [u8; 32],
    manifest: Option<[u8; 32]>,
    expected: Option<[u8; 32]>,
) -> (bool, Option<bool>, &'static str, &'static str) {
    let sha_match = manifest == Some(sha_out);
    let expected_match = expected.map(|e| e == sha_out);
    let (status, reason) = if !sha_match {
        ("FAIL", "SHA-256 du fichier relu différent du manifeste")
    } else if expected_match == Some(false) {
        ("FAIL", "SHA-256 du fichier différent de --expect-sha256")
    } else {
        ("PASS", "fichier reconstruit, SHA-256 identique")
    };
    (sha_match, expected_match, status, reason)
}

/// Sous-plage d'images (rangs de lignes de `frames.jsonl`), `a..b` (exclusif), `a..=b`, `a..`,
/// `..b`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct FrameRange {
    /// Premier rang lu.
    pub start: u64,
    /// Rang de fin exclu (`None` : jusqu'à la fin).
    pub end: Option<u64>,
}

impl FrameRange {
    /// Analyse `a..b`, `a..=b`, `a..`, `..b`.
    pub fn parse(s: &str) -> Result<FrameRange, String> {
        let (a, b) = s
            .split_once("..")
            .ok_or_else(|| format!("plage « {s} » : forme a..b attendue"))?;
        let num = |t: &str| -> Result<Option<u64>, String> {
            let t = t.trim();
            if t.is_empty() {
                Ok(None)
            } else {
                t.parse()
                    .map(Some)
                    .map_err(|_| format!("plage « {s} » : « {t} » n'est pas un entier"))
            }
        };
        let start = num(a)?.unwrap_or(0);
        let end = match b.strip_prefix('=') {
            Some(b) => num(b)?
                .map(|v| v.checked_add(1).ok_or("borne trop grande"))
                .transpose()?,
            None => num(b)?,
        };
        if end.is_some_and(|e| e <= start) {
            return Err(format!("plage « {s} » vide"));
        }
        Ok(FrameRange { start, end })
    }

    fn contains(&self, r: u64) -> bool {
        r >= self.start && self.end.is_none_or(|e| r < e)
    }
}

/// Analyse un SHA-256 hexadécimal (64 chiffres, minuscules ou majuscules), par la règle du
/// runtime de réception (`parse_hex32`) : un caractère non ASCII ou un « + » est refusé.
pub fn parse_sha256(s: &str) -> Result<[u8; 32], String> {
    let s = s.trim();
    if s.len() != 64 {
        return Err(format!(
            "SHA-256 « {s} » : 64 chiffres hexadécimaux attendus"
        ));
    }
    parse_hex32(s).ok_or_else(|| format!("SHA-256 « {s} » : caractère non hexadécimal"))
}

/// Analyse `--ruler-purity` (REC-H-01) : nombre décimal lu directement en `f32`, fini, de 0.50
/// à 1.00 (règle du runtime de réception, `check_ruler_purity`).
pub fn parse_ruler_purity(s: &str) -> Result<f32, String> {
    let v: f32 = s
        .trim()
        .parse()
        .map_err(|_| format!("« {s} » : nombre décimal de 0.50 à 1.00 attendu"))?;
    check_ruler_purity(v)?;
    Ok(v)
}

/// Options de [`run`].
#[derive(Debug, Clone)]
pub struct FastDecodeOptions {
    /// Jeu `vqlab-capture-1`.
    pub capture: PathBuf,
    /// Répertoire de sortie (magasin `vq-rx` dans `store/`, fichier reconstruit).
    pub out: PathBuf,
    /// Répertoire des CSV et du résumé (défaut : `<out>/rapport`).
    pub report: Option<PathBuf>,
    /// Admet les codes EXPÉRIMENTAUX 4 à 6 (option de labo).
    pub experimental_codes: bool,
    /// SHA-256 attendu du fichier : seul le manifeste qui porte cette empreinte est confirmé.
    pub expect_sha256: Option<[u8; 32]>,
    /// Étiquette de la session à recevoir (seul son manifeste est confirmé).
    pub tag: Option<[u8; 8]>,
    /// Sous-plage d'images.
    pub frames: Option<FrameRange>,
    /// Arrête la lecture dès le fichier complet (sinon, toute la capture est décodée pour les
    /// statistiques de blocs et d'états).
    pub stop_when_complete: bool,
    /// Remplace un magasin `<out>/store` existant.
    pub force: bool,
    /// Ligne de progression toutes les N images (0 : aucune).
    pub progress_every: u64,
    /// Pureté minimale des règles latérales d'une rangée propre (`--ruler-purity`, REC-H-01),
    /// hors ligne et avec `--realtime` ; `None` : défaut du récepteur FF1 (0.70,
    /// `FF1_RULER_PURITY`).
    pub ruler_purity: Option<f32>,
}

/// Options du décodage hors ligne seul : révision FF1-H (sessions à types mêlés, lot A5) : types
/// décodés, politique de saut, reprise d'un magasin ; relevé par bloc (`--blocks-csv`). Le
/// défaut (tous les types, politique coupée, magasin neuf, sans relevé) est le décodage d'avant
/// le lot.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FastDecodeTypes {
    /// `--types` : les observations des autres types sont écartées avant démodulation.
    pub types: TypesArg,
    /// `--skip-policy on` : politique de saut sans retour (coupée hors ligne par défaut, pour
    /// que le rapport par type d'une séance soit complet).
    pub skip_policy: bool,
    /// `--resume` : rouvre le magasin `<out>/store` d'une capture précédente au lieu de le
    /// refuser (exige `--expect-sha256` ou `--tag` ; incompatible avec `--force`).
    pub resume: bool,
    /// `--blocks-csv` : écrit [`BLOCKS_CSV`] (une ligne par bloc affiché), coupé par défaut.
    pub blocks_csv: bool,
}

/// Fichier de `<out>` qui garde, d'une capture à l'autre, les durées de capture décodées dans
/// le même magasin (débit sur le temps de capture cumulé, `--resume`).
pub const RESUME_FILE: &str = "reprise.json";

/// Captures gardées au plus dans [`RESUME_FILE`].
const RESUME_MAX_CAPTURES: usize = 64;

/// Une capture décodée dans un magasin ([`RESUME_FILE`]).
#[derive(Debug, Clone, PartialEq, Serialize, serde::Deserialize)]
pub struct ResumeCapture {
    /// Jeu lu.
    pub capture: String,
    /// Fichier visé par cette capture (`sha256:<hex>` de `--expect-sha256`, sinon
    /// `tag:<hex>` de `--tag`) ; seules les captures du MÊME fichier entrent dans le temps de
    /// capture cumulé (relecture A5). Absent : capture d'un fichier inconnu, jamais cumulée.
    #[serde(default)]
    pub file: Option<String>,
    /// Secondes capteur comptées : de la première image utile (sinon de la première image) au
    /// fichier complet (sinon à la dernière image).
    pub seconds: f64,
    /// Fichier complet à la fin de cette capture.
    pub complete: bool,
}

/// Reprise d'un magasin (`--resume`).
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct ResumeInfo {
    /// Session persistée reprise à l'ouverture (même fichier) ; `false` : aucune session de ce
    /// fichier dans le magasin, elle sera créée au premier manifeste.
    pub session_resumed: bool,
    /// Chunks déjà vérifiés (fragments complets) à la reprise.
    pub chunks_verified_before: u32,
    /// Chunks partiels (symboles et fragments persistés) à la reprise.
    pub chunks_partial_before: u32,
    /// Octets du fichier déjà vérifiés à la reprise.
    pub verified_bytes_before: u64,
    /// Octets du magasin temporaire (symboles et fragments des chunks non vérifiés) à la
    /// reprise.
    pub temp_bytes_before: u64,
    /// Captures précédentes du MÊME fichier décodées dans ce magasin ([`RESUME_FILE`]) ;
    /// 0 si aucune session de ce fichier n'est reprise.
    pub captures_before: usize,
    /// Leurs secondes capteur cumulées.
    pub seconds_before: f64,
    /// Secondes capteur cumulées, cette capture comprise.
    pub seconds_cumulative: f64,
    /// Débit UTILE de fichier sur le temps de capture cumulé (Kio/s), si le fichier est
    /// complet.
    pub useful_kio_s_cumulative: Option<f64>,
}

/// Identité du fichier visé, écrite dans [`RESUME_FILE`] : `sha256:<hex>` de
/// `--expect-sha256`, sinon `tag:<hex>` de `--tag`.
fn resume_file_key(sha: Option<[u8; 32]>, tag: Option<[u8; 8]>) -> Option<String> {
    match (sha, tag) {
        (Some(s), _) => Some(format!("sha256:{}", hex(&s))),
        (None, Some(t)) => Some(format!("tag:{}", hex(&t))),
        (None, None) => None,
    }
}

/// Lit [`RESUME_FILE`] (fichier écrit par cet outil ; illisible ou trop gros : ignoré).
fn read_resume_file(out: &Path) -> Vec<ResumeCapture> {
    let p = out.join(RESUME_FILE);
    match fs::metadata(&p) {
        Ok(m) if m.len() <= 1 << 20 => {}
        _ => return Vec::new(),
    }
    let Ok(bytes) = fs::read(&p) else {
        return Vec::new();
    };
    let v: serde_json::Value = serde_json::from_slice(&bytes).unwrap_or_default();
    let mut caps: Vec<ResumeCapture> = v
        .get("captures")
        .cloned()
        .and_then(|c| serde_json::from_value(c).ok())
        .unwrap_or_default();
    caps.retain(|c| c.seconds.is_finite() && c.seconds >= 0.0);
    let n = caps.len().saturating_sub(RESUME_MAX_CAPTURES);
    caps.drain(..n);
    caps
}

/// Réglages FF1 sérialisables (copie de `Ff1Format`, qui ne dépend pas de serde).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct FormatInfo {
    /// Largeur de l'écran.
    pub width: u16,
    /// Hauteur.
    pub height: u16,
    /// Module M.
    pub module: u8,
    /// Cellule (px).
    pub cell_px: u8,
    /// Identifiant de code.
    pub code: u8,
}

impl From<Ff1Format> for FormatInfo {
    fn from(f: Ff1Format) -> FormatInfo {
        FormatInfo {
            width: f.width,
            height: f.height,
            module: f.module,
            cell_px: f.cell_px,
            code: f.code,
        }
    }
}

impl From<FormatInfo> for Ff1Format {
    fn from(f: FormatInfo) -> Ff1Format {
        Ff1Format {
            width: f.width,
            height: f.height,
            module: f.module,
            cell_px: f.cell_px,
            code: f.code,
        }
    }
}

/// Statistiques par identifiant de code.
#[derive(Debug, Clone, Default, Serialize)]
pub struct CodeStats {
    /// Identifiant de code.
    pub code: u8,
    /// États décodés.
    pub states: u64,
    /// Blocs affichés de ces états.
    pub blocks: u64,
    /// Blocs décodés (charge rendue, CRC juste).
    pub decoded: u64,
    /// Non convergés.
    pub not_converged: u64,
    /// CRC en défaut après convergence.
    pub crc_failed: u64,
    /// Entièrement effacés (aucune cellule observée).
    pub erased: u64,
    /// Rejetés après CRC juste (en-tête mal formé).
    pub rejected_header: u64,
    /// Itérations cumulées (blocs tentés).
    pub iterations: u64,
    /// Itérations maximales.
    pub iterations_max: u32,
}

/// Statistiques de durées (ms).
#[derive(Debug, Clone, Default, Serialize)]
pub struct MsStats {
    /// Échantillons.
    pub n: usize,
    /// Moyenne.
    pub mean: f64,
    /// Médiane.
    pub p50: f64,
    /// 95ᵉ centile.
    pub p95: f64,
    /// Maximum.
    pub max: f64,
}

impl MsStats {
    fn of(v: &mut [f64]) -> MsStats {
        if v.is_empty() {
            return MsStats::default();
        }
        v.sort_by(f64::total_cmp);
        let q = |p: f64| v[((v.len() - 1) as f64 * p).round() as usize];
        MsStats {
            n: v.len(),
            mean: v.iter().sum::<f64>() / v.len() as f64,
            p50: q(0.5),
            p95: q(0.95),
            max: v[v.len() - 1],
        }
    }
}

/// Coûts de calcul mesurés sur ce PC (horloge murale).
#[derive(Debug, Clone, Default, Serialize)]
pub struct Timing {
    /// Fils du pool rayon utilisé.
    pub threads: usize,
    /// Lecture d'une image (E/S disque).
    pub read_ms: MsStats,
    /// Front par image (marqueurs, bandeaux, règles, recalage, échantillonnage, égalisation).
    pub front_ms: MsStats,
    /// Moyennes par étape du front : marqueurs, bandeaux, règles, recalage, échantillonnage,
    /// égalisation.
    pub front_stage_mean_ms: [f64; 6],
    /// Appel complet `push_frame` (front + décodage des états clos par l'image).
    pub push_ms: MsStats,
    /// Décodage LDPC d'un état (lots de 16, mur).
    pub ldpc_ms: MsStats,
    /// Étalonnage + π⁻¹ + débrouillage d'un état.
    pub calib_deint_ms: MsStats,
    /// Ingestion `vq-rx` d'un état (manifeste, symboles, décodage RaptorQ, journal).
    pub ingest_ms: MsStats,
    /// Images traitées par seconde (lecture comprise).
    pub frames_per_s: f64,
    /// États par seconde que le LDPC seul tiendrait (1000 / moyenne de `ldpc_ms`).
    pub ldpc_states_per_s: f64,
    /// Durée totale (s).
    pub wall_s: f64,
}

/// Rapport de `fast-decode`.
#[derive(Debug, Clone, Default, Serialize)]
pub struct FastDecodeReport {
    /// Nature du résultat.
    pub nature: String,
    /// PASS, FAIL, INCOMPLETE, REFUSED, NOTHING_RECEIVED.
    pub status: String,
    /// Motif du statut.
    pub reason: String,
    /// Jeu lu.
    pub capture: String,
    /// Dimensions du plan Y.
    pub width: usize,
    /// Hauteur.
    pub height: usize,
    /// `frame_count` de meta.json.
    pub frame_count_meta: Option<u64>,
    /// Lignes de `frames.jsonl` lues (illisibles comprises).
    pub lines: u64,
    /// Lignes illisibles.
    pub bad_lines: u64,
    /// Lignes dont `index` diffère du rang.
    pub index_mismatches: u64,
    /// Images hors de `--frames`.
    pub frames_skipped: u64,
    /// Images décodées.
    pub frames: u64,
    /// Jeu tronqué (message), lecture arrêtée.
    pub truncated: Option<String>,
    /// Somme des `dropped_before` des images lues.
    pub dropped_before_total: u64,
    /// Images sans horodatage capteur (horodatage estimé par la cadence).
    pub frames_without_timestamp: u64,
    /// Horodatages qui reculaient ou sautaient de plus de 60 s, remplacés par une estimation.
    pub timestamps_replaced: u64,
    /// Images sautées : `luma_offset` hors de `luma.raw` alors que la suite du jeu y est encore
    /// (ligne corrompue, pas une troncature).
    pub frames_bad_offset: u64,
    /// Images verrouillées.
    pub frames_locked: u64,
    /// Images avec au moins un bandeau lu.
    pub frames_banner: u64,
    /// Images avec les deux bandeaux lus.
    pub frames_both_banners: u64,
    /// Bandeaux refusés (illisibles, autre version…).
    pub banner_errors: u64,
    /// Images ayant fourni au moins une observation d'état.
    pub frames_with_observations: u64,
    /// Époques du récepteur.
    pub epochs: u32,
    /// États abandonnés (changements d'époque).
    pub states_abandoned: usize,
    /// États décodés (toutes sessions).
    pub states_decoded: u64,
    /// États décodés en mode mire.
    pub states_mire: u64,
    /// Format FF1 de la session du fichier (dernier bandeau lu sinon).
    pub format: Option<FormatInfo>,
    /// Étiquette du fichier (hex).
    pub tag: Option<String>,
    /// Compteurs du premier et du dernier état décodé de la session du fichier.
    pub counter_first: Option<u32>,
    /// Dernier compteur.
    pub counter_last: Option<u32>,
    /// États de la session du fichier jamais décodés entre le premier et le dernier.
    pub states_missing: u64,
    /// Observations (images) moyennes par état décodé.
    pub observations_per_state: f64,
    /// Par code.
    pub codes: Vec<CodeStats>,
    /// Blocs affichés des états décodés (toutes sessions).
    pub blocks_shown: u64,
    /// Blocs décodés.
    pub blocks_decoded: u64,
    /// Taux de blocs perdus dans les états décodés.
    pub block_loss: f64,
    /// Taux de blocs perdus en comptant les états jamais décodés de la session du fichier.
    pub block_loss_with_missing_states: f64,
    /// Ingestion FF1.
    pub ingest: Ff1IngestStats,
    /// Règle de choix de la session : `--expect-sha256`, `--tag` ou premier manifeste.
    pub session_selection: String,
    /// Manifestes valides autres que celui retenu (non confirmés).
    pub foreign_manifests: u64,
    /// Ces manifestes (64 au plus) : étiquette, SHA-256 du fichier, taille, chunks.
    pub foreign_manifest_list: Vec<ForeignManifest>,
    /// Taille du fichier (manifeste).
    pub file_size: Option<u64>,
    /// Chunks du fichier.
    pub chunk_count: Option<u32>,
    /// Chunks vérifiés.
    pub chunks_verified: u32,
    /// Instant capteur de la première image lue (ns).
    pub t_first_frame_ns: Option<i64>,
    /// Instant capteur de la première image utile (bandeau portant l'étiquette du fichier).
    pub t_first_useful_ns: Option<i64>,
    /// Instant capteur de l'image dont l'état a apporté le manifeste confirmé.
    pub t_manifest_ns: Option<i64>,
    /// Instant capteur du décodage complet (image dont le traitement a vérifié le dernier
    /// chunk).
    pub t_complete_ns: Option<i64>,
    /// Décodage complet obtenu seulement à la clôture des états en fin de capture.
    pub complete_at_flush: bool,
    /// Secondes capteur de la première image utile au décodage complet.
    pub seconds_useful_to_complete: Option<f64>,
    /// Secondes capteur de la première image au décodage complet.
    pub seconds_first_to_complete: Option<f64>,
    /// Débit UTILE de fichier (Kio/s) : octets ÷ (complet − première image utile).
    pub useful_kio_s: Option<f64>,
    /// Même débit compté depuis la première image de la capture.
    pub useful_kio_s_from_first_frame: Option<f64>,
    /// Symboles neufs (de 256 o) livrés à la fontaine avant le décodage complet.
    pub new_symbols_to_complete: u64,
    /// Débit de symboles neufs en régime établi (Kio/s, de 10 % à 90 % des symboles neufs).
    pub steady_new_symbols_kio_s: Option<f64>,
    /// Cadence d'états mesurée (pente compteur / horodatage capteur des bandeaux du fichier).
    pub states_per_s: Option<f64>,
    /// Symboles de données par état du format.
    pub data_symbols_per_state: Option<usize>,
    /// Débit NET CALCULÉ à la cadence mesurée, ε = 10 %, fraction utile 0,998 (Kio/s).
    pub net_calc_kio_s: Option<f64>,
    /// Débit brut de symboles à la cadence mesurée, sans réserve (Kio/s).
    pub raw_calc_kio_s: Option<f64>,
    /// Fichier reconstruit.
    pub final_path: Option<String>,
    /// SHA-256 recalculé en relisant le fichier publié.
    pub sha256_out: Option<String>,
    /// SHA-256 annoncé par le manifeste.
    pub sha256_manifest: Option<String>,
    /// SHA-256 attendu (`--expect-sha256`).
    pub sha256_expected: Option<String>,
    /// Fichier relu = manifeste.
    pub sha_match: Option<bool>,
    /// Fichier relu = attendu.
    pub expected_match: Option<bool>,
    /// Coûts de calcul.
    pub timing: Timing,
    /// Pic de mémoire estimé par `vq-rx` (octets, relevé après chaque image).
    pub rx_peak_memory_bytes: u64,
    /// Pic de mémoire résidente du processus (octets), si la plateforme le donne.
    pub peak_rss_bytes: Option<u64>,
    /// Avertissements.
    pub warnings: Vec<String>,
    /// Répertoire des CSV.
    pub report_dir: String,
    /// Égaliseur à voisinage (option EXPÉRIMENTALE `--neighbor-eq`, lot L8c) activé.
    pub neighbor_eq: bool,
    /// `--types` (révision FF1-H § 4.6).
    pub type_filter: String,
    /// `--skip-policy on`.
    pub skip_policy: bool,
    /// `--ruler-purity`, seulement si la valeur diffère du défaut du récepteur FF1 (0.70 ; 0.95
    /// donné est donc écrit) : absent du JSON sinon.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ruler_purity: Option<f32>,
    /// `--blocks-csv` : relevé par bloc écrit ; absent du JSON sinon.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub blocks_csv: bool,
    /// Session du fichier à types mêlés (bandeaux à `FLAG_MIXED`).
    pub mixed: bool,
    /// Période de la table `T` apprise (session mêlée).
    pub period: Option<u32>,
    /// Rapport par type de la session du fichier (`types.csv`).
    pub types: Vec<TypeStats>,
    /// Premier et dernier compteurs lus dans les bandeaux de la session du fichier (bornes des
    /// états affichés de `types.csv`).
    pub banner_counters: Option<(u32, u32)>,
    /// Échantillons de règle propres d'états sans type connu (`rangees_sans_type`).
    pub untyped_rows: u64,
    /// Échantillons de règle propres d'états au type contesté.
    pub contested_rows: u64,
    /// Bandeaux dont le type contredit la table `T` (`conflits_type`).
    pub type_conflicts: u64,
    /// Bandeaux refusés : septième type distinct (`TypesEnTrop`).
    pub types_refused: u64,
    /// Observations refusées par l'assemblage : autre type que l'état ouvert.
    pub mixed_type_observations: u64,
    /// Session mêlée : états clos sans géométrie de leur type (non décodés ; relecture A5).
    pub states_without_geometry: u64,
    /// Reprise d'un magasin (`--resume`).
    pub resume: Option<ResumeInfo>,
}

/// Code court d'un refus de bandeau (CSV).
fn banner_error_code(e: &BannerError) -> &'static str {
    match e {
        BannerError::Unreadable => "illisible",
        BannerError::Foreign(_) => "autre_version",
        BannerError::ReservedFlags(_) => "drapeaux",
        BannerError::MireWithTag => "mire_etiquette",
        BannerError::Format(_) => "format",
    }
}

/// Manifeste valide non retenu (autre session).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ForeignManifest {
    /// Étiquette (hex).
    pub tag: String,
    /// SHA-256 du fichier annoncé (hex).
    pub file_sha256: String,
    /// Taille annoncée.
    pub file_size: u64,
    /// Chunks.
    pub chunk_count: u32,
    /// Pourquoi il n'a pas été retenu.
    pub reason: String,
}

/// Choix de la session à confirmer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Selector {
    /// Premier manifeste valide (aucun critère donné).
    First,
    /// Manifeste portant ce SHA-256 de fichier.
    Sha([u8; 32]),
    /// Manifeste de cette étiquette.
    Tag([u8; 8]),
}

impl Selector {
    pub(crate) fn name(self) -> &'static str {
        match self {
            Selector::First => "premier manifeste valide (ni --expect-sha256 ni --tag)",
            Selector::Sha(_) => "--expect-sha256",
            Selector::Tag(_) => "--tag",
        }
    }

    fn accepts(self, m: &ManifestInfo) -> bool {
        match self {
            Selector::First => true,
            Selector::Sha(s) => m.file_sha256 == s,
            Selector::Tag(t) => m.tag == t,
        }
    }
}

/// Une session vue (étiquette) : premier instant d'un bandeau, pente des compteurs.
#[derive(Debug, Clone, Copy)]
pub(crate) struct TagSeen {
    pub(crate) tag: [u8; 8],
    pub(crate) first_t: i64,
    pub(crate) first_counter: u32,
    pub(crate) last_t: i64,
    pub(crate) last_counter: u32,
}

/// Échantillon de progression.
#[derive(Debug, Clone, Copy)]
struct ProgressSample {
    t: i64,
    new_symbols: u64,
}

/// En-tête de `etats.csv` (session à un type ; en session mêlée, colonne `type` en dernier).
const STATES_CSV_HEADER: &str = "compteur,epoque,code,mire,etiquette,images,cellules_observees,\
cellules,references_accord,blocs,decodes,non_convergents,crc_faux,effaces,entete_rejete,\
iterations_moyennes,iterations_max,etalonnage_ms,desentrelacement_ms,ldpc_ms,blocs_acceptes,\
blocs_refuses,symboles_neufs,ingestion_ms,ts_cloture_ns,chunks_verifies";

/// Lignes de `etats.csv` en cours d'écriture : chaque ligne porte le type de son état en
/// dernier champ ; [`Csvs::finish`] ne le garde que si la capture contient une session mêlée
/// (session à un type : fichier identique octet pour octet à celui d'avant le lot A5).
const STATES_PARTIAL: &str = "etats.csv.partiel";

/// Relevé par bloc (`--blocks-csv`, outil de mesure d'ACC-03), écrit dans le dossier du rapport.
pub const BLOCKS_CSV: &str = "blocs.csv";

/// En-tête de [`BLOCKS_CSV`].
pub const BLOCKS_CSV_HEADER: &str = "compteur,epoque,type,rang,issue,iterations,\
cellules_reference,references_accord,iterations_etat";

/// Lignes de [`BLOCKS_CSV`] d'un état : une par bloc affiché, par rang croissant. Un bloc décodé
/// porte l'issue `decode` et ses itérations LDPC. L'API publique de `vq-fast` ne rend, bloc par
/// bloc, ni l'issue ni les itérations des autres blocs (seulement leurs comptes par état) : leur
/// issue n'est écrite que si l'état n'a qu'une sorte d'échec (`non_convergent`, `crc_faux`,
/// `efface`, `entete_rejete`), sinon `autre`, et leurs itérations restent vides. Par état :
/// cellules de référence observées, cellules de référence en accord, itérations cumulées des
/// blocs tentés (`iterations_etat`, d'où se déduisent celles des blocs non décodés).
fn write_block_lines(w: &mut impl Write, st: &StateDecoded) -> std::io::Result<()> {
    let r = &st.report;
    let mut failures = [
        (r.lost_not_converged, "non_convergent"),
        (r.lost_crc, "crc_faux"),
        (r.lost_erased, "efface"),
        (r.rejected_header, "entete_rejete"),
    ]
    .into_iter()
    .filter(|(n, _)| *n > 0);
    let failed = match (failures.next(), failures.next()) {
        (Some((_, k)), None) => k,
        _ => "autre",
    };
    let kind = st.session.kind();
    let mut decoded = st.blocks.iter().peekable();
    for j in 0..r.blocks {
        let (issue, iterations) = match decoded.next_if(|b| b.index == j) {
            Some(b) => ("decode", b.iterations.to_string()),
            None => (failed, String::new()),
        };
        writeln!(
            w,
            "{},{},{kind},{j},{issue},{iterations},{},{},{}",
            r.counter, r.epoch, r.reference_cells, r.reference_agreeing, r.iterations
        )?;
    }
    Ok(())
}

struct Csvs {
    dir: PathBuf,
    frames: BufWriter<File>,
    states: BufWriter<File>,
    progress: BufWriter<File>,
    /// [`BLOCKS_CSV`] (`--blocks-csv`).
    blocks: Option<BufWriter<File>>,
}

impl Csvs {
    fn create(dir: &Path) -> Result<Csvs, CliError> {
        fs::create_dir_all(dir).ctx(format!("création de {}", dir.display()))?;
        let f = |n: &str, head: Option<&str>| -> Result<BufWriter<File>, CliError> {
            let p = dir.join(n);
            let mut w =
                BufWriter::new(File::create(&p).ctx(format!("création de {}", p.display()))?);
            if let Some(head) = head {
                writeln!(w, "{head}").ctx(format!("écriture de {}", p.display()))?;
            }
            Ok(w)
        };
        Ok(Csvs {
            dir: dir.to_path_buf(),
            frames: f(
                "images.csv",
                Some(
                    "rang,index,ts_ns,t_s,dropped_before,invalide,verrouillee,marqueurs,echelle,rms_px,\
                 bandeau_haut,bandeau_bas,nouvelle_session,amorcage,identifiee_par_precedente,\
                 rangees_propres,etats_attribues,cellules_observees,etats_clos,blocs_decodes,\
                 front_ms,marqueurs_ms,bandeaux_ms,regles_ms,recalage_ms,echantillonnage_ms,\
                 egalisation_ms,push_ms,lecture_ms",
                ),
            )?,
            states: f(STATES_PARTIAL, None)?,
            progress: f(
                "progression.csv",
                Some(
                    "rang,ts_ns,t_s,etats_decodes,blocs_decodes,symboles_neufs,chunks_verifies,\
                 octets_verifies",
                ),
            )?,
            blocks: None,
        })
    }

    /// Ouvre [`BLOCKS_CSV`] (en-tête écrit).
    fn open_blocks(&mut self) -> Result<(), CliError> {
        let p = self.dir.join(BLOCKS_CSV);
        let mut w = BufWriter::new(File::create(&p).ctx(format!("création de {}", p.display()))?);
        writeln!(w, "{BLOCKS_CSV_HEADER}").ctx(format!("écriture de {}", p.display()))?;
        self.blocks = Some(w);
        Ok(())
    }

    fn flush(&mut self) -> Result<(), CliError> {
        self.frames.flush().ctx("écriture de images.csv")?;
        self.states.flush().ctx("écriture de etats.csv")?;
        if let Some(b) = self.blocks.as_mut() {
            b.flush().ctx("écriture de blocs.csv")?;
        }
        self.progress.flush().ctx("écriture de progression.csv")
    }

    /// Écrit `etats.csv` : en-tête, puis les lignes en cours, avec leur colonne `type` si
    /// `mixed`, sans elle sinon.
    fn finish(mut self, mixed: bool) -> Result<(), CliError> {
        use std::io::BufRead;
        self.flush()?;
        // Fichiers fermés avant la relecture et la suppression (Windows refuse de supprimer un
        // fichier ouvert).
        let Csvs {
            dir,
            frames,
            states,
            progress,
            blocks,
        } = self;
        drop((frames, states, progress, blocks));
        let part = dir.join(STATES_PARTIAL);
        let out = dir.join("etats.csv");
        let mut w =
            BufWriter::new(File::create(&out).ctx(format!("création de {}", out.display()))?);
        let head = if mixed {
            format!("{STATES_CSV_HEADER},type")
        } else {
            STATES_CSV_HEADER.to_string()
        };
        writeln!(w, "{head}").ctx("écriture de etats.csv")?;
        let r = std::io::BufReader::new(
            File::open(&part).ctx(format!("lecture de {}", part.display()))?,
        );
        for line in r.lines() {
            let line = line.ctx("lecture de etats.csv.partiel")?;
            let line = if mixed {
                line.as_str()
            } else {
                line.rsplit_once(',').map_or(line.as_str(), |(a, _)| a)
            };
            writeln!(w, "{line}").ctx("écriture de etats.csv")?;
        }
        w.flush().ctx("écriture de etats.csv")?;
        fs::remove_file(&part).ctx(format!("suppression de {}", part.display()))
    }
}

/// Partie réception : ingestion, accord, finalisation.
pub(crate) struct RxSide {
    pub(crate) ingest: Ff1Ingest,
    pub(crate) selector: Selector,
    pub(crate) confirmed: Option<ManifestInfo>,
    pub(crate) foreign: Vec<([u8; 32], ForeignManifest)>,
    pub(crate) refusal: Option<String>,
    pub(crate) complete: bool,
    pub(crate) finalized: Option<vq_rx::FinalFile>,
}

impl RxSide {
    fn note_foreign(&mut self, pm: &ManifestInfo, reason: &str) {
        if self.foreign.iter().any(|(id, _)| *id == pm.manifest_id) || self.foreign.len() >= 64 {
            return;
        }
        self.foreign.push((
            pm.manifest_id,
            ForeignManifest {
                tag: hex(&pm.tag),
                file_sha256: hex(&pm.file_sha256),
                file_size: pm.file_size,
                chunk_count: pm.chunk_count,
                reason: reason.into(),
            },
        ));
    }

    /// Accord : le manifeste choisi par [`Selector`] seulement (le premier valide si aucun
    /// critère n'est donné) ; les autres sont listés.
    pub(crate) fn confirm_pending(&mut self) -> Result<bool, CliError> {
        let Some(pm) = self.ingest.receiver().pending_manifest() else {
            return Ok(false);
        };
        match &self.confirmed {
            Some(c) if c.manifest_id == pm.manifest_id => Ok(false),
            Some(_) => {
                self.note_foreign(&pm, "une autre session est déjà retenue");
                Ok(false)
            }
            None if !self.selector.accepts(&pm) => {
                let why = match self.selector {
                    Selector::Sha(_) => "SHA-256 du fichier différent de --expect-sha256",
                    Selector::Tag(_) => "étiquette différente de --tag",
                    Selector::First => "non retenu",
                };
                self.note_foreign(&pm, why);
                Ok(false)
            }
            None => match self.ingest.receiver_mut().confirm(pm.manifest_id) {
                Ok(()) => {
                    self.confirmed = Some(pm);
                    Ok(true)
                }
                Err(e @ (RxError::FileTooLarge { .. } | RxError::InsufficientStorage { .. })) => {
                    if self.refusal.is_none() {
                        self.refusal = Some(format!("manifeste refusé : {e}"));
                    }
                    self.note_foreign(&pm, "manifeste refusé (taille ou place disque)");
                    Ok(false)
                }
                Err(e) => Err(e.into()),
            },
        }
    }

    pub(crate) fn verified(&self) -> u32 {
        self.ingest.receiver().chunk_counts().verified
    }
}

fn ms_since(t: Instant) -> f64 {
    t.elapsed().as_secs_f64() * 1e3
}

/// Exécute `fast-decode` ; `progress` reçoit les lignes de progression.
pub fn run(o: &FastDecodeOptions, progress: &mut dyn Write) -> Result<FastDecodeReport, CliError> {
    run_with(o, None, progress)
}

/// Comme [`run`], avec l'égaliseur à voisinage `neighbor_eq` (option EXPÉRIMENTALE
/// `--neighbor-eq`, lot L8c ; `None` : [`run`]).
pub fn run_with(
    o: &FastDecodeOptions,
    neighbor_eq: Option<NeighborEqConfig>,
    progress: &mut dyn Write,
) -> Result<FastDecodeReport, CliError> {
    run_typed(o, &FastDecodeTypes::default(), neighbor_eq, progress)
}

/// Comme [`run_with`], avec les options de la révision FF1-H (lot A5) : `--types`,
/// `--skip-policy`, `--resume` ([`FastDecodeTypes`] ; défaut : [`run_with`]).
pub fn run_typed(
    o: &FastDecodeOptions,
    t: &FastDecodeTypes,
    neighbor_eq: Option<NeighborEqConfig>,
    progress: &mut dyn Write,
) -> Result<FastDecodeReport, CliError> {
    if neighbor_eq.is_some_and(|n| !n.is_valid()) {
        return Err(CliError::Usage(
            "égaliseur à voisinage : réglages invalides".into(),
        ));
    }
    if let Some(p) = o.ruler_purity {
        check_ruler_purity(p).map_err(|e| CliError::Usage(format!("--ruler-purity : {e}")))?;
    }
    if t.resume && o.force {
        return Err(CliError::Usage(
            "--resume et --force sont incompatibles (reprendre ou remplacer le magasin)".into(),
        ));
    }
    if t.resume && o.expect_sha256.is_none() && o.tag.is_none() {
        return Err(CliError::Usage(
            "--resume exige --expect-sha256 ou --tag (un magasin repris doit être celui du \
             même fichier)"
                .into(),
        ));
    }
    let t_wall = Instant::now();
    let codes = if o.experimental_codes {
        Ff1CodeSet::WithExperimental
    } else {
        Ff1CodeSet::Decided
    };
    let type_filter = t.types.filter(codes).map_err(CliError::Usage)?;
    let mut reader = CaptureReader::open(&o.capture)?;
    let mut rep = FastDecodeReport {
        nature: "REJEU hors ligne d'un jeu de capture (si le jeu vient de fast-synth : \
                 SIMULATION, caméra synthétique, pas une mesure)"
            .into(),
        capture: o.capture.display().to_string(),
        width: reader.meta.width,
        height: reader.meta.height,
        frame_count_meta: reader.meta.frame_count,
        neighbor_eq: neighbor_eq.is_some(),
        type_filter: t.types.label(),
        skip_policy: t.skip_policy,
        ruler_purity: o
            .ruler_purity
            .filter(|p| p.to_bits() != default_ruler_purity().to_bits()),
        blocks_csv: t.blocks_csv,
        ..FastDecodeReport::default()
    };
    if let Some(n) = reader.meta.frame_count {
        let plane = reader.plane_len() as u64;
        if n.checked_mul(plane).is_some_and(|b| b > reader.luma_len()) {
            rep.warnings.push(format!(
                "luma.raw ({} octets) plus court que frame_count × plan ({n} × {plane}) : jeu tronqué",
                reader.luma_len()
            ));
        }
    }
    fs::create_dir_all(&o.out).ctx(format!("création de {}", o.out.display()))?;
    let store = o.out.join("store");
    if store.exists() && !t.resume {
        if o.force {
            fs::remove_dir_all(&store).ctx(format!("suppression de {}", store.display()))?;
        } else {
            return Err(CliError::Usage(format!(
                "{} existe déjà (décodage précédent) : --force pour le remplacer, --resume pour \
                 le reprendre, ou un autre --out",
                store.display()
            )));
        }
    }
    let report_dir = o.report.clone().unwrap_or_else(|| o.out.join("rapport"));
    rep.report_dir = report_dir.display().to_string();
    let mut csv = Csvs::create(&report_dir)?;
    if t.blocks_csv {
        csv.open_blocks()?;
    }
    let mut rx = vq_rx::Receiver::open(&store, ff1_limits(MAX_RX_WINDOW))?;
    let selector = match (o.expect_sha256, o.tag) {
        (_, Some(t)) => Selector::Tag(t),
        (Some(s), None) => Selector::Sha(s),
        (None, None) => Selector::First,
    };
    rep.session_selection = selector.name().into();
    // Reprise : la session persistée du même fichier est rouverte tout de suite (fragments
    // RaptorQ et symboles persistés ; aucune valeur souple n'est gardée d'une capture à
    // l'autre) ; elle est retenue sans attendre son manifeste à l'écran.
    let previous = if t.resume {
        read_resume_file(&o.out)
    } else {
        Vec::new()
    };
    let file_key = resume_file_key(o.expect_sha256, o.tag);
    let mut confirmed = None;
    if t.resume {
        let mut info = ResumeInfo::default();
        if let Some(m) = rx.sessions().into_iter().find(|m| selector.accepts(m)) {
            rx.resume_session(m.manifest_id)?;
            let c = rx.chunk_counts();
            // Temps de capture cumulé : captures précédentes du MÊME fichier seulement.
            let same: Vec<&ResumeCapture> = previous
                .iter()
                .filter(|c| file_key.is_some() && c.file == file_key)
                .collect();
            info.captures_before = same.len();
            info.seconds_before = same.iter().map(|c| c.seconds).sum();
            info.session_resumed = true;
            info.chunks_verified_before = c.verified;
            info.chunks_partial_before = c.partial + c.decoding + c.quarantined;
            info.verified_bytes_before = rx.verified_bytes();
            info.temp_bytes_before = rx.temp_disk_bytes();
            confirmed = Some(m);
        } else {
            rep.warnings.push(
                "--resume : aucune session de ce fichier dans le magasin ; elle sera créée au \
                 premier manifeste ; les durées des captures précédentes ne sont pas cumulées"
                    .into(),
            );
        }
        rep.resume = Some(info);
    }
    let mut side = RxSide {
        ingest: Ff1Ingest::new(rx, codes),
        selector,
        confirmed,
        foreign: Vec::new(),
        refusal: None,
        complete: false,
        finalized: None,
    };
    let mut receiver_config = Ff1ReceiverConfig {
        codes,
        neighbor_eq,
        types: type_filter,
        skip_policy: t.skip_policy,
        ..Ff1ReceiverConfig::default()
    };
    if let Some(p) = o.ruler_purity {
        receiver_config.front.purity = p;
    }
    let mut receiver = Ff1Receiver::new(receiver_config);
    let mut ledger = TypeLedger::new();
    let period_ns: i64 = reader
        .meta
        .fps_target
        .filter(|f| *f > 0.1 && *f < 1000.0)
        .map_or(33_333_333, |f| (1e9 / f) as i64);
    let (w, h) = (reader.meta.width, reader.meta.height);
    let mut buf = Vec::new();
    let mut codes_stats: BTreeMap<u8, CodeStats> = BTreeMap::new();
    let mut tags: Vec<TagSeen> = Vec::new();
    let mut last_format: Option<Ff1Format> = None;
    let mut samples: Vec<ProgressSample> = Vec::new();
    let (mut v_read, mut v_front, mut v_push, mut v_ldpc, mut v_cal, mut v_ing) = (
        Vec::new(),
        Vec::new(),
        Vec::new(),
        Vec::new(),
        Vec::new(),
        Vec::new(),
    );
    let mut stage_sum = [0f64; 6];
    let mut obs_sum = 0u64;
    let mut blocks_decoded_cum = 0u64;
    let mut new_symbols_cum = 0u64;
    // (compteur, étiquette) des états décodés, par session : premier et dernier, nombre.
    let mut decoded_counters: BTreeMap<[u8; 8], (u32, u32, u64)> = BTreeMap::new();
    let mut t_first: Option<i64> = None;
    let mut last_t: i64 = 0;
    let mut last_ts_seen: Option<i64> = None;

    // Traitement des états décodés d'une image (ou de la clôture finale).
    #[allow(clippy::too_many_arguments)]
    fn handle_states(
        states: Vec<StateDecoded>,
        t: i64,
        side: &mut RxSide,
        rep: &mut FastDecodeReport,
        codes_stats: &mut BTreeMap<u8, CodeStats>,
        decoded_counters: &mut BTreeMap<[u8; 8], (u32, u32, u64)>,
        csv: &mut Csvs,
        v_ldpc: &mut Vec<f64>,
        v_cal: &mut Vec<f64>,
        v_ing: &mut Vec<f64>,
        obs_sum: &mut u64,
        blocks_decoded_cum: &mut u64,
        new_symbols_cum: &mut u64,
        ledger: &mut TypeLedger,
    ) -> Result<(), CliError> {
        for st in states {
            let r = &st.report;
            rep.states_decoded += 1;
            *obs_sum += r.frames as u64;
            if st.session.mire() {
                rep.states_mire += 1;
            }
            let c = codes_stats
                .entry(st.session.format.code)
                .or_insert(CodeStats {
                    code: st.session.format.code,
                    ..CodeStats::default()
                });
            c.states += 1;
            c.blocks += r.blocks as u64;
            c.decoded += r.decoded as u64;
            c.not_converged += r.lost_not_converged as u64;
            c.crc_failed += r.lost_crc as u64;
            c.erased += r.lost_erased as u64;
            c.rejected_header += r.rejected_header as u64;
            c.iterations += r.iterations;
            c.iterations_max = c.iterations_max.max(r.iterations_max);
            rep.blocks_shown += r.blocks as u64;
            rep.blocks_decoded += st.blocks.len() as u64;
            *blocks_decoded_cum += st.blocks.len() as u64;
            v_ldpc.push(r.decode_ms);
            v_cal.push(r.calib_ms + r.deinterleave_ms);
            if !st.session.mire() {
                let e = decoded_counters
                    .entry(st.session.tag)
                    .or_insert((r.counter, r.counter, 0));
                // Premier et dernier compteur dans l'ordre de clôture (compteurs croissants).
                e.1 = r.counter;
                e.2 += 1;
            }
            let ti = Instant::now();
            let ing = if side.complete {
                vorqalux_rx::ff1::StateIngest::default()
            } else {
                side.ingest.ingest_state(&st)
            };
            if !side.complete {
                side.confirm_pending()?;
                side.ingest.receiver_mut().run_until_idle()?;
            }
            let ing_ms = ms_since(ti);
            v_ing.push(ing_ms);
            *new_symbols_cum += u64::from(ing.new_symbols);
            ledger.note_state(&st, u64::from(ing.new_symbols));
            let tried = r.blocks.saturating_sub(r.lost_erased).max(1);
            // Dernier champ : type de l'état, gardé seulement si la capture contient une
            // session mêlée (`Csvs::finish`).
            writeln!(
                csv.states,
                "{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{:.2},{},{:.2},{:.2},{:.2},{},{},{},{:.2},{},{},{}",
                r.counter,
                r.epoch,
                st.session.format.code,
                u8::from(st.session.mire()),
                hex(&st.session.tag),
                r.frames,
                r.observed_cells,
                r.data_cells,
                r.reference_agreeing,
                r.blocks,
                r.decoded,
                r.lost_not_converged,
                r.lost_crc,
                r.lost_erased,
                r.rejected_header,
                r.iterations as f64 / tried as f64,
                r.iterations_max,
                r.calib_ms,
                r.deinterleave_ms,
                r.decode_ms,
                ing.accepted,
                ing.refused,
                ing.new_symbols,
                ing_ms,
                t,
                side.verified(),
                st.session.kind()
            )
            .ctx("écriture de etats.csv")?;
            if let Some(b) = csv.blocks.as_mut() {
                write_block_lines(b, &st).ctx("écriture de blocs.csv")?;
            }
        }
        Ok(())
    }

    // Fichier complet : instant capteur noté, finalisation (SHA-256 complet par `vq-rx`).
    fn check_complete(
        side: &mut RxSide,
        rep: &mut FastDecodeReport,
        t: i64,
    ) -> Result<(), CliError> {
        if side.complete {
            return Ok(());
        }
        let Some(m) = &side.confirmed else {
            return Ok(());
        };
        if side.verified() >= m.chunk_count {
            side.complete = true;
            rep.t_complete_ns = Some(t);
            let r = side.ingest.receiver_mut();
            r.run_until_idle()?;
            side.finalized = Some(r.finalize()?);
        }
        Ok(())
    }

    loop {
        if side.complete && o.stop_when_complete {
            break;
        }
        let Some(rec) = reader.next_record()? else {
            break;
        };
        rep.lines += 1;
        let rec = match rec {
            Ok(r) => r,
            Err(FrameIssue::BadLine(m)) => {
                if rep.warnings.len() < 32 {
                    rep.warnings.push(m);
                }
                continue;
            }
            Err(e) => {
                rep.truncated = Some(e.to_string());
                break;
            }
        };
        if o.frames.is_some_and(|r| !r.contains(rec.rank)) {
            rep.frames_skipped += 1;
            if o.frames
                .is_some_and(|r| r.end.is_some_and(|e| rec.rank >= e))
            {
                break;
            }
            continue;
        }
        let tr = Instant::now();
        match reader.read_luma(&rec, &mut buf) {
            Ok(()) => {}
            Err(e @ FrameIssue::BadOffset { .. }) => {
                rep.frames_bad_offset += 1;
                if rep.warnings.len() < 32 {
                    rep.warnings
                        .push(format!("image {} sautée : {e}", rec.rank));
                }
                continue;
            }
            Err(e) => {
                rep.truncated = Some(e.to_string());
                break;
            }
        }
        let read_ms = ms_since(tr);
        v_read.push(read_ms);
        rep.frames += 1;
        let dropped = rec.dropped_before.unwrap_or(0);
        rep.dropped_before_total = rep.dropped_before_total.saturating_add(dropped);
        // Horodatage : capteur s'il avance de 60 s au plus, sinon estimé (dernier instant retenu
        // + période × (1 + images perdues déclarées)).
        let step = period_ns.saturating_mul(1 + dropped.min(1 << 20) as i64);
        let estimate = last_ts_seen.map_or((rec.rank as i64).saturating_mul(period_ns), |l| {
            l.saturating_add(step)
        });
        let t = match rec.sensor_timestamp_ns {
            Some(ts)
                if last_ts_seen.is_none_or(|l| {
                    let d = ts.saturating_sub(l);
                    d > 0 && d <= MAX_TS_JUMP_NS
                }) =>
            {
                ts
            }
            Some(_) => {
                rep.timestamps_replaced += 1;
                estimate
            }
            None => {
                rep.frames_without_timestamp += 1;
                estimate
            }
        };
        last_ts_seen = Some(t);
        let t0 = *t_first.get_or_insert(t);
        last_t = t;
        let input = FrameInput {
            index: rec.index,
            ts: rec.sensor_timestamp_ns,
            dropped_before: dropped,
            luma: &buf,
            width: w,
            height: h,
        };
        let tp = Instant::now();
        let step = receiver.push_frame(&input);
        let push_ms = ms_since(tp);
        v_push.push(push_ms);
        let f = &step.frame;
        let st = &f.times;
        let stages = [
            st.locate_ms,
            st.header_ms,
            st.ruler_ms,
            st.register_ms,
            st.sample_ms,
            st.equalize_ms,
        ];
        let front_ms: f64 = stages.iter().sum();
        for (a, b) in stage_sum.iter_mut().zip(stages) {
            *a += b;
        }
        v_front.push(front_ms);
        rep.frames_locked += u64::from(f.locked);
        let nb = f.headers.iter().flatten().count();
        rep.frames_banner += u64::from(nb > 0);
        rep.frames_both_banners += u64::from(nb == 2);
        rep.banner_errors += f.banner_errors.iter().flatten().count() as u64;
        rep.frames_with_observations += u64::from(!step.observed.is_empty());
        for hd in f.headers.iter().flatten() {
            last_format = Some(hd.format);
            note_tag(&mut tags, hd, t);
            ledger.note_header(hd);
        }
        // Sessions mêlées (révision FF1-H § 4.2, § 4.6) : comptes du front et de l'assemblage,
        // états écartés à cause de leur type, règle des quatre marqueurs.
        rep.untyped_rows += u64::from(f.untyped_rows);
        rep.contested_rows += u64::from(f.contested_rows);
        rep.type_conflicts += u64::from(f.type_conflicts);
        rep.types_refused += u64::from(f.types_refused);
        rep.mixed_type_observations += step.report.mixed_type_observations as u64;
        rep.states_without_geometry += step.report.states_without_geometry as u64;
        ledger.note_frame(
            f.session.as_ref(),
            &step.observed,
            &f.type_drops,
            f.markers & 0x0F == 0x0F,
        );
        let banner = |i: usize| -> String {
            match (&f.headers[i], &f.banner_errors[i]) {
                (Some(h), _) => h.counter.to_string(),
                (None, Some(e)) => banner_error_code(e).to_string(),
                _ => "-".to_string(),
            }
        };
        let attributed: Vec<String> = step
            .observed
            .iter()
            .map(|(p, _)| (*p as u32).to_string())
            .collect();
        let observed_cells: u64 = step.observed.iter().map(|(_, c)| *c).sum();
        let decoded_blocks: usize = step.states.iter().map(|s| s.blocks.len()).sum();
        writeln!(
            csv.frames,
            "{},{},{},{:.6},{},{},{},{},{:.4},{:.3},{},{},{},{},{},{:.4},{},{},{},{},{:.2},{:.2},{:.2},{:.2},{:.2},{:.2},{:.2},{:.2},{:.2}",
            rec.rank,
            rec.index,
            rec.sensor_timestamp_ns.map_or(String::new(), |v| v.to_string()),
            secs_between(t0, t),
            dropped,
            u8::from(f.invalid_image),
            u8::from(f.locked),
            f.markers,
            f.scale,
            f.rms_px,
            banner(0),
            banner(1),
            u8::from(f.session_change.is_some()),
            u8::from(f.bootstrap.is_some()),
            u8::from(f.identified_by_previous),
            f.clean_row_fraction,
            attributed.join(" "),
            observed_cells,
            step.report.closed_states,
            decoded_blocks,
            front_ms,
            stages[0],
            stages[1],
            stages[2],
            stages[3],
            stages[4],
            stages[5],
            push_ms,
            read_ms
        )
        .ctx("écriture de images.csv")?;
        side.ingest
            .receiver_mut()
            .set_time(u64::try_from(t.saturating_sub(t0) / 1_000_000).unwrap_or(0));
        let had_manifest = side.confirmed.is_some();
        handle_states(
            step.states,
            t,
            &mut side,
            &mut rep,
            &mut codes_stats,
            &mut decoded_counters,
            &mut csv,
            &mut v_ldpc,
            &mut v_cal,
            &mut v_ing,
            &mut obs_sum,
            &mut blocks_decoded_cum,
            &mut new_symbols_cum,
            &mut ledger,
        )?;
        if !had_manifest && side.confirmed.is_some() {
            rep.t_manifest_ns = Some(t);
        }
        check_complete(&mut side, &mut rep, t)?;
        if !side.complete || rep.t_complete_ns == Some(t) {
            samples.push(ProgressSample {
                t,
                new_symbols: new_symbols_cum,
            });
        }
        writeln!(
            csv.progress,
            "{},{},{:.6},{},{},{},{},{}",
            rec.rank,
            t,
            secs_between(t0, t),
            rep.states_decoded,
            blocks_decoded_cum,
            new_symbols_cum,
            side.verified(),
            side.ingest.receiver().verified_bytes()
        )
        .ctx("écriture de progression.csv")?;
        rep.rx_peak_memory_bytes = rep
            .rx_peak_memory_bytes
            .max(side.ingest.receiver().memory_report().estimated_bytes);
        if o.progress_every > 0 && rep.frames % o.progress_every == 0 {
            let _ = writeln!(
                progress,
                "[fast-decode] image {} (t = {:.2} s) : {} verrouillées, {} états décodés, {} / {} blocs, chunks vérifiés {}{}",
                rec.rank,
                secs_between(t0, t),
                rep.frames_locked,
                rep.states_decoded,
                rep.blocks_decoded,
                rep.blocks_shown,
                side.verified(),
                side.confirmed
                    .as_ref()
                    .map_or(String::new(), |m| format!(" / {}", m.chunk_count))
            );
        }
    }
    // Fin de flux : clôture des états encore ouverts.
    let had_manifest = side.confirmed.is_some();
    let was_complete = side.complete;
    handle_states(
        receiver.flush(),
        last_t,
        &mut side,
        &mut rep,
        &mut codes_stats,
        &mut decoded_counters,
        &mut csv,
        &mut v_ldpc,
        &mut v_cal,
        &mut v_ing,
        &mut obs_sum,
        &mut blocks_decoded_cum,
        &mut new_symbols_cum,
        &mut ledger,
    )?;
    if !had_manifest && side.confirmed.is_some() {
        rep.t_manifest_ns = Some(last_t);
    }
    check_complete(&mut side, &mut rep, last_t)?;
    if !was_complete && side.complete {
        rep.complete_at_flush = true;
        samples.push(ProgressSample {
            t: last_t,
            new_symbols: new_symbols_cum,
        });
    }
    ledger.close();
    csv.finish(ledger.mixed_states)?;
    rep.bad_lines = reader.bad_lines;
    rep.index_mismatches = reader.index_mismatches;
    rep.epochs = receiver.epoch();
    rep.states_abandoned = receiver.abandoned_total;
    rep.ingest = *side.ingest.stats();
    rep.foreign_manifests = side.foreign.len() as u64;
    rep.foreign_manifest_list = side.foreign.iter().map(|(_, f)| f.clone()).collect();
    rep.codes = codes_stats.into_values().collect();
    rep.t_first_frame_ns = t_first;
    rep.observations_per_state = if rep.states_decoded > 0 {
        obs_sum as f64 / rep.states_decoded as f64
    } else {
        0.0
    };
    rep.block_loss = if rep.blocks_shown > 0 {
        1.0 - rep.blocks_decoded as f64 / rep.blocks_shown as f64
    } else {
        0.0
    };
    rep.chunks_verified = side.verified();
    // Session du fichier : celle du manifeste confirmé, sinon la plus vue.
    let file_tag = side.confirmed.as_ref().map(|m| m.tag);
    let main_tag = file_tag.or_else(|| {
        decoded_counters
            .iter()
            .max_by_key(|(_, v)| v.2)
            .map(|(t, _)| *t)
    });
    if let Some(tag) = main_tag {
        rep.tag = Some(hex(&tag));
        if let Some(&(first, last, n)) = decoded_counters.get(&tag) {
            rep.counter_first = Some(first);
            rep.counter_last = Some(last);
            let span = u64::from(last.wrapping_sub(first)) + 1;
            // Un compteur qui recule (redémarrage de l'émetteur) rend l'écart non significatif.
            rep.states_missing = if span < 1 << 20 {
                span.saturating_sub(n)
            } else {
                0
            };
        }
        if let Some(ts) = tags.iter().find(|x| x.tag == tag) {
            rep.t_first_useful_ns = Some(ts.first_t);
            let dt = secs_between(ts.first_t, ts.last_t);
            let dc = ts.last_counter.wrapping_sub(ts.first_counter);
            if dt >= 0.5 && dc < 1 << 20 {
                rep.states_per_s = Some(f64::from(dc) / dt);
            }
        }
    }
    rep.format = last_format.map(FormatInfo::from);
    if let Some(fmt) = last_format {
        if let Ok(cap) = fmt.capacity_in(codes) {
            rep.data_symbols_per_state = Some(cap.data_symbols);
            let blocks_missing = rep.states_missing * cap.blocks as u64;
            let shown = rep.blocks_shown + blocks_missing;
            rep.block_loss_with_missing_states = if shown > 0 {
                1.0 - rep.blocks_decoded as f64 / shown as f64
            } else {
                0.0
            };
            if let Some(rate) = rep.states_per_s {
                let raw = cap.data_symbols as f64 * 256.0 * rate / 1024.0;
                rep.raw_calc_kio_s = Some(raw);
                rep.net_calc_kio_s = Some(raw / (1.0 + NET_EPSILON) * NET_USEFUL_FRACTION);
            }
        }
    }
    if let Some(m) = &side.confirmed {
        rep.file_size = Some(m.file_size);
        rep.chunk_count = Some(m.chunk_count);
        rep.sha256_manifest = Some(hex(&m.file_sha256));
    }
    rep.sha256_expected = o.expect_sha256.map(|s| hex(&s));
    if let (Some(tc), Some(size)) = (rep.t_complete_ns, rep.file_size) {
        let kio = size as f64 / 1024.0;
        if let Some(tu) = rep.t_first_useful_ns {
            let s = secs_between(tu, tc);
            rep.seconds_useful_to_complete = Some(s);
            if s > 0.0 {
                rep.useful_kio_s = Some(kio / s);
            }
        }
        if let Some(tf) = rep.t_first_frame_ns {
            let s = secs_between(tf, tc);
            rep.seconds_first_to_complete = Some(s);
            if s > 0.0 {
                rep.useful_kio_s_from_first_frame = Some(kio / s);
            }
        }
        rep.new_symbols_to_complete = samples.last().map_or(0, |s| s.new_symbols);
        rep.steady_new_symbols_kio_s = steady_rate(&samples);
    }
    // Rapport par type de la session du fichier (révision FF1-H § 4.6). Session mêlée : les
    // grandeurs « par format » du résumé deviennent des sommes sur les types.
    let end_t = rep.t_complete_ns.unwrap_or(last_t);
    if let Some(tag) = main_tag {
        let counters = tags
            .iter()
            .find(|x| x.tag == tag)
            .map(|x| (x.first_counter, x.last_counter));
        let seconds = rep.t_first_useful_ns.map(|tu| secs_between(tu, end_t));
        rep.types = ledger.report(tag, counters, rep.states_per_s, seconds, codes);
        rep.banner_counters = counters;
    }
    rep.period = rep.types.first().map(|x| x.period).filter(|p| *p > 1);
    rep.mixed = rep.period.is_some();
    if rep.mixed {
        rep.data_symbols_per_state = None;
        let (dec, shown): (u64, u64) = rep.types.iter().fold((0, 0), |(d, s), x| {
            (d + x.blocks_decoded, s + x.blocks_shown)
        });
        rep.block_loss_with_missing_states = if shown > 0 {
            (1.0 - dec as f64 / shown as f64).max(0.0)
        } else {
            0.0
        };
        rep.net_calc_kio_s = rep
            .states_per_s
            .map(|_| rep.types.iter().filter_map(|x| x.net_d5_kio_s).sum());
        rep.raw_calc_kio_s = rep
            .net_calc_kio_s
            .map(|n| n * (1.0 + NET_EPSILON) / NET_USEFUL_FRACTION);
    }
    // Durée de cette capture pour le débit cumulé d'un magasin repris (`reprise.json`).
    let this_seconds = rep
        .t_first_useful_ns
        .or(rep.t_first_frame_ns)
        .map_or(0.0, |t0| secs_between(t0, end_t).max(0.0));
    if let Some(info) = rep.resume.as_mut() {
        info.seconds_cumulative = info.seconds_before + this_seconds;
        if let (Some(_), Some(size)) = (rep.t_complete_ns, rep.file_size) {
            if info.seconds_cumulative > 0.0 {
                info.useful_kio_s_cumulative = Some(size as f64 / 1024.0 / info.seconds_cumulative);
            }
        }
    }
    let mut history = previous;
    history.push(ResumeCapture {
        capture: o.capture.display().to_string(),
        file: file_key,
        seconds: this_seconds,
        complete: side.complete,
    });
    let n = history.len().saturating_sub(RESUME_MAX_CAPTURES);
    history.drain(..n);
    fs::write(
        o.out.join(RESUME_FILE),
        serde_json::to_string_pretty(&serde_json::json!({
            "format": "vorqalux-fastdecode-reprise-1",
            "captures": history,
        }))?,
    )
    .ctx(format!("écriture de {}", RESUME_FILE))?;
    // Fichier final et SHA-256 (relu sur disque, comparé au manifeste et à l'attendu).
    let mut verdict = None;
    if let Some(f) = &side.finalized {
        let sha = sha256_file(&f.path)?;
        rep.final_path = Some(f.path.display().to_string());
        rep.sha256_out = Some(hex(&sha));
        let manifest_sha = side.confirmed.as_ref().map(|m| m.file_sha256);
        let (m, e, status, reason) = sha_verdict(sha, manifest_sha, o.expect_sha256);
        rep.sha_match = Some(m);
        rep.expected_match = e;
        verdict = Some((status, reason));
    }
    let blocked = side.ingest.receiver().state() == RxState::Error;
    (rep.status, rep.reason) = if let Some((status, reason)) = verdict {
        (status.into(), reason.into())
    } else if let Some(r) = &side.refusal {
        ("REFUSED".into(), r.clone())
    } else if blocked {
        (
            "SUSPENDED".into(),
            side.ingest
                .receiver()
                .snapshot()
                .error
                .unwrap_or_else(|| "session suspendue".into()),
        )
    } else if rep.ingest.symbols == 0 && rep.ingest.manifests == 0 {
        (
            "NOTHING_RECEIVED".into(),
            if rep.states_mire > 0 && rep.states_mire == rep.states_decoded {
                "rien reçu : seulement des états en mode mire (aucun fichier)".into()
            } else if rep.frames_locked == 0 {
                "rien reçu : aucune image verrouillée (pas de trame FF1 reconnue)".into()
            } else {
                "rien reçu : aucun bloc de fichier décodé".into()
            },
        )
    } else if side.confirmed.is_none() && !side.foreign.is_empty() {
        (
            "INCOMPLETE".into(),
            format!(
                "aucun manifeste conforme à {} ; {} autre(s) manifeste(s) vu(s) \
                 (foreign_manifest_list)",
                side.selector.name(),
                side.foreign.len()
            ),
        )
    } else if side.confirmed.is_none() {
        ("INCOMPLETE".into(), "aucun manifeste décodé".into())
    } else {
        (
            "INCOMPLETE".into(),
            format!(
                "{} chunks vérifiés sur {}{}",
                rep.chunks_verified,
                rep.chunk_count.unwrap_or(0),
                if rep.truncated.is_some() {
                    " (jeu tronqué)"
                } else {
                    ""
                }
            ),
        )
    };
    let wall = t_wall.elapsed().as_secs_f64();
    rep.timing = Timing {
        threads: rayon_threads(),
        read_ms: MsStats::of(&mut v_read),
        front_ms: MsStats::of(&mut v_front),
        front_stage_mean_ms: stage_sum.map(|s| s / rep.frames.max(1) as f64),
        push_ms: MsStats::of(&mut v_push),
        ldpc_ms: MsStats::of(&mut v_ldpc),
        calib_deint_ms: MsStats::of(&mut v_cal),
        ingest_ms: MsStats::of(&mut v_ing),
        frames_per_s: if wall > 0.0 {
            rep.frames as f64 / wall
        } else {
            0.0
        },
        ldpc_states_per_s: 0.0,
        wall_s: wall,
    };
    if rep.timing.ldpc_ms.mean > 0.0 {
        rep.timing.ldpc_states_per_s = 1000.0 / rep.timing.ldpc_ms.mean;
    }
    rep.peak_rss_bytes = peak_rss().0;
    write_summary(&report_dir, &rep)?;
    Ok(rep)
}

/// Fils du pool rayon courant (celui du front et du LDPC).
fn rayon_threads() -> usize {
    rayon::current_num_threads()
}

pub(crate) fn note_tag(tags: &mut Vec<TagSeen>, h: &Ff1Header, t: i64) {
    if h.mire() {
        return;
    }
    if let Some(x) = tags.iter_mut().find(|x| x.tag == h.tag) {
        // Pente sur des compteurs croissants seulement (un redémarrage repart ailleurs).
        let d = h.counter.wrapping_sub(x.last_counter);
        if t > x.last_t && d < 1 << 16 {
            x.last_t = t;
            x.last_counter = h.counter;
        }
        return;
    }
    if tags.len() < 64 {
        tags.push(TagSeen {
            tag: h.tag,
            first_t: t,
            first_counter: h.counter,
            last_t: t,
            last_counter: h.counter,
        });
    }
}

/// Débit de symboles neufs entre 10 % et 90 % des symboles neufs livrés (Kio/s).
fn steady_rate(s: &[ProgressSample]) -> Option<f64> {
    let total = s.last()?.new_symbols;
    if total < 10 {
        return None;
    }
    let at = |q: f64| s.iter().find(|p| p.new_symbols as f64 >= q * total as f64);
    let (a, b) = (at(0.1)?, at(0.9)?);
    let dt = secs_between(a.t, b.t);
    (dt > 0.0).then(|| b.new_symbols.saturating_sub(a.new_symbols) as f64 * 256.0 / 1024.0 / dt)
}

fn opt<T: std::fmt::Display>(v: Option<T>) -> String {
    v.map_or("-".into(), |x| x.to_string())
}

fn opt_f(v: Option<f64>, d: usize) -> String {
    v.map_or("-".into(), |x| format!("{x:.d$}"))
}

/// Résumé lisible.
pub fn print(out: &mut dyn Write, r: &FastDecodeReport) -> std::io::Result<()> {
    writeln!(out, "fast-decode : {} - {}", r.status, r.reason)?;
    writeln!(out, "nature : {}", r.nature)?;
    if r.neighbor_eq {
        writeln!(
            out,
            "égaliseur à voisinage : ACTIVÉ (--neighbor-eq, EXPÉRIMENTAL, zones 8 × 5, fenêtre 8)"
        )?;
    }
    // REC-H-01 et relevé par bloc : lignes absentes au défaut (résumé inchangé).
    if let Some(p) = r.ruler_purity {
        writeln!(
            out,
            "pureté des règles latérales : {p} (--ruler-purity, RECHERCHE ; défaut {})",
            default_ruler_purity()
        )?;
    }
    if r.blocks_csv {
        writeln!(out, "relevé par bloc : {BLOCKS_CSV} (--blocks-csv)")?;
    }
    // Options de la révision FF1-H : lignes absentes au défaut (résumé d'une session à un type
    // identique à celui d'avant le lot A5).
    if (!r.type_filter.is_empty() && r.type_filter != "all") || r.skip_policy {
        writeln!(
            out,
            "types décodés : {} ; politique de saut : {}",
            r.type_filter,
            if r.skip_policy { "activée" } else { "coupée" }
        )?;
    }
    if let Some(x) = &r.resume {
        writeln!(
            out,
            "reprise du magasin (--resume) : session {} ; {} chunks déjà vérifiés, {} partiels, {} octets vérifiés, {} octets en magasin temporaire ; {} capture(s) précédente(s), {:.3} s ; temps de capture cumulé {:.3} s, débit UTILE cumulé {} Kio/s",
            if x.session_resumed {
                "reprise"
            } else {
                "absente (créée au premier manifeste)"
            },
            x.chunks_verified_before,
            x.chunks_partial_before,
            x.verified_bytes_before,
            x.temp_bytes_before,
            x.captures_before,
            x.seconds_before,
            x.seconds_cumulative,
            opt_f(x.useful_kio_s_cumulative, 1)
        )?;
    }
    writeln!(
        out,
        "jeu : {} ({} × {}, frame_count {}) ; lignes {}, illisibles {}, hors plage {}, images décodées {}, dropped_before cumulé {}{}",
        r.capture,
        r.width,
        r.height,
        opt(r.frame_count_meta),
        r.lines,
        r.bad_lines,
        r.frames_skipped,
        r.frames,
        r.dropped_before_total,
        r.truncated
            .as_ref()
            .map_or(String::new(), |t| format!(" ; TRONQUÉ : {t}"))
    )?;
    writeln!(
        out,
        "images : {} verrouillées, {} avec bandeau lu ({} avec les deux), {} bandeaux refusés, {} avec observations ; époques {}, états abandonnés {}",
        r.frames_locked,
        r.frames_banner,
        r.frames_both_banners,
        r.banner_errors,
        r.frames_with_observations,
        r.epochs,
        r.states_abandoned
    )?;
    if let Some(f) = r.format {
        writeln!(
            out,
            "format : {} × {}, M = {}, c = {} px, code {} ; étiquette {} ; {} symboles de données par état",
            f.width,
            f.height,
            f.module,
            f.cell_px,
            f.code,
            opt(r.tag.as_ref()),
            opt(r.data_symbols_per_state)
        )?;
    }
    writeln!(
        out,
        "états : {} décodés ({} en mode mire), compteurs {} → {}, {} jamais décodés dans l'intervalle, {:.2} images par état",
        r.states_decoded,
        r.states_mire,
        opt(r.counter_first),
        opt(r.counter_last),
        r.states_missing,
        r.observations_per_state
    )?;
    writeln!(
        out,
        "blocs : {} décodés / {} affichés dans les états décodés (pertes {:.4} %) ; avec les états jamais décodés : pertes {:.4} %",
        r.blocks_decoded,
        r.blocks_shown,
        100.0 * r.block_loss,
        100.0 * r.block_loss_with_missing_states
    )?;
    for c in &r.codes {
        writeln!(
            out,
            "  code {} : {} états, {} / {} blocs, non convergés {}, CRC faux {}, effacés {}, en-tête rejeté {}, itérations moyennes {:.2} (max {})",
            c.code,
            c.states,
            c.decoded,
            c.blocks,
            c.not_converged,
            c.crc_failed,
            c.erased,
            c.rejected_header,
            c.iterations as f64 / c.blocks.saturating_sub(c.erased).max(1) as f64,
            c.iterations_max
        )?;
    }
    if r.mixed {
        writeln!(
            out,
            "types (session mêlée, période {}) : rangées sans type {}, contestées {}, bandeaux contraires à T {}, septième type refusé {}, observations d'un autre type refusées {}, états clos sans géométrie {}",
            opt(r.period),
            r.untyped_rows,
            r.contested_rows,
            r.type_conflicts,
            r.types_refused,
            r.mixed_type_observations,
            r.states_without_geometry
        )?;
        for x in &r.types {
            writeln!(
                out,
                "  type {} ({} / {} résidus, {} blocs × {} symboles de données par état) : {} états affichés, {} observés, {} décodés, {} sautés, {} exclus ; {} / {} blocs (pertes {} %) ; {} symboles livrés ; NET D5 {} Kio/s, livré {} Kio/s ; vus sur 4 marqueurs : {} états, {} blocs, {} perdus",
                x.label,
                x.residues,
                x.period,
                x.blocks_per_state,
                x.data_symbols_per_state,
                x.states_shown,
                x.states_observed,
                x.states_decoded,
                x.states_skipped,
                x.states_excluded,
                x.blocks_decoded,
                x.blocks_shown,
                opt_f(x.loss_pct, 4),
                x.symbols_delivered,
                opt_f(x.net_d5_kio_s, 1),
                opt_f(x.delivered_kio_s, 1),
                x.states_4_markers,
                x.blocks_4_markers,
                x.lost_4_markers
            )?;
        }
    }
    let i = &r.ingest;
    writeln!(
        out,
        "ingestion : {} blocs, {} manifestes ({} refusés), {} symboles ({} stockés, {} tampon, {} doublons, {} chunk déjà vérifié), refus {} ; autres manifestes {}",
        i.blocks,
        i.manifests,
        i.manifests_rejected,
        i.symbols,
        i.symbols_stored,
        i.symbols_buffered,
        i.symbols_duplicate,
        i.symbols_for_verified,
        i.refused_mire + i.refused_no_tag + i.refused_code + i.refused_length + i.refused_kind + i.refused_esi + i.refused_chunk,
        r.foreign_manifests
    )?;
    writeln!(
        out,
        "session retenue par : {} ; horodatages remplacés {}, images sautées (luma_offset aberrant) {}",
        r.session_selection, r.timestamps_replaced, r.frames_bad_offset
    )?;
    for f in &r.foreign_manifest_list {
        writeln!(
            out,
            "  autre manifeste : étiquette {}, SHA-256 {}, {} octets, {} chunks ({})",
            f.tag, f.file_sha256, f.file_size, f.chunk_count, f.reason
        )?;
    }
    writeln!(
        out,
        "fichier : {} octets, {} / {} chunks vérifiés",
        opt(r.file_size),
        r.chunks_verified,
        opt(r.chunk_count)
    )?;
    writeln!(
        out,
        "temps capteur : première image utile → complet {} s ; première image → complet {} s{}",
        opt_f(r.seconds_useful_to_complete, 3),
        opt_f(r.seconds_first_to_complete, 3),
        if r.complete_at_flush {
            " (complet à la clôture de fin de capture)"
        } else {
            ""
        }
    )?;
    writeln!(
        out,
        "débit UTILE de fichier : {} Kio/s (depuis la première image : {}) ; symboles neufs en régime établi {} Kio/s",
        opt_f(r.useful_kio_s, 1),
        opt_f(r.useful_kio_s_from_first_frame, 1),
        opt_f(r.steady_new_symbols_kio_s, 1)
    )?;
    writeln!(
        out,
        "cadence mesurée {} états/s ; NET CALCULÉ à cette cadence (ε = 10 %, × 0,998) {} Kio/s ; brut {} Kio/s",
        opt_f(r.states_per_s, 3),
        opt_f(r.net_calc_kio_s, 1),
        opt_f(r.raw_calc_kio_s, 1)
    )?;
    if let Some(p) = &r.final_path {
        writeln!(out, "fichier reconstruit : {p}")?;
    }
    writeln!(
        out,
        "SHA-256 relu {} ; manifeste {} ; attendu {} ; concordance manifeste {} ; attendu {}",
        opt(r.sha256_out.as_ref()),
        opt(r.sha256_manifest.as_ref()),
        opt(r.sha256_expected.as_ref()),
        opt(r.sha_match.map(|b| if b { "OUI" } else { "NON" })),
        opt(r.expected_match.map(|b| if b { "OUI" } else { "NON" }))
    )?;
    let t = &r.timing;
    writeln!(
        out,
        "calcul (ce PC, {} fils, durées murales, machine éventuellement chargée) : front {:.1} ms/image (p95 {:.1}, max {:.1}) ; push {:.1} ms/image ; LDPC {:.1} ms/état (p95 {:.1}) soit {:.1} états/s ; étalonnage+π⁻¹ {:.1} ms/état ; ingestion {:.2} ms/état ; lecture {:.1} ms/image ; {:.2} images/s ; {:.1} s",
        t.threads,
        t.front_ms.mean,
        t.front_ms.p95,
        t.front_ms.max,
        t.push_ms.mean,
        t.ldpc_ms.mean,
        t.ldpc_ms.p95,
        t.ldpc_states_per_s,
        t.calib_deint_ms.mean,
        t.ingest_ms.mean,
        t.read_ms.mean,
        t.frames_per_s,
        t.wall_s
    )?;
    let s = t.front_stage_mean_ms;
    writeln!(
        out,
        "  front par étape (moyennes, ms) : marqueurs {:.2}, bandeaux {:.2}, règles {:.2}, recalage {:.2}, échantillonnage {:.2}, égalisation {:.2}",
        s[0], s[1], s[2], s[3], s[4], s[5]
    )?;
    writeln!(
        out,
        "mémoire : pic résident du processus {} Mio ; pic estimé par vq-rx {:.1} Mio",
        r.peak_rss_bytes
            .map_or("-".into(), |b| format!("{:.1}", b as f64 / 1048576.0)),
        r.rx_peak_memory_bytes as f64 / 1048576.0
    )?;
    for w in &r.warnings {
        writeln!(out, "avertissement : {w}")?;
    }
    writeln!(out, "pièces : {}", r.report_dir)?;
    Ok(())
}

fn write_summary(dir: &Path, r: &FastDecodeReport) -> Result<(), CliError> {
    let mut txt = Vec::new();
    print(&mut txt, r).ctx("résumé")?;
    fs::write(dir.join("summary.txt"), &txt).ctx("écriture de summary.txt")?;
    let mut codes = String::from(
        "code,etats,blocs,decodes,non_convergents,crc_faux,effaces,entete_rejete,iterations_moyennes,iterations_max\n",
    );
    for c in &r.codes {
        codes.push_str(&format!(
            "{},{},{},{},{},{},{},{},{:.3},{}\n",
            c.code,
            c.states,
            c.blocks,
            c.decoded,
            c.not_converged,
            c.crc_failed,
            c.erased,
            c.rejected_header,
            c.iterations as f64 / c.blocks.saturating_sub(c.erased).max(1) as f64,
            c.iterations_max
        ));
    }
    fs::write(dir.join("codes.csv"), codes).ctx("écriture de codes.csv")?;
    fs::write(dir.join("types.csv"), types_csv(&r.types)).ctx("écriture de types.csv")?;
    fs::write(dir.join("summary.json"), serde_json::to_string_pretty(r)?)
        .ctx("écriture de summary.json")?;
    Ok(())
}

/// Arguments de `vorqalux-lab fast-decode`.
#[derive(Debug, Clone, clap::Args)]
pub struct FastDecodeArgs {
    /// Jeu de capture vqlab-capture-1 (meta.json, frames.jsonl, luma.raw).
    #[arg(long)]
    pub capture: PathBuf,
    /// Répertoire de sortie : magasin vq-rx (store/) et fichier reconstruit.
    #[arg(long)]
    pub out: PathBuf,
    /// Répertoire des CSV et du résumé (défaut : <out>/rapport).
    #[arg(long)]
    pub report: Option<PathBuf>,
    /// Admet les codes EXPÉRIMENTAUX 4 à 6 (option de labo ; refusés par défaut).
    #[arg(long)]
    pub experimental_codes: bool,
    /// SHA-256 attendu (hexadécimal) : seul le manifeste qui porte cette empreinte est confirmé
    /// (une autre émission en tête de capture est ignorée et listée) ; code de retour 3 si le
    /// fichier publié diffère.
    #[arg(long, value_parser = parse_sha256)]
    pub expect_sha256: Option<[u8; 32]>,
    /// Étiquette de la session à recevoir (16 chiffres hexadécimaux, visible dans
    /// foreign_manifest_list d'un premier décodage) : seul son manifeste est confirmé.
    #[arg(long, value_parser = parse_tag)]
    pub tag: Option<[u8; 8]>,
    /// Sous-plage d'images (rangs) : a..b, a..=b, a.., ..b.
    #[arg(long, value_parser = FrameRange::parse)]
    pub frames: Option<FrameRange>,
    /// Fils de calcul (front et LDPC) ; défaut : tous les cœurs.
    #[arg(long)]
    pub threads: Option<usize>,
    /// Arrête la lecture dès le fichier complet (sinon toute la capture est décodée pour les
    /// statistiques).
    #[arg(long)]
    pub stop_when_complete: bool,
    /// Remplace un magasin <out>/store existant.
    #[arg(long)]
    pub force: bool,
    /// Ligne de progression toutes les N images (0 : aucune).
    #[arg(long, default_value_t = 100)]
    pub progress_every: u64,
    /// Rapport JSON sur la sortie standard.
    #[arg(long)]
    pub json: bool,
    /// Rejeu CADENCÉ dans le pipeline temps réel (lot L8a) : images soumises au rythme de leurs
    /// horodatages capteur (× --speed), sans jamais attendre le pipeline ; rapport : images
    /// refusées, états abandonnés par cause, retards par étage, files, fils, débit utile, SHA-256.
    #[arg(long)]
    pub realtime: bool,
    /// --realtime : fils de front.
    #[arg(long, default_value_t = 2)]
    pub front_threads: usize,
    /// --realtime : fils LDPC.
    #[arg(long, default_value_t = 2)]
    pub ldpc_threads: usize,
    /// --realtime : facteur d'accélération du rejeu (2 = images deux fois plus rapprochées,
    /// comme un processeur deux fois plus lent).
    #[arg(long, default_value_t = 1.0)]
    pub speed: f64,
    /// --realtime : recalage amorti, champ de décalages recalculé une image sur N.
    #[arg(long, default_value_t = vorqalux_rx::ff1::realtime::DEFAULT_REGISTER_EVERY)]
    pub register_every: u32,
    /// --realtime : détection complète des marqueurs à chaque image (sans suivi par région).
    #[arg(long)]
    pub no_tracking: bool,
    /// --realtime : taille de la file d'entrée (images).
    #[arg(long, default_value_t = 3)]
    pub input_queue: usize,
    /// --realtime : taille de la file d'étalonnage (états).
    #[arg(long, default_value_t = 4)]
    pub calib_queue: usize,
    /// --realtime : taille de la file LDPC (états).
    #[arg(long, default_value_t = 4)]
    pub ldpc_queue: usize,
    /// --realtime : sans dégradation graduée (2) à (4) ; une file pleine fait attendre
    /// l'étage amont (la soumission n'attend toujours pas : images refusées).
    #[arg(long)]
    pub no_degrade: bool,
    /// --realtime : plafond d'itérations LDPC de la règle (3).
    #[arg(long, default_value_t = 20)]
    pub capped_iterations: u32,
    /// --realtime : politique d'épinglage des fils du pipeline (lot L8b) : `none` (défaut),
    /// `p-cores` (un cœur physique de la classe la plus rapide par fil), `p-cores-set` (chaque
    /// fil sur tous les fils logiques de la classe la plus rapide), `fastest` (un cœur physique
    /// distinct par fil, les plus rapides d'abord toutes classes confondues : téléphones à un
    /// seul cœur « prime »), `e-cores` (comparaison).
    #[arg(long, default_value = "none", value_parser = crate::affinity::Policy::parse, requires = "realtime")]
    pub pin: crate::affinity::Policy,
    /// --realtime : cœurs des fils de front (liste `0,2` ou plage `0-3` ; le fil K prend le
    /// K-ième, modulo) ; remplace la politique --pin pour cet étage.
    #[arg(long, value_parser = crate::affinity::parse_cpu_list, requires = "realtime")]
    pub pin_front: Option<Vec<usize>>,
    /// --realtime : cœurs du fil d'étalonnage.
    #[arg(long, value_parser = crate::affinity::parse_cpu_list, requires = "realtime")]
    pub pin_calib: Option<Vec<usize>>,
    /// --realtime : cœurs des fils LDPC.
    #[arg(long, value_parser = crate::affinity::parse_cpu_list, requires = "realtime")]
    pub pin_ldpc: Option<Vec<usize>>,
    /// --realtime : priorité des fils du pipeline (`normal`, `above`, `highest` ; Windows
    /// seulement, refus signalé ailleurs).
    #[arg(long, default_value = "normal", value_parser = crate::affinity::Priority::parse, requires = "realtime")]
    pub thread_priority: crate::affinity::Priority,
    /// --realtime : demande la qualité de service « haute » (aucune limitation d'exécution,
    /// Windows) pour le processus et les fils du pipeline.
    #[arg(long, requires = "realtime")]
    pub high_qos: bool,
    /// --realtime : lecture anticipée du banc de rejeu (lot L8b) : N images lues d'avance par
    /// un fil lecteur dédié (0 : aucune, défaut ; au plus 256, soit ≈ 2,1 Go en 4K). N'agit que
    /// sur le retard de soumission dû aux arrêts de la lecture du brut, pas sur le pipeline.
    #[arg(long, default_value_t = 0, requires = "realtime")]
    pub read_ahead: usize,
    /// EXPÉRIMENTAL (lot L8c) : égaliseur à voisinage aveugle avant l'étalonnage (zones 8 × 5,
    /// fenêtre de 8 états, appris sur les pilotes et le bourrage) ; hors ligne et avec
    /// --realtime. Coupé par défaut (décodage inchangé au bit près).
    #[arg(long)]
    pub neighbor_eq: bool,
    /// Types décodés (session à types mêlés, révision FF1-H) : all, exclude-densest (tous sauf
    /// le plus dense), robust (le seul type le plus robuste, diagnostic) ou une liste
    /// c<cellule>:<code> (ex. c8:3,c12:3) ; les observations des autres types sont écartées
    /// avant démodulation et comptées « exclus ».
    #[arg(long, default_value = "all", value_parser = TypesArg::parse)]
    pub types: TypesArg,
    /// Politique de saut sans retour (on, off) : un type sans aucun bloc décodé sur 8 états
    /// n'est plus démodulé pendant au plus 2 s ; coupée par défaut hors ligne.
    #[arg(long, default_value = "off", value_parser = parse_on_off, action = clap::ArgAction::Set)]
    pub skip_policy: bool,
    /// Rouvre le magasin <out>/store d'une capture précédente au lieu de le refuser (exige
    /// --expect-sha256 ou --tag ; incompatible avec --force) ; le débit est aussi compté sur le
    /// temps de capture cumulé.
    #[arg(long, conflicts_with = "force")]
    pub resume: bool,
    /// RECHERCHE (REC-H-01) : pureté minimale des règles latérales d'une rangée propre (0.50 à
    /// 1.00 ; défaut du récepteur 0.70, 0.95 avant le 2026-12-12) ; hors ligne et avec
    /// --realtime. Une rangée moins pure n'est pas démodulée.
    #[arg(long, value_parser = parse_ruler_purity)]
    pub ruler_purity: Option<f32>,
    /// Outil de mesure (ACC-03), hors ligne seulement : écrit blocs.csv dans le dossier du
    /// rapport, une ligne par bloc affiché (compteur, époque, type, rang, issue, itérations LDPC
    /// des blocs décodés, cellules de référence et leur accord, itérations de l'état). Coupé par
    /// défaut.
    #[arg(long)]
    pub blocks_csv: bool,
}

impl FastDecodeArgs {
    /// Options de la révision FF1-H (`--types`, `--skip-policy`, `--resume`).
    pub fn types_options(&self) -> FastDecodeTypes {
        FastDecodeTypes {
            types: self.types.clone(),
            skip_policy: self.skip_policy,
            resume: self.resume,
            blocks_csv: self.blocks_csv,
        }
    }

    /// Réglages des fils du rejeu cadencé (`--realtime`, lot L8b) : épinglage, priorité.
    pub fn thread_options(&self) -> crate::fastrealtime::ThreadOptions {
        crate::fastrealtime::ThreadOptions {
            policy: self.pin,
            front: self.pin_front.clone(),
            calib: self.pin_calib.clone(),
            ldpc: self.pin_ldpc.clone(),
            priority: self.thread_priority,
            high_qos: self.high_qos,
        }
    }

    /// Réglages du rejeu cadencé (`--realtime`).
    pub fn realtime_options(&self) -> crate::fastrealtime::RealtimeOptions {
        crate::fastrealtime::RealtimeOptions {
            front_threads: self.front_threads,
            ldpc_threads: self.ldpc_threads,
            speed: self.speed,
            register_every: self.register_every,
            tracking: !self.no_tracking,
            input_queue: self.input_queue,
            calib_queue: self.calib_queue,
            ldpc_queue: self.ldpc_queue,
            degrade: !self.no_degrade,
            capped_iterations: self.capped_iterations,
            read_ahead: self.read_ahead,
            neighbor_eq: self.neighbor_eq,
        }
    }

    /// Égaliseur à voisinage demandé (`--neighbor-eq`) : réglages du prototype.
    pub fn neighbor_eq_config(&self) -> Option<NeighborEqConfig> {
        self.neighbor_eq.then(NeighborEqConfig::default)
    }

    /// Options de [`run`].
    pub fn options(&self) -> FastDecodeOptions {
        FastDecodeOptions {
            capture: self.capture.clone(),
            out: self.out.clone(),
            report: self.report.clone(),
            experimental_codes: self.experimental_codes,
            expect_sha256: self.expect_sha256,
            tag: self.tag,
            frames: self.frames,
            stop_when_complete: self.stop_when_complete,
            force: self.force,
            progress_every: self.progress_every,
            ruler_purity: self.ruler_purity,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Lignes de commande analysées par clap : `--skip-policy on|off` prend sa valeur (séparée
    /// ou après `=`, défaut off ; le booléen gardait l'action par défaut de clap et refusait
    /// toute valeur), `--ruler-purity` (REC-H-01) de 0.50 à 1.00 lu en `f32` (absent : aucun
    /// réglage), `--blocks-csv` coupé par défaut.
    #[test]
    fn offline_options_take_their_values_on_the_command_line() {
        #[derive(clap::Parser)]
        struct Cmd {
            #[command(flatten)]
            a: FastDecodeArgs,
        }
        let parse = |extra: &[&str]| {
            let mut v = vec!["fast-decode", "--capture", "c", "--out", "o"];
            v.extend_from_slice(extra);
            <Cmd as clap::Parser>::try_parse_from(v).map(|c| c.a)
        };
        let d = parse(&[]).unwrap();
        assert!(!d.skip_policy && !d.blocks_csv && d.ruler_purity.is_none());
        assert_eq!(d.types_options(), FastDecodeTypes::default());
        assert!(d.options().ruler_purity.is_none());
        for (args, on) in [
            (&["--skip-policy", "on"][..], true),
            (&["--skip-policy=on"], true),
            (&["--skip-policy", "off"], false),
            (&["--skip-policy=off"], false),
        ] {
            let a = parse(args).unwrap();
            assert_eq!(a.skip_policy, on, "{args:?}");
            assert_eq!(a.types_options().skip_policy, on, "{args:?}");
        }
        for (arg, v) in [("0.70", 0.70f32), ("0.5", 0.5), ("1", 1.0), ("0.95", 0.95)] {
            let a = parse(&["--ruler-purity", arg]).unwrap();
            assert_eq!(a.ruler_purity.map(f32::to_bits), Some(v.to_bits()), "{arg}");
            let o = a.options();
            assert_eq!(o.ruler_purity.map(f32::to_bits), Some(v.to_bits()), "{arg}");
        }
        let a = parse(&["--blocks-csv", "--skip-policy", "on"]).unwrap();
        assert!(a.types_options().blocks_csv && a.types_options().skip_policy);
        for bad in [
            &["--skip-policy"][..],
            &["--skip-policy", "true"],
            &["--skip-policy", "oui"],
            &["--ruler-purity"],
            &["--ruler-purity", "0.49"],
            &["--ruler-purity", "1.01"],
            &["--ruler-purity=-1"],
            &["--ruler-purity", "NaN"],
            &["--ruler-purity", "inf"],
            &["--ruler-purity", "0,7"],
            &["--blocks-csv", "on"],
        ] {
            assert!(parse(bad).is_err(), "{bad:?}");
        }
        assert!(parse_ruler_purity(" 0.7 ").is_ok());
        assert!(parse_ruler_purity("-1").is_err());
    }

    #[test]
    fn ranges_and_sha_parse() {
        assert_eq!(
            FrameRange::parse("10..20").unwrap(),
            FrameRange {
                start: 10,
                end: Some(20)
            }
        );
        assert_eq!(
            FrameRange::parse("10..=20").unwrap(),
            FrameRange {
                start: 10,
                end: Some(21)
            }
        );
        assert_eq!(
            FrameRange::parse("5..").unwrap(),
            FrameRange {
                start: 5,
                end: None
            }
        );
        assert_eq!(
            FrameRange::parse("..7").unwrap(),
            FrameRange {
                start: 0,
                end: Some(7)
            }
        );
        assert!(FrameRange::parse("7..7").is_err());
        assert!(FrameRange::parse("x..7").is_err());
        assert!(FrameRange::parse("7").is_err());
        assert!(parse_sha256(&"ab".repeat(32)).is_ok());
        assert!(parse_sha256(&"zz".repeat(32)).is_err());
        assert!(parse_sha256("abc").is_err());
    }

    /// `--expect-sha256` : 64 chiffres hexadécimaux exactement. Une entrée non ASCII de 64
    /// octets est une erreur (jamais une panique par découpe au milieu d'un caractère) et un
    /// « + » en tête de paire est refusé ; les entrées valides, minuscules ou majuscules, sont
    /// lues comme avant.
    #[test]
    fn sha_parse_rejects_non_ascii_and_plus() {
        let non_ascii = format!("aé{}", "a".repeat(61));
        assert_eq!(non_ascii.len(), 64);
        assert_eq!(
            parse_sha256(&non_ascii).unwrap_err(),
            format!("SHA-256 « {non_ascii} » : caractère non hexadécimal")
        );
        let plus = "+f".repeat(32);
        assert_eq!(
            parse_sha256(&plus).unwrap_err(),
            format!("SHA-256 « {plus} » : caractère non hexadécimal")
        );
        assert_eq!(
            parse_sha256(" abc ").unwrap_err(),
            "SHA-256 « abc » : 64 chiffres hexadécimaux attendus"
        );
        let lower = "0123456789abcdef".repeat(4);
        let want: Vec<u8> = (0..32)
            .map(|i| [0x01, 0x23, 0x45, 0x67, 0x89, 0xab, 0xcd, 0xef][i % 8])
            .collect();
        assert_eq!(parse_sha256(&lower).unwrap().to_vec(), want);
        let upper = format!(" {} ", lower.to_uppercase());
        assert_eq!(parse_sha256(&upper).unwrap().to_vec(), want);
    }

    #[test]
    fn steady_rate_uses_the_10_90_interval() {
        let s: Vec<ProgressSample> = (0..=10)
            .map(|i| ProgressSample {
                t: i * 1_000_000_000,
                new_symbols: i as u64 * 400,
            })
            .collect();
        // 400 symboles/s = 100 Kio/s.
        assert!((steady_rate(&s).unwrap() - 100.0).abs() < 1e-9);
        // Horodatages hostiles : aucune soustraction ne déborde (profil de développement).
        let h = [
            ProgressSample {
                t: i64::MAX,
                new_symbols: 0,
            },
            ProgressSample {
                t: i64::MIN,
                new_symbols: 100,
            },
        ];
        assert!(steady_rate(&h).is_none());
        assert_eq!(secs_between(i64::MIN, i64::MAX), i64::MAX as f64 * 1e-9);
    }

    /// Statut final : les quatre cas de la comparaison du SHA-256 relu au manifeste et à
    /// l'attendu (relecture adverse : la comparaison au manifeste n'était protégée par aucun
    /// test).
    #[test]
    fn sha_verdict_covers_manifest_and_expected() {
        let (a, b) = ([1u8; 32], [2u8; 32]);
        assert_eq!(
            sha_verdict(a, Some(a), None),
            (true, None, "PASS", "fichier reconstruit, SHA-256 identique")
        );
        assert_eq!(sha_verdict(a, Some(a), Some(a)).2, "PASS");
        let (m, e, st, why) = sha_verdict(a, Some(b), Some(a));
        assert_eq!((m, e, st), (false, Some(true), "FAIL"));
        assert!(why.contains("manifeste"), "{why}");
        let (m, e, st, why) = sha_verdict(a, Some(a), Some(b));
        assert_eq!((m, e, st), (true, Some(false), "FAIL"));
        assert!(why.contains("--expect-sha256"), "{why}");
        assert_eq!(sha_verdict(a, None, None).2, "FAIL");
        assert_eq!(parse_tag("0123456789abcdef").unwrap()[7], 0xef);
        assert!(parse_tag("0123").is_err() && parse_tag("zz23456789abcdef").is_err());
        assert!(parse_tag("é123456789abcde").is_err());
        // Messages de `--tag` gardés à l'octet depuis le partage de `parse_tag_hex` (MIG-7c).
        assert_eq!(
            parse_tag(" 0123 ").unwrap_err(),
            "étiquette « 0123 » : 16 chiffres hexadécimaux attendus"
        );
        assert_eq!(
            parse_tag("é123456789abcde").unwrap_err(),
            "étiquette « é123456789abcde » : 16 chiffres hexadécimaux attendus"
        );
        assert_eq!(
            parse_tag("zz23456789abcdef").unwrap_err(),
            "étiquette « zz23456789abcdef » : caractère non hexadécimal"
        );
        assert_eq!(parse_tag("+f+f+f+f+f+f+f+f").unwrap(), [0x0f; 8]);
    }

    fn unit_dir(label: &str) -> PathBuf {
        // Sous le répertoire cible (pas le répertoire temporaire système).
        let d = std::env::current_exe()
            .unwrap()
            .parent()
            .unwrap()
            .join(format!("vq-fastdecode-{label}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    /// Choix de la session : avec `--expect-sha256` (ou `--tag`), une autre émission présentée
    /// D'ABORD est listée et ignorée, la session attendue est confirmée ; sans critère, la règle
    /// du premier manifeste s'applique (limite connue).
    #[test]
    fn selector_skips_a_foreign_session_shown_first() {
        use std::sync::atomic::AtomicBool;
        use vq_sched::{FastConfig, Ff1StateProducer, PolicyChoice, TxConfig, TxSession};
        let dir = unit_dir("sel");
        let fmt = Ff1Format {
            width: 1280,
            height: 800,
            module: 8,
            cell_px: 2,
            code: 1,
        };
        let producer = |name: &str, seed: u8| {
            let p = dir.join(name);
            let data: Vec<u8> = (0..70_000u32)
                .map(|i| (i.wrapping_mul(2_654_435_761) >> 13) as u8 ^ seed)
                .collect();
            fs::write(&p, &data).unwrap();
            let cfg = TxConfig {
                policy: PolicyChoice::P0Carousel,
                ..TxConfig::default()
            };
            let s = TxSession::open(&p, &cfg, &mut |_, _| {}, &AtomicBool::new(false)).unwrap();
            Ff1StateProducer::new(s, fmt, Ff1CodeSet::Decided, FastConfig::default(), 5).unwrap()
        };
        let mut a = producer("a.bin", 0x11);
        let mut b = producer("b.bin", 0x22);
        let sha_b = b.session().manifest().file_sha256;
        let tag_b = b.tag();
        let first_block = |p: &mut Ff1StateProducer| {
            let tag = p.tag();
            let st = p.next_state().unwrap();
            (
                Ff1Header {
                    format: fmt,
                    flags: 0,
                    counter: st.counter,
                    tag,
                },
                st.payloads[0].clone(),
            )
        };
        let (ha, ba) = first_block(&mut a);
        let (hb, bb) = first_block(&mut b);
        for (k, sel) in [Selector::Sha(sha_b), Selector::Tag(tag_b), Selector::First]
            .into_iter()
            .enumerate()
        {
            let rx = vq_rx::Receiver::open(&dir.join(format!("rx{k}")), ff1_limits(128)).unwrap();
            let mut side = RxSide {
                ingest: Ff1Ingest::new(rx, Ff1CodeSet::Decided),
                selector: sel,
                confirmed: None,
                foreign: Vec::new(),
                refusal: None,
                complete: false,
                finalized: None,
            };
            side.ingest.ingest_block(&ha, &ba);
            side.confirm_pending().unwrap();
            side.ingest.ingest_block(&hb, &bb);
            side.confirm_pending().unwrap();
            let got = side.confirmed.as_ref().map(|m| m.tag).unwrap();
            if sel == Selector::First {
                assert_eq!(got, ha.tag, "premier manifeste");
                assert_eq!(side.foreign[0].1.tag, hex(&tag_b));
            } else {
                assert_eq!(got, tag_b, "{sel:?}");
                assert_eq!(side.foreign.len(), 1);
                assert_eq!(side.foreign[0].1.tag, hex(&ha.tag));
                assert_eq!(
                    side.foreign[0].1.file_sha256,
                    hex(&a.session().manifest().file_sha256)
                );
            }
        }
        drop((a, b));
        let _ = fs::remove_dir_all(&dir);
    }

    /// Horodatages hostiles (−9·10¹⁸ puis +9·10¹⁸, `dropped_before` maximal) : aucune panique, même
    /// en profil de développement (débordements contrôlés), horodatage remplacé et compté ; une
    /// ligne dont `luma_offset` sort de `luma.raw` au milieu du jeu est sautée, les images
    /// suivantes sont lues (relecture adverse du lot L6).
    #[test]
    fn hostile_timestamps_and_a_bad_offset_mid_capture_are_survived() {
        use crate::capture::{CaptureWriter, FrameFields};
        let dir = unit_dir("hostile");
        let cap = dir.join("cap");
        let mut w = CaptureWriter::create(&cap, 64, 48).unwrap();
        let img = vec![128u8; 64 * 48];
        for ts in [
            -9_000_000_000_000_000_000i64,
            9_000_000_000_000_000_000,
            1_000,
        ] {
            let f = FrameFields {
                sensor_timestamp_ns: Some(ts),
                dropped_before: u64::MAX,
                ..FrameFields::default()
            };
            w.push(&f, |y| &img[y * 64..y * 64 + 64]).unwrap();
        }
        w.finish(30.0, "test").unwrap();
        let run_on = |out: &str| {
            run(
                &FastDecodeOptions {
                    capture: cap.clone(),
                    out: dir.join(out),
                    report: None,
                    experimental_codes: false,
                    expect_sha256: None,
                    tag: None,
                    frames: None,
                    stop_when_complete: false,
                    force: false,
                    progress_every: 0,
                    ruler_purity: None,
                },
                &mut std::io::sink(),
            )
            .unwrap()
        };
        let r = run_on("d1");
        assert_eq!(r.status, "NOTHING_RECEIVED", "{}", r.reason);
        assert_eq!(r.frames, 3);
        assert_eq!(r.timestamps_replaced, 2);
        assert_eq!(r.t_first_frame_ns, Some(-9_000_000_000_000_000_000));
        // Ligne du milieu corrompue (luma_offset hors du fichier) : sautée, pas une troncature.
        let lines = fs::read_to_string(cap.join("frames.jsonl")).unwrap();
        let fixed: Vec<String> = lines
            .lines()
            .enumerate()
            .map(|(i, l)| {
                if i == 1 {
                    l.replace("\"luma_offset\":3072", "\"luma_offset\":1000000000000000")
                } else {
                    l.to_string()
                }
            })
            .collect();
        assert_ne!(fixed.join("\n"), lines.trim_end());
        fs::write(cap.join("frames.jsonl"), fixed.join("\n") + "\n").unwrap();
        let r = run_on("d2");
        assert_eq!((r.frames, r.frames_bad_offset), (2, 1), "{:?}", r.warnings);
        assert!(r.truncated.is_none());
        let _ = fs::remove_dir_all(&dir);
    }

    /// `reprise.json` hostile (illisible, trop gros, durées absurdes, trop de captures) : ignoré
    /// ou borné, jamais une panique ; un fichier écrit par l'outil est relu tel quel.
    #[test]
    fn resume_file_is_bounded_and_hostile_content_is_ignored() {
        let dir = unit_dir("reprise");
        let p = dir.join(RESUME_FILE);
        assert!(read_resume_file(&dir).is_empty(), "absent");
        fs::write(&p, b"{pas du JSON").unwrap();
        assert!(read_resume_file(&dir).is_empty());
        fs::write(&p, vec![b' '; (1 << 20) + 1]).unwrap();
        assert!(read_resume_file(&dir).is_empty(), "trop gros");
        let caps: Vec<serde_json::Value> = (0..200)
            .map(|i| {
                serde_json::json!({
                    "capture": format!("c{i}"),
                    "seconds": if i == 3 { -1.0 } else { 1.5 },
                    "complete": false
                })
            })
            .collect();
        fs::write(&p, serde_json::json!({ "captures": caps }).to_string()).unwrap();
        let got = read_resume_file(&dir);
        assert_eq!(got.len(), RESUME_MAX_CAPTURES);
        assert!(got.iter().all(|c| c.seconds == 1.5));
        assert_eq!(got.last().unwrap().capture, "c199");
        fs::write(
            &p,
            br#"{"captures": [{"capture": "x", "seconds": "beaucoup"}]}"#,
        )
        .unwrap();
        assert!(read_resume_file(&dir).is_empty());
        let _ = fs::remove_dir_all(&dir);
    }

    /// `etats.csv` : sans session mêlée, l'en-tête et les lignes d'avant le lot A5 (le dernier
    /// champ, le type, est retiré) ; avec, une colonne `type` en dernier.
    #[test]
    fn states_csv_gets_its_type_column_only_for_mixed_sessions() {
        for mixed in [false, true] {
            let dir = unit_dir(if mixed { "etats-m" } else { "etats-1" });
            let mut c = Csvs::create(&dir).unwrap();
            writeln!(
                c.states,
                "1,0,3,0,ab,1,2,3,4,5,6,7,8,9,0,1.00,2,0.10,0.20,0.30,1,0,5,0.40,7,0,c2:3"
            )
            .unwrap();
            writeln!(
                c.states,
                "2,0,0,0,ab,1,2,3,4,5,6,7,8,9,0,1.00,2,0.10,0.20,0.30,1,0,5,0.40,7,1,c4:0"
            )
            .unwrap();
            c.finish(mixed).unwrap();
            let text = fs::read_to_string(dir.join("etats.csv")).unwrap();
            let lines: Vec<&str> = text.lines().collect();
            assert_eq!(lines.len(), 3);
            assert!(!dir.join(STATES_PARTIAL).exists());
            let cols = STATES_CSV_HEADER.split(',').count();
            if mixed {
                assert_eq!(lines[0], format!("{STATES_CSV_HEADER},type"));
                assert!(lines[2].ends_with(",1,c4:0"));
                assert!(lines.iter().all(|l| l.split(',').count() == cols + 1));
            } else {
                assert_eq!(lines[0], STATES_CSV_HEADER);
                assert!(lines[2].ends_with(",7,1"));
                assert!(lines.iter().all(|l| l.split(',').count() == cols));
            }
            let _ = fs::remove_dir_all(&dir);
        }
    }
}
