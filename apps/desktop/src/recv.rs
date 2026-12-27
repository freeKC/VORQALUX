//! Écran Recevoir : réception par webcam dans l'application, par la bibliothèque du récepteur
//! `vq-webcam-rx` (apps/webcam-rx) : même ouverture de source ([`vq_webcam_rx::open_source`]),
//! même réception ([`vq_webcam_rx::rx::run_with`] : session rapide native de la façade
//! `vorqalux-rx`, magasin persistant, reprise, copie du fichier et SHA-256 relu, bilan) que le
//! binaire en ligne de commande ; seul le destinataire des messages change (l'écran au lieu de
//! la console).
//!
//! * La caméra n'est ouverte qu'au bouton « Démarrer la réception » (fil de réception) et fermée
//!   à la fin de ce fil (arrêt, fichier reconstruit, erreur) ; la liste des caméras n'en active
//!   aucune. Seul le bouton « Lire les formats annoncés » du mode avancé active la caméra choisie,
//!   le temps de lire ses types de média, sans flux ni image.
//! * Aucune image de la caméra n'est écrite sur disque par défaut (l'enregistrement d'un jeu pour
//!   rejeu est un choix du mode avancé). Le magasin de la session (chunks vérifiés, pour la
//!   reprise) et le bilan JSON sont dans un dossier de données local.
//! * Aperçu pour viser : pendant la réception seulement, la bibliothèque dépose une copie
//!   RÉDUITE de la luminance ([`vq_webcam_rx::preview`], au plus 12,5 images par seconde, jamais
//!   d'attente pour la capture) que l'écran affiche en niveaux de gris dans un cadre de visée
//!   (couleur d'après [`crate::aim`]) ; en mémoire seulement, rien n'est écrit ni envoyé, et la
//!   texture est libérée à la fin de la réception.
//! * Consentement : le parcours simple reçoit en mode d'acceptation `manual` ; dès qu'un fichier
//!   est annoncé, l'écran demande « Recevoir ce fichier ? » (nom, taille, « Recevoir »,
//!   « Refuser ») et la session ne crée la réception qu'après « Recevoir ». « Refuser » revient
//!   à la recherche ; un fichier déjà accepté (session dans le magasin) reprend sans question.
//!   Outils experts : premier fichier accepté (comportement de la ligne de commande) sauf case
//!   « Demander avant de recevoir ».
//! * Aucun réseau. La réception n'influence jamais une émission : l'application n'en lance
//!   aucune pendant une réception, et l'écran Envoyer n'affiche rien de la réception.
//! * Parcours simple ([`RecvState::ui_simple`]) : c'est le clic sur « Recevoir » qui ouvre la
//!   caméra ([`RecvState::arm_auto_start`]) ; la réception démarre dès que la première caméra
//!   annoncée par le système est connue, au format et aux réglages par défaut, vers le dossier
//!   par défaut, sans rien demander (une liste « Caméra » n'apparaît que s'il y en a plusieurs).
//!   L'écran « Recevoir » des outils experts ([`RecvState::ui`]) garde le bouton « Démarrer la
//!   réception » et tous les réglages.
//! * Réglages de capture : le parcours simple applique toujours les réglages recommandés pour
//!   webcam ([`vq_webcam_rx::recommended`], séance du 2026-12-13 : 1920 × 1080 à 30 i/s avec
//!   replis, pose manuelle courte, gain au maximum) ; les outils experts gardent leurs défauts
//!   (1280 × 720 à 30 i/s, commandes inchangées) et les appliquent d'un clic (« Réglages
//!   recommandés pour webcam »). Dans tous les cas, chaque commande de la caméra changée par la
//!   réception est remise dans son état d'avant à la fin (bibliothèque, module `controls`).
//! * Texte ou lien reçu (ADR 0019) : à la fin, le fil de réception reconnaît le fichier livré et
//!   revérifié par la règle du cœur ([`received::of_outcome`]) ; le parcours simple montre alors
//!   « Texte reçu » ou « Lien reçu » ([`received::body`]) au lieu de « Fichier reçu », le
//!   fichier restant enregistré comme avant. Rien n'est copié ni ouvert sans clic. Les outils
//!   experts gardent leur écran de fin.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use egui::RichText;
use vq_webcam_rx::args::{Args, CameraSel, Ctl};
use vq_webcam_rx::mode::{ModeRequest, NativeMode};
use vq_webcam_rx::preview::PreviewTap;
use vq_webcam_rx::recommended;
use vq_webcam_rx::rx::{self, PendingFile, ProgressSample, Report, RunOutcome};
use vq_webcam_rx::source::SourceDesc;

use crate::aim::{self, ExposureWatch, FrameSeen};
use crate::brand;
use crate::cadence::{fr, human_duration, human_size};
use crate::plain::{self, big_button, details};
use crate::progress::{self, Reading, Signal};
use crate::received::{self, Content, EndScreen, Gestures, SystemGestures};

/// Réveil de la boucle d'événements (nouvelle image de l'interface).
pub type Wake = Arc<dyn Fn() + Send + Sync>;

/// Nom du bilan JSON de la dernière réception, dans le dossier de données.
pub const BILAN_NAME: &str = "bilan-derniere-reception.json";

/// Réglage de session du parcours simple : accord de l'utilisateur avant toute réception
/// (décision du propriétaire du 2026-12-13, « on garde le consentement »). Seul réglage passé à
/// la session ; tous les autres gardent les défauts du produit.
pub const ASK_CONFIG: &str = r#"{"accept":"manual"}"#;

/// Largeur maximale de l'aperçu à l'écran (points).
const PREVIEW_MAX_W: f32 = 480.0;

/// Format de capture demandé.
#[derive(Debug, Clone, PartialEq)]
pub enum FormatChoice {
    /// Défaut des outils experts : 1280 × 720 à 30 i/s si la caméra l'annonce, sinon le choix
    /// automatique.
    Recommended,
    /// Réglages recommandés pour webcam ([`recommended::mode_requests`]) : 1920 × 1080 à
    /// 30 i/s, sinon 1280 × 720 à 30 i/s, sinon le choix automatique (parcours simple).
    Webcam,
    /// Plus grand mode d'au moins 24,5 i/s (NV12, puis YUY2, puis MJPG à taille égale).
    Auto,
    /// Taille et cadence exigées (refus motivé si la caméra ne les annonce pas).
    Size { width: u32, height: u32, fps: f64 },
    /// Type natif lu sur la caméra (mode avancé).
    Native(NativeMode),
}

/// Tailles proposées en plus du défaut.
const PRESETS: [(u32, u32); 2] = [(1920, 1080), (640, 480)];

impl FormatChoice {
    /// Libellé.
    pub fn label(&self) -> String {
        match self {
            FormatChoice::Recommended => "1280 × 720 à 30 i/s (sinon automatique)".into(),
            FormatChoice::Webcam => format!(
                "{} × {} à {} i/s (recommandé pour webcam ; sinon {} × {}, sinon automatique)",
                recommended::SIZE.0,
                recommended::SIZE.1,
                fr(recommended::FPS, 0),
                recommended::FALLBACK_SIZE.0,
                recommended::FALLBACK_SIZE.1
            ),
            FormatChoice::Auto => "Automatique (plus grand mode d'au moins 24,5 i/s)".into(),
            FormatChoice::Size { width, height, fps } => {
                format!("{width} × {height} à {} i/s exactement", fr(*fps, 0))
            }
            FormatChoice::Native(m) => format!("{} (type {})", m.label(), m.index),
        }
    }

    /// Demande faite à la capture et replis, dans l'ordre.
    pub fn request(&self) -> (ModeRequest, Vec<ModeRequest>) {
        match self {
            FormatChoice::Recommended => (
                ModeRequest {
                    size: Some((1280, 720)),
                    fps: Some(30.0),
                    format: None,
                },
                vec![ModeRequest::default()],
            ),
            FormatChoice::Webcam => recommended::mode_requests(),
            FormatChoice::Auto => (ModeRequest::default(), Vec::new()),
            FormatChoice::Size { width, height, fps } => (
                ModeRequest {
                    size: Some((*width, *height)),
                    fps: Some(*fps),
                    format: None,
                },
                Vec::new(),
            ),
            FormatChoice::Native(m) => (
                ModeRequest {
                    size: Some((m.width, m.height)),
                    fps: Some(m.fps()),
                    format: Some(m.subtype.to_ascii_lowercase()),
                },
                Vec::new(),
            ),
        }
    }
}

/// Seuil de pureté de la règle (`ruler_purity`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Purity {
    /// Défaut du produit (0,70 depuis le 2026-12-12) : aucun réglage passé à la session.
    Product,
    /// 0,95 (ancien défaut).
    Strict,
    /// Valeur choisie.
    Custom(f64),
}

impl Purity {
    fn value(self) -> Option<f64> {
        match self {
            Purity::Product => None,
            Purity::Strict => Some(0.95),
            Purity::Custom(v) => Some(v),
        }
    }
}

/// Source des images (mode avancé).
#[derive(Debug, Clone, PartialEq)]
pub enum SourceChoice {
    /// Caméra (défaut).
    Camera,
    /// Rejeu d'un jeu `vqlab-capture-1` par le chemin de la caméra (source simulée).
    Replay(PathBuf),
}

/// Préréglage de séance (sous-commande `receive`) : l'application s'ouvre sur l'écran Recevoir
/// des outils experts avec ces réglages et la réception démarre sans clic.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct RecvPreset {
    /// Taille de capture exigée (30 i/s).
    pub size: Option<(u32, u32)>,
    /// Pose manuelle (log2 secondes).
    pub exposure: Option<i32>,
    /// Gain manuel (unités du pilote).
    pub gain: Option<i32>,
    /// Demander l'accord avant de recevoir (défaut : premier fichier accepté).
    pub ask: bool,
}

/// Préréglage donné sur la ligne de commande, lu une fois à la création de l'interface.
pub static PRESET: OnceLock<RecvPreset> = OnceLock::new();

/// Réglages de l'écran Recevoir.
#[derive(Debug, Clone, PartialEq)]
pub struct RecvForm {
    /// Rang de la caméra dans l'énumération.
    pub camera: usize,
    pub format: FormatChoice,
    /// Dossier où le fichier reconstruit est copié ; vide s'il n'est pas connu.
    pub out_dir: PathBuf,
    /// Dossier de données : magasin de la session (reprise) et bilan ; vide s'il n'est pas connu.
    pub data_dir: PathBuf,
    // Mode avancé.
    pub source: SourceChoice,
    /// Cadence du rejeu (`None` : au plus vite).
    pub replay_speed: Option<f64>,
    pub purity: Purity,
    pub exposure: Ctl,
    pub gain: Ctl,
    /// Enregistrement d'un jeu pour rejeu (écrit les images de luminance sur disque).
    pub record: Option<PathBuf>,
    /// SHA-256 attendu (comparé à la fin, jamais donné à la session).
    pub expect_sha256: String,
    /// Réglages de session supplémentaires (objet JSON, comme `--config`).
    pub extra_config: String,
    /// Outils experts : demander l'accord avant de recevoir (parcours simple : toujours).
    pub ask_consent: bool,
}

impl RecvForm {
    /// Réglages par défaut : première caméra, format recommandé, fichiers reçus dans
    /// `Téléchargements/VORQALUX`, données dans le dossier local de l'application
    /// ([`crate::folders`]).
    pub fn new() -> RecvForm {
        let folders = crate::folders::current();
        RecvForm {
            camera: 0,
            format: FormatChoice::Recommended,
            out_dir: folders.received.unwrap_or_default(),
            data_dir: folders.reception.unwrap_or_default(),
            source: SourceChoice::Camera,
            replay_speed: Some(1.0),
            purity: Purity::Product,
            exposure: Ctl::Unchanged,
            gain: Ctl::Unchanged,
            record: None,
            expect_sha256: String::new(),
            extra_config: String::new(),
            ask_consent: false,
        }
    }

    /// Un dossier manque : aucun dossier personnel n'est connu ([`crate::folders`]).
    fn folder_missing(&self) -> bool {
        self.out_dir.as_os_str().is_empty() || self.data_dir.as_os_str().is_empty()
    }

    /// Magasin de la session (reprise d'une réception interrompue).
    pub fn store_dir(&self) -> PathBuf {
        self.data_dir.join("magasin")
    }

    /// Réglages recommandés pour webcam d'un coup (outils experts) : format, pose et gain de
    /// [`recommended`].
    pub fn apply_webcam_recommended(&mut self) {
        self.format = FormatChoice::Webcam;
        self.exposure = recommended::EXPOSURE;
        self.gain = recommended::GAIN;
    }

    /// Les réglages recommandés pour webcam sont en place (outils experts).
    pub fn webcam_recommended(&self) -> bool {
        self.format == FormatChoice::Webcam
            && self.exposure == recommended::EXPOSURE
            && self.gain == recommended::GAIN
    }

    /// Arguments de la bibliothèque du récepteur. Hors mode avancé (parcours simple), seuls la
    /// caméra et le dossier de sortie comptent : la capture prend les réglages recommandés pour
    /// webcam ([`recommended::apply`] : format avec replis, pose, gain, quel que soit le format
    /// choisi dans les outils experts), les autres réglages avancés gardent leurs défauts, et la
    /// session demande l'accord de l'utilisateur ([`ASK_CONFIG`]).
    pub fn args(&self, advanced: bool) -> Result<Args, String> {
        let mut a = Args::default();
        a.capture.camera = CameraSel::Index(self.camera);
        a.camera_given = true;
        let (mode, fallbacks) = self.format.request();
        a.capture.mode = mode;
        a.capture.mode_fallbacks = fallbacks;
        if self.out_dir.as_os_str().is_empty() {
            return Err("choisissez le dossier où écrire le fichier reçu".into());
        }
        if self.data_dir.as_os_str().is_empty() {
            return Err("choisissez le dossier de données de la réception".into());
        }
        a.out = self.out_dir.clone();
        a.store = self.store_dir();
        a.bilan = Some(self.data_dir.join(BILAN_NAME));
        a.quiet = true;
        if !advanced {
            recommended::apply(&mut a.capture);
            a.config = Some(ASK_CONFIG.into());
            return Ok(a);
        }
        if let SourceChoice::Replay(d) = &self.source {
            a.sim = Some(d.clone());
            a.sim_speed = self.replay_speed;
        }
        a.capture.exposure = self.exposure;
        a.capture.gain = self.gain;
        a.record = self.record.clone();
        let sha = self.expect_sha256.trim().to_ascii_lowercase();
        if !sha.is_empty() {
            if sha.len() != 64 || !sha.bytes().all(|c| c.is_ascii_hexdigit()) {
                return Err("SHA-256 attendu : 64 chiffres hexadécimaux".into());
            }
            a.expect_sha256 = Some(sha);
        }
        let mut cfg = serde_json::Map::new();
        let extra = self.extra_config.trim();
        if !extra.is_empty() {
            match serde_json::from_str::<serde_json::Value>(extra) {
                Ok(serde_json::Value::Object(m)) => cfg = m,
                Ok(_) => return Err("réglages de session : objet JSON attendu".into()),
                Err(e) => return Err(format!("réglages de session : JSON illisible : {e}")),
            }
        }
        if let Some(p) = self.purity.value() {
            if !(p.is_finite() && p > 0.0 && p <= 1.0) {
                return Err(format!("seuil de pureté {p} hors de ]0, 1]"));
            }
            cfg.insert("ruler_purity".into(), serde_json::json!(p));
        }
        if self.ask_consent {
            // Un `accept` donné dans les réglages JSON l'emporte.
            cfg.entry("accept")
                .or_insert_with(|| serde_json::json!("manual"));
        }
        if !cfg.is_empty() {
            let text = serde_json::Value::Object(cfg).to_string();
            rx::merged_config(Some(&text))?;
            a.config = Some(text);
        }
        Ok(a)
    }
}

impl Default for RecvForm {
    fn default() -> RecvForm {
        RecvForm::new()
    }
}

/// Étape de la réception.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    /// Ouverture de la caméra (ou du jeu rejoué).
    Opening,
    /// Images reçues.
    Receiving,
    /// Arrêt demandé : finalisation de la session.
    Stopping,
    /// Fin (issue disponible).
    Ended,
}

/// État partagé avec le fil de réception.
pub struct Live {
    pub phase: Phase,
    pub desc: Option<SourceDesc>,
    pub config: String,
    pub sample: Option<ProgressSample>,
    /// Derniers relevés (au plus [`HISTORY`]), du plus ancien au plus récent.
    pub history: std::collections::VecDeque<ProgressSample>,
    /// Progression du parcours simple (symboles collectés, temps restant, signal).
    pub reading: Option<Reading>,
    /// Dernières lignes d'information de la réception (au plus 40).
    pub notes: Vec<String>,
    pub outcome: Option<Result<RunOutcome, String>>,
    /// Sens du fichier reçu (texte, lien ou fichier), reconnu par le fil de réception à la fin
    /// ([`received::of_outcome`]) ; posé avec `outcome`.
    pub content: Content,
    /// Réponses de l'utilisateur aux fichiers annoncés, pour cette réception.
    pub consent: Consent,
}

/// Réponses de l'utilisateur aux fichiers annoncés (identifiants de manifeste), pour une
/// réception : chaque fichier n'est demandé qu'une fois ; « Réessayer » repart de zéro.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Consent {
    /// Accord à transmettre à la session (pris par le fil de relevé dans les 50 ms).
    pub request: Option<String>,
    /// Fichiers acceptés.
    pub accepted: Vec<String>,
    /// Fichiers refusés (ou dont l'accord a été refusé par la session).
    pub refused: Vec<String>,
    /// Refus de la session à un accord (message brut, « Détails »).
    pub failed: Option<String>,
}

/// Relevés gardés pour la progression (un par seconde).
pub const HISTORY: usize = 30;

impl Live {
    /// Nouveau relevé : historique borné et progression recalculée (la barre ne recule pas).
    fn push_sample(&mut self, sample: &ProgressSample) {
        if self.history.len() >= HISTORY {
            self.history.pop_front();
        }
        self.history.push_back(sample.clone());
        let shown = self.reading.as_ref().map_or(0.0, |r| r.fraction);
        self.reading = progress::read(self.history.make_contiguous(), shown);
        self.sample = Some(sample.clone());
    }
}

impl Live {
    fn new() -> Live {
        Live {
            phase: Phase::Opening,
            desc: None,
            config: String::new(),
            sample: None,
            history: std::collections::VecDeque::new(),
            reading: None,
            notes: Vec::new(),
            outcome: None,
            content: Content::File,
            consent: Consent::default(),
        }
    }
}

fn lock(m: &Mutex<Live>) -> std::sync::MutexGuard<'_, Live> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// Messages de la réception vers l'écran.
struct ScreenReport {
    live: Arc<Mutex<Live>>,
    preview: Arc<PreviewTap>,
    wake: Wake,
}

impl ScreenReport {
    fn note(&self, line: &str) {
        let mut l = lock(&self.live);
        if l.notes.len() >= 40 {
            l.notes.remove(0);
        }
        l.notes.push(line.to_string());
    }
}

impl Report for ScreenReport {
    fn out(&self, line: &str) {
        self.note(line);
    }
    fn err(&self, line: &str) {
        self.note(line);
    }
    fn started(&self, desc: &SourceDesc, config: &str) {
        let mut l = lock(&self.live);
        l.desc = Some(desc.clone());
        l.config = config.to_string();
        if l.phase == Phase::Opening {
            l.phase = Phase::Receiving;
        }
        drop(l);
        (self.wake)();
    }
    fn progress(&self, sample: &ProgressSample) {
        lock(&self.live).push_sample(sample);
        (self.wake)();
    }
    fn preview(&self) -> Option<&PreviewTap> {
        Some(&self.preview)
    }
    fn take_confirm(&self) -> Option<String> {
        lock(&self.live).consent.request.take()
    }
    fn confirmed(&self, manifest_id: &str, result: Result<(), String>) {
        if let Err(e) = result {
            let mut l = lock(&self.live);
            let c = &mut l.consent;
            c.accepted.retain(|a| a != manifest_id);
            c.refused.push(manifest_id.to_string());
            c.failed = Some(e);
        }
        (self.wake)();
    }
}

/// Réception en cours (fil dédié, qui possède la caméra).
pub struct RecvJob {
    stop: Arc<AtomicBool>,
    pub live: Arc<Mutex<Live>>,
    /// Aperçu de la caméra déposé par le fil de capture (en mémoire seulement).
    pub preview: Arc<PreviewTap>,
    handle: Option<JoinHandle<()>>,
    pub started: Instant,
}

impl RecvJob {
    /// Ouvre la source et reçoit dans un fil dédié : la caméra est ouverte dans ce fil et
    /// fermée à sa fin.
    pub fn spawn(args: Args, wake: Wake) -> RecvJob {
        let stop = Arc::new(AtomicBool::new(false));
        let live = Arc::new(Mutex::new(Live::new()));
        let preview = Arc::new(PreviewTap::new());
        let (stop2, live2, preview2) = (stop.clone(), live.clone(), preview.clone());
        let handle = std::thread::Builder::new()
            .name("vq-recv".into())
            .spawn(move || {
                let report = ScreenReport {
                    live: live2.clone(),
                    preview: preview2,
                    wake: wake.clone(),
                };
                let r = match vq_webcam_rx::open_source(&args) {
                    Err(e) => Err(e),
                    Ok(mut src) => {
                        let r = rx::run_with(
                            &args,
                            src.as_mut(),
                            &stop2,
                            &report,
                            vec!["application vorqalux : écran Recevoir".into()],
                        );
                        drop(src); // caméra fermée
                        r
                    }
                };
                // Texte ou lien : reconnu ici, hors du fil de l'interface, sur le fichier livré
                // et revérifié (ADR 0019) ; rien n'est ouvert ni copié.
                let content = r.as_ref().map_or(Content::File, received::of_outcome);
                let mut l = lock(&live2);
                l.outcome = Some(r);
                l.content = content;
                l.phase = Phase::Ended;
                drop(l);
                wake();
            })
            .ok();
        if handle.is_none() {
            let mut l = lock(&live);
            l.outcome = Some(Err("fil de réception : création impossible".into()));
            l.phase = Phase::Ended;
        }
        RecvJob {
            stop,
            live,
            preview,
            handle,
            started: Instant::now(),
        }
    }

    /// Fichier annoncé qui attend une réponse : présent dans le dernier relevé, ni accepté ni
    /// refusé pendant cette réception.
    pub fn question(&self) -> Option<PendingFile> {
        let l = lock(&self.live);
        let p = l.sample.as_ref()?.pending_file.clone()?;
        let c = &l.consent;
        (!c.accepted.contains(&p.manifest_id) && !c.refused.contains(&p.manifest_id)).then_some(p)
    }

    /// Réponse de l'utilisateur : « Recevoir » transmet l'accord à la session (fil de relevé),
    /// « Refuser » écarte ce fichier pour cette réception (la recherche continue).
    pub fn answer(&self, manifest_id: &str, accept: bool) {
        let mut l = lock(&self.live);
        let c = &mut l.consent;
        if c.accepted
            .iter()
            .chain(&c.refused)
            .any(|x| x == manifest_id)
        {
            return;
        }
        if accept {
            c.accepted.push(manifest_id.to_string());
            c.request = Some(manifest_id.to_string());
            c.failed = None;
        } else {
            c.refused.push(manifest_id.to_string());
        }
    }

    /// Demande l'arrêt (finalisation de la session, copie du fichier s'il est complet).
    pub fn request_stop(&self) {
        self.stop.store(true, Ordering::Release);
        let mut l = lock(&self.live);
        if l.phase != Phase::Ended {
            l.phase = Phase::Stopping;
        }
    }

    /// Fil terminé.
    pub fn finished(&self) -> bool {
        self.handle.as_ref().is_none_or(|h| h.is_finished())
    }

    /// Arrête et attend la fin au plus `grace` ; vrai si le fil est fini.
    pub fn shutdown(&mut self, grace: Duration) -> bool {
        self.request_stop();
        let deadline = Instant::now() + grace;
        while !self.finished() {
            if Instant::now() >= deadline {
                return false;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
        true
    }

    /// Issue, une fois le fil fini.
    pub fn take_outcome(&mut self) -> Option<Result<RunOutcome, String>> {
        if !self.finished() {
            return None;
        }
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
        lock(&self.live).outcome.take()
    }
}

/// Dossier à choisir par le dialogue du système.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Pick {
    Out,
    Data,
    Replay,
    Record,
}

type Slot<T> = Arc<Mutex<Option<T>>>;

/// État de l'écran Recevoir.
pub struct RecvState {
    pub form: RecvForm,
    /// Noms des caméras (énumération sans activation).
    pub cameras: Option<Result<Vec<String>, String>>,
    camera_slot: Slot<Result<Vec<String>, String>>,
    listing: bool,
    /// Types annoncés par la caméra choisie (mode avancé, lus à la demande).
    pub modes: Option<Result<Vec<NativeMode>, String>>,
    modes_slot: Slot<Result<Vec<NativeMode>, String>>,
    reading_modes: bool,
    picked: Slot<(Pick, Result<Option<PathBuf>, String>)>,
    picking: bool,
    pub job: Option<RecvJob>,
    /// Issue de la dernière réception.
    pub last: Option<Result<RunOutcome, String>>,
    /// Sens du fichier de la dernière réception (posé avec `last`) : texte ou lien montrés par
    /// le parcours simple ([`received::body`]) ; sinon écran de fin habituel.
    pub content: Content,
    /// État de l'écran d'un texte ou d'un lien reçu : suite du dernier geste (« Copié », message
    /// d'échec), délai avant que les boutons répondent, dernier geste de chaque bouton.
    pub(crate) end: EndScreen,
    /// Presse-papiers et navigateur, appelés seulement dans un geste (injectés : un espion dans
    /// les essais, qui n'ouvrent rien et ne touchent pas au presse-papiers du poste).
    pub gestures: Box<dyn Gestures>,
    /// Ouverture d'un dossier dans le gestionnaire de fichiers, appelée seulement par le bouton
    /// « Ouvrir le dossier » (remplacée dans les essais, qui n'ouvrent rien).
    open_folder: fn(&Path) -> Result<(), String>,
    /// Échec du dernier « Ouvrir le dossier » de l'écran de fin affiché.
    folder_error: Option<String>,
    /// Dernières lignes de la dernière réception (mode avancé).
    last_notes: Vec<String>,
    pub message: Option<String>,
    /// Parcours simple : démarrer la réception dès qu'une caméra est connue (armé par le clic
    /// sur « Recevoir »).
    pub auto_start: bool,
    /// Outils experts : démarrage sans clic demandé par un préréglage de séance.
    pub preset_start: bool,
    /// Parcours simple : caméra changée pendant une réception ; elle reprend sur la nouvelle à
    /// la fin de l'arrêt.
    restart_pending: bool,
    /// Aperçu affiché (texture egui, en mémoire ; libérée à la fin de la réception).
    preview_tex: Option<egui::TextureHandle>,
    /// Taille de l'image d'aperçu (pixels).
    preview_size: Option<[u32; 2]>,
    /// Images d'aperçu affichées pendant la réception en cours.
    pub preview_shown: u64,
    /// Exposition d'après les images d'aperçu.
    exposure: ExposureWatch,
    wake: Wake,
}

impl RecvState {
    pub fn new(wake: Wake) -> RecvState {
        RecvState {
            form: RecvForm::new(),
            cameras: None,
            camera_slot: Arc::new(Mutex::new(None)),
            listing: false,
            modes: None,
            modes_slot: Arc::new(Mutex::new(None)),
            reading_modes: false,
            picked: Arc::new(Mutex::new(None)),
            picking: false,
            job: None,
            last: None,
            content: Content::File,
            end: EndScreen::default(),
            gestures: Box::new(SystemGestures::default()),
            open_folder: crate::system::open_folder,
            folder_error: None,
            last_notes: Vec::new(),
            message: None,
            auto_start: false,
            preset_start: false,
            restart_pending: false,
            preview_tex: None,
            preview_size: None,
            preview_shown: 0,
            exposure: ExposureWatch::default(),
            wake,
        }
    }

    /// Aperçu : prend la dernière image déposée par le fil de capture et la met dans la texture
    /// (niveaux de gris) ; demande un nouvel affichage dans 80 ms tant que la réception dure.
    fn update_preview(&mut self, ctx: &egui::Context) {
        let Some(job) = &self.job else {
            return;
        };
        ctx.request_repaint_after(Duration::from_millis(80));
        let Some(f) = job.preview.take() else {
            return;
        };
        if let Some(s) = aim::luma_stats(&f.luma) {
            self.exposure.push(s);
        }
        let img = egui::ColorImage::from_gray([f.width as usize, f.height as usize], &f.luma);
        match &mut self.preview_tex {
            Some(t) => t.set(img, egui::TextureOptions::LINEAR),
            None => {
                self.preview_tex =
                    Some(ctx.load_texture("vq-apercu-camera", img, egui::TextureOptions::LINEAR));
            }
        }
        self.preview_size = Some([f.width, f.height]);
        self.preview_shown += 1;
    }

    /// Fin de la réception : l'aperçu disparaît (texture libérée).
    fn drop_preview(&mut self) {
        self.preview_tex = None;
        self.preview_size = None;
        self.preview_shown = 0;
        self.exposure = ExposureWatch::default();
    }

    /// Aperçu, cadre de visée et aide à l'exposition (parcours simple et outils experts).
    fn preview_block(
        &self,
        ui: &mut egui::Ui,
        sample: Option<&ProgressSample>,
        reading: Option<&Reading>,
    ) {
        preview_ui(
            ui,
            self.preview_tex.as_ref(),
            self.preview_size,
            aim::frame_seen(sample),
        );
        if let Some(h) = self.exposure.hint(aim::going_well(sample, reading)) {
            ui.colored_label(brand::WARNING, h);
        }
        ui.small(plain::PREVIEW_PRIVATE);
    }

    /// Au moins une caméra est connue.
    fn has_camera(&self) -> bool {
        matches!(&self.cameras, Some(Ok(n)) if !n.is_empty())
    }

    /// Parcours simple : le clic sur « Recevoir » arme le démarrage automatique (la liste des
    /// caméras est relue si aucune n'était connue, sans en activer aucune).
    pub fn arm_auto_start(&mut self) {
        if self.running() {
            return;
        }
        self.auto_start = true;
        self.last = None;
        self.message = None;
        if !self.has_camera() {
            self.list_cameras();
        }
    }

    /// Applique un préréglage de séance : format, pose, accord, et démarrage sans clic à la
    /// prochaine image de l'écran Recevoir des outils experts.
    pub fn apply_preset(&mut self, p: &RecvPreset) {
        if let Some((width, height)) = p.size {
            self.form.format = FormatChoice::Size {
                width,
                height,
                fps: 30.0,
            };
        }
        if let Some(e) = p.exposure {
            self.form.exposure = Ctl::Manual(e);
        }
        if let Some(g) = p.gain {
            self.form.gain = Ctl::Manual(g);
        }
        self.form.ask_consent = p.ask;
        self.preset_start = true;
    }

    /// Le démarrage automatique peut avoir lieu maintenant : armé, aucune réception ni émission
    /// en cours, liste des caméras lue et non vide.
    pub fn auto_start_ready(&self, sending: bool) -> bool {
        self.auto_start && !self.running() && !sending && !self.listing && self.has_camera()
    }

    /// Réception en cours.
    pub fn running(&self) -> bool {
        self.job.is_some()
    }

    /// Travail de fond en cours (rafraîchir l'écran régulièrement).
    pub fn busy(&self) -> bool {
        self.job.is_some() || self.listing || self.reading_modes || self.picking
    }

    /// Énumère les caméras (sans en activer aucune), dans un fil.
    pub fn list_cameras(&mut self) {
        if self.listing {
            return;
        }
        self.listing = true;
        let (slot, wake) = (self.camera_slot.clone(), self.wake.clone());
        std::thread::spawn(move || {
            let r = vq_webcam_rx::camera::names();
            *slot.lock().unwrap_or_else(|e| e.into_inner()) = Some(r);
            wake();
        });
    }

    /// Lit les types annoncés par la caméra choisie (l'ACTIVE sans flux), dans un fil.
    fn read_modes(&mut self) {
        if self.reading_modes || self.running() {
            return;
        }
        self.reading_modes = true;
        let sel = CameraSel::Index(self.form.camera);
        let (slot, wake) = (self.modes_slot.clone(), self.wake.clone());
        std::thread::spawn(move || {
            let r = vq_webcam_rx::camera::modes(&sel);
            *slot.lock().unwrap_or_else(|e| e.into_inner()) = Some(r);
            wake();
        });
    }

    fn pick(&mut self, what: Pick) {
        if self.picking {
            return;
        }
        self.picking = true;
        let (slot, wake) = (self.picked.clone(), self.wake.clone());
        let start = match what {
            Pick::Out => Some(self.form.out_dir.clone()),
            Pick::Data => Some(self.form.data_dir.clone()),
            _ => None,
        };
        std::thread::spawn(move || {
            let mut d = rfd::FileDialog::new().set_title(match what {
                Pick::Out => "Dossier où écrire le fichier reçu",
                Pick::Data => "Dossier de données de la réception (magasin, bilan)",
                Pick::Replay => "Jeu enregistré à rejouer (dossier vqlab-capture-1)",
                Pick::Record => "Dossier où enregistrer le jeu",
            });
            if let Some(s) = start.filter(|s| s.is_dir()) {
                d = d.set_directory(s);
            }
            let r = match d.pick_folder() {
                None => crate::system::file_dialog_missing().map_or(Ok(None), Err),
                chosen => Ok(chosen),
            };
            *slot.lock().unwrap_or_else(|e| e.into_inner()) = Some((what, r));
            wake();
        });
    }

    /// Démarre la réception (bouton « Démarrer la réception ») ; seule voie d'ouverture de la
    /// caméra.
    pub fn start(&mut self, advanced: bool) {
        if self.running() {
            return;
        }
        match self.form.args(advanced) {
            Err(e) => self.message = Some(e),
            Ok(a) => {
                self.message = None;
                self.last = None;
                self.last_notes.clear();
                self.job = Some(RecvJob::spawn(a, self.wake.clone()));
            }
        }
    }

    /// Fermeture de l'application : arrêt borné de la réception (la caméra est rendue au
    /// système à la fin du processus au plus tard).
    pub fn shutdown(&mut self, grace: Duration) {
        if let Some(mut j) = self.job.take() {
            j.shutdown(grace);
        }
        self.drop_preview();
    }

    /// Avance les travaux de fond.
    pub fn poll(&mut self) {
        if let Some(r) = self.camera_slot.lock().ok().and_then(|mut s| s.take()) {
            self.listing = false;
            if let Ok(names) = &r {
                if self.form.camera >= names.len() {
                    self.form.camera = 0;
                }
            }
            self.cameras = Some(r);
        }
        if let Some(r) = self.modes_slot.lock().ok().and_then(|mut s| s.take()) {
            self.reading_modes = false;
            self.modes = Some(r);
        }
        if let Some((what, r)) = self.picked.lock().ok().and_then(|mut s| s.take()) {
            self.picking = false;
            match r {
                Ok(Some(p)) => match what {
                    Pick::Out => self.form.out_dir = p,
                    Pick::Data => self.form.data_dir = p,
                    Pick::Replay => self.form.source = SourceChoice::Replay(p),
                    Pick::Record => self.form.record = Some(p),
                },
                Ok(None) => {}
                Err(why) => self.message = Some(why),
            }
        }
        if let Some(j) = self.job.as_mut() {
            if let Some(r) = j.take_outcome() {
                let mut l = lock(&j.live);
                self.last_notes = std::mem::take(&mut l.notes);
                self.content = std::mem::take(&mut l.content);
                drop(l);
                self.end.forget();
                self.folder_error = None;
                self.last = Some(r);
                self.job = None;
                self.drop_preview();
                if std::mem::take(&mut self.restart_pending) {
                    // Parcours simple : caméra changée en cours de réception.
                    self.last = None;
                    self.content = Content::File;
                    self.last_notes.clear();
                    self.start(false);
                }
            }
        }
    }

    /// Parcours simple : « Réessayer » (nouvelle réception, liste des caméras relue si besoin).
    fn retry(&mut self) {
        self.last = None;
        self.message = None;
        self.arm_auto_start();
    }

    /// Écran Recevoir du parcours simple : aucun réglage ni terme technique. La réception
    /// démarre seule quand le clic sur « Recevoir » l'a armée ([`RecvState::arm_auto_start`]) et
    /// qu'une caméra est connue : la première annoncée par le système, format et réglages par
    /// défaut (`RecvForm::args(false)`), dossier par défaut. Le détail technique reste derrière
    /// « Détails ». Rend vrai quand l'utilisateur clique « Terminer ».
    pub fn ui_simple(&mut self, ui: &mut egui::Ui, sending: bool) -> bool {
        self.poll();
        if self.form.folder_missing() && self.job.is_none() && self.last.is_none() {
            // Avant toute recherche de caméra : rien ne pourrait être rangé.
            self.auto_start = false;
            ui.colored_label(brand::ERROR, plain::NO_FOLDER);
            return false;
        }
        if self.cameras.is_none() && !self.listing {
            self.list_cameras();
        }
        if self.auto_start_ready(sending) {
            self.auto_start = false;
            self.start(false);
        } else if self.auto_start && !self.listing && (sending || !self.has_camera()) {
            // Démarrage impossible : le message et « Réessayer » le disent ci-dessous.
            self.auto_start = false;
        }
        self.simple_camera_choice(ui);
        ui.add_space(8.0);
        if self.job.is_some() {
            self.simple_live(ui);
            return false;
        }
        if self.auto_start || (self.listing && self.cameras.is_none()) {
            ui.label(RichText::new(plain::OPENING_CAMERA).size(18.0));
            return false;
        }
        if self.last.is_some() {
            return self.simple_result(ui);
        }
        if sending {
            ui.colored_label(brand::WARNING, plain::SENDING_ELSEWHERE);
            if ui.button(plain::RETRY).clicked() {
                self.retry();
            }
            return false;
        }
        if !self.has_camera() {
            if matches!(&self.cameras, Some(Err(e)) if crate::system::capture_absent(e)) {
                // Rien à brancher ni à régler, donc rien à réessayer.
                ui.colored_label(
                    brand::ERROR,
                    crate::system::unavailable(plain::CAMERA_RECEPTION),
                );
                return false;
            }
            ui.colored_label(brand::ERROR, plain::NO_CAMERA);
            if ui
                .add_enabled(!self.listing, egui::Button::new(plain::RETRY))
                .clicked()
            {
                self.cameras = None;
                self.retry();
            }
            if let Some(Err(e)) = &self.cameras {
                details(ui, "simple_no_camera", |ui| {
                    ui.small(e);
                });
            }
            return false;
        }
        if let Some(m) = &self.message {
            ui.colored_label(brand::ERROR, plain::CAMERA_FAILED);
            let m = m.clone();
            details(ui, "simple_message", |ui| {
                ui.small(m);
            });
            if ui.button(plain::RETRY).clicked() {
                self.retry();
            }
            return false;
        }
        // Écran ouvert sans le clic « Recevoir » (par exemple au retour des outils experts).
        ui.label(plain::RECEIVE_IDLE);
        if ui.add(big_button(plain::START)).clicked() {
            self.start(false);
        }
        ui.small(format!(
            "{} : {}",
            plain::RECEIVED_FOLDER,
            self.form.out_dir.display()
        ));
        false
    }

    /// Liste « Caméra », seulement s'il y en a plusieurs (seul choix du parcours simple). Un
    /// changement pendant la réception la reprend sur la caméra choisie.
    fn simple_camera_choice(&mut self, ui: &mut egui::Ui) {
        let Some(Ok(names)) = &self.cameras else {
            return;
        };
        if names.len() < 2 {
            return;
        }
        let before = self.form.camera;
        ui.horizontal(|ui| {
            ui.label(format!("{} :", plain::CAMERA));
            egui::ComboBox::from_id_salt("simple_camera")
                .selected_text(names.get(self.form.camera).cloned().unwrap_or_default())
                .width(360.0)
                .show_ui(ui, |ui| {
                    for (i, n) in names.iter().enumerate() {
                        ui.selectable_value(&mut self.form.camera, i, n);
                    }
                });
        });
        if before != self.form.camera {
            self.modes = None;
            if matches!(self.form.format, FormatChoice::Native(_)) {
                self.form.format = FormatChoice::Recommended;
            }
            if let Some(j) = &self.job {
                j.request_stop();
                self.restart_pending = true;
            }
        }
    }

    /// Réception en cours : consigne, question « Recevoir ce fichier ? » dès qu'un fichier est
    /// annoncé, état en trois temps, progression, aperçu de la caméra dans son cadre de visée,
    /// aide à l'exposition, « Arrêter ».
    fn simple_live(&mut self, ui: &mut egui::Ui) {
        self.update_preview(ui.ctx());
        let Some(job) = &self.job else {
            return;
        };
        // Valeurs lues puis verrou rendu (l'arrêt et la réponse reprennent le même verrou).
        let (phase, receiving, sample, reading, refused, failed) = {
            let l = lock(&job.live);
            let receiving = l.sample.as_ref().and_then(|s| {
                s.file_size.map(|n| {
                    (
                        l.reading.clone(),
                        s.file_name.clone().unwrap_or_default(),
                        n,
                    )
                })
            });
            (
                l.phase,
                receiving,
                l.sample.clone(),
                l.reading.clone(),
                !l.consent.refused.is_empty(),
                l.consent.failed.clone(),
            )
        };
        let question = job.question();
        ui.label(
            RichText::new(plain::AIM)
                .strong()
                .size(22.0)
                .color(egui::Color32::WHITE),
        );
        ui.add_space(6.0);
        match (phase, &question, &receiving) {
            (Phase::Opening, _, _) => {
                ui.label(RichText::new(plain::OPENING_CAMERA).size(18.0));
            }
            (Phase::Stopping, _, _) => {
                ui.label(RichText::new(plain::STOPPING).size(18.0));
            }
            (_, Some(q), _) => {
                if let Some(accept) = consent_question(ui, q) {
                    job.answer(&q.manifest_id, accept);
                }
            }
            (_, None, None) => {
                ui.label(RichText::new(plain::SEARCHING).size(18.0));
                if failed.is_some() {
                    ui.colored_label(brand::ERROR, plain::ACCEPT_FAILED);
                } else if refused {
                    ui.label(plain::REFUSED_WAITING);
                }
            }
            (_, None, Some((reading, name, size))) => {
                ui.label(RichText::new(plain::RECEIVING).size(18.0));
                // Symboles collectés (pas seulement les octets vérifiés, qui ne montent qu'à la
                // fin de chaque chunk) ; jamais en recul, 100 % seulement à « Fichier reçu ».
                let f = reading.as_ref().map_or(0.0, |r| r.fraction);
                ui.add(
                    egui::ProgressBar::new(f as f32)
                        .fill(brand::VERIFIED)
                        .show_percentage(),
                );
                ui.label(format!("{name} ({})", plain::file_size(*size)));
                if let Some(r) = reading {
                    match r.signal {
                        Signal::Lost => {
                            ui.colored_label(brand::WARNING, plain::SIGNAL_LOST);
                        }
                        Signal::TooFar => {
                            ui.colored_label(brand::WARNING, plain::MOVE_CLOSER);
                        }
                        Signal::Good => {
                            if let Some(t) = r.remaining_s {
                                ui.label(plain::remaining(t));
                            }
                        }
                    }
                }
            }
        }
        ui.add_space(6.0);
        self.preview_block(ui, sample.as_ref(), reading.as_ref());
        ui.add_space(6.0);
        if ui
            .add_enabled(phase != Phase::Stopping, big_button(plain::STOP))
            .clicked()
        {
            job.request_stop();
        }
        let live = job.live.clone();
        let stats = job.preview.stats();
        let last = self.exposure.last;
        details(ui, "simple_recv_live", |ui| {
            let l = lock(&live);
            if let Some(d) = &l.desc {
                ui.small(source_line(d));
            }
            if let Some(s) = &l.sample {
                indicators(ui, s);
            }
            if let Some(e) = &failed {
                ui.small(format!("Accord refusé par la session : {e}"));
            }
            preview_details(ui, &stats, last);
            notes(ui, &l.notes, &l.config);
        });
    }

    /// Vrai si l'écran de fin du parcours simple montre un texte ou un lien reçu.
    pub fn shows_content(&self) -> bool {
        self.job.is_none() && self.last.is_some() && !self.content.is_file()
    }

    /// Fin de la réception : « Fichier reçu » ou l'issue en langage courant, avec une action.
    fn simple_result(&mut self, ui: &mut egui::Ui) -> bool {
        let Some(r) = self.last.clone() else {
            return false;
        };
        let mut retry = false;
        let mut finish = false;
        match &r {
            Ok(o) => match &o.file {
                Some(f)
                    if f.manifest_ok && f.expected_ok != Some(false) && !self.content.is_file() =>
                {
                    // Texte ou lien reçu (ADR 0019) : montré, rien n'est ouvert ni copié sans
                    // geste ; le fichier reste enregistré comme avant.
                    received::body(ui, &self.content, self.gestures.as_mut(), &mut self.end);
                    ui.add_space(6.0);
                    ui.label(plain::also_saved(&plain::file_name(&f.path)));
                    let dir = f.path.parent().map(Path::to_path_buf).unwrap_or_default();
                    ui.small(format!("{} : {}", plain::SAVED_IN, dir.display()));
                    ui.horizontal(|ui| {
                        if ui.add(big_button(plain::OPEN_FOLDER)).clicked() {
                            self.folder_error = (self.open_folder)(&dir).err();
                        }
                        finish = ui.add(big_button(plain::FINISH)).clicked();
                    });
                }
                Some(f) if f.manifest_ok && f.expected_ok != Some(false) => {
                    ui.label(
                        RichText::new(plain::RECEIVED)
                            .strong()
                            .size(24.0)
                            .color(brand::VERIFIED_TEXT),
                    );
                    ui.label(format!(
                        "{} ({})",
                        plain::file_name(&f.path),
                        plain::file_size(f.size)
                    ));
                    let dir = f.path.parent().map(Path::to_path_buf).unwrap_or_default();
                    ui.small(format!("{} : {}", plain::SAVED_IN, dir.display()));
                    ui.horizontal(|ui| {
                        if ui.add(big_button(plain::OPEN_FOLDER)).clicked() {
                            self.folder_error = (self.open_folder)(&dir).err();
                        }
                        finish = ui.add(big_button(plain::FINISH)).clicked();
                    });
                }
                Some(_) => {
                    ui.colored_label(brand::ERROR, plain::BAD_FILE);
                    (retry, finish) = retry_or_finish(ui);
                }
                None => {
                    if o.capture_error.is_some() {
                        ui.colored_label(brand::ERROR, plain::CAMERA_LOST);
                    } else {
                        ui.label(RichText::new(plain::RECEIVE_STOPPED).strong().size(20.0));
                    }
                    (retry, finish) = retry_or_finish(ui);
                }
            },
            Err(_) => {
                ui.colored_label(brand::ERROR, plain::CAMERA_FAILED);
                (retry, finish) = retry_or_finish(ui);
            }
        }
        let folder_error = self.folder_error.clone();
        if folder_error.is_some() {
            ui.colored_label(brand::WARNING, plain::FOLDER_NOT_OPENED);
        }
        if let Some(c) = folder_error.as_deref().and_then(crate::system::shown_cause) {
            ui.label(c);
        }
        let notes_last = self.last_notes.clone();
        details(ui, "simple_recv_end", |ui| {
            if let Some(e) = folder_error {
                ui.small(e);
            }
            outcome(ui, &r);
            notes(ui, &notes_last, "");
        });
        if retry {
            self.retry();
        }
        if finish {
            self.last = None;
            self.message = None;
            self.content = Content::File;
            self.end.forget();
        }
        finish
    }

    /// Écran Recevoir. `sending` : une émission est en cours (réception refusée).
    pub fn ui(&mut self, ui: &mut egui::Ui, advanced: bool, sending: bool) {
        self.poll();
        self.update_preview(ui.ctx());
        if self.cameras.is_none() && !self.listing {
            self.list_cameras();
        }
        if advanced && self.preset_start && !self.listing && self.cameras.is_some() {
            // Préréglage de séance : un seul essai de démarrage, sans clic.
            self.preset_start = false;
            if !sending && self.has_camera() && !self.running() {
                self.start(true);
            }
        }
        let running = self.running();
        let intro = crate::system::reception_hint(
            plain::CAMERA_RECEPTION,
            "Filmez l'écran émetteur avec une webcam de cet ordinateur : le fichier est \
             reconstruit et vérifié ici. Rien n'est renvoyé à l'émetteur.",
        );
        ui.label(RichText::new(intro).color(brand::MUTED_DARK));
        ui.add_space(8.0);
        ui.strong("1. Caméra et format");
        ui.group(|ui| {
            ui.add_enabled_ui(!running, |ui| self.zone_camera(ui, advanced));
        });
        ui.add_space(8.0);
        ui.strong("2. Fichier reçu");
        ui.group(|ui| {
            ui.add_enabled_ui(!running, |ui| {
                ui.horizontal(|ui| {
                    ui.label("Dossier :");
                    ui.monospace(self.form.out_dir.display().to_string());
                    if ui
                        .add_enabled(!self.picking, egui::Button::new("Choisir…"))
                        .clicked()
                    {
                        self.pick(Pick::Out);
                    }
                });
            });
            ui.small(
                "Seul le fichier reconstruit et vérifié y est écrit (jamais par-dessus un \
                 fichier existant). Aucune image de la caméra n'est enregistrée.",
            );
        });
        if advanced {
            ui.add_space(8.0);
            ui.label(
                RichText::new("Réglages avancés de la réception")
                    .strong()
                    .color(brand::SPECTRUM),
            );
            ui.group(|ui| {
                ui.add_enabled_ui(!running, |ui| self.zone_advanced(ui));
            });
        }
        ui.add_space(8.0);
        ui.strong("3. Réception");
        ui.group(|ui| {
            if let Some(job) = &self.job {
                let live = lock(&job.live);
                let phase = live.phase;
                // L'arrêt reprend le verrou de `live` : il n'est demandé qu'une fois ce verrou
                // rendu (un appel fait ici, sous le verrou, figeait l'application).
                let mut stop_clicked = false;
                ui.horizontal(|ui| {
                    let stopping = phase == Phase::Stopping;
                    if ui
                        .add_enabled(!stopping, egui::Button::new("Arrêter la réception"))
                        .clicked()
                    {
                        stop_clicked = true;
                    }
                    ui.label(match phase {
                        Phase::Opening => "Ouverture de la caméra…",
                        Phase::Receiving => "Réception en cours",
                        Phase::Stopping => "Arrêt : finalisation de la session…",
                        Phase::Ended => "Terminée",
                    });
                    ui.label(format!(
                        "({})",
                        human_duration(job.started.elapsed().as_secs_f64())
                    ));
                });
                if let Some(d) = &live.desc {
                    ui.small(source_line(d));
                }
                match &live.sample {
                    Some(s) => indicators(ui, s),
                    None => {
                        ui.label("En attente des premières images…");
                    }
                }
                if advanced {
                    notes(ui, &live.notes, &live.config);
                }
                let (sample, reading) = (live.sample.clone(), live.reading.clone());
                drop(live);
                if stop_clicked {
                    job.request_stop();
                }
                if let Some(q) = job.question() {
                    ui.separator();
                    if let Some(accept) = consent_question(ui, &q) {
                        job.answer(&q.manifest_id, accept);
                    }
                }
                ui.separator();
                self.preview_block(ui, sample.as_ref(), reading.as_ref());
                preview_details(ui, &job.preview.stats(), self.exposure.last);
            } else {
                let can = !sending && !self.picking;
                ui.horizontal(|ui| {
                    if ui
                        .add_enabled(
                            can,
                            egui::Button::new(RichText::new("Démarrer la réception").strong()),
                        )
                        .clicked()
                    {
                        self.start(advanced);
                    }
                    if sending {
                        ui.colored_label(
                            brand::WARNING,
                            "Une émission est en cours : arrêtez-la avant de recevoir.",
                        );
                    }
                });
                ui.small(
                    "La caméra n'est ouverte qu'à partir de ce bouton et refermée à l'arrêt. La \
                     réception s'arrête d'elle-même quand le fichier est reconstruit.",
                );
                if let Some(m) = &self.message {
                    ui.colored_label(brand::ERROR, m);
                }
                if let Some(r) = &self.last {
                    ui.separator();
                    outcome(ui, r);
                    if advanced {
                        notes(ui, &self.last_notes, "");
                    }
                }
            }
        });
    }

    fn zone_camera(&mut self, ui: &mut egui::Ui, advanced: bool) {
        ui.horizontal(|ui| {
            ui.label("Caméra :");
            match &self.cameras {
                None => {
                    ui.label("recherche…");
                }
                Some(Err(e)) if crate::system::capture_absent(e) => {
                    ui.colored_label(brand::ERROR, crate::system::NOT_AVAILABLE);
                }
                Some(Err(e)) => {
                    ui.colored_label(brand::ERROR, e);
                }
                Some(Ok(names)) if names.is_empty() => {
                    ui.colored_label(
                        brand::WARNING,
                        plain::by_system(
                            "aucune caméra vue ; accès peut-être refusé par Windows (Paramètres > \
                             Confidentialité et sécurité > Caméra > « Autoriser les applications \
                             de bureau à accéder à votre caméra »)",
                            "aucune caméra vue ; accès peut-être refusé par le système",
                        ),
                    );
                }
                Some(Ok(names)) => {
                    let before = self.form.camera;
                    egui::ComboBox::from_id_salt("recv_camera")
                        .selected_text(
                            names
                                .get(self.form.camera)
                                .cloned()
                                .unwrap_or_else(|| "?".into()),
                        )
                        .width(360.0)
                        .show_ui(ui, |ui| {
                            for (i, n) in names.iter().enumerate() {
                                ui.selectable_value(&mut self.form.camera, i, format!("[{i}] {n}"));
                            }
                        });
                    if before != self.form.camera {
                        self.modes = None;
                        if matches!(self.form.format, FormatChoice::Native(_)) {
                            self.form.format = FormatChoice::Recommended;
                        }
                    }
                }
            }
            if ui
                .add_enabled(!self.listing, egui::Button::new("Actualiser"))
                .clicked()
            {
                self.list_cameras();
            }
        });
        ui.horizontal(|ui| {
            ui.label("Format :");
            let mut choices = vec![
                FormatChoice::Recommended,
                FormatChoice::Webcam,
                FormatChoice::Auto,
            ];
            choices.extend(PRESETS.iter().map(|&(width, height)| FormatChoice::Size {
                width,
                height,
                fps: 30.0,
            }));
            if advanced {
                if let Some(Ok(modes)) = &self.modes {
                    choices.extend(native_choices(modes));
                }
            }
            egui::ComboBox::from_id_salt("recv_format")
                .selected_text(self.form.format.label())
                .width(360.0)
                .show_ui(ui, |ui| {
                    for c in choices {
                        let l = c.label();
                        ui.selectable_value(&mut self.form.format, c, l);
                    }
                });
        });
        if advanced {
            ui.horizontal(|ui| {
                if ui
                    .add_enabled(
                        !self.reading_modes,
                        egui::Button::new("Lire les formats annoncés"),
                    )
                    .on_hover_text(
                        "Active brièvement la caméra choisie pour lire ses types de média, sans \
                         capturer d'image.",
                    )
                    .clicked()
                {
                    self.read_modes();
                }
                match &self.modes {
                    Some(Ok(m)) => {
                        ui.label(format!(
                            "{} types annoncés (dans la liste des formats)",
                            m.len()
                        ));
                    }
                    Some(Err(e)) => {
                        ui.colored_label(brand::ERROR, e);
                    }
                    None if self.reading_modes => {
                        ui.label("lecture…");
                    }
                    None => {}
                }
            });
        }
    }

    fn zone_advanced(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            if ui
                .button("Réglages recommandés pour webcam")
                .on_hover_text(format!(
                    "Format {} ; pose {} ; gain {}. Valeurs de la séance du 2026-12-13 (webcam \
                     intégrée d'un portable). Les commandes changées sont remises dans leur état \
                     d'avant à la fin de la réception.",
                    FormatChoice::Webcam.label(),
                    recommended::EXPOSURE.label(),
                    recommended::GAIN.label()
                ))
                .clicked()
            {
                self.form.apply_webcam_recommended();
            }
            if self.form.webcam_recommended() {
                ui.label("appliqués (format, pose, gain)");
            }
        });
        egui::Grid::new("recv_advanced")
            .num_columns(2)
            .striped(true)
            .show(ui, |ui| {
                ui.label("Seuil de pureté de la règle");
                ui.horizontal(|ui| {
                    ui.radio_value(&mut self.form.purity, Purity::Product, "0,70 (défaut)");
                    ui.radio_value(&mut self.form.purity, Purity::Strict, "0,95");
                    let custom = matches!(self.form.purity, Purity::Custom(_));
                    if ui.radio(custom, "autre").clicked() && !custom {
                        self.form.purity = Purity::Custom(0.80);
                    }
                    if let Purity::Custom(v) = &mut self.form.purity {
                        ui.add(egui::DragValue::new(v).range(0.05..=1.0).speed(0.01));
                    }
                });
                ui.end_row();
                ui.label("Pose");
                ctl_ui(
                    ui,
                    "pose",
                    &mut self.form.exposure,
                    -7,
                    "log2 s (-7 = 7,8 ms)",
                    recommended::EXPOSURE,
                );
                ui.end_row();
                ui.label("Gain");
                ctl_ui(
                    ui,
                    "gain",
                    &mut self.form.gain,
                    0,
                    "unités du pilote",
                    recommended::GAIN,
                );
                ui.end_row();
                ui.label("Source des images");
                ui.horizontal(|ui| {
                    let replay = matches!(self.form.source, SourceChoice::Replay(_));
                    if ui.radio(!replay, "caméra").clicked() {
                        self.form.source = SourceChoice::Camera;
                    }
                    if ui.radio(replay, "jeu enregistré (rejeu)").clicked() {
                        self.pick(Pick::Replay);
                    }
                    if let SourceChoice::Replay(d) = &self.form.source {
                        ui.monospace(d.display().to_string());
                        let mut free = self.form.replay_speed.is_none();
                        if ui.checkbox(&mut free, "au plus vite").changed() {
                            self.form.replay_speed = if free { None } else { Some(1.0) };
                        }
                    }
                });
                ui.end_row();
                ui.label("Enregistrer un jeu pour rejeu");
                ui.horizontal(|ui| {
                    let mut on = self.form.record.is_some();
                    if ui.checkbox(&mut on, "").changed() {
                        if on {
                            self.pick(Pick::Record);
                        } else {
                            self.form.record = None;
                        }
                    }
                    match &self.form.record {
                        Some(d) => {
                            ui.monospace(d.display().to_string());
                        }
                        None => {
                            ui.label("non (aucune image écrite)");
                        }
                    }
                })
                .response
                .on_hover_text(
                    "Écrit la luminance de chaque image (vqlab-capture-1) : environ 1,5 Gio par \
                     minute en 1280 × 720 à 30 i/s.",
                );
                ui.end_row();
                ui.label("SHA-256 attendu");
                ui.add(
                    egui::TextEdit::singleline(&mut self.form.expect_sha256)
                        .hint_text("facultatif ; comparé à la fin, jamais donné à la session")
                        .desired_width(420.0),
                );
                ui.end_row();
                ui.label("Accord avant réception");
                ui.checkbox(
                    &mut self.form.ask_consent,
                    "Demander « Recevoir ce fichier ? » (sinon le premier fichier annoncé est \
                     accepté, comme la ligne de commande)",
                );
                ui.end_row();
                ui.label("Réglages de session (JSON)");
                ui.add(
                    egui::TextEdit::singleline(&mut self.form.extra_config)
                        .hint_text("facultatif, comme --config")
                        .desired_width(420.0),
                );
                ui.end_row();
                ui.label("Dossier de données");
                ui.horizontal(|ui| {
                    ui.monospace(self.form.data_dir.display().to_string());
                    if ui.button("Choisir…").clicked() {
                        self.pick(Pick::Data);
                    }
                });
                ui.end_row();
            });
        ui.small(format!(
            "Magasin (reprise) : {} ; bilan : {}. Ligne de commande équivalente : vq-webcam-rx \
             --camera {} … (voir apps/webcam-rx/README.md).",
            self.form.store_dir().display(),
            self.form.data_dir.join(BILAN_NAME).display(),
            self.form.camera
        ));
    }
}

/// Question du consentement : « Recevoir ce fichier ? », nom et taille, « Recevoir » et
/// « Refuser » ; rend la réponse donnée à cette image.
fn consent_question(ui: &mut egui::Ui, q: &PendingFile) -> Option<bool> {
    ui.label(
        RichText::new(plain::ACCEPT_QUESTION)
            .strong()
            .size(20.0)
            .color(egui::Color32::WHITE),
    );
    ui.label(format!("{} ({})", q.name, plain::file_size(q.size)));
    ui.horizontal(|ui| {
        if ui.add(big_button(plain::RECEIVE)).clicked() {
            return Some(true);
        }
        if ui.add(big_button(plain::REFUSE)).clicked() {
            return Some(false);
        }
        None
    })
    .inner
}

/// Aperçu en niveaux de gris à son rapport d'aspect (16:9 tant qu'aucune image n'est arrivée),
/// bordure et coins de visée gris, orangés ou verts selon [`FrameSeen`].
fn preview_ui(
    ui: &mut egui::Ui,
    tex: Option<&egui::TextureHandle>,
    size: Option<[u32; 2]>,
    seen: FrameSeen,
) {
    let w = ui.available_width().clamp(160.0, PREVIEW_MAX_W);
    let aspect = size
        .filter(|s| s[0] > 0)
        .map_or(9.0 / 16.0, |s| s[1] as f32 / s[0] as f32);
    let (rect, _) = ui.allocate_exact_size(egui::vec2(w, w * aspect), egui::Sense::hover());
    let p = ui.painter_at(rect);
    p.rect_filled(rect, 4.0, egui::Color32::from_gray(10));
    if let Some(t) = tex {
        // Aperçu en MIROIR (affichage seulement, la session reçoit l'image telle quelle) : avec
        // une webcam tournée vers l'utilisateur, déplacer l'écran émetteur vers la droite le
        // déplace vers la droite à l'écran, comme dans une application de visioconférence.
        let uv = egui::Rect::from_min_max(egui::pos2(1.0, 0.0), egui::pos2(0.0, 1.0));
        p.image(t.id(), rect, uv, egui::Color32::WHITE);
    }
    let color = match seen {
        FrameSeen::Nothing => egui::Color32::from_gray(150),
        FrameSeen::Partly => brand::WARNING,
        FrameSeen::Mostly => brand::VERIFIED,
    };
    p.rect_stroke(
        rect,
        4.0,
        egui::Stroke::new(3.0, color),
        egui::StrokeKind::Inside,
    );
    // Coins de visée : rectangle central de 80 % de la largeur et de la hauteur.
    let inner = rect.shrink2(rect.size() * 0.1);
    let arm = inner.width().min(inner.height()) * 0.15;
    let stroke = egui::Stroke::new(2.5, color);
    for (c, dx, dy) in [
        (inner.left_top(), 1.0, 1.0),
        (inner.right_top(), -1.0, 1.0),
        (inner.left_bottom(), 1.0, -1.0),
        (inner.right_bottom(), -1.0, -1.0),
    ] {
        p.line_segment([c, c + egui::vec2(dx * arm, 0.0)], stroke);
        p.line_segment([c, c + egui::vec2(0.0, dy * arm)], stroke);
    }
}

/// Mesures de l'aperçu (« Détails » et outils experts) : images, coût sur le fil de capture,
/// images sautées, luminance de la dernière image.
fn preview_details(
    ui: &mut egui::Ui,
    s: &vq_webcam_rx::preview::PreviewStats,
    last: Option<aim::LumaStats>,
) {
    let ms = |ns: u64| fr(ns as f64 / 1e6, 2);
    ui.small(format!(
        "Aperçu : {} images réduites sur {} reçues ({} prises par l'écran) ; coût sur le fil de \
         capture {} ms par image réduite en moyenne, {} ms au plus ; sautées : {} (cadence), {} \
         (écran en retard)",
        s.delivered,
        s.offered,
        s.taken,
        s.cost_ns_mean().map_or("-".into(), ms),
        ms(s.cost_ns_max),
        s.skipped_rate,
        s.skipped_busy
    ));
    if let Some(l) = last {
        ui.small(format!(
            "Luminance de l'aperçu : moyenne {}, saturés {} %, centile 99 : {}",
            fr(l.mean, 0),
            fr(100.0 * l.clipped, 1),
            l.p99
        ));
    }
}

/// « Réessayer » et « Terminer » côte à côte : (réessayer, terminer).
fn retry_or_finish(ui: &mut egui::Ui) -> (bool, bool) {
    ui.horizontal(|ui| {
        let retry = ui.add(big_button(plain::RETRY)).clicked();
        let finish = ui.add(big_button(plain::FINISH)).clicked();
        (retry, finish)
    })
    .inner
}

/// Types annoncés que la capture de ce système sait lire, seuls proposés.
fn native_choices(modes: &[NativeMode]) -> impl Iterator<Item = FormatChoice> + '_ {
    modes
        .iter()
        .filter(|m| vq_webcam_rx::camera::readable(m))
        .cloned()
        .map(FormatChoice::Native)
}

/// Commande de la caméra : inchangée, automatique, manuelle (valeur), ou recommandée
/// (`recommended`, résolue d'après la plage du pilote à l'ouverture de la caméra).
fn ctl_ui(ui: &mut egui::Ui, id: &str, c: &mut Ctl, initial: i32, unit: &str, recommended: Ctl) {
    ui.horizontal(|ui| {
        egui::ComboBox::from_id_salt(("recv_ctl", id))
            .selected_text(match c {
                Ctl::Unchanged => "inchangée",
                Ctl::Auto => "automatique",
                Ctl::Manual(_) => "manuelle",
                Ctl::ManualNear { .. } | Ctl::ManualMax => "recommandée",
            })
            .show_ui(ui, |ui| {
                ui.selectable_value(c, Ctl::Unchanged, "inchangée");
                ui.selectable_value(c, Ctl::Auto, "automatique");
                if ui
                    .selectable_label(matches!(c, Ctl::Manual(_)), "manuelle")
                    .clicked()
                    && !matches!(c, Ctl::Manual(_))
                {
                    *c = Ctl::Manual(initial);
                }
                ui.selectable_value(c, recommended, "recommandée");
            });
        match c {
            Ctl::Manual(v) => {
                ui.add(egui::DragValue::new(v));
                ui.label(unit);
            }
            Ctl::ManualNear { .. } | Ctl::ManualMax => {
                ui.small(c.label());
            }
            Ctl::Unchanged | Ctl::Auto => {}
        }
    });
}

/// Ligne de description de la source.
fn source_line(d: &SourceDesc) -> String {
    format!(
        "Source : {} « {} », {} × {}{} ; natif {}, livré {} ; conversion : {}",
        if d.kind == "webcam" {
            "caméra"
        } else {
            "jeu rejoué"
        },
        d.device,
        d.width,
        d.height,
        d.fps_nominal
            .map_or(String::new(), |f| format!(" à {} i/s annoncées", fr(f, 1))),
        d.native_subtype,
        d.output_subtype,
        d.conversion
    )
}

fn pct(x: Option<f64>) -> String {
    x.map_or("-".into(), |v| format!("{} %", fr(100.0 * v, 0)))
}

/// Couleur d'une part : vert au-delà de 90 %, avertissement en dessous.
fn share_color(x: Option<f64>) -> egui::Color32 {
    match x {
        Some(v) if v >= 0.9 => brand::VERIFIED_TEXT,
        Some(_) => brand::WARNING,
        None => brand::MUTED_DARK,
    }
}

/// Indicateurs en direct (compteurs réels de la capture et de la session).
fn indicators(ui: &mut egui::Ui, s: &ProgressSample) {
    if let (Some(v), Some(n), Some(f)) = (s.verified_bytes, s.file_size, s.fraction) {
        ui.add(
            egui::ProgressBar::new(f as f32)
                .fill(brand::VERIFIED)
                .show_percentage()
                .text(format!("{} / {} prouvés", human_size(v), human_size(n))),
        );
    } else {
        ui.label("Aucun manifeste lu pour l'instant : cadrez l'écran émetteur entier.");
    }
    egui::Grid::new("recv_live")
        .num_columns(2)
        .striped(true)
        .show(ui, |ui| {
            ui.label("Images");
            ui.label(format!(
                "{} ({} i/s) ; perdues {} ; refusées {}",
                s.images, s.images_last_s, s.lost, s.refused
            ));
            ui.end_row();
            let (locked, banner) = (s.share(s.locked_last_s), s.share(s.banner_last_s));
            ui.label("Trame vue / bandeau lu");
            ui.horizontal(|ui| {
                ui.colored_label(share_color(locked), pct(locked));
                ui.label("/");
                ui.colored_label(share_color(banner), pct(banner));
                ui.small("(viser 100 % des deux)");
            });
            ui.end_row();
            ui.label("États décodés");
            ui.label(format!("{} (+{}/s)", s.states, s.states_last_s));
            ui.end_row();
            ui.label("Blocs décodés / montrés");
            if s.types.is_empty() {
                ui.label(format!("{} / {}", s.blocks_decoded, s.blocks_shown));
            } else {
                ui.label(
                    s.types
                        .iter()
                        .map(|t| format!("{} {}/{}", t.kind, t.decoded, t.shown))
                        .collect::<Vec<_>>()
                        .join(" · "),
                );
            }
            ui.end_row();
            ui.label("Débit utile");
            ui.label(match s.rate_bytes_per_s {
                Some(r) => format!(
                    "{} Kio/s{}",
                    fr(r / 1024.0, 1),
                    s.remaining_s().map_or(String::new(), |t| format!(
                        " ; reste ≈ {}",
                        human_duration(t)
                    ))
                ),
                None => "-".into(),
            });
            ui.end_row();
            ui.label("Luminance moyenne");
            ui.label(format!(
                "{} (ni noire ni saturée : 60 à 200)",
                fr(s.y_mean, 0)
            ));
            ui.end_row();
        });
}

/// Issue d'une réception.
fn outcome(ui: &mut egui::Ui, r: &Result<RunOutcome, String>) {
    let o = match r {
        Err(e) => {
            ui.colored_label(brand::ERROR, format!("Réception impossible : {e}"));
            return;
        }
        Ok(o) => o,
    };
    match &o.file {
        Some(f) if f.manifest_ok && f.expected_ok != Some(false) => {
            ui.label(
                RichText::new("Fichier reçu et vérifié")
                    .strong()
                    .color(brand::VERIFIED_TEXT),
            );
            file_grid(ui, f.path.as_path(), f.size, &f.sha256);
            ui.small(
                "SHA-256 relu sur la copie, identique à celui du manifeste de l'émission \
                 (vérification intégrale par le récepteur).",
            );
        }
        Some(f) => {
            ui.colored_label(
                brand::ERROR,
                "Fichier reconstruit mais NON conforme (SHA-256 différent) : ne pas l'utiliser.",
            );
            file_grid(ui, f.path.as_path(), f.size, &f.sha256);
        }
        None => {
            ui.colored_label(brand::WARNING, "Pas de fichier complet.");
            ui.small(&o.verdict);
        }
    }
    ui.small(format!(
        "Arrêt : {} ; {} images{} ; perdues {} ; seuil de pureté {} ; temps jusqu'au fichier {}.",
        o.stop_reason,
        o.images,
        o.fps_measured
            .map_or(String::new(), |f| format!(" ({} i/s mesurées)", fr(f, 1))),
        o.lost,
        fr(f64::from(o.ruler_purity), 2),
        o.time_to_file_s
            .map_or("-".into(), |t| format!("{} s", fr(t, 1)))
    ));
    if let Some(e) = &o.capture_error {
        ui.colored_label(brand::ERROR, format!("Erreur de capture : {e}"));
    }
    ui.small(format!("Bilan : {}", o.bilan.display()));
}

fn file_grid(ui: &mut egui::Ui, path: &Path, size: u64, sha: &str) {
    egui::Grid::new("recv_file").num_columns(2).show(ui, |ui| {
        ui.label("Fichier");
        ui.monospace(path.display().to_string());
        ui.end_row();
        ui.label("Taille");
        ui.label(human_size(size));
        ui.end_row();
        ui.label("SHA-256");
        ui.add(egui::Label::new(RichText::new(sha).monospace()).selectable(true));
        ui.end_row();
    });
}

fn notes(ui: &mut egui::Ui, notes: &[String], config: &str) {
    egui::CollapsingHeader::new("Journal de la réception")
        .id_salt(("recv_notes", config.is_empty()))
        .show(ui, |ui| {
            if !config.is_empty() {
                ui.small(format!("Configuration de la session : {config}"));
            }
            for n in notes {
                ui.small(n);
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wake() -> Wake {
        Arc::new(|| {})
    }

    /// Parcours simple : caméra, réglages recommandés pour webcam (1920 × 1080 à 30 i/s, puis
    /// 1280 × 720 à 30 i/s, puis automatique ; pose courte ; gain au maximum), dossier de
    /// sortie ; un seul réglage de session, l'accord de l'utilisateur (`accept` `manual`) ; pour
    /// le reste les défauts du produit (pureté 0,70), aucune image écrite, pas de rejeu.
    #[test]
    fn simple_mode_keeps_the_product_defaults() {
        let mut f = RecvForm::new();
        f.camera = 1;
        f.purity = Purity::Strict;
        f.record = Some(PathBuf::from("jeu"));
        f.source = SourceChoice::Replay(PathBuf::from("x"));
        f.exposure = Ctl::Manual(-3);
        f.gain = Ctl::Auto;
        let a = f.args(false).unwrap();
        assert_eq!(a.capture.camera, CameraSel::Index(1));
        assert_eq!(a.capture.mode.size, Some((1920, 1080)));
        assert_eq!(a.capture.mode.fps, Some(30.0));
        let fb: Vec<_> = a.capture.mode_fallbacks.iter().map(|m| m.label()).collect();
        assert_eq!(fb, ["1280x720 à 30 i/s, format libre", "automatique"]);
        // Le format choisi dans les outils experts n'y change rien.
        for format in [FormatChoice::Auto, FormatChoice::Recommended] {
            f.format = format;
            let b = f.args(false).unwrap();
            assert_eq!(b.capture.mode.size, Some((1920, 1080)));
            assert_eq!(b.capture.mode_fallbacks.len(), 2);
        }
        assert_eq!(a.config.as_deref(), Some(ASK_CONFIG));
        let c: serde_json::Value =
            serde_json::from_str(&rx::merged_config(a.config.as_deref()).unwrap()).unwrap();
        assert_eq!(
            c,
            serde_json::json!({"accept": "manual", "fingerprint": true}),
            "seul l'accord change par rapport à la ligne de commande"
        );
        f.ask_consent = false;
        assert_eq!(f.args(false).unwrap().config.as_deref(), Some(ASK_CONFIG));
        assert!(a.record.is_none() && a.sim.is_none());
        assert!(a.journal.is_none() && a.trace.is_none() && a.expect_sha256.is_none());
        assert_eq!(
            (a.capture.exposure, a.capture.gain, a.capture.focus),
            (
                Ctl::ManualNear {
                    target: -7,
                    at_most: -6
                },
                Ctl::ManualMax,
                Ctl::Unchanged
            )
        );
        assert!(a.quiet && !a.keep_running && a.seconds.is_none());
        assert_eq!(a.store, f.data_dir.join("magasin"));
        assert_eq!(a.bilan, Some(f.data_dir.join(BILAN_NAME)));
    }

    /// Chemins COMPLETS des données sous Windows, noms de fichiers compris, tels que la 0.3.2 les
    /// écrit : une version nouvelle retrouve l'accord et les réceptions interrompues. Écrits ici en
    /// toutes lettres : aucune constante de l'application n'est employée. Le script de
    /// l'installateur, lu comme un texte, vise les mêmes chemins dans sa procédure de suppression des
    /// données, par des appels entiers et hors commentaires ; aucune désinstallation n'est jouée ici.
    #[cfg(windows)]
    #[test]
    fn data_files_are_where_the_published_version_and_the_installer_expect_them() {
        let local = PathBuf::from(std::env::var_os("LOCALAPPDATA").expect("LOCALAPPDATA"));
        let home = PathBuf::from(std::env::var_os("USERPROFILE").expect("USERPROFILE"));
        let iss = std::fs::read_to_string(
            Path::new(env!("CARGO_MANIFEST_DIR")).join("installer/vorqalux.iss"),
        )
        .unwrap();
        // Instructions de la procédure, sans les lignes de commentaire.
        let body = iss
            .split_once("procedure SupprimerDonneesUtilisateur;")
            .unwrap()
            .1;
        let body = &body[..body.find("\nend;").unwrap()];
        let calls: Vec<&str> = body
            .lines()
            .map(str::trim)
            .filter(|l| !l.starts_with("//"))
            .collect();
        // Aucun commentaire d'une autre forme (`(* *)`, `{ }`), que ce tri ne verrait pas.
        assert!(!body.contains("(*") && body.matches('{').count() == 1);
        assert!(calls.contains(&r"D := ExpandConstant('{localappdata}\VORQALUX');"));
        let mut files = vec![(
            crate::consent::Consent::default_path().unwrap(),
            r"\accord-scintillement.txt",
        )];
        let f = RecvForm::new();
        for advanced in [false, true] {
            let a = f.args(advanced).unwrap();
            files.push((a.store, r"\reception\magasin"));
            files.push((
                a.bilan.unwrap(),
                r"\reception\bilan-derniere-reception.json",
            ));
            assert_eq!(a.out, home.join(r"Downloads\VORQALUX"));
        }
        for (path, name) in files {
            let mut expected = local.join("VORQALUX").into_os_string();
            expected.push(name);
            assert_eq!(path.as_os_str(), expected);
            let call = if name.ends_with("magasin") {
                format!("if DelTree(D + '{name}', True, True, True) then")
            } else {
                format!("SupprimerFichier(D + '{name}');")
            };
            assert!(calls.contains(&call.as_str()), "{call}");
        }
    }

    /// Mode avancé : pureté 0,95, réglages JSON fusionnés, enregistrement, rejeu, contrôles.
    #[test]
    fn advanced_mode_passes_its_settings() {
        let mut f = RecvForm::new();
        let a = f.args(true).unwrap();
        assert!(a.config.is_none(), "défaut du produit : rien n'est imposé");
        f.purity = Purity::Strict;
        f.extra_config = r#"{"input_queue":64}"#.into();
        f.record = Some(PathBuf::from("jeu"));
        f.exposure = Ctl::Manual(-7);
        f.source = SourceChoice::Replay(PathBuf::from("prise"));
        f.replay_speed = None;
        f.format = FormatChoice::Auto;
        let a = f.args(true).unwrap();
        let c: serde_json::Value = serde_json::from_str(a.config.as_deref().unwrap()).unwrap();
        assert_eq!(c["ruler_purity"], 0.95);
        assert_eq!(c["input_queue"], 64);
        assert_eq!(a.record, Some(PathBuf::from("jeu")));
        assert_eq!(a.sim, Some(PathBuf::from("prise")));
        assert_eq!(a.sim_speed, None);
        assert_eq!(a.capture.exposure, Ctl::Manual(-7));
        assert!(a.capture.mode.size.is_none() && a.capture.mode_fallbacks.is_empty());
        f.extra_config = "[1]".into();
        assert!(f.args(true).is_err());
        f.extra_config.clear();
        f.expect_sha256 = "abc".into();
        assert!(f.args(true).is_err());
        f.expect_sha256.clear();
        f.purity = Purity::Custom(1.5);
        assert!(f.args(true).is_err());
        f.purity = Purity::Product;
        // Outils experts : premier fichier accepté (ligne de commande) sauf demande.
        assert!(f.args(true).unwrap().config.is_none());
        f.ask_consent = true;
        let c: serde_json::Value =
            serde_json::from_str(f.args(true).unwrap().config.as_deref().unwrap()).unwrap();
        assert_eq!(c, serde_json::json!({"accept": "manual"}));
        f.extra_config = r#"{"accept":"first"}"#.into();
        let c: serde_json::Value =
            serde_json::from_str(f.args(true).unwrap().config.as_deref().unwrap()).unwrap();
        assert_eq!(c["accept"], "first", "le JSON donné l'emporte");
        f.extra_config.clear();
        f.ask_consent = false;
        f.out_dir = PathBuf::new();
        assert!(f.args(true).is_err());
    }

    #[test]
    fn format_choices_map_to_capture_requests() {
        let (m, fb) = FormatChoice::Size {
            width: 1920,
            height: 1080,
            fps: 30.0,
        }
        .request();
        assert_eq!(
            (m.size, m.fps, fb.is_empty()),
            (Some((1920, 1080)), Some(30.0), true)
        );
        let (m, fb) = FormatChoice::Recommended.request();
        assert_eq!((m.size, fb.len()), (Some((1280, 720)), 1));
        let (m, fb) = FormatChoice::Webcam.request();
        assert_eq!((m.size, fb.len()), (Some((1920, 1080)), 2));
        assert_eq!(fb[0].size, Some((1280, 720)));
        let n = NativeMode {
            index: 3,
            subtype: "MJPG".into(),
            width: 1280,
            height: 720,
            fps_num: 30,
            fps_den: 1,
        };
        let (m, _) = FormatChoice::Native(n).request();
        assert_eq!(m.format.as_deref(), Some("mjpg"));
    }

    /// Outils experts : rien ne change par défaut (1280 × 720 à 30 i/s avec repli automatique,
    /// commandes inchangées) ; « Réglages recommandés pour webcam » applique d'un coup les
    /// valeurs du parcours simple, que l'opérateur peut encore modifier une à une.
    #[test]
    fn expert_defaults_are_unchanged_and_the_webcam_choice_applies_the_simple_settings() {
        let mut f = RecvForm::new();
        let a = f.args(true).unwrap();
        assert_eq!(a.capture.mode.size, Some((1280, 720)));
        assert_eq!(a.capture.mode.fps, Some(30.0));
        let fb: Vec<_> = a.capture.mode_fallbacks.iter().map(|m| m.label()).collect();
        assert_eq!(fb, ["automatique"]);
        assert_eq!(
            (a.capture.exposure, a.capture.gain),
            (Ctl::Unchanged, Ctl::Unchanged)
        );
        assert!(!f.webcam_recommended());
        f.apply_webcam_recommended();
        assert!(f.webcam_recommended());
        let (e, s) = (f.args(true).unwrap(), f.args(false).unwrap());
        assert_eq!(e.capture.mode.size, s.capture.mode.size);
        assert_eq!(e.capture.mode.fps, s.capture.mode.fps);
        let labels = |a: &Args| -> Vec<String> {
            a.capture.mode_fallbacks.iter().map(|m| m.label()).collect()
        };
        assert_eq!(labels(&e), labels(&s));
        assert_eq!(
            (e.capture.exposure, e.capture.gain),
            (s.capture.exposure, s.capture.gain)
        );
        f.gain = Ctl::Manual(90);
        assert!(!f.webcam_recommended());
        assert_eq!(f.args(true).unwrap().capture.gain, Ctl::Manual(90));
        // Préréglage de séance (sous-commande `receive`) : inchangé.
        let mut st = RecvState::new(wake());
        st.apply_preset(&RecvPreset {
            size: Some((1920, 1080)),
            exposure: Some(-7),
            gain: Some(128),
            ask: true,
        });
        let a = st.form.args(true).unwrap();
        assert_eq!(a.capture.mode.size, Some((1920, 1080)));
        assert!(a.capture.mode_fallbacks.is_empty());
        assert_eq!(
            (a.capture.exposure, a.capture.gain),
            (Ctl::Manual(-7), Ctl::Manual(128))
        );
        assert!(st.preset_start && st.form.ask_consent);
    }

    /// Parcours simple : aperçu à la luminance moyenne de la pose courte de la séance du
    /// 2026-12-13 (25, sans partie claire) ; le message « image trop sombre » n'apparaît pas.
    #[test]
    fn simple_screen_does_not_call_the_short_exposure_too_dark() {
        // Écran du parcours simple après assez d'images d'aperçu uniformes de niveau `level`
        // pour que le message d'exposition puisse changer ; rend les textes de la dernière image.
        let shown_with = |level: u8| -> (String, RecvState) {
            let mut st = RecvState::new(wake());
            st.cameras = Some(Ok(vec!["Caméra de test".into()]));
            let unseen = ProgressSample {
                locked_last_s: 0,
                banner_last_s: 0,
                ..sample(false)
            };
            st.job = Some(fake_job(Phase::Receiving, vec![unseen]));
            let ctx = egui::Context::default();
            let frame = vec![level; 1280 * 720];
            let mut texts = Vec::new();
            for _ in 0..80 {
                if st.preview_shown > u64::from(aim::HOLD_FRAMES) {
                    break;
                }
                st.job.as_ref().unwrap().preview.offer(&frame, 1280, 720);
                let out = ctx.run_ui(egui::RawInput::default(), |ui| {
                    st.ui_simple(ui, false);
                });
                texts = plain::shapes_text(&out);
                out.drop_without_applying_deltas();
                std::thread::sleep(Duration::from_millis(85));
            }
            assert!(
                st.preview_shown > u64::from(aim::HOLD_FRAMES),
                "aperçu affiché"
            );
            (texts.join("\n"), st)
        };
        let (t, st) = shown_with(25);
        assert!(!t.contains(plain::TOO_DARK), "{t}");
        assert!(st
            .exposure
            .last
            .is_some_and(|l| (l.mean - 25.0).abs() < 1.0));
        // Témoin : une image presque noire donne bien le message.
        let (t, _) = shown_with(8);
        assert!(t.contains(plain::TOO_DARK), "{t}");
    }

    /// Centre de la forme de texte `label` dans une image dessinée hors écran.
    fn text_center(out: &egui::FullOutput, label: &str) -> Option<egui::Pos2> {
        out.shapes.iter().find_map(|c| match &c.shape {
            egui::Shape::Text(t) if t.galley.text() == label => {
                Some(c.shape.visual_bounding_rect().center())
            }
            _ => None,
        })
    }

    /// Non-régression (défaut corrigé par le commit 6c6af60) : dans l'écran Recevoir des outils
    /// experts, le clic sur « Arrêter la réception » reprenait le verrou de l'état de réception
    /// déjà tenu par le dessin de l'écran, et l'application se figeait. L'écran est dessiné
    /// (caméra de test, réception fictive en cours), puis le clic est simulé (pointeur sur le
    /// bouton, appui, relâchement) dans un fil à part : un retour du défaut bloque ce fil, et le
    /// test échoue au bout du délai au lieu de bloquer le banc.
    #[test]
    fn expert_stop_click_does_not_freeze_the_screen() {
        let (tx, rx) = std::sync::mpsc::channel();
        let handle = std::thread::Builder::new()
            .name("vq-test-arret".into())
            .spawn(move || {
                let mut st = RecvState::new(wake());
                st.cameras = Some(Ok(vec!["Caméra de test".into()]));
                st.job = Some(fake_job(Phase::Receiving, vec![sample(true)]));
                let ctx = egui::Context::default();
                let mut frame = |events: Vec<egui::Event>| {
                    let input = egui::RawInput {
                        events,
                        ..Default::default()
                    };
                    let out = ctx.run_ui(input, |ui| st.ui(ui, true, false));
                    let at = text_center(&out, "Arrêter la réception");
                    out.drop_without_applying_deltas();
                    at
                };
                let at = frame(Vec::new()).expect("bouton « Arrêter la réception » dessiné");
                frame(vec![egui::Event::PointerMoved(at)]);
                let press = |pressed| egui::Event::PointerButton {
                    pos: at,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: egui::Modifiers::NONE,
                };
                frame(vec![press(true)]);
                frame(vec![press(false)]);
                // Image suivante : l'écran se redessine après l'arrêt demandé.
                frame(Vec::new());
                let job = st.job.as_ref().expect("réception toujours suivie");
                let stop = job.stop.load(Ordering::Acquire);
                let phase = lock(&job.live).phase;
                let _ = tx.send((stop, phase));
            })
            .unwrap();
        match rx.recv_timeout(Duration::from_secs(60)) {
            Ok((stop, phase)) => {
                assert!(stop, "le clic doit demander l'arrêt");
                assert_eq!(phase, Phase::Stopping);
                handle.join().unwrap();
            }
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => panic!(
                "l'écran Recevoir ne rend pas la main après le clic sur « Arrêter la réception » \
                 (verrou de l'état de réception repris pendant le dessin : défaut du commit \
                 6c6af60 revenu)"
            ),
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => {
                // Échec dans le fil (bouton introuvable…) : sa panique est relancée ici.
                if let Err(p) = handle.join() {
                    std::panic::resume_unwind(p);
                }
                panic!("le fil de test s'est terminé sans réponse");
            }
        }
    }

    /// Outils experts : seuls les types lisibles sur ce système sont proposés. Tous lisent le MJPG ;
    /// GREY, Linux seulement.
    #[test]
    fn only_the_types_this_system_reads_are_offered() {
        let modes: Vec<NativeMode> = ["MJPG", "YUY2", "GREY", "H264"]
            .into_iter()
            .enumerate()
            .map(|(k, subtype)| NativeMode {
                index: k as u32,
                subtype: subtype.into(),
                width: 640,
                height: 480,
                fps_num: 30,
                fps_den: 1,
            })
            .collect();
        let offered: Vec<String> = native_choices(&modes)
            .map(|c| match c {
                FormatChoice::Native(m) => m.subtype,
                c => panic!("{c:?}"),
            })
            .collect();
        if cfg!(all(target_os = "linux", target_pointer_width = "64")) {
            assert_eq!(offered, ["MJPG", "YUY2", "GREY"]);
        } else {
            assert_eq!(offered, ["MJPG", "YUY2"]);
        }
        let mut st = RecvState::new(wake());
        st.cameras = Some(Ok(vec!["Caméra de test".into()]));
        st.modes = Some(Ok(modes));
        let ctx = egui::Context::default();
        let out = ctx.run_ui(egui::RawInput::default(), |ui| st.ui(ui, true, false));
        let shown = plain::shapes_text(&out).join("\n").replace('\n', " ");
        out.drop_without_applying_deltas();
        assert!(shown.contains("4 types annoncés"), "{shown}");
    }

    /// Sous Linux, l'écran passe par la vraie capture V4L2 (IND-I2-42) : la liste des caméras n'est
    /// jamais la réponse « pas de capture sur ce système », et une réception ouvre la source de ce
    /// système. Caméra d'un rang impossible : aucune n'est démarrée, même s'il y en a une.
    #[cfg(all(target_os = "linux", target_pointer_width = "64"))]
    #[test]
    fn the_screen_uses_the_linux_capture() {
        let mut st = RecvState::new(wake());
        st.list_cameras();
        let end = Instant::now() + Duration::from_secs(20);
        while st.listing && Instant::now() < end {
            st.poll();
            std::thread::sleep(Duration::from_millis(5));
        }
        let cameras = st.cameras.clone().expect("liste rendue");
        println!("caméras vues : {cameras:?}");
        if let Err(e) = &cameras {
            assert!(!crate::system::capture_absent(e), "{e}");
        }
        let ctx = egui::Context::default();
        let out = ctx.run_ui(egui::RawInput::default(), |ui| {
            st.ui_simple(ui, false);
        });
        let shown = plain::shapes_text(&out).join("\n");
        out.drop_without_applying_deltas();
        println!("{shown}");
        assert!(!shown.contains(crate::system::NOT_AVAILABLE), "{shown}");
        if !st.has_camera() {
            assert!(shown.contains(plain::NO_CAMERA), "{shown}");
        }

        let mut form = RecvForm::new();
        form.camera = usize::MAX;
        let mut job = RecvJob::spawn(form.args(false).unwrap(), wake());
        let end = Instant::now() + Duration::from_secs(20);
        while !job.finished() && Instant::now() < end {
            std::thread::sleep(Duration::from_millis(5));
        }
        let e = job.take_outcome().expect("fil fini").unwrap_err();
        println!("ouverture : {e}");
        assert!(!crate::system::capture_absent(&e), "{e}");
        assert!(e.contains("caméra"), "{e}");
    }

    /// macOS n'a pas encore de capture (IND-I2-47) : par le vrai chemin de l'application, la liste des
    /// caméras rend la réponse de la réalisation absente, l'écran le dit, et rien de V4L2 n'est
    /// proposé. À remplacer par le lot qui écrit cette capture.
    #[cfg(target_os = "macos")]
    #[test]
    fn the_screen_says_macos_has_no_capture_yet() {
        let mut st = RecvState::new(wake());
        st.list_cameras();
        let end = Instant::now() + Duration::from_secs(20);
        while st.listing && Instant::now() < end {
            st.poll();
            std::thread::sleep(Duration::from_millis(5));
        }
        match st.cameras.as_ref().expect("liste rendue") {
            Err(e) => assert!(crate::system::capture_absent(e), "{e}"),
            Ok(c) => panic!("{c:?}"),
        }
        let ctx = egui::Context::default();
        let out = ctx.run_ui(egui::RawInput::default(), |ui| {
            st.ui_simple(ui, false);
        });
        let shown = plain::shapes_text(&out).join("\n");
        out.drop_without_applying_deltas();
        let said = "Réception par la caméra : pas encore disponible sous macOS";
        assert!(shown.contains(said), "{shown}");
        // L'accueil dit la même chose sous « Recevoir ».
        let home = crate::system::reception_hint(plain::CAMERA_RECEPTION, plain::RECEIVE_HINT);
        assert_eq!(home, said);
        for no in [plain::NO_CAMERA, plain::RETRY, "V4L2", "Linux"] {
            assert!(!shown.contains(no), "{no} : {shown}");
        }
        // Outils experts : même réponse, sans webcam promise ni option d'un autre programme.
        let out = ctx.run_ui(egui::RawInput::default(), |ui| st.ui(ui, true, false));
        let shown = plain::shapes_text(&out).join("\n");
        out.drop_without_applying_deltas();
        assert!(shown.contains(said), "{shown}");
        for no in ["--sim", "Filmez", "V4L2"] {
            assert!(!shown.contains(no), "{no} : {shown}");
        }
        assert!(!vq_webcam_rx::camera::FORMATS.contains(&"grey"));
        assert_eq!(vq_webcam_rx::camera::HELP_NOTE, "");
    }

    /// L'écran Recevoir se dessine sans fenêtre ni GPU, dans les deux modes, et n'ouvre pas de
    /// caméra (aucune réception démarrée).
    #[test]
    fn screen_draws_headless_without_opening_a_camera() {
        let mut st = RecvState::new(wake());
        st.cameras = Some(Ok(vec!["Caméra de test".into()]));
        let ctx = egui::Context::default();
        for advanced in [false, true] {
            let out = ctx.run_ui(egui::RawInput::default(), |ui| st.ui(ui, advanced, false));
            out.drop_without_applying_deltas();
        }
        assert!(st.job.is_none());
    }

    /// Démarrage automatique du parcours simple : armé par le clic « Recevoir », il attend
    /// qu'une caméra soit connue et n'a jamais lieu pendant une émission ni pendant une autre
    /// réception (décision seule : aucune caméra ouverte ici).
    #[test]
    fn auto_start_waits_for_a_camera_and_never_during_an_emission() {
        let mut st = RecvState::new(wake());
        st.cameras = Some(Ok(vec!["Caméra de test".into()]));
        assert!(!st.auto_start_ready(false), "non armé");
        st.arm_auto_start();
        assert!(st.auto_start && !st.listing);
        assert!(st.auto_start_ready(false));
        assert!(!st.auto_start_ready(true), "émission en cours");
        st.listing = true;
        assert!(!st.auto_start_ready(false), "liste des caméras en cours");
        st.listing = false;
        st.cameras = Some(Ok(vec![]));
        assert!(!st.auto_start_ready(false), "aucune caméra");
        st.cameras = Some(Err("refus".into()));
        assert!(!st.auto_start_ready(false), "énumération refusée");
        st.cameras = Some(Ok(vec!["Caméra de test".into()]));
        st.job = Some(fake_job(Phase::Receiving, vec![]));
        assert!(!st.auto_start_ready(false), "réception déjà en cours");
        st.auto_start = false;
        st.arm_auto_start();
        assert!(!st.auto_start, "pas d'armement pendant une réception");
    }

    /// Réception fictive (aucun fil, aucune caméra) dans l'étape `phase`.
    fn fake_job(phase: Phase, samples: Vec<ProgressSample>) -> RecvJob {
        let mut live = Live::new();
        live.phase = phase;
        for s in &samples {
            live.push_sample(s);
        }
        RecvJob {
            stop: Arc::new(AtomicBool::new(false)),
            live: Arc::new(Mutex::new(live)),
            preview: Arc::new(PreviewTap::new()),
            handle: None,
            started: Instant::now(),
        }
    }

    fn pending(name: &str) -> ProgressSample {
        ProgressSample {
            pending_file: Some(PendingFile {
                manifest_id: "ab".repeat(32),
                name: name.into(),
                size: 1_900_000,
            }),
            ..sample(false)
        }
    }

    fn sample(manifest: bool) -> ProgressSample {
        ProgressSample {
            t_s: 9.0,
            images: 270,
            images_last_s: 30,
            lost: 0,
            refused: 0,
            processed_last_s: 30,
            locked_last_s: 30,
            banner_last_s: 29,
            states: 120,
            states_last_s: 20,
            types: vec![rx::TypeBlocks {
                kind: "c8:0".into(),
                decoded: 10,
                shown: 12,
            }],
            blocks_decoded: 10,
            blocks_shown: 12,
            verified_bytes: manifest.then_some(798_000),
            file_size: manifest.then_some(1_900_000),
            file_name: manifest.then(|| "photo-vacances.jpg".into()),
            // 1 900 000 octets : 8 chunks de 1 025 symboles ; 3 444 symboles = 42 %.
            symbols_unique: if manifest { 3_444 } else { 0 },
            symbols_received: 5_000,
            symbols_needed: None,
            symbols_useful: None,
            fraction: manifest.then_some(0.42),
            rate_bytes_per_s: manifest.then_some(90_000.0),
            y_mean: 120.0,
            complete: false,
            pending_file: None,
        }
    }

    fn outcome_with(file: Option<(bool, &str)>, capture_error: Option<&str>) -> RunOutcome {
        RunOutcome {
            code: 0,
            verdict: "FICHIER RECONSTRUIT".into(),
            stop_reason: "fichier reconstruit".into(),
            file: file.map(|(ok, dir)| rx::Delivered {
                path: PathBuf::from(dir).join("photo-vacances.jpg"),
                safe_name: "photo-vacances.jpg".into(),
                size: 1_900_000,
                sha256: "ab".repeat(32),
                manifest_sha256: "ab".repeat(32),
                manifest_ok: ok,
                expected_ok: None,
            }),
            bilan: PathBuf::from("bilan.json"),
            capture_error: capture_error.map(String::from),
            time_to_file_s: Some(12.0),
            ruler_purity: 0.70,
            images: 360,
            lost: 0,
            fps_measured: Some(30.0),
            status: "PASS".into(),
        }
    }

    /// Parcours simple : chaque état de l'écran Recevoir, dessiné hors écran, est en langage
    /// courant (hors « Détails », replié) et dit quoi faire ; aucune caméra n'est ouverte (les
    /// réceptions sont fictives). Les textes sont imprimés (liste du rendu).
    #[test]
    fn simple_screen_states_use_plain_words() {
        let mut st = RecvState::new(wake());
        let ctx = egui::Context::default();
        ctx.set_visuals(crate::brand::visuals());
        let draw = |st: &mut RecvState, sending: bool, name: &str| -> (String, bool) {
            let mut finish = false;
            let out = ctx.run_ui(egui::RawInput::default(), |ui| {
                finish = st.ui_simple(ui, sending);
            });
            let texts = plain::shapes_text(&out);
            out.drop_without_applying_deltas();
            println!("== {name}");
            for t in &texts {
                println!("   {t}");
            }
            plain::assert_plain(&texts, name);
            (texts.join("\n"), finish)
        };
        st.listing = true;
        st.auto_start = true;
        let (t, _) = draw(&mut st, false, "Recevoir : recherche des caméras");
        assert!(t.contains(plain::OPENING_CAMERA), "{t}");
        st.listing = false;
        st.cameras = Some(Ok(vec![]));
        let (t, _) = draw(&mut st, false, "Recevoir : aucune caméra");
        assert!(
            t.contains(plain::NO_CAMERA) && t.contains(plain::RETRY),
            "{t}"
        );
        assert!(
            !st.auto_start,
            "démarrage abandonné, « Réessayer » le relance"
        );
        st.cameras = Some(Err("MFEnumDeviceSources : 0x80070005".into()));
        let (t, _) = draw(&mut st, false, "Recevoir : caméras refusées");
        assert!(
            t.contains(plain::NO_CAMERA) && t.contains(plain::DETAILS),
            "{t}"
        );
        assert!(!t.contains("0x8007"), "{t}");
        // Système sans capture : la vraie raison, sans conseil inutile ni « Réessayer ». Le message
        // ne vient que de la réponse de la réalisation absente.
        st.cameras = Some(vq_webcam_rx::camera_absent::camera_names());
        let (t, _) = draw(&mut st, false, "Recevoir : capture absente de ce système");
        assert!(
            t.contains(&crate::system::unavailable(plain::CAMERA_RECEPTION)),
            "{t}"
        );
        assert!(
            !t.contains(plain::NO_CAMERA) && !t.contains(plain::RETRY),
            "{t}"
        );
        st.cameras = Some(Ok(vec!["Caméra avant".into(), "Caméra arrière".into()]));
        let (t, _) = draw(&mut st, false, "Recevoir : au repos, deux caméras");
        assert!(
            t.contains(plain::CAMERA) && t.contains("Caméra avant"),
            "{t}"
        );
        assert!(t.contains(plain::RECEIVE_IDLE), "{t}");
        st.auto_start = true;
        let (t, _) = draw(&mut st, true, "Recevoir : émission en cours");
        assert!(
            t.contains(plain::SENDING_ELSEWHERE) && t.contains(plain::RETRY),
            "{t}"
        );
        assert!(!st.auto_start && st.job.is_none());
        st.job = Some(fake_job(Phase::Opening, vec![]));
        let (t, _) = draw(&mut st, false, "Recevoir : ouverture de la caméra");
        assert!(
            t.contains(plain::AIM) && t.contains(plain::OPENING_CAMERA),
            "{t}"
        );
        assert!(t.contains(plain::STOP), "{t}");
        st.job = Some(fake_job(Phase::Receiving, vec![sample(false)]));
        let (t, _) = draw(&mut st, false, "Recevoir : recherche de l'écran");
        assert!(
            t.contains(plain::AIM) && t.contains(plain::SEARCHING),
            "{t}"
        );
        st.job = Some(fake_job(Phase::Receiving, vec![sample(true)]));
        let (t, _) = draw(&mut st, false, "Recevoir : réception");
        assert!(t.contains(plain::RECEIVING) && t.contains("42"), "{t}");
        assert!(t.contains("photo-vacances.jpg (1,9 Mo)"), "{t}");
        assert!(t.contains(plain::STOP) && t.contains(plain::DETAILS), "{t}");
        // Aucun octet vérifié mais la moitié des symboles : la barre avance quand même ; temps
        // restant au rythme récent ; puis signal perdu, puis trop loin.
        let at = |t: f64, unique: u64, received: u64, shown: u64, decoded: u64| ProgressSample {
            t_s: t,
            verified_bytes: Some(0),
            fraction: Some(0.0),
            symbols_unique: unique,
            symbols_received: received,
            blocks_shown: shown,
            blocks_decoded: decoded,
            ..sample(true)
        };
        let steady: Vec<_> = (0..=10u32)
            .map(|i| {
                let i = u64::from(i);
                at(i as f64, 3_100 + 100 * i, 5_000 + 120 * i, 10 * i, 9 * i)
            })
            .collect();
        st.job = Some(fake_job(Phase::Receiving, steady.clone()));
        let (t, _) = draw(&mut st, false, "Recevoir : réception, temps restant");
        assert!(t.contains("50%"), "{t}");
        assert!(t.contains("Environ 40 s restantes"), "{t}");
        let mut lost = steady.clone();
        for i in 11..=14u32 {
            lost.push(at(f64::from(i), 4_100, 6_200, 100, 90));
        }
        st.job = Some(fake_job(Phase::Receiving, lost));
        let (t, _) = draw(&mut st, false, "Recevoir : signal perdu");
        assert!(t.contains(plain::SIGNAL_LOST) && t.contains("50%"), "{t}");
        let far: Vec<_> = (0..=10u32)
            .map(|i| {
                let i = u64::from(i);
                at(i as f64, 3_100 + 100 * i, 5_000 + 120 * i, 30 * i, 10 * i)
            })
            .collect();
        st.job = Some(fake_job(Phase::Receiving, far));
        let (t, _) = draw(&mut st, false, "Recevoir : trop loin");
        assert!(t.contains(plain::MOVE_CLOSER), "{t}");
        st.job = Some(fake_job(Phase::Stopping, vec![sample(true)]));
        let (t, _) = draw(&mut st, false, "Recevoir : arrêt");
        assert!(t.contains(plain::STOPPING), "{t}");
        // Consentement : la question, puis le refus (retour à la recherche, plus de question),
        // puis l'accord (transmis à la session), puis un accord refusé par la session.
        st.job = Some(fake_job(
            Phase::Receiving,
            vec![pending("photo-vacances.jpg")],
        ));
        let (t, _) = draw(&mut st, false, "Recevoir : fichier annoncé");
        for w in [
            plain::AIM,
            plain::ACCEPT_QUESTION,
            plain::RECEIVE,
            plain::REFUSE,
            plain::PREVIEW_PRIVATE,
        ] {
            assert!(t.contains(w), "{w} absent : {t}");
        }
        assert!(t.contains("photo-vacances.jpg (1,9 Mo)"), "{t}");
        assert!(!t.contains(plain::SEARCHING), "{t}");
        let job = st.job.as_ref().unwrap();
        job.answer(&"ab".repeat(32), false);
        assert!(job.question().is_none());
        assert_eq!(lock(&job.live).consent.request, None, "rien transmis");
        let (t, _) = draw(&mut st, false, "Recevoir : fichier refusé");
        assert!(
            t.contains(plain::SEARCHING) && t.contains(plain::REFUSED_WAITING),
            "{t}"
        );
        assert!(!t.contains(plain::ACCEPT_QUESTION), "{t}");
        st.job = Some(fake_job(
            Phase::Receiving,
            vec![pending("photo-vacances.jpg")],
        ));
        let job = st.job.as_ref().unwrap();
        job.answer(&"ab".repeat(32), true);
        job.answer(&"ab".repeat(32), false);
        let c = lock(&job.live).consent.clone();
        assert_eq!(c.request, Some("ab".repeat(32)), "accord transmis une fois");
        assert!(c.refused.is_empty(), "réponse unique");
        let (t, _) = draw(&mut st, false, "Recevoir : fichier accepté, en attente");
        assert!(
            t.contains(plain::SEARCHING) && !t.contains(plain::ACCEPT_QUESTION),
            "{t}"
        );
        let report = ScreenReport {
            live: st.job.as_ref().unwrap().live.clone(),
            preview: st.job.as_ref().unwrap().preview.clone(),
            wake: wake(),
        };
        assert_eq!(report.take_confirm(), Some("ab".repeat(32)));
        assert_eq!(report.take_confirm(), None);
        report.confirmed(&"ab".repeat(32), Err("fichier trop gros".into()));
        let (t, _) = draw(&mut st, false, "Recevoir : accord refusé par la session");
        assert!(t.contains(plain::ACCEPT_FAILED), "{t}");
        assert!(
            !t.contains("trop gros"),
            "message brut dans « Détails » : {t}"
        );
        // Aperçu : une image déposée par la dérivation est affichée ; image trop sombre puis
        // trop claire (messages d'exposition), cadre selon la trame vue.
        let unseen = ProgressSample {
            locked_last_s: 0,
            banner_last_s: 0,
            ..sample(false)
        };
        st.job = Some(fake_job(Phase::Receiving, vec![unseen]));
        let dark = vec![8u8; 1280 * 720];
        for i in 0..aim::HOLD_FRAMES {
            let job = st.job.as_ref().unwrap();
            assert!(job.preview.offer(&dark, 1280, 720));
            let (t, _) = draw(&mut st, false, "Recevoir : aperçu sombre");
            if i + 1 < aim::HOLD_FRAMES {
                assert!(!t.contains(plain::TOO_DARK), "{t}");
            }
            std::thread::sleep(Duration::from_millis(85));
        }
        let (t, _) = draw(&mut st, false, "Recevoir : image trop sombre");
        assert!(st.preview_shown >= 1, "aperçu affiché");
        assert_eq!(st.preview_size, Some([427, 240]));
        assert!(t.contains(plain::TOO_DARK), "{t}");
        let bright = vec![255u8; 1280 * 720];
        for _ in 0..=aim::HOLD_FRAMES {
            st.job.as_ref().unwrap().preview.offer(&bright, 1280, 720);
            draw(&mut st, false, "Recevoir : aperçu clair");
            std::thread::sleep(Duration::from_millis(85));
        }
        let (t, _) = draw(&mut st, false, "Recevoir : image trop claire");
        assert!(t.contains(plain::TOO_BRIGHT), "{t}");
        st.job = None;
        st.drop_preview();
        st.job = None;
        st.last = Some(Ok(outcome_with(Some((true, "Recus")), None)));
        let (t, _) = draw(&mut st, false, "Recevoir : fichier reçu");
        for w in [
            plain::RECEIVED,
            plain::OPEN_FOLDER,
            plain::FINISH,
            plain::SAVED_IN,
        ] {
            assert!(t.contains(w), "{w} absent : {t}");
        }
        assert!(t.contains("photo-vacances.jpg (1,9 Mo)"), "{t}");
        st.last = Some(Ok(outcome_with(Some((false, "Recus")), None)));
        let (t, _) = draw(&mut st, false, "Recevoir : fichier non conforme");
        assert!(
            t.contains(plain::BAD_FILE) && t.contains(plain::RETRY),
            "{t}"
        );
        assert!(!t.contains(plain::RECEIVED), "{t}");
        st.last = Some(Ok(outcome_with(None, None)));
        let (t, _) = draw(&mut st, false, "Recevoir : réception arrêtée");
        assert!(
            t.contains(plain::RECEIVE_STOPPED) && t.contains(plain::RETRY),
            "{t}"
        );
        st.last = Some(Ok(outcome_with(
            None,
            Some("MF_E_HW_MFT_FAILED_START_STREAMING"),
        )));
        let (t, _) = draw(&mut st, false, "Recevoir : caméra perdue");
        assert!(t.contains(plain::CAMERA_LOST), "{t}");
        st.last = Some(Err("caméra 0 : accès refusé (0x80070005)".into()));
        let (t, _) = draw(&mut st, false, "Recevoir : caméra indisponible");
        assert!(
            t.contains(plain::CAMERA_FAILED) && t.contains(plain::FINISH),
            "{t}"
        );
        assert!(!t.contains("0x8007"), "{t}");
        st.last = None;
        st.message = Some("dossier de sortie absent".into());
        let (t, _) = draw(&mut st, false, "Recevoir : démarrage impossible");
        assert!(t.contains(plain::CAMERA_FAILED), "{t}");
        assert!(st.job.is_none(), "aucune réception réelle démarrée");
    }

    /// Répertoire de travail sous le répertoire cible (jamais dans le dépôt), supprimé à la fin.
    struct Work(PathBuf);

    impl Drop for Work {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn work(name: &str) -> Work {
        let exe = std::env::current_exe().unwrap();
        let d = exe
            .parent()
            .unwrap()
            .join(format!("vq-winapp-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        Work(d)
    }

    fn sha256_hex(data: &[u8]) -> String {
        use sha2::{Digest, Sha256};
        Sha256::digest(data)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect()
    }

    /// Bout en bout par le MÊME chemin que l'écran Recevoir (réglages de l'écran, bouton
    /// « Démarrer la réception », fil de réception, bibliothèque vq-webcam-rx, session rapide de
    /// la façade vorqalux-rx) sur un jeu de la caméra SYNTHÉTIQUE (`fast-synth`, SIMULATION :
    /// valide la chaîne logicielle, pas le canal optique) : fichier reconstruit dans le dossier
    /// choisi, SHA-256 attendu, pureté effective 0,70, indicateurs en direct alimentés.
    #[test]
    fn receive_screen_reconstructs_a_synthetic_capture() {
        let w = work("recv");
        let (capture, sha) = synth_capture(&w, None);
        let mut st = RecvState::new(wake());
        st.form.out_dir = w.0.join("recus");
        st.form.data_dir = w.0.join("donnees");
        st.form.source = SourceChoice::Replay(capture);
        st.form.replay_speed = Some(1.0);
        st.form.expect_sha256 = sha.clone();
        st.start(true);
        assert!(st.running());
        let t0 = Instant::now();
        let mut saw_progress = false;
        while st.running() {
            assert!(
                t0.elapsed() < Duration::from_secs(300),
                "réception trop longue"
            );
            if let Some(j) = &st.job {
                saw_progress |= lock(&j.live).sample.is_some();
                assert!(j.question().is_none(), "outils experts : aucune question");
            }
            std::thread::sleep(Duration::from_millis(50));
            st.poll();
        }
        let o = st.last.clone().unwrap().unwrap();
        assert_eq!(o.code, rx::exit::OK, "{}", o.verdict);
        assert_eq!(o.status, "PASS");
        let f = o.file.unwrap();
        assert!(f.manifest_ok);
        assert_eq!(f.expected_ok, Some(true));
        assert_eq!(f.sha256, sha);
        assert!(f.path.starts_with(w.0.join("recus")));
        assert_eq!(sha256_hex(&std::fs::read(&f.path).unwrap()), sha);
        assert!((o.ruler_purity - 0.70).abs() < 1e-6, "{}", o.ruler_purity);
        assert!(o.bilan.is_file());
        assert!(saw_progress || o.images > 0);
        println!(
            "écran Recevoir (SIMULATION) : {} images, fichier en {:?} s, SHA-256 {}",
            o.images, o.time_to_file_s, f.sha256
        );
    }

    /// Jeu de la caméra SYNTHÉTIQUE (`fast-synth`, SIMULATION : valide la chaîne logicielle, pas
    /// le canal optique) d'un fichier pseudo-aléatoire de 48 Kio `source.bin`, filmé `seconds`
    /// secondes (sinon la durée par défaut de `fast-synth`) : (jeu, SHA-256).
    fn synth_capture(w: &Work, seconds: Option<f64>) -> (PathBuf, String) {
        let mut x = 0x2545_F491_4F6C_DD1Du64;
        let data: Vec<u8> = (0..48 * 1024)
            .map(|_| {
                x ^= x << 13;
                x ^= x >> 7;
                x ^= x << 17;
                (x >> 24) as u8
            })
            .collect();
        synth_capture_of(w, "source.bin", &data, seconds)
    }

    /// Jeu de la caméra SYNTHÉTIQUE (SIMULATION) du fichier `name` de contenu `data`.
    fn synth_capture_of(
        w: &Work,
        name: &str,
        data: &[u8],
        seconds: Option<f64>,
    ) -> (PathBuf, String) {
        use vorqalux_cli::fastsynth::{self, FastSynthOptions};
        use vq_fast::ff1::Ff1Format;

        let src = w.0.join("source").join(name);
        std::fs::create_dir_all(src.parent().unwrap()).unwrap();
        std::fs::write(&src, data).unwrap();
        let sha = sha256_hex(data);
        let capture = w.0.join(format!("jeu-{name}"));
        let mut o = FastSynthOptions::new(capture.clone());
        o.file = Some(src.clone());
        o.format = Ff1Format {
            width: 1280,
            height: 800,
            module: 8,
            cell_px: 2,
            code: 3,
        };
        o.sensor = Some((1408, 880));
        o.seconds = seconds;
        fastsynth::run(&o, &mut std::io::sink()).unwrap();
        (capture, sha)
    }

    /// Ce qu'une réception du parcours simple a montré (rejeu dessiné hors écran image par
    /// image, comme l'application).
    struct SimpleRun {
        outcome: RunOutcome,
        asked: bool,
        preview_shown: u64,
        preview: vq_webcam_rx::preview::PreviewStats,
    }

    /// Réception du parcours simple (réglages `RecvForm::args(false)`, donc accord demandé) sur
    /// la source simulée `capture`, par le même fil, la même bibliothèque et le même écran ;
    /// `answer` : réponse donnée à la question (aucune si `None`).
    fn simple_run(
        st: &mut RecvState,
        capture: &Path,
        speed: Option<f64>,
        answer: Option<bool>,
        expected: (&str, u64),
    ) -> SimpleRun {
        let ctx = egui::Context::default();
        let mut a = st.form.args(false).unwrap();
        a.sim = Some(capture.to_path_buf());
        a.sim_speed = speed;
        st.job = Some(RecvJob::spawn(a, wake()));
        let (mut asked, mut answered, mut shown) = (false, false, 0);
        let mut preview = Default::default();
        let t0 = Instant::now();
        loop {
            assert!(
                t0.elapsed() < Duration::from_secs(300),
                "réception trop longue"
            );
            // Question lue AVANT le dessin : le fil de réception peut l'annoncer entre le dessin
            // et la lecture (course vue sur un fichier de 34 octets, annoncé très tôt).
            let question = st.job.as_ref().and_then(RecvJob::question);
            let out = ctx.run_ui(egui::RawInput::default(), |ui| {
                st.ui_simple(ui, false);
            });
            let texts = plain::shapes_text(&out);
            out.drop_without_applying_deltas();
            plain::assert_plain(&texts, "Recevoir (rejeu)");
            shown = shown.max(st.preview_shown);
            let Some(job) = &st.job else {
                break;
            };
            preview = job.preview.stats();
            if let Some(q) = question {
                assert!(
                    texts.iter().any(|t| t.contains(plain::ACCEPT_QUESTION)),
                    "{texts:?}"
                );
                assert_eq!((q.name.as_str(), q.size), expected);
                assert!(!answered, "un fichier refusé n'est pas redemandé");
                // Avant la réponse, aucune réception n'est créée.
                let l = lock(&job.live);
                assert!(l.sample.as_ref().is_some_and(|s| s.file_size.is_none()));
                drop(l);
                asked = true;
                if let Some(a) = answer {
                    job.answer(&q.manifest_id, a);
                    answered = true;
                }
            }
            std::thread::sleep(Duration::from_millis(40));
        }
        SimpleRun {
            outcome: st.last.take().unwrap().unwrap(),
            asked,
            preview_shown: shown,
            preview,
        }
    }

    /// Fin de l'application pendant une réception (fenêtre fermée, ou demande du système sous Linux) :
    /// [`RecvState::shutdown`], appelée par `app::App::exiting`, arrête le fil avant son délai. La source
    /// est alors détruite, ce qui remet la webcam en état (`vq-webcam-rx`), et le bilan est écrit.
    #[test]
    fn closing_the_application_ends_a_reception_and_writes_its_report() {
        let w = work("fin");
        let (capture, _) = synth_capture(&w, Some(8.0));
        let mut st = RecvState::new(wake());
        st.form.out_dir = w.0.join("recus");
        st.form.data_dir = w.0.join("donnees");
        let mut a = st.form.args(false).unwrap();
        a.sim = Some(capture);
        a.sim_speed = Some(1.0);
        let job = RecvJob::spawn(a, wake());
        let live = job.live.clone();
        st.job = Some(job);
        let start = Instant::now();
        while lock(&live).phase != Phase::Receiving {
            assert!(
                start.elapsed() < Duration::from_secs(60),
                "jamais commencée"
            );
            std::thread::sleep(Duration::from_millis(5));
        }
        let start = Instant::now();
        st.shutdown(Duration::from_secs(5));
        assert!(start.elapsed() < Duration::from_secs(5), "délai épuisé");
        assert!(st.job.is_none());
        let l = lock(&live);
        assert_eq!(l.phase, Phase::Ended);
        assert!(matches!(&l.outcome, Some(Ok(o)) if o.file.is_none()));
        assert!(w.0.join("donnees").join(BILAN_NAME).is_file());
    }

    /// Parcours simple, de bout en bout par le chemin de l'écran sur un jeu SYNTHÉTIQUE
    /// (SIMULATION) : (1) refus : la question n'est plus posée, aucune session n'est créée dans
    /// le magasin, aucun fichier ; (2) accord : fichier reconstruit et conforme, et l'aperçu a
    /// reçu et affiché des images pendant le rejeu (coût mesuré) ; (3) même fichier de nouveau
    /// sur le même magasin : reprise sans question (accord déjà donné pour ce manifeste).
    #[test]
    fn simple_path_asks_before_receiving_and_previews_the_camera() {
        let w = work("accord");
        // 8 s filmées : le temps de voir la question au rythme de la prise (×1).
        let (capture, sha) = synth_capture(&w, Some(8.0));
        let mut st = RecvState::new(wake());
        st.cameras = Some(Ok(vec!["Caméra de test".into()]));
        st.form.out_dir = w.0.join("recus");
        st.form.data_dir = w.0.join("donnees");

        let source = ("source.bin", 48 * 1024);
        let r = simple_run(&mut st, &capture, Some(1.0), Some(false), source);
        assert!(r.asked, "question posée");
        assert!(r.outcome.file.is_none(), "{}", r.outcome.verdict);
        assert_eq!(
            r.outcome.code,
            rx::exit::INCOMPLETE,
            "{}",
            r.outcome.verdict
        );
        let sessions = vorqalux_rx::runtime::list_sessions(&st.form.store_dir()).unwrap();
        assert!(sessions.is_empty(), "aucune réception créée : {sessions:?}");
        assert!(!w.0.join("recus").join("source.bin").exists());
        println!(
            "refus : {} ; {} images",
            r.outcome.verdict, r.outcome.images
        );

        let r = simple_run(&mut st, &capture, Some(1.0), Some(true), source);
        assert!(r.asked);
        assert_eq!(r.outcome.code, rx::exit::OK, "{}", r.outcome.verdict);
        // Fichier ordinaire : écran de fin habituel (ADR 0019 : rien ne change pour lui).
        assert!(st.content.is_file(), "{:?}", st.content);
        let f = r.outcome.file.clone().unwrap();
        assert!(f.manifest_ok);
        assert_eq!(f.sha256, sha);
        assert_eq!(sha256_hex(&std::fs::read(&f.path).unwrap()), sha);
        assert!(
            r.preview.delivered > 0 && r.preview.taken > 0,
            "{:?}",
            r.preview
        );
        assert!(r.preview_shown > 0, "aperçu affiché pendant le rejeu");
        assert!(r.preview.delivered <= r.preview.offered);
        println!(
            "accord : {} images, fichier en {:?} s ; aperçu {:?}, coût moyen {:?} ns",
            r.outcome.images,
            r.outcome.time_to_file_s,
            r.preview,
            r.preview.cost_ns_mean()
        );
        assert!(st.preview_tex.is_none(), "aperçu libéré à la fin");

        let r = simple_run(&mut st, &capture, None, None, source);
        assert!(!r.asked, "reprise sans question");
        assert_eq!(r.outcome.code, rx::exit::OK, "{}", r.outcome.verdict);
        assert_eq!(r.outcome.file.unwrap().sha256, sha);
        println!("reprise : {}", r.outcome.verdict);
    }

    /// Rejeu d'une prise RÉELLE enregistrée (jeu `vqlab-capture-1`, lecture seule) par le même
    /// chemin que l'écran Recevoir, à la cadence de la prise, en `--release` comme l'application
    /// (en profil de développement, opt-level 1, la prise GC-E5p n'a pas donné de fichier en
    /// 61 s ; cause non instruite). Ignoré par défaut (jeu hors dépôt) :
    /// `VQ_WINAPP_JEU=<dossier du jeu> VQ_WINAPP_SHA=<SHA-256 attendu> cargo test --release …
    /// recv::tests::receive_screen_replays_a_recorded_set -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn receive_screen_replays_a_recorded_set() {
        let jeu = PathBuf::from(std::env::var("VQ_WINAPP_JEU").expect("VQ_WINAPP_JEU"));
        let sha = std::env::var("VQ_WINAPP_SHA").expect("VQ_WINAPP_SHA");
        let w = work("rejeu");
        let mut st = RecvState::new(wake());
        st.form.out_dir = w.0.join("recus");
        st.form.data_dir = w.0.join("donnees");
        st.form.source = SourceChoice::Replay(jeu);
        st.form.replay_speed = Some(1.0);
        st.start(true);
        let t0 = Instant::now();
        while st.running() {
            assert!(
                t0.elapsed() < Duration::from_secs(900),
                "réception trop longue"
            );
            std::thread::sleep(Duration::from_millis(100));
            st.poll();
        }
        let o = st.last.clone().unwrap().unwrap();
        for n in &st.last_notes {
            println!("  {n}");
        }
        let f = o.file.clone().expect("fichier reconstruit");
        println!(
            "rejeu d'une prise réelle : {} ; {} images ; fichier en {:?} s ; pureté {}",
            o.verdict, o.images, o.time_to_file_s, o.ruler_purity
        );
        assert_eq!(o.code, rx::exit::OK);
        assert!(f.manifest_ok);
        assert_eq!(f.sha256, sha.to_ascii_lowercase());
    }

    /// Issue d'une réception du fichier `name` dans `Recus` (conforme si `ok`).
    fn outcome_named(name: &str, ok: bool) -> RunOutcome {
        let mut o = outcome_with(Some((ok, "Recus")), None);
        let f = o.file.as_mut().unwrap();
        f.path = PathBuf::from("Recus").join(name);
        f.safe_name = name.into();
        f.size = 34;
        o
    }

    /// Clic simulé sur le texte `label` (pointeur, appui, relâchement), image par image, à
    /// l'horloge d'egui (aucune attente) : l'écran est montré depuis plus d'une seconde (boutons
    /// actifs, geste précédent assez loin).
    fn click(ctx: &egui::Context, st: &mut RecvState, label: &str) -> bool {
        let mut finish = false;
        let mut frame = |st: &mut RecvState, dt: f64, events: Vec<egui::Event>| {
            let input = egui::RawInput {
                time: Some(ctx.input(|i| i.time) + dt),
                events,
                ..Default::default()
            };
            let out = ctx.run_ui(input, |ui| finish |= st.ui_simple(ui, false));
            let at = text_center(&out, label);
            out.drop_without_applying_deltas();
            at
        };
        frame(st, 0.1, Vec::new());
        let at = frame(st, 1.1, Vec::new()).unwrap_or_else(|| panic!("« {label} » absent"));
        frame(st, 0.1, vec![egui::Event::PointerMoved(at)]);
        let press = |pressed| egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        frame(st, 0.1, vec![press(true)]);
        frame(st, 0.1, vec![press(false)]);
        frame(st, 0.1, Vec::new());
        finish
    }

    /// Parcours simple, fin de réception : écran « Texte reçu » et « Lien reçu » pour un
    /// fichier conforme, jamais pour un fichier non conforme ; écran d'un fichier ordinaire
    /// inchangé, texte pour texte ; rien n'est copié ni ouvert sans clic ; « Terminer » efface
    /// le contenu reçu.
    #[test]
    fn simple_result_shows_text_and_link_and_keeps_the_file_screen() {
        let mut st = RecvState::new(wake());
        // Caméra fictive : aucune énumération des caméras du poste.
        st.cameras = Some(Ok(vec!["Caméra de test".into()]));
        let spy = received::Spy::new(true);
        st.gestures = Box::new(spy.clone());
        let ctx = egui::Context::default();
        ctx.set_visuals(crate::brand::visuals());
        let draw = |st: &mut RecvState, name: &str| -> Vec<String> {
            let out = ctx.run_ui(egui::RawInput::default(), |ui| {
                st.ui_simple(ui, false);
            });
            let texts = plain::shapes_text(&out);
            out.drop_without_applying_deltas();
            println!("== {name}");
            for t in &texts {
                println!("   {t}");
            }
            plain::assert_plain(&texts, name);
            texts
        };
        // Fichier ordinaire : exactement l'écran d'avant (textes dessinés, dans l'ordre).
        st.last = Some(Ok(outcome_with(Some((true, "Recus")), None)));
        st.content = Content::File;
        let file_screen = draw(&mut st, "Recevoir : fichier reçu");
        let expected: Vec<String> = [
            plain::RECEIVED,
            "photo-vacances.jpg (1,9 Mo)",
            "Enregistré dans : Recus",
            plain::OPEN_FOLDER,
            plain::FINISH,
            plain::DETAILS,
        ]
        .map(String::from)
        .into();
        assert_eq!(file_screen, expected);
        // Texte vide classé texte par le cœur : montré comme un fichier.
        st.content = Content::from_core(vorqalux_rx::delivered::classify_delivered(
            "partage.txt",
            b" \n",
        ));
        assert_eq!(draw(&mut st, "Recevoir : texte blanc"), expected);

        // Texte.
        st.last = Some(Ok(outcome_named("partage.txt", true)));
        st.content = Content::from_core(vorqalux_rx::delivered::classify_delivered(
            "partage.txt",
            "Rendez-vous à 18 h\u{202E}fdp.exe".as_bytes(),
        ));
        let t = draw(&mut st, "Recevoir : texte reçu").join("\n");
        for w in [
            plain::TEXT_RECEIVED,
            plain::COPY,
            &plain::also_saved("partage.txt"),
            "Enregistré dans : Recus",
            plain::OPEN_FOLDER,
            plain::FINISH,
            "Rendez-vous à 18 h\u{FFFD}fdp.exe",
        ] {
            assert!(t.contains(w), "{w} absent : {t}");
        }
        assert!(
            !t.contains('\u{202E}') && !t.contains(plain::RECEIVED),
            "{t}"
        );
        // Lien.
        st.last = Some(Ok(outcome_named("lien.txt", true)));
        st.content = Content::from_core(vorqalux_rx::delivered::classify_delivered(
            "lien.txt",
            b"https://example.com/page?q=1#haut\n",
        ));
        let t = draw(&mut st, "Recevoir : lien reçu").join("\n");
        for w in [
            plain::LINK_RECEIVED,
            plain::LINK_SITE,
            "example.com",
            plain::LINK_ADDRESS,
            "https://example.com/page?q=1#haut",
            plain::LINK_CHECK,
            plain::OPEN_LINK,
            plain::COPY_ADDRESS,
            &plain::also_saved("lien.txt"),
            plain::OPEN_FOLDER,
            plain::FINISH,
        ] {
            assert!(t.contains(w), "{w} absent : {t}");
        }
        for _ in 0..5 {
            draw(&mut st, "Recevoir : lien reçu (images suivantes)");
        }
        assert!(spy.calls().is_empty(), "rien sans clic : {:?}", spy.calls());
        // Fichier NON conforme, même avec un lien posé : écran d'erreur, ni lien ni bouton.
        st.last = Some(Ok(outcome_named("lien.txt", false)));
        let t = draw(&mut st, "Recevoir : lien non conforme").join("\n");
        assert!(t.contains(plain::BAD_FILE), "{t}");
        for w in [plain::LINK_RECEIVED, plain::OPEN_LINK, "example.com"] {
            assert!(!t.contains(w), "{w} : {t}");
        }
        // Clic : un seul lancement, l'adresse du cœur ; puis « Terminer » efface le contenu.
        st.last = Some(Ok(outcome_named("lien.txt", true)));
        assert!(!click(&ctx, &mut st, plain::OPEN_LINK));
        assert_eq!(
            spy.calls(),
            vec![("open", "https://example.com/page?q=1#haut".to_string())]
        );
        assert!(click(&ctx, &mut st, plain::FINISH));
        assert!(st.content.is_file() && st.last.is_none());
        assert_eq!(spy.calls().len(), 1);
    }

    /// Aucun dossier personnel connu : l'écran le dit et rien ne commence, même armé ; ni caméra cherchée
    /// ni dossier relatif au dossier courant. Les outils experts disent quel dossier choisir.
    #[test]
    fn without_a_home_folder_nothing_is_received_and_the_reason_is_said() {
        for (out, data) in [("", ""), ("", "donnees"), ("recus", "")] {
            let mut st = RecvState::new(wake());
            st.form.out_dir = PathBuf::from(out);
            st.form.data_dir = PathBuf::from(data);
            st.cameras = Some(Ok(vec!["Caméra de test".into()]));
            st.auto_start = true;
            let ctx = egui::Context::default();
            let shown = ctx.run_ui(egui::RawInput::default(), |ui| {
                st.ui_simple(ui, false);
            });
            let texts = plain::shapes_text(&shown);
            shown.drop_without_applying_deltas();
            assert_eq!(texts, [plain::NO_FOLDER], "{out:?} {data:?}");
            assert!(st.job.is_none() && !st.auto_start && !st.listing);
            for advanced in [false, true] {
                st.start(advanced);
                assert!(st.job.is_none());
                assert!(st
                    .message
                    .take()
                    .unwrap()
                    .starts_with("choisissez le dossier"));
            }
        }
    }

    /// « Ouvrir le dossier » qui échoue le dit à l'écran, pour un fichier comme pour un texte, la
    /// cause sous « Détails », et sous Linux à l'écran aussi ; un essai suivant réussi efface le message.
    /// Rien n'est ouvert ici.
    #[test]
    fn a_folder_that_does_not_open_is_said_on_screen() {
        for (name, content) in [
            ("photo.jpg", Content::File),
            (
                "partage.txt",
                Content::from_core(vorqalux_rx::delivered::classify_delivered(
                    "partage.txt",
                    b"Bonjour",
                )),
            ),
        ] {
            let mut st = RecvState::new(wake());
            st.cameras = Some(Ok(vec!["Caméra de test".into()]));
            st.gestures = Box::new(received::Spy::new(true));
            st.open_folder = |dir| {
                assert_eq!(dir, Path::new("Recus"));
                Err("cause technique".into())
            };
            st.last = Some(Ok(outcome_named(name, true)));
            st.content = content;
            let ctx = egui::Context::default();
            let draw = |st: &mut RecvState| {
                let out = ctx.run_ui(egui::RawInput::default(), |ui| {
                    st.ui_simple(ui, false);
                });
                let texts = plain::shapes_text(&out).join("\n");
                out.drop_without_applying_deltas();
                texts
            };
            assert!(!draw(&mut st).contains(plain::FOLDER_NOT_OPENED));
            click(&ctx, &mut st, plain::OPEN_FOLDER);
            assert_eq!(st.folder_error.as_deref(), Some("cause technique"));
            let t = draw(&mut st);
            assert!(t.contains(plain::FOLDER_NOT_OPENED), "{name} : {t}");
            let caused = cfg!(target_os = "linux");
            assert_eq!(t.contains("cause technique"), caused, "{name} : {t}");
            st.open_folder = |_| Ok(());
            click(&ctx, &mut st, plain::OPEN_FOLDER);
            let t = draw(&mut st);
            assert!(!t.contains(plain::FOLDER_NOT_OPENED) && !t.contains("cause technique"));
        }
    }

    /// Deux réceptions de suite sans « Terminer » : le « Copié » du premier texte ne s'affiche
    /// pas sur le second, dont les boutons attendent de nouveau.
    #[test]
    fn a_new_reception_forgets_the_previous_gesture() {
        let mut st = RecvState::new(wake());
        st.cameras = Some(Ok(vec!["Caméra de test".into()]));
        let spy = received::Spy::new(true);
        st.gestures = Box::new(spy.clone());
        let ctx = egui::Context::default();
        let draw = |st: &mut RecvState| {
            let out = ctx.run_ui(egui::RawInput::default(), |ui| {
                st.ui_simple(ui, false);
            });
            let texts = plain::shapes_text(&out).join("\n");
            out.drop_without_applying_deltas();
            texts
        };
        // Fin d'une réception du texte `body`, reprise par l'écran comme dans l'application.
        let receive = |st: &mut RecvState, body: &str| {
            st.last = None;
            st.job = Some(fake_job(Phase::Receiving, Vec::new()));
            draw(st);
            {
                let mut l = lock(&st.job.as_ref().unwrap().live);
                l.outcome = Some(Ok(outcome_named("partage.txt", true)));
                l.content = Content::from_core(vorqalux_rx::delivered::classify_delivered(
                    "partage.txt",
                    body.as_bytes(),
                ));
                l.phase = Phase::Ended;
            }
            st.poll();
            draw(st)
        };
        let t = receive(&mut st, "Premier");
        assert!(t.contains("Premier") && !t.contains(plain::COPIED), "{t}");
        assert!(st.shows_content());
        click(&ctx, &mut st, plain::COPY);
        assert_eq!(spy.calls(), vec![("copy", "Premier".to_string())]);
        assert!(draw(&mut st).contains(plain::COPIED));
        let t = receive(&mut st, "Second");
        assert!(t.contains("Second") && !t.contains(plain::COPIED), "{t}");
        click(&ctx, &mut st, plain::COPY);
        assert_eq!(spy.calls().last(), Some(&("copy", "Second".to_string())));
        // De même pour l'échec d'une copie refusée.
        st.gestures = Box::new(received::Spy::new(false));
        receive(&mut st, "Troisième");
        click(&ctx, &mut st, plain::COPY);
        assert!(draw(&mut st).contains(plain::COPY_FAILED));
        let t = receive(&mut st, "Quatrième");
        assert!(
            t.contains("Quatrième") && !t.contains(plain::COPY_FAILED),
            "{t}"
        );
        // Fichier ordinaire, ou réception en cours : ni texte ni lien montré.
        st.job = Some(fake_job(Phase::Receiving, Vec::new()));
        assert!(!st.shows_content());
        st.job = None;
        st.content = Content::File;
        assert!(!st.shows_content());
    }

    /// Bout en bout par le chemin de l'écran sur un jeu SYNTHÉTIQUE (SIMULATION) d'un fichier
    /// `lien.txt` qui contient une adresse : la réception reconnaît le lien sur le fichier livré,
    /// identique octet pour octet à l'original, n'ouvre rien d'elle-même, et ouvre l'adresse
    /// une fois au clic ; la même adresse reçue une seconde fois (copie `lien (1).txt`)
    /// est encore un lien, et une troisième (`lien (2).txt`) aussi.
    #[test]
    fn simple_path_recognises_a_received_link_and_opens_it_only_on_click() {
        let w = work("lien");
        let data = b"https://example.com/page?q=1#haut\n";
        let (capture, sha) = synth_capture_of(&w, "lien.txt", data, Some(8.0));
        let mut st = RecvState::new(wake());
        let spy = received::Spy::new(true);
        st.gestures = Box::new(spy.clone());
        st.cameras = Some(Ok(vec!["Caméra de test".into()]));
        st.form.out_dir = w.0.join("recus");
        st.form.data_dir = w.0.join("donnees");
        let expect = Content::Link {
            url: "https://example.com/page?q=1#haut".into(),
            host: "example.com".into(),
        };
        let r = simple_run(
            &mut st,
            &capture,
            Some(1.0),
            Some(true),
            ("lien.txt", data.len() as u64),
        );
        assert_eq!(r.outcome.code, rx::exit::OK, "{}", r.outcome.verdict);
        let f = r.outcome.file.clone().unwrap();
        assert_eq!((f.sha256.as_str(), f.manifest_ok), (sha.as_str(), true));
        assert_eq!(
            std::fs::read(&f.path).unwrap(),
            data,
            "fichier .txt inchangé"
        );
        assert_eq!(f.path.file_name().unwrap(), "lien.txt");
        assert_eq!(st.content, expect);
        assert!(
            spy.calls().is_empty(),
            "rien ouvert à la fin : {:?}",
            spy.calls()
        );
        let ctx = egui::Context::default();
        st.last = Some(Ok(r.outcome));
        for _ in 0..5 {
            let out = ctx.run_ui(egui::RawInput::default(), |ui| {
                st.ui_simple(ui, false);
            });
            let texts = plain::shapes_text(&out).join("\n");
            out.drop_without_applying_deltas();
            assert!(texts.contains(plain::LINK_RECEIVED), "{texts}");
        }
        assert!(spy.calls().is_empty(), "{:?}", spy.calls());
        click(&ctx, &mut st, plain::OPEN_LINK);
        assert_eq!(
            spy.calls(),
            vec![("open", "https://example.com/page?q=1#haut".to_string())]
        );

        // Même fichier de nouveau : la copie est numérotée avant l'extension, le nom du manifeste
        // reste `lien.txt`, la première copie n'est pas touchée.
        for copy in ["lien (1).txt", "lien (2).txt"] {
            let r = simple_run(
                &mut st,
                &capture,
                None,
                None,
                ("lien.txt", data.len() as u64),
            );
            assert_eq!(r.outcome.code, rx::exit::OK, "{}", r.outcome.verdict);
            assert!(r.outcome.verdict.contains(copy), "{}", r.outcome.verdict);
            let f = r.outcome.file.unwrap();
            assert_eq!(f.path, w.0.join("recus").join(copy));
            assert_eq!(f.safe_name, "lien.txt");
            assert_eq!(std::fs::read(&f.path).unwrap(), data);
            assert_eq!(st.content, expect);
        }
        assert_eq!(spy.calls().len(), 1, "aucun lancement de plus");
    }
}
