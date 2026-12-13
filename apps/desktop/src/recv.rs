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
//!   rejeu est un choix du mode avancé) ; aucun aperçu vidéo. Le magasin de la session (chunks
//!   vérifiés, pour la reprise) et le bilan JSON sont dans un dossier de données local.
//! * Aucun réseau. La réception n'influence jamais une émission : l'application n'en lance
//!   aucune pendant une réception, et l'écran Envoyer n'affiche rien de la réception.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use egui::RichText;
use vq_webcam_rx::args::{Args, CameraSel, Ctl};
use vq_webcam_rx::mode::{ModeRequest, NativeMode};
use vq_webcam_rx::rx::{self, ProgressSample, Report, RunOutcome};
use vq_webcam_rx::source::SourceDesc;

use crate::brand;
use crate::cadence::{fr, human_duration, human_size};

/// Réveil de la boucle d'événements (nouvelle image de l'interface).
pub type Wake = Arc<dyn Fn() + Send + Sync>;

/// Nom du bilan JSON de la dernière réception, dans le dossier de données.
pub const BILAN_NAME: &str = "bilan-derniere-reception.json";

/// Format de capture demandé.
#[derive(Debug, Clone, PartialEq)]
pub enum FormatChoice {
    /// 1280 × 720 à 30 i/s si la caméra l'annonce, sinon le choix automatique.
    Recommended,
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
            FormatChoice::Recommended => {
                "1280 × 720 à 30 i/s (recommandé ; sinon automatique)".into()
            }
            FormatChoice::Auto => "Automatique (plus grand mode d'au moins 24,5 i/s)".into(),
            FormatChoice::Size { width, height, fps } => {
                format!("{width} × {height} à {} i/s exactement", fr(*fps, 0))
            }
            FormatChoice::Native(m) => format!("{} (type {})", m.label(), m.index),
        }
    }

    /// Demande faite à la capture et repli.
    pub fn request(&self) -> (ModeRequest, Option<ModeRequest>) {
        match self {
            FormatChoice::Recommended => (
                ModeRequest {
                    size: Some((1280, 720)),
                    fps: Some(30.0),
                    format: None,
                },
                Some(ModeRequest::default()),
            ),
            FormatChoice::Auto => (ModeRequest::default(), None),
            FormatChoice::Size { width, height, fps } => (
                ModeRequest {
                    size: Some((*width, *height)),
                    fps: Some(*fps),
                    format: None,
                },
                None,
            ),
            FormatChoice::Native(m) => (
                ModeRequest {
                    size: Some((m.width, m.height)),
                    fps: Some(m.fps()),
                    format: Some(m.subtype.to_ascii_lowercase()),
                },
                None,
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

/// Réglages de l'écran Recevoir.
#[derive(Debug, Clone, PartialEq)]
pub struct RecvForm {
    /// Rang de la caméra dans l'énumération.
    pub camera: usize,
    pub format: FormatChoice,
    /// Dossier où le fichier reconstruit est copié.
    pub out_dir: PathBuf,
    /// Dossier de données : magasin de la session (reprise) et bilan.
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
}

/// Dossier personnel de l'utilisateur, s'il est connu.
fn home_dir() -> Option<PathBuf> {
    std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from)
}

impl RecvForm {
    /// Réglages par défaut : première caméra, format recommandé, fichiers reçus dans
    /// `Téléchargements/VORQALUX`, données dans le dossier local de l'application.
    pub fn new() -> RecvForm {
        let out_dir = home_dir()
            .map(|h| h.join("Downloads").join("VORQALUX"))
            .unwrap_or_else(|| PathBuf::from("VORQALUX-recus"));
        let data_dir = std::env::var_os("LOCALAPPDATA")
            .map(|d| PathBuf::from(d).join("VORQALUX").join("reception"))
            .unwrap_or_else(|| std::env::temp_dir().join("vorqalux-reception"));
        RecvForm {
            camera: 0,
            format: FormatChoice::Recommended,
            out_dir,
            data_dir,
            source: SourceChoice::Camera,
            replay_speed: Some(1.0),
            purity: Purity::Product,
            exposure: Ctl::Unchanged,
            gain: Ctl::Unchanged,
            record: None,
            expect_sha256: String::new(),
            extra_config: String::new(),
        }
    }

    /// Magasin de la session (reprise d'une réception interrompue).
    pub fn store_dir(&self) -> PathBuf {
        self.data_dir.join("magasin")
    }

    /// Arguments de la bibliothèque du récepteur. Hors mode avancé, seuls la caméra, le format
    /// et le dossier de sortie comptent : les réglages avancés gardent leurs défauts.
    pub fn args(&self, advanced: bool) -> Result<Args, String> {
        let mut a = Args::default();
        a.capture.camera = CameraSel::Index(self.camera);
        a.camera_given = true;
        let (mode, fallback) = self.format.request();
        a.capture.mode = mode;
        a.capture.mode_fallback = fallback;
        if self.out_dir.as_os_str().is_empty() {
            return Err("choisissez le dossier où écrire le fichier reçu".into());
        }
        a.out = self.out_dir.clone();
        a.store = self.store_dir();
        a.bilan = Some(self.data_dir.join(BILAN_NAME));
        a.quiet = true;
        if !advanced {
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
    /// Dernières lignes d'information de la réception (au plus 40).
    pub notes: Vec<String>,
    pub outcome: Option<Result<RunOutcome, String>>,
}

impl Live {
    fn new() -> Live {
        Live {
            phase: Phase::Opening,
            desc: None,
            config: String::new(),
            sample: None,
            notes: Vec::new(),
            outcome: None,
        }
    }
}

fn lock(m: &Mutex<Live>) -> std::sync::MutexGuard<'_, Live> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// Messages de la réception vers l'écran.
struct ScreenReport {
    live: Arc<Mutex<Live>>,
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
        lock(&self.live).sample = Some(sample.clone());
        (self.wake)();
    }
}

/// Réception en cours (fil dédié, qui possède la caméra).
pub struct RecvJob {
    stop: Arc<AtomicBool>,
    pub live: Arc<Mutex<Live>>,
    handle: Option<JoinHandle<()>>,
    pub started: Instant,
}

impl RecvJob {
    /// Ouvre la source et reçoit dans un fil dédié : la caméra est ouverte dans ce fil et
    /// fermée à sa fin.
    pub fn spawn(args: Args, wake: Wake) -> RecvJob {
        let stop = Arc::new(AtomicBool::new(false));
        let live = Arc::new(Mutex::new(Live::new()));
        let (stop2, live2) = (stop.clone(), live.clone());
        let handle = std::thread::Builder::new()
            .name("vq-recv".into())
            .spawn(move || {
                let report = ScreenReport {
                    live: live2.clone(),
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
                            vec!["application vorqalux-tx : écran Recevoir".into()],
                        );
                        drop(src); // caméra fermée
                        r
                    }
                };
                let mut l = lock(&live2);
                l.outcome = Some(r);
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
            handle,
            started: Instant::now(),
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
    picked: Slot<(Pick, Option<PathBuf>)>,
    picking: bool,
    pub job: Option<RecvJob>,
    /// Issue de la dernière réception.
    pub last: Option<Result<RunOutcome, String>>,
    /// Dernières lignes de la dernière réception (mode avancé).
    last_notes: Vec<String>,
    pub message: Option<String>,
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
            last_notes: Vec::new(),
            message: None,
            wake,
        }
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
            #[cfg(windows)]
            let r = vq_webcam_rx::mf::camera_names();
            #[cfg(not(windows))]
            let r: Result<Vec<String>, String> = Err(vq_webcam_rx::NO_CAPTURE.into());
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
            #[cfg(windows)]
            let r = vq_webcam_rx::mf::camera_modes(&sel);
            #[cfg(not(windows))]
            let r: Result<Vec<NativeMode>, String> = {
                let _ = sel;
                Err(vq_webcam_rx::NO_CAPTURE.into())
            };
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
            let r = d.pick_folder();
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
            if let Some(p) = r {
                match what {
                    Pick::Out => self.form.out_dir = p,
                    Pick::Data => self.form.data_dir = p,
                    Pick::Replay => self.form.source = SourceChoice::Replay(p),
                    Pick::Record => self.form.record = Some(p),
                }
            }
        }
        if let Some(j) = self.job.as_mut() {
            if let Some(r) = j.take_outcome() {
                self.last_notes = std::mem::take(&mut lock(&j.live).notes);
                self.last = Some(r);
                self.job = None;
            }
        }
    }

    /// Écran Recevoir. `sending` : une émission est en cours (réception refusée).
    pub fn ui(&mut self, ui: &mut egui::Ui, advanced: bool, sending: bool) {
        self.poll();
        if self.cameras.is_none() && !self.listing {
            self.list_cameras();
        }
        let running = self.running();
        ui.label(
            RichText::new(
                "Filmez l'écran émetteur avec une webcam de cet ordinateur : le fichier est \
                 reconstruit et vérifié ici. Rien n'est renvoyé à l'émetteur.",
            )
            .color(brand::MUTED_DARK),
        );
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
                ui.horizontal(|ui| {
                    let stopping = phase == Phase::Stopping;
                    if ui
                        .add_enabled(!stopping, egui::Button::new("Arrêter la réception"))
                        .clicked()
                    {
                        job.request_stop();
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
                Some(Err(e)) => {
                    ui.colored_label(brand::ERROR, e);
                }
                Some(Ok(names)) if names.is_empty() => {
                    ui.colored_label(
                        brand::WARNING,
                        "aucune caméra vue ; accès peut-être refusé par Windows (Paramètres > \
                         Confidentialité et sécurité > Caméra > « Autoriser les applications de \
                         bureau à accéder à votre caméra »)",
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
            let mut choices = vec![FormatChoice::Recommended, FormatChoice::Auto];
            choices.extend(PRESETS.iter().map(|&(width, height)| FormatChoice::Size {
                width,
                height,
                fps: 30.0,
            }));
            if advanced {
                if let Some(Ok(modes)) = &self.modes {
                    choices.extend(
                        modes
                            .iter()
                            .filter(|m| m.subtype_rank().is_some())
                            .cloned()
                            .map(FormatChoice::Native),
                    );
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
                );
                ui.end_row();
                ui.label("Gain");
                ctl_ui(ui, "gain", &mut self.form.gain, 0, "unités du pilote");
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

fn ctl_ui(ui: &mut egui::Ui, id: &str, c: &mut Ctl, initial: i32, unit: &str) {
    ui.horizontal(|ui| {
        egui::ComboBox::from_id_salt(("recv_ctl", id))
            .selected_text(match c {
                Ctl::Unchanged => "inchangée",
                Ctl::Auto => "automatique",
                Ctl::Manual(_) => "manuelle",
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
            });
        if let Ctl::Manual(v) = c {
            ui.add(egui::DragValue::new(v));
            ui.label(unit);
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

    /// Parcours simple : caméra, format recommandé avec repli, dossier de sortie ; aucun
    /// réglage de session (défauts du produit, pureté 0,70), aucune image écrite, pas de rejeu.
    #[test]
    fn simple_mode_keeps_the_product_defaults() {
        let mut f = RecvForm::new();
        f.camera = 1;
        f.purity = Purity::Strict;
        f.record = Some(PathBuf::from("jeu"));
        f.source = SourceChoice::Replay(PathBuf::from("x"));
        let a = f.args(false).unwrap();
        assert_eq!(a.capture.camera, CameraSel::Index(1));
        assert_eq!(a.capture.mode.size, Some((1280, 720)));
        assert_eq!(a.capture.mode.fps, Some(30.0));
        assert!(a.capture.mode_fallback.is_some());
        assert!(a.config.is_none() && a.record.is_none() && a.sim.is_none());
        assert!(a.journal.is_none() && a.trace.is_none() && a.expect_sha256.is_none());
        assert_eq!(
            (a.capture.exposure, a.capture.gain),
            (Ctl::Unchanged, Ctl::Unchanged)
        );
        assert!(a.quiet && !a.keep_running && a.seconds.is_none());
        assert_eq!(a.store, f.data_dir.join("magasin"));
        assert_eq!(a.bilan, Some(f.data_dir.join(BILAN_NAME)));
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
        assert!(a.capture.mode.size.is_none() && a.capture.mode_fallback.is_none());
        f.extra_config = "[1]".into();
        assert!(f.args(true).is_err());
        f.extra_config.clear();
        f.expect_sha256 = "abc".into();
        assert!(f.args(true).is_err());
        f.expect_sha256.clear();
        f.purity = Purity::Custom(1.5);
        assert!(f.args(true).is_err());
        f.purity = Purity::Product;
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
            (m.size, m.fps, fb.is_none()),
            (Some((1920, 1080)), Some(30.0), true)
        );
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
        use vorqalux_cli::fastsynth::{self, FastSynthOptions};
        use vq_fast::ff1::Ff1Format;

        let w = work("recv");
        let src = w.0.join("source.bin");
        let mut x = 0x2545_F491_4F6C_DD1Du64;
        let data: Vec<u8> = (0..48 * 1024)
            .map(|_| {
                x ^= x << 13;
                x ^= x >> 7;
                x ^= x << 17;
                (x >> 24) as u8
            })
            .collect();
        std::fs::write(&src, &data).unwrap();
        let sha = sha256_hex(&data);
        let capture = w.0.join("jeu");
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
        fastsynth::run(&o, &mut std::io::sink()).unwrap();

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
}
