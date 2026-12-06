//! `vorqalux fast-synth` (sous-commande CACHÉE, outil de TEST du lot L6 de l'ADR 0012) : caméra
//! SYNTHÉTIQUE qui filme l'émission FF1 d'un fichier et écrit un jeu `vqlab-capture-1` sur
//! disque, que `vorqalux fast-decode` relit comme un jeu réel. **Ce n'est pas une mesure** : le
//! canal `vq-sim` n'est calibré ni sur le Galaxy S24+ ni sur l'écran ; un jeu ainsi produit
//! valide la CHAÎNE LOGICIELLE (bandeau, bourrage, brouillage, π, LDPC, ingestion, fontaine,
//! SHA-256), pas le canal optique.
//!
//! Chaîne : fichier → `vq_sched::Ff1StateProducer` (lot L4 : `FastCarousel`, ε, W, ρ) →
//! `vq_fast::ff1::Ff1Renderer` (plan R8 exact de l'émetteur) → écran `vq-sim` (rafraîchissement
//! 120 Hz, tenue 8 ou 6 : présentation `k` → état `⌊k / tenue⌋`, temps de réponse, sRGB puis
//! gamma du panneau) → canal `vq-sim` (`ChannelParams::typical_phone` modifié : vue de l'écran
//! avec légère perspective, échelle ≈ 1,047 px capteur par px écran, PSF, vignetage, lumière
//! ambiante, bruit de grenaille et de lecture, obturateur déroulant de 6,54 ms, pose de 8 ms) →
//! horloge caméra (30 i/s, phase réglable, gigue, dérive d'horloge) → images perdues
//! (`--drop`, déclarées par `dropped_before`), dérive lente de la position de l'écran
//! (`--drift-px-s`) → `luma.raw`, `frames.jsonl`, `meta.json`.
//!
//! Une image qui tombe sur un changement d'état mélange les deux états (rangées exposées avant
//! et après le changement) : c'est l'obturateur déroulant de `vq-sim`, pas une approximation.
//! Pièces hors contrat (tolérées par le format) : `truth_sim.jsonl` (présentations et compteurs
//! couverts par chaque image), `txlog.csv` (journal des états émis), `synth.json` (réglages et
//! bilan). Contenus de contrôle : `--content mire` (trame FF1 en mode mire, aucun fichier) et
//! `--content noise` (bruit seul, aucune trame).
//!
//! Essai CROISÉ des deux binaires (intégration des lots L5 et L6) : `--emitted DOSSIER
//! [--emitted-txlog JOURNAL]` filme les images exactes enregistrées par l'émetteur produit
//! (`vorqalux-tx send --profile fast --offscreen DOSSIER --store raw --states N --txlog
//! JOURNAL`) au lieu de produire les états ici ; le journal de l'émetteur dit quel état chaque
//! présentation a montré, chaque image relue est contrôlée par son SHA-256 (`states.jsonl`).
//! Script : `tools/ff1_croise.sh`.
//!
//! Sessions à types mêlés (ADR 0012, révision FF1-H § 5, lot A5) : `--program` émet un
//! programme de types (même grammaire que `vorqalux-tx send --program`, validé sur l'écran) ;
//! le type de chaque état est `T[compteur mod p]`, rendu sous SA géométrie (π partagée par
//! cellule). Une émission enregistrée mêlée (`--emitted`) est filmée telle quelle (le programme
//! vient de son bilan). Le MÊME signal se filme par plusieurs caméras synthétiques (`--sensor`,
//! `--scale`, `--blur`) : un jeu par caméra. `txlog.csv` gagne alors une colonne `type`.

use std::borrow::Cow;
use std::cell::RefCell;
use std::collections::{BTreeSet, VecDeque};
use std::fs::{self, File};
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use std::time::Instant;

use serde::Serialize;
use vq_fast::ff1::{
    Ff1CodeSet, Ff1Format, Ff1Geometry, Ff1GeometryCache, Ff1Program, Ff1Renderer, Ff1Type,
    MAX_TYPES,
};
use vq_sched::{
    BlockSpec, FastCarousel, FastConfig, FastParams, FastProgram, Ff1StateProducer, PolicyChoice,
    TxConfig, TxSession, TypeShape,
};
use vq_sim::{
    CameraClock, CaptureKind, Channel, ChannelParams, ClockParams, Geometry, GilbertElliott,
    LinearImage, PresentationCache, ScreenSource, ScreenView, TransferCurve,
};

use crate::capture::{CaptureWriter, FrameFields};
use crate::common::{hex, sha256_file, CliError, IoCtx, SplitMix64};
use crate::fastdecode::FormatInfo;
use crate::fastlogical::parse_size;

/// Échelle mesurée de la rafale du soir (px capteur par px écran, sur la hauteur).
pub const DEFAULT_SCALE: f64 = 1.047;

/// Obturateur déroulant mesuré sur le Galaxy S24+ (`rolling_shutter_skew_ns`, séance 1).
pub const DEFAULT_READOUT_MS: f64 = 6.540_75;

/// Budget disque par défaut d'un jeu synthétique (octets de `luma.raw`).
pub const DEFAULT_MAX_BYTES: u64 = 4_200_000_000;

/// États rendus d'avance gardés (réponse de l'écran, pose, obturateur : < 3 états).
const RECENT_STATES: usize = 6;

/// Contenu filmé.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum SynthContent {
    /// Émission FF1 d'un fichier (cas nominal).
    File,
    /// Trame FF1 en mode mire (charges publiques, aucun fichier).
    Mire,
    /// Bruit seul (aucune trame).
    Noise,
}

impl SynthContent {
    /// Analyse `file`, `mire`, `noise`.
    pub fn parse(s: &str) -> Result<SynthContent, String> {
        match s {
            "file" | "fichier" => Ok(SynthContent::File),
            "mire" => Ok(SynthContent::Mire),
            "noise" | "bruit" => Ok(SynthContent::Noise),
            _ => Err(format!("contenu « {s} » inconnu (file, mire, noise)")),
        }
    }
}

/// Options de [`run`].
#[derive(Debug, Clone)]
pub struct FastSynthOptions {
    /// Fichier émis (sinon `size` : fichier pseudo-aléatoire `source_synth.bin` dans le jeu).
    pub file: Option<PathBuf>,
    /// Taille du fichier généré.
    pub size: Option<u64>,
    /// Graine du fichier généré.
    pub gen_seed: u64,
    /// Jeu écrit.
    pub capture: PathBuf,
    /// Contenu.
    pub content: SynthContent,
    /// Format FF1 de l'émetteur.
    pub format: Ff1Format,
    /// Codes expérimentaux admis.
    pub experimental_codes: bool,
    /// ε.
    pub epsilon: f64,
    /// W.
    pub window: u32,
    /// ρ.
    pub rho: f64,
    /// Compteur initial (sinon tiré de la graine).
    pub initial_counter: Option<u32>,
    /// Tenue (rafraîchissements par état).
    pub hold: u32,
    /// Rafraîchissement de l'écran (Hz).
    pub refresh_hz: f64,
    /// Cadence de la caméra (i/s).
    pub fps: f64,
    /// Taille du capteur (sinon écran × échelle × 1,10).
    pub sensor: Option<(u32, u32)>,
    /// Pixels capteur par pixel écran (vue de face).
    pub scale: f64,
    /// Roulis (degrés).
    pub rotation_deg: f64,
    /// Lacet (degrés).
    pub yaw_deg: f64,
    /// Tangage (degrés).
    pub pitch_deg: f64,
    /// PSF (σ, pixels capteur).
    pub blur: f64,
    /// Vignetage.
    pub vignetting: f64,
    /// Pose (ms).
    pub exposure_ms: f64,
    /// Obturateur déroulant (ms).
    pub readout_ms: f64,
    /// Phase de la caméra (ms) par rapport au début de l'émission.
    pub phase_ms: f64,
    /// Arrivée de la caméra (s après le début de l'émission).
    pub start_s: f64,
    /// Durée filmée (s) ; sinon : états nécessaires sans perte + marge.
    pub seconds: Option<f64>,
    /// Probabilité qu'une image soit perdue (indépendante, déclarée par `dropped_before`).
    pub drop: f64,
    /// Dérive lente de la position de l'écran (px capteur par seconde).
    pub drift_px_s: f64,
    /// Graine du canal.
    pub seed: u64,
    /// Budget de `luma.raw` (octets).
    pub max_bytes: u64,
    /// Paramètres complets du canal (JSON `vq-sim`), à la place du préréglage.
    pub channel_json: Option<PathBuf>,
    /// Émission RÉELLE à filmer : dossier `--offscreen` de `vorqalux-tx send --profile fast
    /// --store raw` (essai croisé des deux binaires) ; format, tenue et rafraîchissement en
    /// viennent, aucun état n'est produit ici.
    pub emitted: Option<PathBuf>,
    /// Journal `--txlog` de cette émission : présentation → état (prolongations comprises).
    pub emitted_txlog: Option<PathBuf>,
    /// Programme de types d'une session mêlée (`c2:3x10,c2:0x6`) sur l'écran de `format` ; la
    /// cellule et le code de `format` sont alors sans objet.
    pub program: Option<String>,
}

impl FastSynthOptions {
    /// Réglages par défaut : écran 3200 × 2000, M = 20, c = 2, code 1 (R), tenue 8 à 120 Hz,
    /// 30 i/s, échelle 1,047.
    pub fn new(capture: PathBuf) -> FastSynthOptions {
        FastSynthOptions {
            file: None,
            size: None,
            gen_seed: 1,
            capture,
            content: SynthContent::File,
            format: Ff1Format {
                code: 1,
                ..Ff1Format::default_for(3200, 2000)
            },
            experimental_codes: false,
            epsilon: 0.10,
            window: 64,
            rho: 0.0,
            initial_counter: None,
            hold: 8,
            refresh_hz: 120.0,
            fps: 30.0,
            sensor: None,
            scale: DEFAULT_SCALE,
            rotation_deg: 0.4,
            yaw_deg: 3.0,
            pitch_deg: -2.0,
            blur: 1.0,
            vignetting: 0.25,
            exposure_ms: 8.0,
            readout_ms: DEFAULT_READOUT_MS,
            phase_ms: 0.0,
            start_s: 0.0,
            seconds: None,
            drop: 0.0,
            drift_px_s: 0.5,
            seed: 1,
            max_bytes: DEFAULT_MAX_BYTES,
            channel_json: None,
            emitted: None,
            emitted_txlog: None,
            program: None,
        }
    }
}

/// Un type du programme émis (bilan `synth.json`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SynthTypeInfo {
    /// Type (`c2:3`).
    #[serde(rename = "type")]
    pub label: String,
    /// États du type par période.
    pub count: u32,
    /// Symboles par bloc.
    pub m: usize,
    /// Blocs par état.
    pub blocks: usize,
    /// Symboles de données par état.
    pub data_symbols: usize,
}

/// Bilan de `fast-synth`.
#[derive(Debug, Clone, Default, Serialize)]
pub struct FastSynthReport {
    /// Nature (toujours SIMULATION).
    pub nature: String,
    /// Jeu écrit.
    pub capture: String,
    /// Contenu.
    pub content: String,
    /// Fichier émis.
    pub source: Option<String>,
    /// SHA-256 du fichier émis.
    pub source_sha256: Option<String>,
    /// Taille.
    pub file_size: Option<u64>,
    /// Chunks.
    pub chunk_count: Option<u32>,
    /// K.
    pub k: Option<u32>,
    /// Étiquette (hex).
    pub tag: Option<String>,
    /// Format FF1.
    pub format: Option<FormatInfo>,
    /// Blocs par état.
    pub blocks_per_state: usize,
    /// Symboles par bloc.
    pub symbols_per_block: usize,
    /// Symboles de données par état.
    pub data_symbols_per_state: usize,
    /// Fenêtres du carrousel.
    pub windows: u32,
    /// ε, W, ρ.
    pub epsilon: f64,
    /// W.
    pub window: u32,
    /// ρ.
    pub rho: f64,
    /// Compteur du premier état émis.
    pub initial_counter: u32,
    /// Tenue.
    pub hold: u32,
    /// Rafraîchissement (Hz).
    pub refresh_hz: f64,
    /// États par seconde nominaux.
    pub states_per_s: f64,
    /// Cadence caméra.
    pub fps: f64,
    /// Capteur.
    pub sensor: (u32, u32),
    /// Échelle (vue de face).
    pub scale: f64,
    /// Arrivée de la caméra (s).
    pub start_s: f64,
    /// Premier état visible par la caméra.
    pub first_state_filmed: u64,
    /// États nécessaires depuis l'arrivée de la caméra, sans aucune perte (modèle de comptage :
    /// chunk complet à K + 2 symboles distincts), CALCUL.
    pub states_needed_zero_loss: Option<u64>,
    /// Durée filmée (s capteur).
    pub seconds: f64,
    /// Images écrites.
    pub frames_written: u64,
    /// Images perdues (horloge et `--drop`).
    pub frames_dropped: u64,
    /// États produits par le carrousel.
    pub states_produced: u64,
    /// États rendus.
    pub states_rendered: u64,
    /// Octets de `luma.raw`.
    pub bytes_written: u64,
    /// Budget disque atteint (jeu arrêté avant la durée demandée).
    pub budget_reached: bool,
    /// Reconstructions du canal (dérive).
    pub channel_rebuilds: u64,
    /// Durée murale (s).
    pub wall_s: f64,
    /// Durée murale moyenne d'une image (ms, rendu, canal et écriture).
    pub ms_per_frame: f64,
    /// Dossier de l'émetteur réel filmé (essai croisé), sinon `None` (états produits ici).
    pub emitted: Option<String>,
    /// Présentations de l'émetteur réel lues dans son journal `--txlog` (sinon tenue nominale).
    pub emitted_presents: Option<u64>,
    /// États de l'émetteur réel disponibles (`states.raw`).
    pub emitted_states: Option<u64>,
    /// Images d'états relues dans `states.raw` dont le SHA-256 est contrôlé contre l'index.
    pub emitted_images_checked: u64,
    /// Programme de types (session mêlée) ; `format` et les tailles par état sont alors ceux
    /// du premier type déclaré.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub program: Option<String>,
    /// Types du programme.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub types: Vec<SynthTypeInfo>,
}

/// Une ligne de `states.jsonl` de l'émetteur (chemin hors écran, lot L5).
#[derive(Debug, Clone)]
pub struct EmittedState {
    /// Compteur du bandeau.
    pub counter: u32,
    /// Décalage de l'image dans `states.raw`.
    pub offset: u64,
    /// SHA-256 de l'image (hexadécimal).
    pub sha256: String,
    /// Symboles de données portés.
    pub data_symbols: u64,
    /// Blocs de données.
    pub data_blocks: u64,
    /// Type de l'état (session mêlée : `cell` et `code` de l'index).
    pub kind: Option<Ff1Type>,
}

/// Émission RÉELLE enregistrée hors écran par l'émetteur produit (`vorqalux-tx send --profile
/// fast --offscreen DOSSIER --store raw --states N`, lot L5) : images luma exactes de chaque
/// état (`states.raw`, `L × H` octets par état), index (`states.jsonl`), bilan (`summary.json`)
/// et, si donné, journal `--txlog` (`vorqalux-ff1-txlog-1`) dont les lignes `state` disent quelles
/// présentations ont montré quel état (prolongations comprises). Sert l'essai croisé des deux
/// binaires : la caméra synthétique filme ces images au lieu de produire les états elle-même.
pub struct EmittedDump {
    /// Format FF1 annoncé (bilan de l'émetteur).
    pub format: Ff1Format,
    /// Code expérimental (4 à 6).
    pub experimental_code: bool,
    /// Tenue.
    pub hold: u32,
    /// Rafraîchissement simulé (Hz).
    pub hz: f64,
    /// Étiquette du fichier.
    pub tag: [u8; 8],
    /// Nom, taille, SHA-256, chunks et K du fichier émis.
    pub file_name: String,
    /// Taille.
    pub file_size: u64,
    /// SHA-256 (hexadécimal).
    pub file_sha256: String,
    /// Chunks.
    pub chunk_count: u32,
    /// K.
    pub k: u32,
    /// Compteur du premier état.
    pub initial_counter: u32,
    /// Paramètres du carrousel de l'émetteur (pour le CALCUL des états nécessaires ; session
    /// mêlée : `m` et `B` du premier type, réglages communs).
    pub params: Option<FastParams>,
    /// Programme d'une émission mêlée (forme canonique) et sa vue du carrousel.
    pub program: Option<(String, FastProgram)>,
    /// États indexés, par rang.
    pub states: Vec<EmittedState>,
    /// Présentation `k` → rang de l'état affiché (journal), sinon tenue nominale.
    pub timeline: Option<Vec<u64>>,
    raw: File,
    frame_len: usize,
    checked: u64,
}

fn json_u64(v: &serde_json::Value, key: &str, what: &str) -> Result<u64, CliError> {
    v.get(key)
        .and_then(serde_json::Value::as_u64)
        .ok_or_else(|| CliError::Other(format!("{what} : champ « {key} » absent ou invalide")))
}

fn json_f64(v: &serde_json::Value, key: &str, what: &str) -> Result<f64, CliError> {
    v.get(key)
        .and_then(serde_json::Value::as_f64)
        .ok_or_else(|| CliError::Other(format!("{what} : champ « {key} » absent ou invalide")))
}

fn json_str<'a>(v: &'a serde_json::Value, key: &str, what: &str) -> Result<&'a str, CliError> {
    v.get(key)
        .and_then(serde_json::Value::as_str)
        .ok_or_else(|| CliError::Other(format!("{what} : champ « {key} » absent ou invalide")))
}

fn small_int<T: TryFrom<u64>>(v: u64, key: &str, what: &str) -> Result<T, CliError> {
    T::try_from(v).map_err(|_| CliError::Other(format!("{what} : « {key} » = {v} hors limites")))
}

impl EmittedDump {
    /// Ouvre le dossier hors écran `dir` de l'émetteur et, si donné, son journal `txlog`.
    /// Toute incohérence (index sans images brutes, compteur du journal différent de l'index,
    /// présentation sans état, étiquette différente) est une erreur.
    pub fn open(dir: &Path, txlog: Option<&Path>) -> Result<EmittedDump, CliError> {
        use std::io::BufRead;
        let what = "summary.json de l'émetteur";
        let summary: serde_json::Value =
            serde_json::from_slice(&fs::read(dir.join("summary.json")).ctx(format!(
                "lecture de {} (dossier --offscreen de vorqalux-tx)",
                dir.join("summary.json").display()
            ))?)?;
        let screen = summary
            .get("screen")
            .and_then(serde_json::Value::as_array)
            .filter(|a| a.len() == 2)
            .ok_or_else(|| CliError::Other(format!("{what} : « screen » absent")))?;
        let (sw, sh) = (
            screen[0].as_u64().unwrap_or(0),
            screen[1].as_u64().unwrap_or(0),
        );
        let hz = json_f64(&summary, "hz", what)?;
        let hold: u32 = small_int(json_u64(&summary, "hold", what)?, "hold", what)?;
        if hold == 0 || !hz.is_finite() || hz <= 0.0 {
            return Err(CliError::Other(format!(
                "{what} : tenue ou fréquence nulle"
            )));
        }
        let e = summary
            .get("emission")
            .ok_or_else(|| CliError::Other(format!("{what} : « emission » absent")))?;
        let f = e
            .get("format")
            .ok_or_else(|| CliError::Other(format!("{what} : « emission.format » absent")))?;
        let format = Ff1Format {
            width: small_int(json_u64(f, "width", what)?, "width", what)?,
            height: small_int(json_u64(f, "height", what)?, "height", what)?,
            module: small_int(json_u64(f, "module", what)?, "module", what)?,
            cell_px: small_int(json_u64(f, "cell_px", what)?, "cell_px", what)?,
            code: small_int(json_u64(f, "code", what)?, "code", what)?,
        };
        if (u64::from(format.width), u64::from(format.height)) != (sw, sh) {
            return Err(CliError::Other(format!(
                "{what} : format {}×{} différent de l'écran {sw}×{sh}",
                format.width, format.height
            )));
        }
        let experimental_code = f
            .get("experimental_code")
            .and_then(serde_json::Value::as_bool)
            .unwrap_or(false);
        let tag_hex = json_str(e, "tag", what)?;
        let mut tag = [0u8; 8];
        if tag_hex.len() != 16 {
            return Err(CliError::Other(format!("{what} : étiquette « {tag_hex} »")));
        }
        for (i, b) in tag.iter_mut().enumerate() {
            *b = u8::from_str_radix(&tag_hex[2 * i..2 * i + 2], 16)
                .map_err(|_| CliError::Other(format!("{what} : étiquette « {tag_hex} »")))?;
        }
        let chunk_count: u32 = small_int(json_u64(e, "chunk_count", what)?, "chunk_count", what)?;
        let k: u32 = small_int(json_u64(e, "k", what)?, "k", what)?;
        let params = (|| -> Option<FastParams> {
            let cap = e.get("capacity")?;
            Some(FastParams {
                chunk_count,
                k,
                m: u32::try_from(cap.get("symbols_per_block")?.as_u64()?).ok()?,
                blocks_per_state: u32::try_from(cap.get("blocks")?.as_u64()?).ok()?,
                config: FastConfig {
                    epsilon_ppm: (e.get("epsilon")?.as_f64()? * 1e6).round() as u32,
                    window: u32::try_from(e.get("window")?.as_u64()?).ok()?,
                    catchup_permille: (e.get("rho")?.as_f64()? * 1000.0).round() as u32,
                    max_tours: if e.get("single_pass")?.as_bool()? {
                        Some(1)
                    } else {
                        None
                    },
                },
            })
        })();
        // Émission mêlée : programme (types, m, B, table `T`) du bilan de l'émetteur.
        let program = match e.get("program") {
            None => None,
            Some(p) => {
                let what = "summary.json de l'émetteur, emission.program";
                let text = json_str(p, "text", what)?.to_owned();
                let types = p
                    .get("types")
                    .and_then(serde_json::Value::as_array)
                    .filter(|a| !a.is_empty() && a.len() <= MAX_TYPES)
                    .ok_or_else(|| CliError::Other(format!("{what} : « types » invalide")))?
                    .iter()
                    .map(|t| {
                        Ok(TypeShape {
                            m: small_int(json_u64(t, "m", what)?, "m", what)?,
                            blocks_per_state: small_int(
                                json_u64(t, "blocks", what)?,
                                "blocks",
                                what,
                            )?,
                        })
                    })
                    .collect::<Result<Vec<_>, CliError>>()?;
                let slots = p
                    .get("slots")
                    .and_then(serde_json::Value::as_array)
                    .filter(|a| a.len() <= vq_fast::ff1::program::MAX_PERIOD)
                    .ok_or_else(|| CliError::Other(format!("{what} : « slots » invalide")))?
                    .iter()
                    .map(|v| {
                        v.as_u64()
                            .and_then(|x| u8::try_from(x).ok())
                            .ok_or_else(|| CliError::Other(format!("{what} : « slots » invalide")))
                    })
                    .collect::<Result<Vec<u8>, CliError>>()?;
                Some((text, FastProgram { types, slots }))
            }
        };
        let frame_len = usize::from(format.width) * usize::from(format.height);
        // Index des états.
        let what = "states.jsonl de l'émetteur";
        let index = File::open(dir.join("states.jsonl")).ctx(format!(
            "ouverture de {}",
            dir.join("states.jsonl").display()
        ))?;
        let mut states = Vec::new();
        for (i, line) in std::io::BufReader::new(index).lines().enumerate() {
            let line = line.ctx("lecture de states.jsonl")?;
            if line.trim().is_empty() {
                continue;
            }
            let v: serde_json::Value = serde_json::from_str(&line)?;
            if json_u64(&v, "seq", what)? != states.len() as u64 {
                return Err(CliError::Other(format!(
                    "{what} : ligne {} hors d'ordre",
                    i + 1
                )));
            }
            let offset = v
                .get("offset")
                .and_then(serde_json::Value::as_u64)
                .ok_or_else(|| {
                    CliError::Other(format!(
                    "{what} : pas d'image brute (relancer l'émetteur avec --store raw --states N)"
                ))
                })?;
            if json_u64(&v, "len", what)? != frame_len as u64 {
                return Err(CliError::Other(format!(
                    "{what} : taille d'image incohérente"
                )));
            }
            states.push(EmittedState {
                counter: small_int(json_u64(&v, "counter", what)?, "counter", what)?,
                offset,
                sha256: json_str(&v, "sha256", what)?.to_owned(),
                data_symbols: json_u64(&v, "data_symbols", what).unwrap_or(0),
                data_blocks: json_u64(&v, "data_blocks", what).unwrap_or(0),
                kind: match (v.get("cell"), v.get("code")) {
                    (Some(c), Some(k)) => {
                        Some(Ff1Type {
                            cell_px: c.as_u64().and_then(|x| u8::try_from(x).ok()).ok_or_else(
                                || CliError::Other(format!("{what} : « cell » invalide")),
                            )?,
                            code: k.as_u64().and_then(|x| u8::try_from(x).ok()).ok_or_else(
                                || CliError::Other(format!("{what} : « code » invalide")),
                            )?,
                        })
                    }
                    _ => None,
                },
            });
        }
        if states.is_empty() {
            return Err(CliError::Other(format!("{what} : aucun état")));
        }
        let raw_path = dir.join("states.raw");
        let raw = File::open(&raw_path).ctx(format!("ouverture de {}", raw_path.display()))?;
        let raw_len = raw.metadata().ctx("states.raw")?.len();
        let need = states
            .iter()
            .map(|s| s.offset + frame_len as u64)
            .max()
            .unwrap_or(0);
        if raw_len < need {
            return Err(CliError::Other(format!(
                "states.raw : {raw_len} octets, {need} attendus (enregistrement tronqué)"
            )));
        }
        // Journal : présentation → état.
        let timeline = match txlog {
            None => None,
            Some(p) => {
                let what = "journal --txlog de l'émetteur";
                let fh = File::open(p).ctx(format!("ouverture de {}", p.display()))?;
                let mut tl: Vec<u64> = Vec::new();
                let mut started = false;
                for line in std::io::BufReader::new(fh).lines() {
                    let line = line.ctx("lecture du journal --txlog")?;
                    if line.trim().is_empty() {
                        continue;
                    }
                    let v: serde_json::Value = serde_json::from_str(&line)?;
                    match v.get("type").and_then(serde_json::Value::as_str) {
                        Some("start") => {
                            if json_str(&v, "format", what)? != "vorqalux-ff1-txlog-1" {
                                return Err(CliError::Other(format!("{what} : format inconnu")));
                            }
                            let t = v.get("emission").map(|e| json_str(e, "tag", what));
                            if !matches!(t, Some(Ok(t)) if t == tag_hex) {
                                return Err(CliError::Other(format!(
                                    "{what} : étiquette différente de celle du dossier hors écran"
                                )));
                            }
                            started = true;
                        }
                        Some("state") => {
                            let seq = json_u64(&v, "seq", what)?;
                            let counter = json_u64(&v, "counter", what)?;
                            let st = states.get(seq as usize).ok_or_else(|| {
                                CliError::Other(format!("{what} : état {seq} absent de l'index"))
                            })?;
                            if u64::from(st.counter) != counter {
                                return Err(CliError::Other(format!(
                                    "{what} : état {seq}, compteur {counter} ≠ {} de l'index",
                                    st.counter
                                )));
                            }
                            let (a, b) = (
                                json_u64(&v, "first_present", what)?,
                                json_u64(&v, "last_present", what)?,
                            );
                            if b < a || b > 50_000_000 {
                                return Err(CliError::Other(format!(
                                    "{what} : présentations {a}..{b} invalides"
                                )));
                            }
                            if tl.len() <= b as usize {
                                tl.resize(b as usize + 1, u64::MAX);
                            }
                            for slot in &mut tl[a as usize..=b as usize] {
                                *slot = seq;
                            }
                        }
                        _ => {}
                    }
                }
                if !started {
                    return Err(CliError::Other(format!("{what} : ligne « start » absente")));
                }
                if tl.is_empty() || tl.contains(&u64::MAX) {
                    return Err(CliError::Other(format!(
                        "{what} : présentations sans état (journal incomplet)"
                    )));
                }
                Some(tl)
            }
        };
        Ok(EmittedDump {
            format,
            experimental_code,
            hold,
            hz,
            tag,
            file_name: json_str(e, "file_name", "summary.json")
                .unwrap_or("-")
                .to_owned(),
            file_size: json_u64(e, "file_size", "summary.json")?,
            file_sha256: json_str(e, "file_sha256", "summary.json")?.to_owned(),
            chunk_count,
            k,
            initial_counter: small_int(
                json_u64(e, "initial_counter", "summary.json")?,
                "initial_counter",
                "summary.json",
            )?,
            params,
            program,
            states,
            timeline,
            raw,
            frame_len,
            checked: 0,
        })
    }

    /// Présentations couvertes (journal) ou états × tenue.
    pub fn presents(&self) -> u64 {
        self.timeline
            .as_ref()
            .map_or(self.states.len() as u64 * u64::from(self.hold), |t| {
                t.len() as u64
            })
    }

    /// Rang de l'état affiché à la présentation `k` (`None` : émission finie).
    pub fn seq_at(&self, k: u64) -> Option<u64> {
        match &self.timeline {
            Some(t) => t.get(k as usize).copied(),
            None => {
                let s = k / u64::from(self.hold);
                (s < self.states.len() as u64).then_some(s)
            }
        }
    }

    /// Instants (s) de la première et de la fin de la dernière présentation de l'état `seq`.
    fn span_s(&self, seq: u64) -> (f64, f64) {
        let (a, b) = match &self.timeline {
            Some(t) => {
                let a = t.iter().position(|&s| s == seq).unwrap_or(0) as u64;
                let b = t.iter().rposition(|&s| s == seq).unwrap_or(0) as u64 + 1;
                (a, b)
            }
            None => (seq * u64::from(self.hold), (seq + 1) * u64::from(self.hold)),
        };
        (a as f64 / self.hz, b as f64 / self.hz)
    }

    /// Relit l'image de l'état `seq` et contrôle son SHA-256 contre l'index.
    fn read(&mut self, seq: u64, buf: &mut Vec<u8>) -> Result<(), String> {
        use sha2::{Digest, Sha256};
        use std::io::{Read, Seek, SeekFrom};
        let st = self
            .states
            .get(seq as usize)
            .ok_or_else(|| format!("état {seq} absent de states.raw"))?;
        buf.resize(self.frame_len, 0);
        self.raw
            .seek(SeekFrom::Start(st.offset))
            .and_then(|_| self.raw.read_exact(buf))
            .map_err(|e| format!("states.raw, état {seq} : {e}"))?;
        if hex(&Sha256::digest(&buf[..])) != st.sha256 {
            return Err(format!(
                "states.raw, état {seq} : SHA-256 différent de states.jsonl"
            ));
        }
        self.checked += 1;
        Ok(())
    }
}

/// Fichier source préparé pour l'émission.
fn open_tx(path: &Path) -> Result<TxSession, CliError> {
    Ok(TxSession::open(
        path,
        &TxConfig {
            policy: PolicyChoice::P0Carousel,
            ..TxConfig::default()
        },
        &mut |_, _| {},
        &AtomicBool::new(false),
    )?)
}

enum Source {
    File(Box<Ff1StateProducer>),
    Mire(u32),
    /// Images enregistrées par l'émetteur réel (essai croisé) et tampon de lecture.
    Emitted(Box<EmittedDump>, Vec<u8>),
}

struct ScreenState {
    source: Source,
    renderer: Ff1Renderer,
    lut: [f32; 256],
    next: u64,
    /// États à partir desquels on rend (avant : produits sans rendu, caméra pas encore là).
    render_from: u64,
    recent: VecDeque<(u64, Arc<LinearImage>)>,
    txlog: BufWriter<File>,
    hold: u32,
    refresh_hz: f64,
    error: Option<String>,
    rendered: u64,
    /// Session mêlée : `txlog.csv` porte le type de chaque état en dernière colonne.
    mixed: bool,
}

impl ScreenState {
    fn produce(&mut self, s: u64) -> Result<(), String> {
        while self.next <= s {
            let idx = self.next;
            let render = idx >= self.render_from && idx + 3 >= s;
            let t0 = idx as f64 * f64::from(self.hold) / self.refresh_hz;
            let t1 = (idx + 1) as f64 * f64::from(self.hold) / self.refresh_hz;
            let ScreenState {
                source,
                renderer,
                lut,
                txlog,
                mixed,
                ..
            } = self;
            let mixed = *mixed;
            let gray: Option<Vec<f32>> = match source {
                Source::File(p) => {
                    let st = p.next_state().map_err(|e| e.to_string())?;
                    let (mut syms, mut data_blocks, mut cmin, mut cmax) =
                        (0u64, 0u32, u32::MAX, 0u32);
                    let mut kind0 = "bourrage";
                    for (j, sp) in st.specs.iter().enumerate() {
                        if j == 0 {
                            kind0 = match sp {
                                BlockSpec::ManifestAndData(Some(_)) => "manifeste+donnees",
                                BlockSpec::ManifestAndData(None) => "manifeste_seul",
                                BlockSpec::Data(_) => "donnees",
                                BlockSpec::Padding => "bourrage",
                            };
                        }
                        if let Some(g) = sp.group() {
                            syms += u64::from(g.count);
                            data_blocks += 1;
                            cmin = cmin.min(g.chunk);
                            cmax = cmax.max(g.chunk);
                        }
                    }
                    writeln!(
                        txlog,
                        "{idx},{},{t0:.6},{t1:.6},{syms},{data_blocks},{kind0},{},{},{}{}",
                        st.counter,
                        if cmin == u32::MAX {
                            String::new()
                        } else {
                            cmin.to_string()
                        },
                        if cmin == u32::MAX {
                            String::new()
                        } else {
                            cmax.to_string()
                        },
                        u8::from(render),
                        if mixed {
                            format!(",{}", Ff1Type::of(&st.format))
                        } else {
                            String::new()
                        }
                    )
                    .map_err(|e| e.to_string())?;
                    if render {
                        let refs = st.payload_refs();
                        let img = renderer
                            .render_typed(st.kind, st.counter, &refs)
                            .map_err(|e| e.to_string())?;
                        Some(img.iter().map(|&c| lut[usize::from(c)]).collect())
                    } else {
                        None
                    }
                }
                Source::Emitted(d, buf) => {
                    let st = d
                        .states
                        .get(idx as usize)
                        .ok_or_else(|| format!("état {idx} absent de l'émission enregistrée"))?;
                    let (t0, t1) = d.span_s(idx);
                    writeln!(
                        txlog,
                        "{idx},{},{t0:.6},{t1:.6},{},{},emetteur,,,{}{}",
                        st.counter,
                        st.data_symbols,
                        st.data_blocks,
                        u8::from(render),
                        match (mixed, st.kind) {
                            (true, Some(k)) => format!(",{k}"),
                            (true, None) => ",".to_string(),
                            _ => String::new(),
                        }
                    )
                    .map_err(|e| e.to_string())?;
                    if render {
                        d.read(idx, buf)?;
                        Some(buf.iter().map(|&c| lut[usize::from(c)]).collect())
                    } else {
                        None
                    }
                }
                Source::Mire(c0) => {
                    let counter = c0.wrapping_add(idx as u32);
                    writeln!(
                        txlog,
                        "{idx},{counter},{t0:.6},{t1:.6},0,0,mire,,,{}",
                        u8::from(render)
                    )
                    .map_err(|e| e.to_string())?;
                    if render {
                        let img = renderer.render_mire(counter).map_err(|e| e.to_string())?;
                        Some(img.iter().map(|&c| lut[usize::from(c)]).collect())
                    } else {
                        None
                    }
                }
            };
            if let Some(data) = gray {
                let g = self.renderer.geometry();
                let (w, h) = (u32::from(g.format.width), u32::from(g.format.height));
                let img = LinearImage::new(w, h, data).map_err(|e| e.to_string())?;
                self.rendered += 1;
                self.recent.push_back((idx, Arc::new(img)));
                while self.recent.len() > RECENT_STATES {
                    self.recent.pop_front();
                }
            }
            self.next += 1;
        }
        Ok(())
    }

    fn image(&mut self, s: u64) -> Option<Arc<LinearImage>> {
        if let Err(e) = self.produce(s) {
            self.error.get_or_insert(e);
            return None;
        }
        self.recent
            .iter()
            .rev()
            .find(|e| e.0 == s)
            .map(|e| Arc::clone(&e.1))
    }
}

/// Écran FF1 piloté par le producteur d'états : la présentation `k` montre l'état `⌊k/tenue⌋`.
struct Ff1Screen {
    width: u32,
    height: u32,
    hold: i64,
    idle: LinearImage,
    state: RefCell<ScreenState>,
}

impl ScreenSource for Ff1Screen {
    fn dimensions(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    fn presentation(&self, index: i64, _t_start_s: f64) -> Cow<'_, LinearImage> {
        if index < 0 {
            return Cow::Borrowed(&self.idle);
        }
        // Émission enregistrée : l'état de la présentation vient du journal de l'émetteur (ou de
        // sa tenue) ; au-delà de sa fin, l'écran est éteint (image de repos).
        let mapped = match &self.state.borrow().source {
            Source::Emitted(d, _) => Some(d.seq_at(index as u64)),
            _ => None,
        };
        let s = match mapped {
            Some(Some(s)) => s,
            Some(None) => return Cow::Borrowed(&self.idle),
            None => (index / self.hold) as u64,
        };
        let img = self.state.borrow_mut().image(s);
        match img {
            // Copie : `vq-sim` ne demande chaque présentation qu'une fois (cache).
            Some(img) => Cow::Owned((*img).clone()),
            None => {
                let mut st = self.state.borrow_mut();
                if st.error.is_none() {
                    st.error = Some(format!("état {s} hors de l'historique gardé"));
                }
                Cow::Borrowed(&self.idle)
            }
        }
    }
}

/// États nécessaires d'une session mêlée (même modèle que [`states_needed`]) : carrousel à N
/// types de `chunk_count` chunks de `k` symboles, réglages `config`, programme `program`,
/// premier compteur `counter0` ; récepteur arrivé à l'état `from`.
pub fn states_needed_program(
    chunk_count: u32,
    k: u32,
    config: FastConfig,
    program: FastProgram,
    counter0: u32,
    from: u64,
    cap: u64,
) -> Option<u64> {
    let mut fc = FastCarousel::new_mixed(chunk_count, k, config, program, counter0).ok()?;
    count_needed(chunk_count, k, from, cap, |specs, s| {
        fc.next_state_at(counter0.wrapping_add(s as u32), specs);
        !fc.finished()
    })
}

/// Modèle de comptage : `next(specs, s)` remplit l'état `s` et rend faux quand l'émission est
/// finie.
fn count_needed(
    chunk_count: u32,
    k: u32,
    from: u64,
    cap: u64,
    mut next: impl FnMut(&mut Vec<BlockSpec>, u64) -> bool,
) -> Option<u64> {
    let need = k + 2;
    let mut got = vec![0u32; chunk_count as usize];
    let mut done = 0u32;
    let mut specs = Vec::new();
    let mut s = 0u64;
    while s < from.saturating_add(cap) {
        let more = next(&mut specs, s);
        if s >= from {
            for g in specs.iter().filter_map(BlockSpec::group) {
                let n = &mut got[g.chunk as usize];
                if *n < need {
                    *n += g.count;
                    if *n >= need {
                        done += 1;
                    }
                }
            }
            if done == chunk_count {
                return Some(s - from + 1);
            }
        }
        if !more {
            return None;
        }
        s += 1;
    }
    None
}

/// États nécessaires (modèle de comptage, aucune perte, chunk complet à K + 2 symboles
/// distincts) pour un récepteur qui arrive à l'état `from`.
pub fn states_needed(params: FastParams, from: u64, cap: u64) -> Option<u64> {
    let mut fc = FastCarousel::new(params).ok()?;
    let need = params.k + 2;
    let mut got = vec![0u32; params.chunk_count as usize];
    let mut done = 0u32;
    let mut specs = Vec::new();
    let mut s = 0u64;
    while s < from.saturating_add(cap) {
        fc.next_state_into(&mut specs);
        if s >= from {
            for g in specs.iter().filter_map(BlockSpec::group) {
                let n = &mut got[g.chunk as usize];
                if *n < need {
                    *n += g.count;
                    if *n >= need {
                        done += 1;
                    }
                }
            }
            if done == params.chunk_count {
                return Some(s - from + 1);
            }
        }
        if fc.finished() {
            return None;
        }
        s += 1;
    }
    None
}

fn generate(path: &Path, size: u64, seed: u64) -> Result<(), CliError> {
    let mut w = BufWriter::new(File::create(path).ctx(format!("création de {}", path.display()))?);
    let mut rng = SplitMix64(seed ^ 0x4C36_5359_4E54_0001);
    let mut buf = vec![0u8; 1 << 20];
    let mut left = size;
    while left > 0 {
        let n = left.min(buf.len() as u64) as usize;
        rng.fill(&mut buf[..n]);
        w.write_all(&buf[..n]).ctx("écriture du fichier généré")?;
        left -= n as u64;
    }
    w.flush().ctx("écriture du fichier généré")
}

fn even(v: f64) -> u32 {
    ((v / 2.0).ceil() as u32 * 2).max(64)
}

/// Paramètres du canal : `typical_phone` modifié (voir l'en-tête du module).
pub fn channel_params(o: &FastSynthOptions, sensor: (u32, u32)) -> Result<ChannelParams, CliError> {
    if let Some(p) = &o.channel_json {
        let s = fs::read_to_string(p).ctx(format!("lecture de {}", p.display()))?;
        let mut c = ChannelParams::from_json(&s)?;
        c.sensor.width = sensor.0;
        c.sensor.height = sensor.1;
        c.validate()?;
        return Ok(c);
    }
    let (w, h) = (f64::from(o.format.width), f64::from(o.format.height));
    let fit = (f64::from(sensor.0) / w).min(f64::from(sensor.1) / h);
    let mut p = ChannelParams::typical_phone();
    p.seed = o.seed;
    p.display.refresh_hz = o.refresh_hz;
    p.display.phase_s = 0.0;
    p.display.tx_encoding = TransferCurve::Srgb;
    p.geometry = Geometry::ScreenView(ScreenView {
        occupancy: o.scale / fit,
        rotation_deg: o.rotation_deg,
        yaw_deg: o.yaw_deg,
        pitch_deg: o.pitch_deg,
        offset_x_px: 0.0,
        offset_y_px: 0.0,
        hfov_deg: 70.0,
    });
    p.optics.psf_sigma_px = o.blur;
    p.optics.vignetting = o.vignetting;
    p.sensor.width = sensor.0;
    p.sensor.height = sensor.1;
    p.sensor.exposure_s = o.exposure_ms * 1e-3;
    p.sensor.readout_s = o.readout_ms * 1e-3;
    p.clock = ClockParams {
        fps: o.fps,
        phase_s: o.start_s + o.phase_ms * 1e-3,
        jitter_s: 0.0003,
        clock_offset_s: 1234.5,
        drift_ppm: 20.0,
        loss: GilbertElliott::none(),
        duplicate_prob: 0.0,
    };
    p.validate()?;
    Ok(p)
}

/// Exécute `fast-synth`.
pub fn run(o: &FastSynthOptions, progress: &mut dyn Write) -> Result<FastSynthReport, CliError> {
    let t_wall = Instant::now();
    // Essai croisé : l'émission enregistrée par l'émetteur réel impose format, tenue et
    // rafraîchissement.
    let mut emitted = None;
    let mut eff = o.clone();
    if let Some(dir) = &o.emitted {
        if o.file.is_some() || o.size.is_some() || o.content != SynthContent::File {
            return Err(CliError::Usage(
                "--emitted filme une émission enregistrée : FICHIER, --size et --content \
                 sont sans objet"
                    .into(),
            ));
        }
        let d = EmittedDump::open(dir, o.emitted_txlog.as_deref())?;
        eff.format = d.format;
        eff.hold = d.hold;
        eff.refresh_hz = d.hz;
        eff.experimental_codes |= d.experimental_code;
        eff.initial_counter = Some(d.initial_counter);
        emitted = Some(d);
    } else if o.emitted_txlog.is_some() {
        return Err(CliError::Usage("--emitted-txlog exige --emitted".into()));
    }
    let o = &eff;
    let codes = if o.experimental_codes {
        Ff1CodeSet::WithExperimental
    } else {
        Ff1CodeSet::Decided
    };
    if o.hold == 0 || o.refresh_hz <= 0.0 || o.fps <= 0.0 || o.scale <= 0.0 {
        return Err(CliError::Usage(
            "tenue, rafraîchissement, cadence et échelle > 0 exigés".into(),
        ));
    }
    // Programme de types (révision FF1-H) : sans objet pour une émission enregistrée (son
    // programme vient de son bilan) et pour les contenus sans fichier.
    let program = match &o.program {
        None => None,
        Some(_) if emitted.is_some() => {
            return Err(CliError::Usage(
                "--program est sans objet avec --emitted (le programme vient du bilan de \
                 l'émetteur)"
                    .into(),
            ))
        }
        Some(_) if o.content != SynthContent::File => {
            return Err(CliError::Usage(
                "--program : contenu « file » seulement".into(),
            ))
        }
        Some(t) => Some(
            Ff1Program::parse(t, codes).map_err(|e| CliError::Usage(format!("--program : {e}")))?,
        ),
    };
    let mixed = program.as_ref().is_some_and(Ff1Program::is_mixed)
        || emitted.as_ref().is_some_and(|d| d.program.is_some());
    fs::create_dir_all(&o.capture).ctx(format!("création de {}", o.capture.display()))?;
    // Géométries : une par type du programme (π partagée par cellule), sinon celle du format.
    let geos: Vec<Arc<Ff1Geometry>> = match &program {
        Some(p) => {
            p.capacities(o.format.width, o.format.height, o.format.module)
                .map_err(|e| CliError::Usage(format!("--program : {e}")))?;
            let mut cache = Ff1GeometryCache::new(codes, MAX_TYPES);
            p.formats(o.format.width, o.format.height, o.format.module)
                .into_iter()
                .map(|f| {
                    cache
                        .get(f)
                        .map_err(|e| CliError::Usage(format!("format FF1 : {e}")))
                })
                .collect::<Result<_, _>>()?
        }
        None => vec![Arc::new(
            Ff1Geometry::new_in(o.format, codes)
                .map_err(|e| CliError::Usage(format!("format FF1 : {e}")))?,
        )],
    };
    let geo = Arc::clone(&geos[0]);
    let cap = geo.capacity;
    let (w, h) = (u32::from(o.format.width), u32::from(o.format.height));
    let sensor = o.sensor.unwrap_or((
        even(f64::from(w) * o.scale * 1.10),
        even(f64::from(h) * o.scale * 1.10),
    ));
    let states_per_s = o.refresh_hz / f64::from(o.hold);
    let first_state = (o.start_s * states_per_s).floor().max(0.0) as u64;
    let mut rep = FastSynthReport {
        nature: "SIMULATION : caméra synthétique vq-sim NON calibrée sur le matériel ; outil de \
                 test de la chaîne logicielle, pas une mesure"
            .into(),
        capture: o.capture.display().to_string(),
        content: format!("{:?}", o.content),
        format: Some(geo.format.into()),
        blocks_per_state: cap.blocks,
        symbols_per_block: cap.symbols_per_block,
        data_symbols_per_state: cap.data_symbols,
        epsilon: o.epsilon,
        window: o.window,
        rho: o.rho,
        hold: o.hold,
        refresh_hz: o.refresh_hz,
        states_per_s,
        fps: o.fps,
        sensor,
        scale: o.scale,
        start_s: o.start_s,
        first_state_filmed: first_state,
        ..FastSynthReport::default()
    };
    let mut seed_rng = SplitMix64(o.seed ^ 0x0C07_17E2);
    let counter0 = o
        .initial_counter
        .unwrap_or_else(|| seed_rng.next_u64() as u32);
    rep.initial_counter = counter0;
    let plane = sensor.0 as usize * sensor.1 as usize;
    let mut writer = CaptureWriter::create(&o.capture, sensor.0 as usize, sensor.1 as usize)?;
    let mut truth = BufWriter::new(
        File::create(o.capture.join("truth_sim.jsonl")).ctx("création de truth_sim.jsonl")?,
    );
    let mut fields = FrameFields {
        exposure_ns: Some((o.exposure_ms * 1e6).round() as i64),
        frame_duration_ns: Some((1e9 / o.fps).round() as i64),
        rolling_shutter_skew_ns: Some((o.readout_ms * 1e6).round() as i64),
        ..FrameFields::default()
    };
    let mut drop_rng = SplitMix64(o.seed ^ 0x00D2_0905);
    if o.content == SynthContent::Noise {
        // Bruit seul : aucune trame, aucun canal.
        let secs = o.seconds.unwrap_or(2.0);
        let n = (secs * o.fps).ceil() as u64;
        let mut img = vec![0u8; plane];
        let mut rng = SplitMix64(o.seed ^ 0x0B21_7000);
        let mut dropped = 0u64;
        for k in 0..n {
            if o.drop > 0.0 && drop_rng.unit() < o.drop {
                dropped += 1;
                rep.frames_dropped += 1;
                continue;
            }
            if writer.bytes() + plane as u64 > o.max_bytes {
                rep.budget_reached = true;
                break;
            }
            for c in img.chunks_mut(8) {
                let v = rng.next_u64().to_le_bytes();
                for (d, s) in c.iter_mut().zip(v) {
                    *d = 64 + (s >> 1);
                }
            }
            fields.sensor_timestamp_ns = Some(1_234_500_000_000 + (k as f64 * 1e9 / o.fps) as i64);
            fields.dropped_before = dropped;
            let sw = sensor.0 as usize;
            writer.push(&fields, |y| &img[y * sw..(y + 1) * sw])?;
            dropped = 0;
        }
        rep.seconds = secs;
        rep.frames_written = writer.count();
        rep.bytes_written = writer.bytes();
        writer.finish(o.fps, "SIMULATION fast-synth : bruit seul")?;
        truth.flush().ctx("truth_sim.jsonl")?;
        rep.wall_s = t_wall.elapsed().as_secs_f64();
        write_report(&o.capture, &rep, None)?;
        return Ok(rep);
    }
    // Source : fichier (producteur d'états du lot L4) ou mire.
    let mut txlog =
        BufWriter::new(File::create(o.capture.join("txlog.csv")).ctx("création de txlog.csv")?);
    writeln!(
        txlog,
        "etat,compteur,t_debut_s,t_fin_s,symboles_donnees,blocs_donnees,bloc0,chunk_min,chunk_max,rendu{}",
        if mixed { ",type" } else { "" }
    )
    .ctx("txlog.csv")?;
    // Fin de l'émission enregistrée (s) : la caméra ne filme pas au-delà.
    let mut emitted_end_s: Option<f64> = None;
    let (source, renderer) = match o.content {
        SynthContent::File if emitted.is_some() => {
            let d = emitted.take().expect("vérifié");
            emitted_end_s = Some(d.presents() as f64 / d.hz);
            rep.source = Some(format!("{} (émetteur vorqalux-tx)", d.file_name));
            rep.source_sha256 = Some(d.file_sha256.clone());
            rep.file_size = Some(d.file_size);
            rep.chunk_count = Some(d.chunk_count);
            rep.k = Some(d.k);
            rep.tag = Some(hex(&d.tag));
            rep.windows = d
                .params
                .map_or(0, |p| p.chunk_count.div_ceil(p.config.window.max(1)));
            rep.window = d.params.map_or(o.window, |p| p.config.window);
            rep.epsilon = d
                .params
                .map_or(o.epsilon, |p| f64::from(p.config.epsilon_ppm) / 1e6);
            rep.rho = d
                .params
                .map_or(o.rho, |p| f64::from(p.config.catchup_permille) / 1e3);
            rep.emitted = o.emitted.as_ref().map(|p| p.display().to_string());
            rep.emitted_presents = d.timeline.as_ref().map(|t| t.len() as u64);
            rep.emitted_states = Some(d.states.len() as u64);
            // Premier état filmé : celui de la présentation à l'arrivée de la caméra.
            let k0 = (o.start_s * o.refresh_hz).floor().max(0.0) as u64;
            rep.first_state_filmed = d.seq_at(k0).unwrap_or(d.states.len() as u64);
            rep.states_needed_zero_loss = match (&d.program, d.params) {
                (Some((text, fp)), Some(p)) => {
                    rep.program = Some(text.clone());
                    states_needed_program(
                        p.chunk_count,
                        p.k,
                        p.config,
                        fp.clone(),
                        d.initial_counter,
                        rep.first_state_filmed,
                        50_000_000,
                    )
                }
                (None, Some(p)) => states_needed(p, rep.first_state_filmed, 50_000_000),
                _ => None,
            };
            let renderer = Ff1Renderer::new(Arc::clone(&geo), 0, d.tag)
                .map_err(|e| CliError::Other(e.to_string()))?;
            (Source::Emitted(Box::new(d), Vec::new()), renderer)
        }
        SynthContent::File => {
            let input = match (&o.file, o.size) {
                (Some(f), _) => f.clone(),
                (None, Some(s)) => {
                    let p = o.capture.join("source_synth.bin");
                    generate(&p, s, o.gen_seed)?;
                    p
                }
                (None, None) => return Err(CliError::Usage("FICHIER ou --size exigé".into())),
            };
            rep.source = Some(input.display().to_string());
            rep.source_sha256 = Some(hex(&sha256_file(&input)?));
            let mut config = FastConfig::with_epsilon(o.epsilon);
            config.window = o.window;
            config.catchup_permille = (o.rho.clamp(0.0, 0.5) * 1000.0).round() as u32;
            let producer = match &program {
                Some(p) => Ff1StateProducer::with_program(
                    open_tx(&input)?,
                    p,
                    o.format.width,
                    o.format.height,
                    o.format.module,
                    config,
                    counter0,
                )?,
                None => Ff1StateProducer::new(open_tx(&input)?, o.format, codes, config, counter0)?,
            };
            let m = producer.session().manifest();
            rep.file_size = Some(m.file_size);
            rep.chunk_count = Some(m.chunk_count);
            rep.k = Some(m.symbols_per_block());
            rep.windows = producer.carousel().windows();
            rep.tag = Some(hex(&producer.tag()));
            rep.states_needed_zero_loss = match producer.carousel().program() {
                Some(fp) => states_needed_program(
                    m.chunk_count,
                    m.symbols_per_block(),
                    config,
                    fp.clone(),
                    counter0,
                    first_state,
                    50_000_000,
                ),
                None => states_needed(*producer.carousel().params(), first_state, 50_000_000),
            };
            if let Some(p) = &program {
                rep.program = Some(p.to_string());
                rep.types = p
                    .entries()
                    .iter()
                    .zip(&geos)
                    .map(|(e, g)| SynthTypeInfo {
                        label: e.kind.to_string(),
                        count: e.count,
                        m: g.capacity.symbols_per_block,
                        blocks: g.capacity.blocks,
                        data_symbols: g.capacity.data_symbols,
                    })
                    .collect();
            }
            let renderer = Ff1Renderer::new_typed(geos.clone(), producer.flags(), producer.tag())
                .map_err(|e| CliError::Other(e.to_string()))?;
            (Source::File(Box::new(producer)), renderer)
        }
        SynthContent::Mire => {
            let renderer = Ff1Renderer::new(Arc::clone(&geo), vq_fast::ff1::FLAG_MIRE, [0; 8])
                .map_err(|e| CliError::Other(e.to_string()))?;
            (Source::Mire(counter0), renderer)
        }
        SynthContent::Noise => unreachable!("traité plus haut"),
    };
    let mut seconds = o
        .seconds
        .unwrap_or_else(|| match rep.states_needed_zero_loss {
            Some(n) => (n as f64 * 1.10 + 6.0) / states_per_s,
            None => 2.0,
        });
    if let Some(end) = emitted_end_s {
        // Au-delà de la dernière présentation enregistrée, l'écran est éteint.
        if o.seconds.is_none() || seconds > end - o.start_s {
            seconds = (end - o.start_s).max(0.0);
        }
    }
    rep.seconds = seconds;
    let mut lut = [0f32; 256];
    for (i, v) in lut.iter_mut().enumerate() {
        *v = TransferCurve::Srgb.decode(i as f64 / 255.0) as f32;
    }
    let idle = LinearImage::filled(w, h, lut[128])?;
    let screen = Ff1Screen {
        width: w,
        height: h,
        hold: i64::from(o.hold),
        idle,
        state: RefCell::new(ScreenState {
            source,
            renderer,
            lut,
            next: 0,
            render_from: rep.first_state_filmed.saturating_sub(2),
            recent: VecDeque::new(),
            txlog,
            hold: o.hold,
            refresh_hz: o.refresh_hz,
            error: None,
            rendered: 0,
            mixed,
        }),
    };
    let mut params = channel_params(o, sensor)?;
    fs::write(o.capture.join("synth_channel.json"), params.to_json()?)
        .ctx("écriture de synth_channel.json")?;
    let clock = CameraClock::new(params.clock.clone(), params.seed)?;
    let mut channel = Channel::new(params.clone(), w, h)?;
    let mut cache = PresentationCache::default();
    let end_t = o.start_s + seconds;
    let mut next_rebuild = o.start_s + 1.0;
    let mut dropped = 0u64;
    let zero_row = vec![0u8; sensor.0 as usize];
    for ev in clock {
        if ev.t_start_s > end_t {
            break;
        }
        if ev.kind == CaptureKind::Dropped || (o.drop > 0.0 && drop_rng.unit() < o.drop) {
            dropped += 1;
            rep.frames_dropped += 1;
            continue;
        }
        if o.drift_px_s != 0.0 && o.channel_json.is_none() && ev.t_start_s >= next_rebuild {
            // Dérive lente : l'image de l'écran glisse sur le capteur (support qui fléchit).
            let dt = ev.t_start_s - o.start_s;
            if let Geometry::ScreenView(v) = &mut params.geometry {
                v.offset_x_px = o.drift_px_s * dt * 0.8;
                v.offset_y_px = o.drift_px_s * dt * 0.6;
            }
            channel = Channel::new(params.clone(), w, h)?;
            cache = PresentationCache::default();
            rep.channel_rebuilds += 1;
            next_rebuild += 1.0;
        }
        if writer.bytes() + plane as u64 > o.max_bytes {
            rep.budget_reached = true;
            break;
        }
        let frame = channel.capture(&screen, ev.t_start_s, ev.index, &mut cache)?;
        if let Some(e) = screen.state.borrow().error.clone() {
            return Err(CliError::Other(format!("émetteur simulé : {e}")));
        }
        fields.sensor_timestamp_ns = i64::try_from(ev.timestamp_ns).ok();
        fields.dropped_before = dropped;
        writer.push(&fields, |y| frame.row(y as u32).unwrap_or(&zero_row))?;
        dropped = 0;
        // Vérité : présentations et compteurs couverts par l'image (toutes rangées).
        let mut pres = BTreeSet::new();
        for row in channel.row_weights(ev.t_start_s) {
            for (k, wgt) in row {
                if wgt > 0.0 {
                    pres.insert(k);
                }
            }
        }
        let (states, counters): (BTreeSet<i64>, Vec<u32>) = match &screen.state.borrow().source {
            // Émission enregistrée : état et compteur de chaque présentation selon l'émetteur.
            Source::Emitted(d, _) => {
                let states: BTreeSet<i64> = pres
                    .iter()
                    .filter(|k| **k >= 0)
                    .filter_map(|k| d.seq_at(*k as u64))
                    .map(|s| s as i64)
                    .collect();
                let counters = states
                    .iter()
                    .map(|s| d.states[*s as usize].counter)
                    .collect();
                (states, counters)
            }
            _ => {
                let states: BTreeSet<i64> = pres
                    .iter()
                    .map(|k| k.div_euclid(i64::from(o.hold)))
                    .collect();
                let counters = states
                    .iter()
                    .filter(|s| **s >= 0)
                    .map(|s| counter0.wrapping_add(*s as u32))
                    .collect();
                (states, counters)
            }
        };
        let line = serde_json::json!({
            "index": writer.count() - 1,
            "clock_index": ev.index,
            "t_start_s": ev.t_start_s,
            "dropped_before": fields.dropped_before,
            "presentations": pres.iter().collect::<Vec<_>>(),
            "states": states.iter().collect::<Vec<_>>(),
            "counters": counters,
        });
        writeln!(truth, "{line}").ctx("truth_sim.jsonl")?;
        if writer.count() % 60 == 0 {
            let _ = writeln!(
                progress,
                "[fast-synth] {} images ({:.1} s capteur), {} perdues, {:.1} Go",
                writer.count(),
                ev.t_start_s - o.start_s,
                rep.frames_dropped,
                writer.bytes() as f64 / 1e9
            );
        }
    }
    {
        let mut st = screen.state.borrow_mut();
        st.txlog.flush().ctx("txlog.csv")?;
        rep.states_produced = st.next;
        rep.states_rendered = st.rendered;
        if let Source::Emitted(d, _) = &st.source {
            rep.emitted_images_checked = d.checked;
        }
    }
    truth.flush().ctx("truth_sim.jsonl")?;
    rep.frames_written = writer.count();
    rep.bytes_written = writer.bytes();
    rep.wall_s = t_wall.elapsed().as_secs_f64();
    rep.ms_per_frame = if rep.frames_written > 0 {
        rep.wall_s * 1e3 / rep.frames_written as f64
    } else {
        0.0
    };
    writer.finish(
        o.fps,
        "SIMULATION fast-synth (caméra synthétique vq-sim non calibrée) : pas une mesure",
    )?;
    write_report(&o.capture, &rep, Some(&params))?;
    Ok(rep)
}

fn write_report(
    dir: &Path,
    r: &FastSynthReport,
    p: Option<&ChannelParams>,
) -> Result<(), CliError> {
    let v = serde_json::json!({ "bilan": r, "canal": p });
    fs::write(dir.join("synth.json"), serde_json::to_string_pretty(&v)?)
        .ctx("écriture de synth.json")
}

/// Résumé lisible.
pub fn print(out: &mut dyn Write, r: &FastSynthReport) -> std::io::Result<()> {
    writeln!(out, "fast-synth : {}", r.nature)?;
    writeln!(
        out,
        "jeu {} : {} images écrites ({} perdues), {:.2} s filmées à partir de {:.2} s, capteur {} × {}, {:.2} Go{}",
        r.capture,
        r.frames_written,
        r.frames_dropped,
        r.seconds,
        r.start_s,
        r.sensor.0,
        r.sensor.1,
        r.bytes_written as f64 / 1e9,
        if r.budget_reached { " (BUDGET DISQUE ATTEINT)" } else { "" }
    )?;
    if let Some(f) = r.format {
        writeln!(
            out,
            "émission : {} × {}, M = {}, c = {}, code {}, {} blocs × {} symboles ({} de données par état), tenue {} à {} Hz ({:.3} états/s), ε = {}, W = {}, ρ = {}",
            f.width, f.height, f.module, f.cell_px, f.code, r.blocks_per_state, r.symbols_per_block,
            r.data_symbols_per_state, r.hold, r.refresh_hz, r.states_per_s, r.epsilon, r.window, r.rho
        )?;
    }
    if let Some(p) = &r.program {
        writeln!(out, "programme de types {p} (session mêlée)")?;
        for t in &r.types {
            writeln!(
                out,
                "  type {} ×{} : {} blocs × {} symboles ({} de données par état)",
                t.label, t.count, t.blocks, t.m, t.data_symbols
            )?;
        }
    }
    if let Some(s) = &r.source_sha256 {
        writeln!(
            out,
            "fichier {} : {} octets, {} chunks, K = {}, SHA-256 {s}, étiquette {}",
            r.source.as_deref().unwrap_or("-"),
            r.file_size.unwrap_or(0),
            r.chunk_count.unwrap_or(0),
            r.k.unwrap_or(0),
            r.tag.as_deref().unwrap_or("-")
        )?;
    }
    if let Some(dir) = &r.emitted {
        writeln!(
            out,
            "émission RÉELLE de vorqalux-tx (hors écran) filmée : {dir}, {} états enregistrés, {} présentations du journal, {} images d'états relues (SHA-256 contrôlé)",
            r.emitted_states.unwrap_or(0),
            r.emitted_presents
                .map_or("- (tenue nominale)".into(), |v| v.to_string()),
            r.emitted_images_checked
        )?;
    }
    writeln!(
        out,
        "états produits {}, rendus {}, nécessaires sans perte depuis l'arrivée {} (CALCUL) ; {:.1} s murales, {:.1} ms par image",
        r.states_produced,
        r.states_rendered,
        r.states_needed_zero_loss.map_or("-".into(), |v| v.to_string()),
        r.wall_s,
        r.ms_per_frame
    )
}

/// Arguments de `vorqalux fast-synth`.
#[derive(Debug, Clone, clap::Args)]
pub struct FastSynthArgs {
    /// Fichier émis (sinon --size).
    pub file: Option<PathBuf>,
    /// Jeu vqlab-capture-1 écrit.
    #[arg(long)]
    pub capture: PathBuf,
    /// Taille du fichier généré (octets ou Kio, Mio, Gio) ; écrit dans le jeu (source_synth.bin).
    #[arg(long, value_parser = parse_size)]
    pub size: Option<u64>,
    /// Graine du fichier généré.
    #[arg(long, default_value_t = 1)]
    pub gen_seed: u64,
    /// Contenu : file, mire (trame FF1 en mode mire) ou noise (bruit seul).
    #[arg(long, default_value = "file", value_parser = SynthContent::parse)]
    pub content: SynthContent,
    /// Identifiant de code FF1 (0 à 3 ; 4 à 6 avec --experimental-codes).
    #[arg(long, default_value_t = 1)]
    pub code: u8,
    /// Admet les codes EXPÉRIMENTAUX 4 à 6.
    #[arg(long)]
    pub experimental_codes: bool,
    /// Largeur de l'écran (pixels).
    #[arg(long, default_value_t = 3200)]
    pub width: u16,
    /// Hauteur de l'écran (pixels).
    #[arg(long, default_value_t = 2000)]
    pub height: u16,
    /// Module M (pixels).
    #[arg(long, default_value_t = 20)]
    pub module: u8,
    /// Cellule (pixels) : 2, 3, 4, 6, 8 ou 12.
    #[arg(long, default_value_t = 2)]
    pub cell_px: u8,
    /// Réserve ε.
    #[arg(long, default_value_t = 0.10)]
    pub epsilon: f64,
    /// Fenêtre W (chunks).
    #[arg(long, default_value_t = 64)]
    pub window: u32,
    /// Rattrapage ρ.
    #[arg(long, default_value_t = 0.0)]
    pub rho: f64,
    /// Compteur initial (sinon tiré de la graine).
    #[arg(long)]
    pub initial_counter: Option<u32>,
    /// Tenue (rafraîchissements par état ; 6 = expérimental).
    #[arg(long, default_value_t = 8)]
    pub hold: u32,
    /// Rafraîchissement de l'écran (Hz).
    #[arg(long, default_value_t = 120.0)]
    pub refresh: f64,
    /// Cadence de la caméra (i/s).
    #[arg(long, default_value_t = 30.0)]
    pub fps: f64,
    /// Capteur LARGEURxHAUTEUR (défaut : écran × échelle × 1,10).
    #[arg(long, value_parser = crate::common::parse_resolution)]
    pub sensor: Option<(u32, u32)>,
    /// Pixels capteur par pixel écran (vue de face).
    #[arg(long, default_value_t = DEFAULT_SCALE)]
    pub scale: f64,
    /// Roulis (degrés).
    #[arg(long, default_value_t = 0.4)]
    pub rotation: f64,
    /// Lacet (degrés).
    #[arg(long, default_value_t = 3.0)]
    pub yaw: f64,
    /// Tangage (degrés).
    #[arg(long, default_value_t = -2.0, allow_negative_numbers = true)]
    pub pitch: f64,
    /// PSF σ (pixels capteur).
    #[arg(long, default_value_t = 1.0)]
    pub blur: f64,
    /// Vignetage.
    #[arg(long, default_value_t = 0.25)]
    pub vignetting: f64,
    /// Pose (ms).
    #[arg(long, default_value_t = 8.0)]
    pub exposure_ms: f64,
    /// Obturateur déroulant (ms).
    #[arg(long, default_value_t = DEFAULT_READOUT_MS)]
    pub readout_ms: f64,
    /// Phase de la caméra (ms).
    #[arg(long, default_value_t = 0.0)]
    pub phase_ms: f64,
    /// Arrivée de la caméra, secondes après le début de l'émission.
    #[arg(long, default_value_t = 0.0)]
    pub start_s: f64,
    /// Durée filmée (s) ; défaut : états nécessaires sans perte × 1,10 + 6 états.
    #[arg(long)]
    pub seconds: Option<f64>,
    /// Probabilité qu'une image soit perdue (déclarée par dropped_before).
    #[arg(long, default_value_t = 0.0, value_parser = crate::common::parse_probability)]
    pub drop: f64,
    /// Dérive lente de l'écran sur le capteur (px capteur par seconde).
    #[arg(long, default_value_t = 0.5)]
    pub drift_px_s: f64,
    /// Graine du canal.
    #[arg(long, default_value_t = 1)]
    pub seed: u64,
    /// Budget de luma.raw (octets ou Kio, Mio, Gio).
    #[arg(long, default_value = "4200000000", value_parser = parse_size)]
    pub max_bytes: u64,
    /// Paramètres complets du canal vq-sim (JSON), à la place du préréglage.
    #[arg(long)]
    pub channel_json: Option<PathBuf>,
    /// Filme une émission RÉELLE enregistrée : dossier --offscreen de « vorqalux-tx send
    /// --profile fast --store raw --states N » (format, tenue et rafraîchissement en viennent).
    #[arg(long)]
    pub emitted: Option<PathBuf>,
    /// Journal --txlog de cette émission (présentation → état, prolongations comprises).
    #[arg(long)]
    pub emitted_txlog: Option<PathBuf>,
    /// Bilan JSON sur la sortie standard.
    #[arg(long)]
    pub json: bool,
    /// Programme de types d'une session mêlée (révision FF1-H), ex. c2:3x10,c2:0x6 ; validé
    /// sur l'écran (--width, --height, --module) ; exclut --code et --cell-px.
    #[arg(long, conflicts_with_all = ["code", "cell_px"])]
    pub program: Option<String>,
}

impl FastSynthArgs {
    /// Options de [`run`].
    pub fn options(&self) -> FastSynthOptions {
        FastSynthOptions {
            file: self.file.clone(),
            size: self.size,
            gen_seed: self.gen_seed,
            capture: self.capture.clone(),
            content: self.content,
            format: Ff1Format {
                width: self.width,
                height: self.height,
                module: self.module,
                cell_px: self.cell_px,
                code: self.code,
            },
            experimental_codes: self.experimental_codes,
            epsilon: self.epsilon,
            window: self.window,
            rho: self.rho,
            initial_counter: self.initial_counter,
            hold: self.hold,
            refresh_hz: self.refresh,
            fps: self.fps,
            sensor: self.sensor,
            scale: self.scale,
            rotation_deg: self.rotation,
            yaw_deg: self.yaw,
            pitch_deg: self.pitch,
            blur: self.blur,
            vignetting: self.vignetting,
            exposure_ms: self.exposure_ms,
            readout_ms: self.readout_ms,
            phase_ms: self.phase_ms,
            start_s: self.start_s,
            seconds: self.seconds,
            drop: self.drop,
            drift_px_s: self.drift_px_s,
            seed: self.seed,
            max_bytes: self.max_bytes,
            channel_json: self.channel_json.clone(),
            emitted: self.emitted.clone(),
            emitted_txlog: self.emitted_txlog.clone(),
            program: self.program.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn states_needed_counts_one_pass_without_loss() {
        // Un chunk, K = 100, m = 4, 10 blocs par état : 39 symboles par état, 102 nécessaires.
        let p = FastParams {
            chunk_count: 1,
            k: 100,
            m: 4,
            blocks_per_state: 10,
            config: FastConfig::default(),
        };
        assert_eq!(states_needed(p, 0, 1000), Some(3));
    }

    /// Dossier hors écran factice de l'émetteur (format de `vorqalux-tx`, lot L5) : 3 états de
    /// 64 × 32 octets, l'état 1 prolongé (12 présentations au lieu de 8) dans le journal.
    fn fake_dump(dir: &Path, bad_counter: bool, with_offset: bool) {
        use sha2::{Digest, Sha256};
        fs::create_dir_all(dir).unwrap();
        let (w, h) = (64usize, 32usize);
        let summary = serde_json::json!({
            "screen": [w, h], "hz": 120.0, "hold": 8,
            "emission": {
                "file_name": "f.bin", "file_size": 1000, "file_sha256": "ab".repeat(32),
                "tag": "0123456789abcdef", "chunk_count": 1, "k": 10, "initial_counter": 7,
                "format": {"width": w, "height": h, "module": 8, "cell_px": 2, "code": 1,
                           "experimental_code": false},
                "capacity": {"symbols_per_block": 4, "blocks": 3},
                "epsilon": 0.1, "window": 128, "rho": 0.0, "single_pass": false
            }
        });
        fs::write(dir.join("summary.json"), summary.to_string()).unwrap();
        let mut raw = Vec::new();
        let mut index = String::new();
        let mut txlog = String::new();
        txlog.push_str(
            &serde_json::json!({"type": "start", "format": "vorqalux-ff1-txlog-1",
                                "emission": {"tag": "0123456789abcdef"}})
            .to_string(),
        );
        txlog.push('\n');
        let spans = [(0u64, 7u64), (8, 19), (20, 27)];
        for (seq, (a, b)) in spans.iter().enumerate() {
            let img = vec![seq as u8 * 50 + 10; w * h];
            let mut line = serde_json::json!({
                "seq": seq, "counter": 7 + seq, "sha256": hex(&Sha256::digest(&img)),
                "len": w * h, "data_symbols": 11, "data_blocks": 3
            });
            if with_offset {
                line["offset"] = serde_json::json!(raw.len());
            }
            index.push_str(&format!("{line}\n"));
            raw.extend_from_slice(&img);
            let counter = if bad_counter && seq == 2 { 99 } else { 7 + seq };
            txlog.push_str(&format!(
                "{}\n",
                serde_json::json!({"type": "state", "seq": seq, "counter": counter,
                                   "first_present": a, "last_present": b})
            ));
        }
        fs::write(dir.join("states.jsonl"), index).unwrap();
        fs::write(dir.join("states.raw"), raw).unwrap();
        fs::write(dir.join("txlog.jsonl"), txlog).unwrap();
    }

    #[test]
    fn emitted_dump_follows_the_emitter_journal_and_checks_images() {
        // Sous le répertoire cible (pas le répertoire temporaire système, sur un disque plein).
        let base = std::env::current_exe()
            .unwrap()
            .parent()
            .unwrap()
            .join(format!("vq_emitted_{}", std::process::id()));
        let ok = base.join("ok");
        fake_dump(&ok, false, true);
        // Sans journal : tenue nominale (8 présentations par état).
        let d = EmittedDump::open(&ok, None).unwrap();
        assert_eq!((d.hold, d.states.len(), d.presents()), (8, 3, 24));
        assert_eq!(
            (d.seq_at(8), d.seq_at(23), d.seq_at(24)),
            (Some(1), Some(2), None)
        );
        // Avec journal : l'état 1 prolongé couvre les présentations 8 à 19.
        let mut d = EmittedDump::open(&ok, Some(&ok.join("txlog.jsonl"))).unwrap();
        assert_eq!(d.presents(), 28);
        assert_eq!(
            (d.seq_at(19), d.seq_at(20), d.seq_at(28)),
            (Some(1), Some(2), None)
        );
        assert_eq!(d.tag, [0x01, 0x23, 0x45, 0x67, 0x89, 0xab, 0xcd, 0xef]);
        assert_eq!(d.params.unwrap().config.max_tours, None);
        let mut buf = Vec::new();
        d.read(2, &mut buf).unwrap();
        assert!(buf.iter().all(|&b| b == 110));
        // Image altérée : refusée par son SHA-256.
        let mut raw = fs::read(ok.join("states.raw")).unwrap();
        raw[64 * 32] ^= 1;
        fs::write(ok.join("states.raw"), raw).unwrap();
        let mut d = EmittedDump::open(&ok, None).unwrap();
        assert!(d.read(1, &mut buf).unwrap_err().contains("SHA-256"));
        // Compteur du journal différent de l'index ; index sans images brutes.
        let bad = base.join("bad");
        fake_dump(&bad, true, true);
        let e = EmittedDump::open(&bad, Some(&bad.join("txlog.jsonl")))
            .err()
            .unwrap();
        assert!(e.to_string().contains("compteur"), "{e}");
        let noraw = base.join("noraw");
        fake_dump(&noraw, false, false);
        let e = EmittedDump::open(&noraw, None).err().unwrap();
        assert!(e.to_string().contains("--store raw"), "{e}");
        fs::remove_dir_all(&base).unwrap();
    }

    /// Émission enregistrée d'une session mêlée (bilan `emission.program`, index avec `cell` et
    /// `code`) : programme et types relus ; programme mal formé refusé sans panique.
    #[test]
    fn emitted_dump_of_a_mixed_session_reads_its_program() {
        let base = std::env::current_exe()
            .unwrap()
            .parent()
            .unwrap()
            .join(format!("vq_emitted_mixed_{}", std::process::id()));
        let ok = base.join("ok");
        fake_dump(&ok, false, true);
        let mut summary: serde_json::Value =
            serde_json::from_slice(&fs::read(ok.join("summary.json")).unwrap()).unwrap();
        summary["emission"]["program"] = serde_json::json!({
            "text": "c2:1x10,c2:0x6", "p": 16, "flags": 2,
            "types": [{"cell": 2, "code": 1, "count": 10, "m": 4, "blocks": 3, "data_symbols": 11},
                      {"cell": 2, "code": 0, "count": 6, "m": 3, "blocks": 3, "data_symbols": 8}],
            "slots": [1, 0, 1, 0, 0, 1, 0, 0, 1, 0, 1, 0, 0, 1, 0, 0],
            "most_robust": 1
        });
        fs::write(ok.join("summary.json"), summary.to_string()).unwrap();
        let index = fs::read_to_string(ok.join("states.jsonl")).unwrap();
        let typed: Vec<String> = index
            .lines()
            .map(|l| {
                let mut v: serde_json::Value = serde_json::from_str(l).unwrap();
                v["cell"] = 2.into();
                v["code"] = 1.into();
                v.to_string()
            })
            .collect();
        fs::write(ok.join("states.jsonl"), typed.join("\n") + "\n").unwrap();
        let d = EmittedDump::open(&ok, None).unwrap();
        let (text, fp) = d.program.as_ref().unwrap();
        assert_eq!(text, "c2:1x10,c2:0x6");
        assert_eq!((fp.types.len(), fp.slots.len()), (2, 16));
        assert_eq!(
            d.states[0].kind,
            Some(Ff1Type {
                cell_px: 2,
                code: 1
            })
        );
        assert!(states_needed_program(
            1,
            10,
            FastConfig::default(),
            fp.clone(),
            d.initial_counter,
            0,
            1000
        )
        .is_some());
        // Table hors bornes (65 cases) : refusée.
        summary["emission"]["program"]["slots"] = serde_json::json!(vec![0; 65]);
        fs::write(ok.join("summary.json"), summary.to_string()).unwrap();
        assert!(EmittedDump::open(&ok, None).is_err());
        fs::remove_dir_all(&base).unwrap();
    }
}
