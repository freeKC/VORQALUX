//! Interface graphique : accueil Envoyer / Recevoir (kit graphique de la charte, `brand`), écran
//! Envoyer, écran Recevoir (`recv`), écran « À propos » et, derrière lui, les « Outils experts »
//! (l'ancien « Mode avancé » : paramètres scientifiques, inchangés).
//!
//! Parcours simple (défaut, textes de [`crate::plain`]) : deux actions, aucun terme technique,
//! aucun choix. Envoyer : un fichier, puis « zéro appui » (décision du propriétaire du
//! 2026-12-13) : l'avertissement de scintillement n'est validé qu'une fois par poste
//! ([`crate::consent`]), ensuite un compte à rebours de 3 s (« L'écran va scintiller »,
//! « Annuler ») lance l'émission seul, si la fenêtre de l'application est au premier plan ;
//! la durée estimée est un minimum ([`crate::progress::min_duration_s`]). L'écran est celui où se trouve la fenêtre de l'application (repli :
//! l'écran principal, [`crate::displays::auto_display`]), la surface celle de la politique
//! [`auto_surface`] (plein écran), les réglages ceux des téléphones et du Web passés par la règle
//! `fit_surface` ([`simple_check`]). Recevoir : voir [`RecvState::ui_simple`].
//!
//! Écran Envoyer, trois zones (DOSSIER §9) : (a) fichier : zone de dépôt + « Choisir un
//! fichier » ; (b) préparation en thread de fond (progression réelle, annulation, empreintes,
//! géométrie) ; (c) émission. Parcours simple : profil rapide FF1-H à ses réglages par défaut
//! ([`crate::fast_form`]), écran, avertissement de scintillement, démarrage, arrêt immédiat
//! (Échap, bouton, fermeture). Mode avancé : choix du profil ; profil rapide réglable champ par
//! champ ; profil P0 avec l'interface d'origine (voies, cadence, ordonnancement, échelle,
//! bandeau, pause), inchangée.
//!
//! L'émetteur est aveugle : l'écran Envoyer n'affiche aucune information de réception, jamais ;
//! la réception (écran Recevoir) ne peut ni démarrer pendant une émission ni en influencer une.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use egui::{Color32, RichText};
use vorqalux_tx::p0::{Lane, LaneSet};
use vorqalux_tx::{PolicyChoice, TxSession};

use crate::brand;
use crate::broadcast::{LiveStats, Phase};
use crate::cadence::{fr, human_duration, human_size, Cadence, CadenceMode};
use crate::consent::Consent;
use crate::displays::DisplayInfo;
use crate::fast_args::FastRequest;
use crate::fast_form::{FastForm, DEFAULT_PROFILE_TEXT};
use crate::fast_settings::FastSettings;
use crate::fast_window::FastWindowOutcome;
use crate::plain::{self, big_button, details};
use crate::prepare::{FileInfo, PrepJob};
use crate::progress;
use crate::recv::RecvState;
use crate::window_surface::{
    auto_surface, plan, type_lines, SurfaceLive, SurfaceMode, Target, FREE_MAX, FREE_MIN,
    WINDOW_PRESETS,
};
use vorqalux_tx::runtime::surface::SurfaceFit;

/// Action demandée par l'interface, exécutée par la boucle d'événements.
#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    PickFile,
    /// Diffusion P0 (mode avancé, interface d'origine).
    Start,
    /// Émission du profil rapide FF1 (parcours simple et mode avancé).
    StartFast,
    Pause,
    Resume,
    Stop,
    RefreshDisplays,
}

/// Infobulle de la fenêtre conjointe : ce qu'elle améliore et ce qu'elle n'améliore pas
/// (ADR 0010, rapport M4 § 5).
const JOINT_HOVER: &str = "Les quatre voies diffusent ensemble les mêmes 64 blocs, chacune une \
     tranche différente de symboles (ADR 0010). Elle réduit l'attente finale quand un seul \
     passage suffit à chaque bloc. Sinon (pertes fortes, absence, téléphone tenu à la main), \
     la fin attend le tour suivant de la fenêtre, environ C × 8,7 s à cadence normale \
     (≈ 58 min pour 100 Mio, ≈ 9,9 h pour 1 Gio), comme le carrousel P0 attend le retour d'un \
     bloc. La voie B seule couvre tout le fichier.";

/// Libellé affiché à côté du bouton de démarrage quand une reprise est possible.
///
/// `resume` : un état de reprise existe ; `current` : ordonnancement de la session préparée
/// (`None` pendant une diffusion) ; `chosen` : ordonnancement choisi dans l'interface. Au
/// démarrage, un changement d'ordonnancement abandonne l'état de reprise
/// (`TxSession::set_policy`) et la diffusion repart du début.
fn resume_label(
    resume: bool,
    current: Option<PolicyChoice>,
    chosen: PolicyChoice,
) -> Option<&'static str> {
    match (resume, current) {
        (true, Some(c)) if c == chosen => Some("(reprend la diffusion là où elle s'était arrêtée)"),
        (true, Some(_)) => Some("(changement d'ordonnancement : la diffusion repart du début)"),
        _ => None,
    }
}

/// Débit en ko/s (1 ko = 1000 o) à la française, « - » s'il n'est pas encore défini.
fn kos(v: Option<f64>) -> String {
    v.map_or("-".into(), |r| fr(r / 1000.0, 1))
}

/// Durée du compte à rebours avant l'émission du parcours simple.
pub const COUNTDOWN: std::time::Duration = std::time::Duration::from_secs(3);

/// Compte à rebours du parcours simple avant l'émission.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Countdown {
    /// Rien d'armé.
    Off,
    /// Fichier choisi : démarre dès que tout est prêt et que la fenêtre est au premier plan.
    Armed,
    /// En cours depuis cet instant.
    Running(std::time::Instant),
    /// Interrompu (la fenêtre a perdu le premier plan) : « Démarrer » le relance.
    Interrupted,
}

/// Écran affiché.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    Home,
    Send,
    Receive,
    /// Version, présentation de VORQALUX et accès aux « Outils experts ».
    About,
}

/// Profil d'émission de l'écran Envoyer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SendProfile {
    /// Profil rapide FF1 (défaut ; seul profil du parcours simple).
    #[default]
    Fast,
    /// Profil universel P0 (mode avancé).
    P0,
}

/// Contrôle de l'émission FF1 sur un écran, avant toute fenêtre (mêmes contrôles que le
/// démarrage : HDR coupé, fréquence connue), et trame de la règle de la façade pour la
/// surface (écran entier ou zone cliente de la fenêtre).
pub struct FastPlan {
    /// Réglages demandés (défaut ou Mode avancé), tenue pour cet écran comprise.
    pub settings: FastSettings,
    /// Trame émise : réglages ajustés, types, états par seconde, débit brut, replis.
    pub fit: SurfaceFit,
    pub hz: f64,
    pub states_per_s: f64,
    /// Description de la trame (résumé, puis une ligne par type).
    pub lines: Vec<String>,
}

/// Plan de l'émission FF1 sur l'écran `d` pour une surface `size` (pixels physiques : l'écran
/// entier en plein écran, la zone cliente en fenêtre), ou refus motivé.
pub fn fast_plan(
    d: &DisplayInfo,
    request: Result<FastRequest, String>,
    size: (u32, u32),
) -> Result<FastPlan, String> {
    let request = request?;
    let fit = plan(
        &Target {
            size,
            display: d.clone(),
        },
        &request,
    )?;
    let mut lines = vec![fit.summary()];
    lines.extend(type_lines(&fit));
    Ok(FastPlan {
        hz: fit.hz,
        states_per_s: fit.states_per_s,
        settings: request.at(fit.hz)?,
        fit,
        lines,
    })
}

/// Fichier préparé, prêt à diffuser.
pub struct Ready {
    /// `None` pendant une diffusion (la session est confiée au thread de rendu).
    pub session: Option<TxSession>,
    pub info: FileInfo,
    /// Reprise après un arrêt : la diffusion suivante continue le carrousel.
    pub resume_state: Option<Arc<Vec<u8>>>,
}

/// Issue du choix d'un fichier : fichier, rien (annulé), ou pourquoi rien n'a pu être proposé.
pub type Choice = Result<Option<PathBuf>, String>;

pub struct GuiState {
    pub prep: Option<PrepJob>,
    pub ready: Option<Ready>,
    pub message: Option<(bool, String)>,
    pub display_idx: usize,
    pub lanes_all: bool,
    /// Ordonnancement appliqué au démarrage de la diffusion (ADR 0010).
    pub schedule: PolicyChoice,
    pub slow: bool,
    pub scale: u32,
    pub scale_auto: bool,
    pub overlay: bool,
    pub flicker_ack: bool,
    pub hovered: bool,
    pub picking: bool,
    pub picked: Arc<Mutex<Option<Choice>>>,
    /// Aucune fenêtre de choix n'a pu s'ouvrir : pourquoi.
    pub no_dialog: Option<String>,
    pub actions: Vec<Action>,
    pub last_end: Option<LiveStats>,
    pub vrr: Option<bool>,
    /// Écran affiché.
    pub screen: Screen,
    /// Outils experts (l'ancien « Mode avancé » : paramètres scientifiques), activés pour la
    /// session depuis l'écran « À propos ».
    pub advanced: bool,
    /// Parcours simple : accord donné une fois par poste à l'avertissement de scintillement.
    pub consent: Consent,
    /// Parcours simple : compte à rebours avant l'émission.
    pub countdown: Countdown,
    /// Parcours simple : une émission vient de s'arrêter (« Émission arrêtée »).
    pub simple_after: bool,
    /// Profil choisi en mode avancé (le parcours simple émet toujours le profil rapide).
    pub profile: SendProfile,
    /// Réglages du profil rapide en mode avancé.
    pub fast_form: FastForm,
    /// Écran Recevoir.
    pub recv: RecvState,
    /// Bilan attendu de l'émission FF1 en cours (déposé par le fil de présentation).
    pub fast_result: Option<Arc<Mutex<Option<FastWindowOutcome>>>>,
    /// Bilan de la dernière émission FF1 (côté émetteur).
    pub last_fast: Option<FastWindowOutcome>,
    /// Surface d'émission FF1 : plein écran (défaut) ou fenêtre redimensionnable.
    pub surface_mode: SurfaceMode,
    /// Taille initiale de la fenêtre : préréglage (indice de [`WINDOW_PRESETS`]) ou libre.
    pub window_preset: Option<usize>,
    pub window_free: (u32, u32),
    /// État de la fenêtre d'émission en cours, puis de la dernière (côté émetteur).
    pub fast_live: Option<Arc<Mutex<SurfaceLive>>>,
    pub last_surface: Option<SurfaceLive>,
    /// Demande au bureau s'il gardera l'écran allumé, à l'ouverture de l'écran Envoyer et jamais avant
    /// (remplacée dans les essais).
    ask_screen: fn(&Arc<dyn Fn() + Send + Sync>),
    wake: Arc<dyn Fn() + Send + Sync>,
}

/// Données externes nécessaires au dessin.
pub struct Env<'a> {
    pub displays: &'a [DisplayInfo],
    pub live: Option<LiveStats>,
    pub broadcasting: bool,
    /// Écran où se trouve la fenêtre de l'application (choix automatique du parcours simple ;
    /// repli : l'écran principal).
    pub app_display: usize,
    /// La fenêtre de l'application est au premier plan (compte à rebours permis).
    pub focused: bool,
}

/// Difficulté du parcours simple : phrase en langage courant qui dit quoi faire, et détail
/// technique (derrière « Détails »).
#[derive(Debug, Clone, PartialEq)]
pub struct Problem {
    pub text: &'static str,
    pub detail: String,
}

/// Choix automatique du parcours simple : l'écran `app_display` (sinon le premier énuméré), la
/// surface et la taille de la politique [`auto_surface`].
pub fn auto_target(
    displays: &[DisplayInfo],
    app_display: usize,
) -> Option<(&DisplayInfo, SurfaceMode, (u32, u32))> {
    let d = displays
        .iter()
        .find(|d| d.index == app_display)
        .or_else(|| displays.first())?;
    let (mode, size) = auto_surface(d);
    Some((d, mode, size))
}

/// Contrôle du parcours simple avant toute fenêtre : écran et surface automatiques, réglages
/// passés par la règle de la façade ([`fast_plan`] : HDR coupé, fréquence connue, trame qui
/// tient, replis sans rien demander). Rend l'écran, la surface et le plan, ou la difficulté en
/// langage courant.
pub fn simple_check(
    displays: &[DisplayInfo],
    app_display: usize,
    request: Result<FastRequest, String>,
) -> Result<(usize, SurfaceMode, FastPlan), Problem> {
    let (d, mode, size) = auto_target(displays, app_display).ok_or_else(|| Problem {
        text: plain::NO_SCREEN,
        detail: "aucun écran énuméré".into(),
    })?;
    let text = if d.hdr_enabled == Some(true) {
        plain::SCREEN_HDR
    } else if d.refresh_hz().is_none() {
        plain::SCREEN_UNKNOWN
    } else {
        plain::SCREEN_TOO_SMALL
    };
    fast_plan(d, request, size)
        .map(|p| (d.index, mode, p))
        .map_err(|detail| Problem { text, detail })
}

/// Difficulté en langage courant, détail technique derrière « Détails ».
fn problem(ui: &mut egui::Ui, text: &str, detail: &str, salt: &str) {
    ui.colored_label(brand::ERROR, text);
    if !detail.is_empty() {
        details(ui, salt, |ui| {
            ui.small(detail);
        });
    }
}

impl GuiState {
    pub fn new(wake: Arc<dyn Fn() + Send + Sync>, default_display: usize) -> GuiState {
        GuiState {
            prep: None,
            ready: None,
            message: None,
            display_idx: default_display,
            lanes_all: true,
            schedule: PolicyChoice::default(),
            slow: false,
            scale: 1,
            scale_auto: true,
            overlay: true,
            flicker_ack: false,
            hovered: false,
            picking: false,
            picked: Arc::new(Mutex::new(None)),
            no_dialog: None,
            actions: Vec::new(),
            last_end: None,
            vrr: crate::system::vrr_user_setting(),
            screen: Screen::Home,
            advanced: false,
            consent: Consent::load(Consent::default_path()),
            countdown: Countdown::Off,
            simple_after: false,
            profile: SendProfile::Fast,
            fast_form: FastForm::default(),
            recv: RecvState::new(wake.clone()),
            fast_result: None,
            last_fast: None,
            surface_mode: SurfaceMode::default(),
            window_preset: Some(0),
            window_free: WINDOW_PRESETS[0],
            fast_live: None,
            last_surface: None,
            ask_screen: crate::system::ask_screen_ahead,
            wake,
        }
    }

    /// Profil effectivement émis : le profil rapide hors mode avancé.
    pub fn effective_profile(&self) -> SendProfile {
        if self.advanced {
            self.profile
        } else {
            SendProfile::Fast
        }
    }

    /// Réglages du profil rapide : ceux par défaut hors mode avancé, ceux du formulaire sinon.
    pub fn fast_settings(&self) -> Result<FastRequest, String> {
        if self.advanced {
            self.fast_form.resolve()
        } else {
            FastForm::default().resolve()
        }
    }

    /// Taille initiale de la zone cliente de la fenêtre d'émission (pixels physiques).
    pub fn window_size(&self) -> (u32, u32) {
        match self.window_preset {
            Some(i) => WINDOW_PRESETS[i.min(WINDOW_PRESETS.len() - 1)],
            None => (
                self.window_free.0.clamp(FREE_MIN.0, FREE_MAX.0),
                self.window_free.1.clamp(FREE_MIN.1, FREE_MAX.1),
            ),
        }
    }

    /// Fin d'une émission FF1 : la session a été consommée par le producteur ; le fichier est
    /// repréparé pour une émission suivante (même chemin).
    pub fn on_fast_end(&mut self, out: Option<FastWindowOutcome>, stats: Option<LiveStats>) {
        self.last_surface = self
            .fast_live
            .take()
            .and_then(|l| l.lock().ok().map(|l| l.clone()));
        let path = self.ready.take().map(|r| r.info.path);
        if let Some(p) = path {
            self.open_file(p);
        }
        let error = out
            .as_ref()
            .and_then(|o| o.error.clone())
            .or_else(|| stats.as_ref().and_then(|s| s.error.clone()));
        self.last_fast = out;
        self.simple_after = true;
        self.message = Some(match error {
            Some(e) => (true, format!("Émission arrêtée : {e}")),
            None => (
                false,
                "Émission terminée. Le fichier est de nouveau préparé pour une prochaine émission."
                    .into(),
            ),
        });
    }

    /// Une émission FF1 est en cours.
    pub fn fast_running(&self) -> bool {
        self.fast_result.is_some()
    }

    /// Lance la préparation d'un fichier (abandonne la précédente).
    pub fn open_file(&mut self, path: PathBuf) {
        if self.ready.as_ref().is_some_and(|r| r.session.is_none()) {
            self.message = Some((
                true,
                "Arrêtez la diffusion avant de changer de fichier.".into(),
            ));
            return;
        }
        self.prep = Some(PrepJob::spawn(path, self.wake.clone()));
        self.ready = None;
        self.message = None;
        self.no_dialog = None;
        self.last_end = None;
        self.simple_after = false;
    }

    /// Écran, surface et taille de l'émission FF1 : ceux choisis dans les outils experts ;
    /// sinon décidés par l'application ([`auto_target`]).
    pub fn send_target(
        &self,
        displays: &[DisplayInfo],
        app_display: usize,
    ) -> Option<(usize, SurfaceMode, (u32, u32))> {
        if self.advanced {
            let full = displays
                .iter()
                .find(|d| d.index == self.display_idx)
                .map_or((0, 0), |d| (d.width, d.height));
            let size = match self.surface_mode {
                SurfaceMode::Window => self.window_size(),
                SurfaceMode::FullScreen => full,
            };
            return Some((self.display_idx, self.surface_mode, size));
        }
        auto_target(displays, app_display).map(|(d, mode, size)| (d.index, mode, size))
    }

    /// Ouvre l'écran Recevoir ; dans le parcours simple, c'est ce clic qui ouvre la caméra (la
    /// réception démarre dès qu'une caméra est connue).
    pub fn go_receive(&mut self) {
        self.screen = Screen::Receive;
        if !self.advanced {
            self.recv.arm_auto_start();
        }
    }

    /// Parcours simple, « Terminer » après une émission : le fichier est oublié, retour à
    /// l'accueil.
    pub fn finish_send(&mut self) {
        self.prep = None; // l'abandon annule une préparation en cours (PrepJob::drop)
        self.ready = None;
        self.message = None;
        self.simple_after = false;
        self.countdown = Countdown::Off;
        self.screen = Screen::Home;
    }

    /// Parcours simple, « Annuler » (avertissement ou compte à rebours) : rien n'est émis, le
    /// fichier est oublié, retour au choix du fichier.
    pub fn cancel_send(&mut self) {
        self.finish_send();
        self.screen = Screen::Send;
    }

    /// Avance le compte à rebours à l'instant `now`. `focused` : fenêtre de l'application au
    /// premier plan ; `ready` : fichier préparé, contrôle de l'écran réussi, aucune réception
    /// ni message d'échec. Rend les secondes restantes pendant le compte à rebours ; à zéro,
    /// l'émission est demandée (`Action::StartFast`).
    pub fn tick_countdown(
        &mut self,
        now: std::time::Instant,
        focused: bool,
        ready: bool,
    ) -> Option<u64> {
        match self.countdown {
            Countdown::Armed if ready && focused && self.consent.accepted() => {
                self.countdown = Countdown::Running(now);
                Some(COUNTDOWN.as_secs())
            }
            Countdown::Running(_) if !focused => {
                self.countdown = Countdown::Interrupted;
                None
            }
            Countdown::Running(_) if !ready || !self.consent.accepted() => {
                self.countdown = Countdown::Armed;
                None
            }
            Countdown::Running(t0) => {
                let elapsed = now.saturating_duration_since(t0);
                if elapsed >= COUNTDOWN {
                    self.countdown = Countdown::Off;
                    self.actions.push(Action::StartFast);
                    None
                } else {
                    Some((COUNTDOWN - elapsed).as_secs_f64().ceil() as u64)
                }
            }
            _ => None,
        }
    }

    /// Avance les travaux de fond (préparation, dialogue de fichier).
    pub fn poll(&mut self) {
        // Réception : issue relevée même si l'écran Recevoir n'est pas affiché.
        self.recv.poll();
        let picked = self.picked.lock().ok().and_then(|mut p| p.take());
        if let Some(choice) = picked {
            self.picking = false;
            self.no_dialog = None;
            match choice {
                Ok(Some(path)) => self.open_file(path),
                Ok(None) => {}
                Err(why) => self.no_dialog = Some(why),
            }
        }
        if let Some(job) = self.prep.as_mut() {
            if let Some(r) = job.take_result() {
                self.prep = None;
                match r {
                    Ok((session, info)) => {
                        self.ready = Some(Ready {
                            session: Some(session),
                            info,
                            resume_state: None,
                        });
                        // Parcours simple : un fichier choisi s'émet sans autre appui (la
                        // nouvelle préparation qui suit une émission n'arme rien).
                        if !self.advanced && !self.simple_after {
                            self.countdown = Countdown::Armed;
                        }
                    }
                    Err(e) => self.message = Some((true, e)),
                }
            }
        }
    }

    pub fn lanes(&self) -> LaneSet {
        if self.lanes_all {
            LaneSet::ALL
        } else {
            LaneSet::B_ONLY
        }
    }

    pub fn cadence_mode(&self) -> CadenceMode {
        if self.slow {
            CadenceMode::Slow
        } else {
            CadenceMode::Normal
        }
    }

    /// Vrai si la fenêtre montre un texte ou un lien reçu (parcours simple, écran Recevoir) :
    /// aucune saisie sur cet écran, une touche maintenue n'y a pas de sens.
    pub fn shows_received(&self) -> bool {
        !self.advanced && self.screen == Screen::Receive && self.recv.shows_content()
    }

    pub fn ui(&mut self, ui: &mut egui::Ui, env: &Env<'_>) {
        // Un compte à rebours ne continue pas hors de l'écran Envoyer du parcours simple.
        if matches!(self.countdown, Countdown::Running(_))
            && (self.screen != Screen::Send || self.advanced)
        {
            self.countdown = Countdown::Interrupted;
        }
        if self.screen == Screen::Send {
            (self.ask_screen)(&self.wake);
        }
        ui.painter()
            .rect_filled(ui.max_rect(), 0.0, brand::DEEP_SPACE);
        egui::Frame::new().inner_margin(16).show(ui, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                self.header(ui);
                ui.add_space(8.0);
                match self.screen {
                    Screen::Home => self.home(ui, env),
                    Screen::Send if self.advanced => self.send_screen(ui, env),
                    Screen::Send => self.send_simple(ui, env),
                    Screen::Receive => {
                        ui.heading(RichText::new(plain::RECEIVE).strong().color(Color32::WHITE));
                        if self.advanced {
                            self.recv.ui(ui, true, env.broadcasting);
                        } else if self.recv.ui_simple(ui, env.broadcasting) {
                            self.screen = Screen::Home;
                        }
                    }
                    Screen::About => self.about(ui, env),
                }
                // Messages bruts : outils experts seulement (le parcours simple les traduit).
                if self.advanced && self.screen != Screen::Receive {
                    if let Some((err, msg)) = &self.message {
                        ui.add_space(8.0);
                        let c = if *err {
                            brand::ERROR
                        } else {
                            brand::VERIFIED_TEXT
                        };
                        ui.colored_label(c, msg);
                    }
                }
            });
        });
    }

    /// Bandeau : symbole, nom, navigation (accueil, Envoyer, Recevoir) ; un lien discret quand
    /// les outils experts sont actifs.
    fn header(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            brand::symbol(ui, 42.0);
            ui.label(
                RichText::new("VORQALUX")
                    .size(22.0)
                    .strong()
                    .color(Color32::WHITE),
            );
            ui.add_space(16.0);
            ui.selectable_value(&mut self.screen, Screen::Home, "Accueil");
            ui.selectable_value(&mut self.screen, Screen::Send, plain::SEND);
            if ui
                .selectable_label(self.screen == Screen::Receive, plain::RECEIVE)
                .clicked()
                && self.screen != Screen::Receive
            {
                self.go_receive();
            }
            if self.advanced {
                ui.separator();
                if ui
                    .link(RichText::new(plain::EXPERT_ACTIVE).color(brand::SPECTRUM))
                    .clicked()
                {
                    self.screen = Screen::About;
                }
            }
        });
        ui.separator();
    }

    /// Accueil : deux actions, Envoyer et Recevoir ; « À propos » en bas, discret.
    fn home(&mut self, ui: &mut egui::Ui, env: &Env<'_>) {
        ui.vertical_centered(|ui| {
            ui.add_space(16.0);
            brand::symbol(ui, 150.0);
            ui.label(
                RichText::new("VORQALUX")
                    .size(36.0)
                    .strong()
                    .color(Color32::WHITE),
            );
            ui.label(
                RichText::new(plain::TAGLINE)
                    .size(16.0)
                    .color(brand::PHOTON_BLUE),
            );
            ui.add_space(24.0);
            let big = |t: &str| {
                egui::Button::new(RichText::new(t).size(22.0).strong())
                    .min_size(egui::Vec2::new(240.0, 60.0))
            };
            if ui.add(big(plain::SEND)).clicked() {
                self.screen = Screen::Send;
            }
            ui.label(RichText::new(plain::SEND_HINT).color(brand::MUTED_DARK));
            ui.add_space(12.0);
            if ui.add(big(plain::RECEIVE)).clicked() {
                self.go_receive();
            }
            let hint = crate::system::reception_hint(plain::CAMERA_RECEPTION, plain::RECEIVE_HINT);
            ui.label(RichText::new(hint).color(brand::MUTED_DARK));
            if env.broadcasting {
                ui.add_space(8.0);
                ui.colored_label(brand::WARNING, plain::HOME_SENDING);
            }
            ui.add_space(28.0);
            if ui
                .link(RichText::new(plain::ABOUT).small().color(brand::MUTED_DARK))
                .clicked()
            {
                self.screen = Screen::About;
            }
        });
    }

    /// « À propos » : version, présentation de VORQALUX et l'entrée des « Outils experts »
    /// (l'ancien mode avancé, pour la session en cours ; figée pendant une émission ou une
    /// réception).
    fn about(&mut self, ui: &mut egui::Ui, env: &Env<'_>) {
        ui.vertical_centered(|ui| {
            ui.add_space(12.0);
            brand::symbol(ui, 90.0);
            ui.label(
                RichText::new("VORQALUX")
                    .size(28.0)
                    .strong()
                    .color(Color32::WHITE),
            );
            ui.label(plain::version_line());
        });
        ui.add_space(12.0);
        ui.label(plain::ABOUT_TEXT);
        ui.add_space(20.0);
        ui.label(
            RichText::new(plain::EXPERT_TOOLS)
                .strong()
                .color(brand::SPECTRUM),
        );
        ui.label(RichText::new(plain::EXPERT_TEXT).color(brand::MUTED_DARK));
        let busy = env.broadcasting || self.recv.running();
        let before = self.advanced;
        ui.add_enabled(
            !busy,
            egui::Checkbox::new(&mut self.advanced, plain::EXPERT_TOGGLE),
        );
        if self.advanced && !before {
            // Les outils experts gardent le bouton « Démarrer la réception » et leur case.
            self.recv.auto_start = false;
            self.countdown = Countdown::Off;
        }
        ui.add_space(16.0);
        if self.consent.accepted() {
            ui.label(plain::CONSENT_GIVEN);
            if ui.button(plain::CONSENT_REVOKE).clicked() {
                let _ = self.consent.revoke();
            }
        } else {
            ui.label(plain::CONSENT_MISSING);
        }
    }

    /// Écran Envoyer du parcours simple : un fichier, l'avertissement, « Démarrer ». L'écran, la
    /// surface et les réglages sont décidés par l'application ([`simple_check`]) ; aucune
    /// information de réception (l'émetteur est aveugle).
    fn send_simple(&mut self, ui: &mut egui::Ui, env: &Env<'_>) {
        ui.heading(RichText::new(plain::SEND).strong().color(Color32::WHITE));
        ui.add_space(8.0);
        self.say_no_dialog(ui);
        if env.broadcasting {
            self.simple_running(ui, env);
            return;
        }
        if self.simple_after {
            self.simple_stopped(ui);
            return;
        }
        if let Some(job) = &self.prep {
            ui.label(RichText::new(plain::PREPARING).strong().size(20.0));
            ui.label(plain::file_name(&job.path));
            ui.add(egui::ProgressBar::new(job.fraction().unwrap_or(0.0)).show_percentage());
            if ui.button(plain::CANCEL).clicked() {
                self.prep = None; // l'abandon annule la préparation (PrepJob::drop)
                self.message = None;
            }
            return;
        }
        let Some(ready) = &self.ready else {
            self.simple_choose(ui);
            if let Some((true, raw)) = &self.message {
                ui.add_space(8.0);
                problem(ui, plain::PREP_FAILED, raw, "simple_prep");
            }
            return;
        };
        let name = format!(
            "{} ({})",
            plain::file_name(&ready.info.path),
            plain::file_size(ready.info.size)
        );
        let prepared = ready.session.is_some();
        ui.horizontal(|ui| {
            ui.label(RichText::new(name).strong().size(18.0));
            if ui
                .add_enabled(!self.picking, egui::Button::new(plain::CHOOSE_FILE))
                .clicked()
            {
                self.actions.push(Action::PickFile);
            }
        });
        ui.add_space(8.0);
        let size = self.ready.as_ref().map_or(0, |r| r.info.size);
        let check = simple_check(env.displays, env.app_display, self.fast_settings());
        match &check {
            Ok((index, mode, p)) => {
                if let Some(t) = progress::min_duration_s(size, p.fit.net_kio_s) {
                    ui.label(RichText::new(plain::estimate(t)).size(16.0));
                }
                ui.label(match mode {
                    SurfaceMode::FullScreen => plain::WHERE_FULL_SCREEN,
                    SurfaceMode::Window => plain::WHERE_WINDOW,
                });
                if crate::system::screen_may_sleep() {
                    ui.colored_label(brand::WARNING, plain::SCREEN_MAY_SLEEP);
                }
                let d = env.displays.iter().find(|d| d.index == *index);
                details(ui, "simple_plan", |ui| {
                    if let Some(d) = d {
                        ui.small(d.label());
                        for w in d.warnings(self.vrr) {
                            ui.small(w);
                        }
                    }
                    for l in &p.lines {
                        ui.small(l);
                    }
                    for w in &p.fit.warnings {
                        ui.small(format!("Repli : {w}"));
                    }
                    for w in p.fit.settings.warnings() {
                        ui.small(w);
                    }
                });
            }
            Err(pb) => {
                problem(ui, pb.text, &pb.detail, "simple_check");
                if ui.button(plain::RETRY).clicked() {
                    self.actions.push(Action::RefreshDisplays);
                }
            }
        }
        ui.add_space(8.0);
        let receiving = self.recv.running();
        if receiving {
            ui.colored_label(brand::WARNING, plain::RECEIVING_ELSEWHERE);
        }
        let failed = matches!(self.message, Some((true, _)));
        let ready = check.is_ok() && prepared && !receiving && !failed;
        let left = self.tick_countdown(std::time::Instant::now(), env.focused, ready);
        let mut cancel = false;
        if !self.consent.accepted() {
            // Première émission sur ce poste : l'avertissement, validé une seule fois.
            ui.colored_label(brand::WARNING, plain::FLICKER_WARNING);
            ui.small(RichText::new(plain::FLICKER_ONCE).color(brand::MUTED_DARK));
            ui.horizontal(|ui| {
                if ui.add(big_button(plain::UNDERSTOOD)).clicked() {
                    let _ = self.consent.accept(); // en échec : accord pour la session
                    if self.countdown != Countdown::Armed {
                        self.countdown = Countdown::Armed;
                    }
                }
                cancel = ui.add(big_button(plain::CANCEL)).clicked();
            });
        } else if let Some(n) = left {
            ui.label(
                RichText::new(plain::FLICKER_SOON)
                    .strong()
                    .size(24.0)
                    .color(brand::WARNING),
            );
            ui.label(RichText::new(plain::countdown(n)).size(18.0));
            cancel = ui.add(big_button(plain::CANCEL)).clicked()
                || ui.input(|i| i.key_pressed(egui::Key::Escape));
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(100));
        } else {
            match self.countdown {
                Countdown::Armed if ready && !env.focused => {
                    ui.label(plain::CLICK_TO_START);
                }
                Countdown::Interrupted => {
                    ui.label(plain::COUNTDOWN_INTERRUPTED);
                }
                _ => {}
            }
            ui.horizontal(|ui| {
                if (self.countdown != Countdown::Armed || !ready)
                    && ui.add_enabled(ready, big_button(plain::START)).clicked()
                {
                    self.countdown = Countdown::Armed;
                }
                cancel = ui.add(big_button(plain::CANCEL)).clicked();
            });
        }
        if let Some((true, raw)) = &self.message {
            ui.add_space(8.0);
            problem(ui, plain::START_FAILED, raw, "simple_start");
            if ui.button(plain::RETRY).clicked() {
                self.message = None;
                self.countdown = Countdown::Armed;
                self.actions.push(Action::RefreshDisplays);
            }
        }
        if cancel {
            self.cancel_send();
        }
    }

    /// Aucune fenêtre de choix sur ce système : la raison, et ce qui reste possible.
    fn say_no_dialog(&self, ui: &mut egui::Ui) {
        if let Some(why) = &self.no_dialog {
            ui.colored_label(brand::WARNING, format!("{why} {}", plain::DROP_INSTEAD));
        }
    }

    /// Choix du fichier : bouton et dépôt.
    fn simple_choose(&mut self, ui: &mut egui::Ui) {
        let stroke = if self.hovered {
            egui::Stroke::new(2.0, brand::PHOTON_BLUE)
        } else {
            egui::Stroke::new(1.0, Color32::from_gray(90))
        };
        egui::Frame::group(ui.style())
            .stroke(stroke)
            .inner_margin(24)
            .show(ui, |ui| {
                ui.set_min_height(90.0);
                ui.vertical_centered(|ui| {
                    if ui
                        .add_enabled(!self.picking, big_button(plain::CHOOSE_FILE))
                        .clicked()
                    {
                        self.actions.push(Action::PickFile);
                    }
                    ui.label(RichText::new(plain::DROP_HINT).color(brand::MUTED_DARK));
                });
            });
    }

    /// Émission en cours : nom du fichier, consigne, temps écoulé, « Arrêter » ; jamais
    /// d'information de réception.
    fn simple_running(&mut self, ui: &mut egui::Ui, env: &Env<'_>) {
        ui.label(
            RichText::new(plain::SENDING)
                .strong()
                .size(22.0)
                .color(Color32::WHITE),
        );
        if let Some(r) = &self.ready {
            ui.label(RichText::new(plain::file_name(&r.info.path)).size(18.0));
        }
        ui.add_space(6.0);
        ui.label(RichText::new(plain::INSTRUCTION).size(16.0));
        if let (Some(r), Ok((_, _, p))) = (
            &self.ready,
            simple_check(env.displays, env.app_display, self.fast_settings()),
        ) {
            if let Some(t) = progress::min_duration_s(r.info.size, p.fit.net_kio_s) {
                ui.label(plain::estimate(t));
            }
        }
        if let Some(s) = &env.live {
            ui.label(format!("Temps écoulé : {}", human_duration(s.elapsed_s)));
        }
        ui.add_space(6.0);
        if ui.add(big_button(plain::STOP)).clicked() {
            self.actions.push(Action::Stop);
        }
        ui.label(plain::ESC_HINT);
        if let Some(s) = &env.live {
            details(ui, "simple_live", |ui| self.fast_live_details(ui, s));
        }
    }

    /// Après une émission : « Émission arrêtée », « Envoyer à nouveau », « Terminer » ; le bilan
    /// côté émetteur derrière « Détails ».
    fn simple_stopped(&mut self, ui: &mut egui::Ui) {
        ui.label(
            RichText::new(plain::SEND_STOPPED)
                .strong()
                .size(22.0)
                .color(Color32::WHITE),
        );
        let failed = self.last_fast.as_ref().is_some_and(|o| o.error.is_some())
            || matches!(self.message, Some((true, _)));
        if failed {
            ui.colored_label(brand::ERROR, plain::SEND_PROBLEM);
        }
        let path = self
            .ready
            .as_ref()
            .map(|r| r.info.path.clone())
            .or_else(|| self.prep.as_ref().map(|j| j.path.clone()));
        if let Some(p) = path {
            ui.label(RichText::new(plain::file_name(&p)).size(18.0));
        }
        ui.label(plain::NO_RECEIPT);
        ui.add_space(6.0);
        let (again, finish) = ui
            .horizontal(|ui| {
                (
                    ui.add(big_button(plain::SEND_AGAIN)).clicked(),
                    ui.add(big_button(plain::FINISH)).clicked(),
                )
            })
            .inner;
        details(ui, "simple_end", |ui| {
            if let Some(o) = &self.last_fast {
                Self::fast_outcome_grid(ui, o);
            }
            if let Some(l) = &self.last_surface {
                Self::surface_grid(ui, l);
            }
            if let Some((_, m)) = &self.message {
                ui.small(m);
            }
        });
        if again {
            self.simple_after = false;
            self.message = None;
            self.countdown = Countdown::Armed;
        }
        if finish {
            self.finish_send();
        }
    }

    /// Écran Envoyer.
    fn send_screen(&mut self, ui: &mut egui::Ui, env: &Env<'_>) {
        ui.heading(RichText::new("Envoyer").strong().color(Color32::WHITE));
        ui.label(
            RichText::new(
                "Le fichier est affiché en plein écran ou dans une fenêtre ; un téléphone ou une webcam le filme.                  Aucun réseau, aucun retour : l'émetteur ne sait jamais ce qui a été reçu.",
            )
            .color(brand::MUTED_DARK),
        );
        ui.add_space(8.0);
        self.zone_file(ui, env);
        ui.add_space(8.0);
        self.zone_prepare(ui);
        ui.add_space(8.0);
        if self.advanced {
            ui.add_enabled_ui(!env.broadcasting, |ui| {
                ui.horizontal(|ui| {
                    ui.label("Profil :");
                    ui.radio_value(
                        &mut self.profile,
                        SendProfile::Fast,
                        "Profil rapide FF1 (défaut)",
                    );
                    ui.radio_value(
                        &mut self.profile,
                        SendProfile::P0,
                        "Profil universel P0 (interface d'origine)",
                    );
                });
            });
        }
        let p0 = if env.broadcasting {
            !self.fast_running()
        } else {
            self.effective_profile() == SendProfile::P0
        };
        if p0 {
            self.zone_broadcast(ui, env);
        } else {
            self.zone_fast(ui, env);
        }
    }

    /// Émission du profil rapide FF1.
    fn zone_fast(&mut self, ui: &mut egui::Ui, env: &Env<'_>) {
        ui.strong("3. Émission");
        ui.group(|ui| {
            if env.displays.is_empty() {
                ui.colored_label(brand::ERROR, "Aucun écran détecté.");
                return;
            }
            if self.display_idx >= env.displays.len() {
                self.display_idx = 0;
            }
            let busy = env.broadcasting;
            if let Some(live) = &env.live {
                self.fast_live_panel(ui, live);
                ui.separator();
            }
            ui.add_enabled_ui(!busy, |ui| {
                ui.horizontal(|ui| {
                    egui::ComboBox::from_label("Écran")
                        .selected_text(env.displays[self.display_idx].label())
                        .width(560.0)
                        .show_ui(ui, |ui| {
                            for d in env.displays {
                                ui.selectable_value(&mut self.display_idx, d.index, d.label());
                            }
                        });
                    if ui.button("Actualiser").clicked() {
                        self.actions.push(Action::RefreshDisplays);
                    }
                });
                ui.horizontal(|ui| {
                    ui.label("Surface d'émission :");
                    ui.radio_value(
                        &mut self.surface_mode,
                        SurfaceMode::FullScreen,
                        "Plein écran (seul mode filmé)",
                    );
                    ui.radio_value(
                        &mut self.surface_mode,
                        SurfaceMode::Window,
                        "Fenêtre redimensionnable",
                    );
                });
                if self.surface_mode == SurfaceMode::Window {
                    ui.horizontal(|ui| {
                        let label = |p: Option<usize>| match p {
                            Some(i) => format!("{} × {}", WINDOW_PRESETS[i].0, WINDOW_PRESETS[i].1),
                            None => "Taille libre".to_string(),
                        };
                        egui::ComboBox::from_label("Taille initiale (zone cliente)")
                            .selected_text(label(self.window_preset))
                            .show_ui(ui, |ui| {
                                for i in 0..WINDOW_PRESETS.len() {
                                    ui.selectable_value(&mut self.window_preset, Some(i), label(Some(i)));
                                }
                                ui.selectable_value(&mut self.window_preset, None, label(None));
                            });
                        if self.window_preset.is_none() {
                            ui.add(
                                egui::DragValue::new(&mut self.window_free.0)
                                    .range(FREE_MIN.0..=FREE_MAX.0)
                                    .suffix(" px"),
                            );
                            ui.label("×");
                            ui.add(
                                egui::DragValue::new(&mut self.window_free.1)
                                    .range(FREE_MIN.1..=FREE_MAX.1)
                                    .suffix(" px"),
                            );
                        }
                    });
                    ui.small(
                        "Pixels physiques. Redimensionnez ensuite la fenêtre à la souris : \
                         l'émission s'arrête pendant le changement (image noire) puis reprend \
                         le même fichier dans la plus grande trame qui tient.",
                    );
                }
                if self.advanced {
                    egui::CollapsingHeader::new("Réglages du profil rapide FF1")
                        .default_open(true)
                        .show(ui, |ui| self.fast_form.ui(ui));
                }
            });
            if !self.advanced {
                ui.label(RichText::new(DEFAULT_PROFILE_TEXT).color(brand::MUTED_DARK));
            }
            let d = &env.displays[self.display_idx];
            let window = self.surface_mode == SurfaceMode::Window;
            let size = if window {
                self.window_size()
            } else {
                (d.width, d.height)
            };
            let plan = fast_plan(d, self.fast_settings(), size);
            match &plan {
                Ok(p) => {
                    ui.label(format!(
                        "{} {} × {} à {} Hz, tenue {} : {} états/s.",
                        if window { "Fenêtre" } else { "Écran" },
                        size.0,
                        size.1,
                        fr(p.hz, 3),
                        p.settings.hold,
                        fr(p.states_per_s, 2)
                    ));
                    ui.label(format!("Trame émise : {}.", p.fit.summary()));
                    if let Some(r) = &self.ready {
                        let est = |net: f64| {
                            progress::min_duration_s(r.info.size, net).map(plain::estimate)
                        };
                        if window {
                            let full = fast_plan(d, self.fast_settings(), (d.width, d.height));
                            if let Some(t) = est(p.fit.net_kio_s) {
                                ui.label(format!("{t} en fenêtre {} × {}", size.0, size.1));
                            }
                            if let Some(t) = full.ok().and_then(|f| est(f.fit.net_kio_s)) {
                                ui.label(format!("{t} en plein écran sur cet écran"));
                            }
                        } else if let Some(t) = est(p.fit.net_kio_s) {
                            ui.label(t);
                        }
                    }
                    for w in &p.fit.warnings {
                        ui.colored_label(brand::WARNING, format!("Repli : {w}"));
                    }
                    if window && (size.0 > d.width || size.1 > d.height) {
                        ui.colored_label(
                            brand::WARNING,
                            format!(
                                "Fenêtre plus grande que l'écran : {} la réduira ; la trame \
                                 suivra la zone cliente réelle.",
                                crate::system::FAMILY.subject()
                            ),
                        );
                    }
                    if self.advanced {
                        for l in &p.lines[1..] {
                            ui.small(l);
                        }
                        ui.small(format!(
                            "Ligne de commande équivalente (réglages demandés, plein écran) : {}",
                            self.fast_form.command_line(d.index)
                        ));
                    }
                    for w in p.fit.settings.warnings() {
                        ui.colored_label(brand::WARNING, w);
                    }
                }
                Err(e) => {
                    ui.colored_label(brand::ERROR, e);
                    ui.label(
                        "Choisissez un autre écran, une fenêtre plus grande, ou réglez le profil \
                         dans le Mode avancé.",
                    );
                }
            }
            for w in d.warnings(self.vrr) {
                ui.colored_label(brand::WARNING, w);
            }
            ui.add_space(4.0);
            ui.colored_label(
                brand::WARNING,
                "Avertissement : l'émission fait scintiller des motifs en plein écran.                  Déconseillé aux personnes photosensibles ; ne fixez pas l'écran.",
            );
            ui.add_enabled(
                !busy,
                egui::Checkbox::new(&mut self.flicker_ack, "J'ai lu l'avertissement de scintillement"),
            );
            ui.add_space(4.0);
            if env.live.is_none() {
                let receiving = self.recv.running();
                let can_start = plan.is_ok()
                    && self.ready.as_ref().is_some_and(|r| r.session.is_some())
                    && self.flicker_ack
                    && self.prep.is_none()
                    && !receiving;
                ui.horizontal(|ui| {
                    if ui
                        .add_enabled(
                            can_start,
                            egui::Button::new(
                                RichText::new(if window {
                                    "Démarrer l'émission dans une fenêtre"
                                } else {
                                    "Démarrer l'émission plein écran"
                                })
                                .strong(),
                            ),
                        )
                        .clicked()
                    {
                        self.actions.push(Action::StartFast);
                    }
                    if receiving {
                        ui.colored_label(
                            brand::WARNING,
                            "Une réception est en cours : arrêtez-la avant d'émettre.",
                        );
                    }
                });
                ui.small(if window {
                    "Pendant l'émission : Échap (fenêtre d'émission active), le bouton d'arrêt ou \
                     la fermeture de la fenêtre l'arrêtent immédiatement."
                } else {
                    "Pendant l'émission : Échap l'arrête immédiatement et ferme le plein écran."
                });
                if let Some(o) = &self.last_fast {
                    ui.separator();
                    ui.label("Dernière émission (côté émetteur) :");
                    Self::fast_outcome_grid(ui, o);
                    if let Some(l) = &self.last_surface {
                        Self::surface_grid(ui, l);
                    }
                }
            }
        });
    }

    fn fast_live_panel(&mut self, ui: &mut egui::Ui, s: &LiveStats) {
        ui.horizontal(|ui| {
            if ui
                .button(RichText::new("Arrêter l'émission").strong())
                .clicked()
            {
                self.actions.push(Action::Stop);
            }
            ui.label(match s.phase {
                Phase::Starting => "Démarrage…",
                Phase::Running => "Émission en cours (Échap : arrêt immédiat)",
                Phase::Paused => "En pause",
                Phase::Ended => "Terminée",
            });
        });
        self.fast_live_details(ui, s);
    }

    /// Temps écoulé, cadence, présentations et fenêtre d'émission (côté émetteur).
    fn fast_live_details(&self, ui: &mut egui::Ui, s: &LiveStats) {
        egui::Grid::new("fast_live")
            .num_columns(2)
            .striped(true)
            .show(ui, |ui| {
                ui.label("Temps écoulé");
                ui.label(human_duration(s.elapsed_s));
                ui.end_row();
                ui.label("Cadence mesurée (dernière s / moyenne)");
                ui.label(format!(
                    "{} / {} Hz (nominale {} Hz)",
                    fr(s.measured_hz_recent, 2),
                    fr(s.measured_hz_mean, 2),
                    fr(s.nominal_hz, 3)
                ));
                ui.end_row();
                ui.label("Présentations / en retard");
                ui.label(format!("{} / {}", s.presents, s.late_presents));
                ui.end_row();
                if let Some(e) = &s.error {
                    ui.label("Erreur");
                    ui.colored_label(brand::ERROR, e);
                    ui.end_row();
                }
            });
        let live = self
            .fast_live
            .as_ref()
            .and_then(|l| l.lock().ok().map(|l| l.clone()));
        if let Some(l) = live {
            Self::surface_grid(ui, &l);
        }
    }

    /// Fenêtre d'émission : phase, zone cliente, trame effective, replis (côté émetteur).
    fn surface_grid(ui: &mut egui::Ui, l: &SurfaceLive) {
        egui::Grid::new("fast_surface")
            .num_columns(2)
            .striped(true)
            .show(ui, |ui| {
                ui.label("Fenêtre");
                ui.label(&l.state);
                ui.end_row();
                ui.label("Zone cliente");
                ui.label(format!("{} × {} px physiques", l.client.0, l.client.1));
                ui.end_row();
                if let Some(f) = &l.fit {
                    ui.label("Trame effective");
                    ui.label(f);
                    ui.end_row();
                }
                ui.label("Segments / transitions");
                ui.label(format!("{} / {}", l.segments, l.transitions));
                ui.end_row();
                if let Some(n) = &l.note {
                    ui.label("Remarque");
                    ui.colored_label(brand::WARNING, n);
                    ui.end_row();
                }
            });
        for t in &l.types {
            ui.small(t);
        }
        for w in &l.fallbacks {
            ui.colored_label(brand::WARNING, format!("Repli : {w}"));
        }
    }

    fn fast_outcome_grid(ui: &mut egui::Ui, o: &FastWindowOutcome) {
        egui::Grid::new("fast_end")
            .num_columns(2)
            .striped(true)
            .show(ui, |ui| {
                ui.label("Arrêt");
                ui.label(&o.stopped_by);
                ui.end_row();
                ui.label("Écran");
                ui.label(format!(
                    "{} ({} Hz, tenue {})",
                    o.display,
                    fr(o.refresh_hz, 3),
                    o.hold
                ));
                ui.end_row();
                let p = &o.presents;
                ui.label("États présentés / prolongés");
                ui.label(format!(
                    "{} / {}{} en {}",
                    p.states_presented,
                    p.states_prolonged,
                    p.prolonged_ratio
                        .map_or(String::new(), |r| format!(" ({} %)", fr(100.0 * r, 2))),
                    human_duration(p.span_s)
                ));
                ui.end_row();
                ui.label("Rafraîchissements manqués (estimation)");
                ui.label(p.missed_refreshes_est.to_string());
                ui.end_row();
                if let Some(e) = &o.error {
                    ui.label("Erreur");
                    ui.colored_label(brand::ERROR, e);
                    ui.end_row();
                }
            });
    }

    fn zone_file(&mut self, ui: &mut egui::Ui, env: &Env<'_>) {
        ui.strong("1. Fichier");
        self.say_no_dialog(ui);
        let stroke = if self.hovered {
            egui::Stroke::new(2.0, Color32::from_rgb(120, 180, 255))
        } else {
            egui::Stroke::new(1.0, Color32::from_gray(90))
        };
        egui::Frame::group(ui.style())
            .stroke(stroke)
            .inner_margin(16)
            .show(ui, |ui| {
                ui.set_min_height(70.0);
                ui.vertical_centered(|ui| {
                    ui.label(if self.hovered {
                        "Relâchez pour préparer ce fichier"
                    } else {
                        "Déposez un fichier ici"
                    });
                    let can = !env.broadcasting && !self.picking;
                    if ui
                        .add_enabled(can, egui::Button::new("Choisir un fichier…"))
                        .clicked()
                    {
                        self.actions.push(Action::PickFile);
                    }
                });
            });
    }

    fn zone_prepare(&mut self, ui: &mut egui::Ui) {
        ui.strong("2. Préparation");
        ui.group(|ui| {
            if let Some(job) = &self.prep {
                ui.label(format!("Fichier : {}", job.path.display()));
                let f = job.fraction().unwrap_or(0.0);
                let done = job.done.load(std::sync::atomic::Ordering::Relaxed);
                let total = job.total.load(std::sync::atomic::Ordering::Relaxed);
                ui.add(egui::ProgressBar::new(f).show_percentage().text(format!(
                    "SHA-256 + Merkle : {} / {}",
                    human_size(done),
                    human_size(total)
                )));
                ui.label(format!(
                    "Écoulé : {}",
                    human_duration(job.started.elapsed().as_secs_f64())
                ));
                if ui.button("Annuler").clicked() {
                    job.cancel();
                }
                return;
            }
            let Some(ready) = &self.ready else {
                ui.label("Aucun fichier préparé.");
                return;
            };
            let i = &ready.info;
            egui::Grid::new("info")
                .num_columns(2)
                .striped(true)
                .show(ui, |ui| {
                    ui.label("Nom (manifeste)");
                    ui.monospace(&i.name);
                    ui.end_row();
                    ui.label("Chemin");
                    ui.label(i.path.display().to_string());
                    ui.end_row();
                    ui.label("Taille");
                    ui.label(human_size(i.size));
                    ui.end_row();
                    ui.label("SHA-256");
                    ui.monospace(&i.sha256_hex);
                    ui.end_row();
                    ui.label("Racine Merkle");
                    ui.monospace(&i.merkle_root_hex);
                    ui.end_row();
                    ui.label("manifest_id (abrégé)");
                    ui.monospace(i.manifest_id_short());
                    ui.end_row();
                    ui.label("Blocs C / symboles K / réparations R");
                    ui.label(format!("{} / {} / {}", i.chunk_count, i.k, i.r));
                    ui.end_row();
                    ui.label("Préparation");
                    ui.label(human_duration(i.prepare_seconds));
                    ui.end_row();
                });
        });
    }

    fn zone_broadcast(&mut self, ui: &mut egui::Ui, env: &Env<'_>) {
        ui.strong("3. Diffusion");
        ui.group(|ui| {
            if env.displays.is_empty() {
                ui.colored_label(Color32::LIGHT_RED, "Aucun écran détecté.");
                return;
            }
            if self.display_idx >= env.displays.len() {
                self.display_idx = 0;
            }
            let busy = env.broadcasting;
            // Pendant la diffusion, l'état d'émission passe en tête (visible sans défiler).
            if let Some(live) = &env.live {
                self.live_panel(ui, live);
                ui.separator();
            }
            ui.add_enabled_ui(!busy, |ui| {
                ui.horizontal(|ui| {
                    egui::ComboBox::from_label("Écran")
                        .selected_text(env.displays[self.display_idx].label())
                        .width(560.0)
                        .show_ui(ui, |ui| {
                            for d in env.displays {
                                ui.selectable_value(&mut self.display_idx, d.index, d.label());
                            }
                        });
                    if ui.button("Actualiser").clicked() {
                        self.actions.push(Action::RefreshDisplays);
                    }
                });
                ui.horizontal(|ui| {
                    ui.label("Voies :");
                    ui.radio_value(&mut self.lanes_all, false, "B seule");
                    ui.radio_value(&mut self.lanes_all, true, "B + H + V + D");
                });
                ui.horizontal(|ui| {
                    ui.label("Cadence :");
                    ui.radio_value(&mut self.slow, false, CadenceMode::Normal.label());
                    ui.radio_value(&mut self.slow, true, CadenceMode::Slow.label());
                });
                ui.horizontal(|ui| {
                    ui.label("Ordonnancement :");
                    ui.radio_value(
                        &mut self.schedule,
                        PolicyChoice::default(),
                        "Fenêtre conjointe de 64 blocs (défaut)",
                    )
                    .on_hover_text(JOINT_HOVER);
                    ui.radio_value(
                        &mut self.schedule,
                        PolicyChoice::P0Carousel,
                        "Carrousel P0 strict (DOSSIER §7.1)",
                    )
                    .on_hover_text("Ordre de référence du profil P0 : un bloc après l'autre.");
                });
                let d = &env.displays[self.display_idx];
                ui.horizontal(|ui| {
                    ui.checkbox(&mut self.scale_auto, format!("Échelle maximale ({})", d.max_scale));
                    if !self.scale_auto {
                        let max = d.max_scale.max(1);
                        self.scale = self.scale.clamp(1, max);
                        ui.add(egui::Slider::new(&mut self.scale, 1..=max).text("pixels physiques par sous-cellule"));
                    }
                });
                ui.checkbox(&mut self.overlay, "Bandeau d'informations dans la marge sous le canvas");
            });

            let d = &env.displays[self.display_idx];
            let scale = if self.scale_auto { d.max_scale } else { self.scale.min(d.max_scale) };
            ui.label(format!(
                "Canvas 416 × 224 sous-cellules × {scale} = {} × {} px physiques ; macro-cellule {} px.",
                416 * scale,
                224 * scale,
                2 * scale
            ));
            match d
                .refresh_hz()
                .map(|hz| Cadence::for_refresh(hz, self.cadence_mode()).map(|c| c.for_schedule(self.schedule)))
            {
                Some(Ok(c)) => {
                    ui.label(format!(
                        "Fréquence réelle {:.3} Hz ; tenues B {} / détails {} rafraîchissements : B {:.2} états/s, H/V/D {:.2} états/s.",
                        c.refresh_hz, c.hold_b, c.hold_detail,
                        c.states_per_s(Lane::B), c.states_per_s(Lane::H)
                    ).replace('.', ","));
                    if let Some(r) = &self.ready {
                        let g = &r.info.geometry;
                        ui.label(format!(
                            "Temps théorique minimal (aucune perte, voies choisies, {} symboles/s) : {}.",
                            fr(c.symbols_per_s(self.lanes()), 1),
                            human_duration(c.min_seconds(g, self.lanes()))
                        ));
                        if self.schedule.is_reference_p0() {
                            let lanes: Vec<Lane> = self.lanes().iter().collect();
                            for l in lanes {
                                ui.label(format!(
                                    "  Voie {:?} : cycle P0 complet théorique {} (manifeste complet : {}).",
                                    l,
                                    human_duration(c.cycle_seconds(g, l)),
                                    human_duration(c.manifest_seconds(l))
                                ));
                            }
                        } else {
                            let round = c.joint_round_seconds(g);
                            ui.label(format!(
                                "  Un tour de fenêtre conjointe : {} (chaque bloc reçoit K+R symboles distincts des quatre voies réunies). \
                                 Un bloc qui n'aboutit pas pendant son passage attend le tour suivant : jusqu'à {} de plus.",
                                human_duration(round),
                                human_duration(round)
                            ));
                            ui.label(format!(
                                "  Voie B seule : tous les symboles en 7 tours, {} (manifeste complet : {}).",
                                human_duration(7.0 * round),
                                human_duration(c.manifest_seconds(Lane::B))
                            ));
                        }
                    }
                }
                _ => {
                    ui.colored_label(Color32::LIGHT_RED, "Fréquence de l'écran inconnue : diffusion impossible.");
                }
            }
            for w in d.warnings(self.vrr) {
                ui.colored_label(Color32::from_rgb(240, 190, 90), w);
            }
            ui.add_space(4.0);
            ui.colored_label(
                Color32::from_rgb(240, 190, 90),
                "Avertissement : la diffusion fait scintiller des motifs à 5–20 Hz en plein écran. \
                 Déconseillé aux personnes photosensibles ; ne fixez pas l'écran.",
            );
            ui.add_enabled(!busy, egui::Checkbox::new(&mut self.flicker_ack, "J'ai lu l'avertissement de scintillement"));
            ui.add_space(4.0);

            if env.live.is_none() {
                let can_start = self.ready.as_ref().is_some_and(|r| r.session.is_some())
                    && self.flicker_ack
                    && self.prep.is_none();
                ui.horizontal(|ui| {
                    if ui
                        .add_enabled(can_start, egui::Button::new(RichText::new("Démarrer la diffusion plein écran").strong()))
                        .clicked()
                    {
                        self.actions.push(Action::Start);
                    }
                    if let Some(text) = self.ready.as_ref().and_then(|r| {
                        resume_label(
                            r.resume_state.is_some(),
                            r.session.as_ref().map(TxSession::policy_choice),
                            self.schedule,
                        )
                    }) {
                        ui.label(text);
                    }
                });
                ui.small("Pendant la diffusion : Échap arrête et quitte le plein écran, Espace met en pause / reprend.");
                if let Some(end) = &self.last_end {
                    ui.separator();
                    ui.label("Dernière diffusion (côté émetteur) :");
                    Self::stats_grid(ui, end);
                }
            }
        });
    }

    fn live_panel(&mut self, ui: &mut egui::Ui, s: &LiveStats) {
        ui.horizontal(|ui| {
            let paused = s.phase == Phase::Paused;
            if paused {
                if ui.button("Reprendre").clicked() {
                    self.actions.push(Action::Resume);
                }
            } else if ui.button("Pause").clicked() {
                self.actions.push(Action::Pause);
            }
            if ui.button("Arrêter").clicked() {
                self.actions.push(Action::Stop);
            }
            ui.label(match s.phase {
                Phase::Starting => "Démarrage…",
                Phase::Running => "Diffusion en cours",
                Phase::Paused => "En pause (état figé à l'écran)",
                Phase::Ended => "Terminée",
            });
        });
        Self::stats_grid(ui, s);
    }

    fn stats_grid(ui: &mut egui::Ui, s: &LiveStats) {
        if let Some(w) = s.cadence_warning() {
            ui.colored_label(Color32::from_rgb(240, 190, 90), w);
        }
        egui::Grid::new(ui.next_auto_id())
            .num_columns(2)
            .striped(true)
            .show(ui, |ui| {
                ui.label("Temps écoulé");
                ui.label(format!(
                    "{} (dont pause {})",
                    human_duration(s.elapsed_s),
                    human_duration(s.paused_s)
                ));
                ui.end_row();
                ui.label("Cadence mesurée (dernière s / moyenne)");
                ui.label(format!(
                    "{} / {} Hz (nominale {} Hz)",
                    fr(s.measured_hz_recent, 2),
                    fr(s.measured_hz_mean, 2),
                    fr(s.nominal_hz, 3)
                ));
                ui.end_row();
                ui.label("Présentations / en retard / non préparées");
                ui.label(format!(
                    "{} / {} (environ {} rafraîchissements manqués) / {}",
                    s.presents, s.late_presents, s.missed_refreshes_est, s.pipeline_underflows
                ));
                ui.end_row();
                ui.label("Intervalle p50 / p99 / max");
                ui.label(format!(
                    "{} / {} / {} ms",
                    fr(s.intervals.p50_ms, 2),
                    fr(s.intervals.p99_ms, 2),
                    fr(s.intervals.max_ms, 2)
                ));
                ui.end_row();
                for l in s.lanes.iter().filter(|l| l.active) {
                    ui.label(format!("Voie {}", l.lane));
                    ui.label(format!(
                        "cycle {}, bloc {}, {} paquets émis ({} états/s)",
                        l.cycles,
                        l.current_block.map_or("-".into(), |b| b.to_string()),
                        l.packets,
                        fr(l.states_per_s, 2)
                    ));
                    ui.end_row();
                }
                ui.label("Débit émis théorique");
                ui.label(format!(
                    "{} ko/s payload, {} ko/s données, {} ko/s sources",
                    fr(s.payload_bytes_per_s / 1000.0, 1),
                    fr(s.data_bytes_per_s / 1000.0, 1),
                    fr(s.source_bytes_per_s / 1000.0, 1)
                ));
                ui.end_row();
                // Grandeurs mesurées côté émetteur (ce qui a été présenté), jamais de réception.
                ui.label("Débit brut affiché (mesuré)");
                ui.label(format!(
                    "{} ko/s, dernière seconde {} ko/s (mots de code de 96 o, toutes voies)",
                    kos(s.brut_affiche_octet_s),
                    kos(s.brut_affiche_recent_octet_s)
                ));
                ui.end_row();
                ui.label("Charge utile émise (mesurée)");
                ui.label(format!(
                    "{} ko/s, dernière seconde {} ko/s, dont sources émises {} ko/s (réémissions comprises)",
                    kos(s.charge_utile_emise_octet_s),
                    kos(s.charge_utile_recent_octet_s),
                    kos(s.source_emise_octet_s)
                ));
                ui.end_row();
                if let Some(j) = &s.txlog {
                    ui.label("Journal par présentation");
                    ui.label(format!(
                        "{} lignes, {} lignes perdues, {} non écrites (taille maximale)",
                        j.lines_written, j.journal_dropped, j.journal_truncated
                    ));
                    ui.end_row();
                }
                if let Some(cpu) = s.cpu_s {
                    ui.label("Temps CPU du processus");
                    ui.label(format!(
                        "{} s ({} % d'un cœur)",
                        fr(cpu, 2),
                        fr(100.0 * cpu / s.elapsed_s.max(1e-9), 1)
                    ));
                    ui.end_row();
                }
                if let Some(g) = &s.gpu {
                    ui.label("Rendu");
                    ui.label(format!(
                        "{} ({}) · {} {} · Fifo · {}×{} px · HDR {}",
                        g.adapter,
                        g.backend,
                        g.surface_format,
                        g.color_space,
                        g.surface_size.0,
                        g.surface_size.1,
                        match g.hdr_active {
                            Some(true) => "ACTIF (déconseillé)",
                            Some(false) => "inactif",
                            None => "non vérifié",
                        }
                    ));
                    ui.end_row();
                }
                if let Some(e) = &s.error {
                    ui.label("Erreur");
                    ui.colored_label(Color32::LIGHT_RED, e);
                    ui.end_row();
                }
            });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Le bureau n'est interrogé sur l'écran allumé qu'une fois l'écran Envoyer ouvert (parcours simple ou
    /// outils experts) : ni à l'ouverture de l'application, ni sur un autre écran.
    #[test]
    fn the_desktop_is_asked_only_once_the_send_screen_is_open() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        static ASKED: AtomicUsize = AtomicUsize::new(0);
        for advanced in [false, true] {
            let mut g = GuiState::new(Arc::new(|| {}), 0);
            g.ask_screen = |_| {
                ASKED.fetch_add(1, Ordering::Relaxed);
            };
            g.advanced = advanced;
            g.recv.cameras = Some(Ok(vec!["Caméra de test".into()]));
            let env = Env {
                displays: &[],
                live: None,
                broadcasting: false,
                app_display: 0,
                focused: true,
            };
            let ctx = egui::Context::default();
            let mut draw = |screen: Screen| {
                g.screen = screen;
                ASKED.store(0, Ordering::Relaxed);
                let out = ctx.run_ui(egui::RawInput::default(), |ui| g.ui(ui, &env));
                out.drop_without_applying_deltas();
                ASKED.load(Ordering::Relaxed) > 0
            };
            assert!(!draw(Screen::Home), "accueil");
            assert!(!draw(Screen::Receive), "Recevoir");
            assert!(!draw(Screen::About), "À propos");
            assert!(draw(Screen::Send), "Envoyer");
        }
    }

    /// Après un arrêt, « reprend » n'est annoncé que si l'ordonnancement choisi est celui de
    /// la session ; sinon la diffusion repart du début et l'interface le dit.
    #[test]
    fn resume_label_reflects_schedule_change() {
        let joint = PolicyChoice::default();
        let p0 = PolicyChoice::P0Carousel;
        let resumes = Some("(reprend la diffusion là où elle s'était arrêtée)");
        let restarts = Some("(changement d'ordonnancement : la diffusion repart du début)");
        assert_eq!(resume_label(true, Some(joint), joint), resumes);
        assert_eq!(resume_label(true, Some(p0), p0), resumes);
        assert_eq!(resume_label(true, Some(joint), p0), restarts);
        assert_eq!(resume_label(true, Some(p0), joint), restarts);
        assert_eq!(
            resume_label(true, Some(joint), PolicyChoice::Joint { window: 32 }),
            restarts
        );
        assert_eq!(resume_label(false, Some(joint), p0), None);
        assert_eq!(resume_label(true, None, joint), None);
    }

    #[test]
    fn rates_in_kilo_octets() {
        assert_eq!(kos(None), "-");
        assert_eq!(kos(Some(259_416.18)), "259,4");
    }

    fn display(width: u32, height: u32, hz: f64, hdr: Option<bool>) -> DisplayInfo {
        DisplayInfo {
            index: 0,
            gdi_name: "ECRAN-TEST".into(),
            friendly_name: "Écran de test".into(),
            width,
            height,
            x: 0,
            y: 0,
            scale_factor: 1.0,
            primary: true,
            refresh_hz_winit: Some(hz),
            refresh_hz_exact: Some(hz),
            signal_vsync_hz: Some(hz),
            hdr_enabled: hdr,
            hdr_supported: Some(false),
            wide_color_enforced: Some(false),
            max_scale: 3,
            adapter_pci: None,
        }
    }

    /// Plan du profil par défaut : contrôles du démarrage (HDR, trame) avant toute fenêtre.
    #[test]
    fn fast_plan_checks_the_screen_before_any_window() {
        let s = || FastForm::default().resolve();
        let p = fast_plan(&display(3200, 2000, 120.0, Some(false)), s(), (3200, 2000)).unwrap();
        assert_eq!(p.settings.hold, 6);
        assert!((p.states_per_s - 20.0).abs() < 1e-9);
        assert!(p.lines.len() > 1, "une ligne par type : {:?}", p.lines);
        assert!(p.fit.as_requested());
        assert_eq!(p.fit.settings, p.settings);
        // À 60 Hz, mêmes 20 états par seconde. En 1920 × 1080, le module demandé (20) tient.
        let hd = fast_plan(&display(1920, 1080, 60.0, Some(false)), s(), (1920, 1080)).unwrap();
        assert_eq!((hd.settings.hold, hd.states_per_s), (3, 20.0));
        assert!(hd.fit.as_requested() && hd.fit.module == 20);
        // Écran 1280 × 720 : plus refusé, la trame qui tient est émise et les replis sont dits.
        let small = fast_plan(&display(1280, 720, 60.0, Some(false)), s(), (1280, 720)).unwrap();
        assert_eq!(small.fit.frame, (1264, 704));
        assert!(!small.fit.warnings.is_empty());
        // Fenêtre 960 × 540 sur l'écran 3200 × 2000.
        let w = fast_plan(&display(3200, 2000, 120.0, Some(false)), s(), (960, 540)).unwrap();
        assert_eq!(w.fit.frame, (944, 524));
        // Fenêtre trop petite : refus motivé.
        assert!(fast_plan(&display(3200, 2000, 120.0, Some(false)), s(), (400, 220)).is_err());
        let hdr = fast_plan(&display(3200, 2000, 120.0, Some(true)), s(), (3200, 2000));
        assert!(hdr.err().is_some_and(|e| e.contains("HDR")));
    }

    /// Texte affiché par une image de l'interface (formes de texte).
    fn screen_text(out: &egui::FullOutput) -> String {
        plain::shapes_text(out).join("\n")
    }

    /// Chaque écran se dessine sans fenêtre ni GPU (contexte egui hors écran), sans action
    /// déclenchée, sans réception démarrée ; l'accueil n'a plus de « Mode avancé » ; les outils
    /// experts (l'ancien mode avancé) gardent tous leurs réglages et n'affichent aucune
    /// information de réception sur l'écran Envoyer.
    #[test]
    fn screens_draw_headless_and_send_shows_no_reception_data() {
        let mut g = GuiState::new(Arc::new(|| {}), 0);
        g.recv.cameras = Some(Ok(vec!["Caméra de test".into()]));
        let displays = [display(3200, 2000, 120.0, Some(false))];
        let env = Env {
            displays: &displays,
            live: None,
            broadcasting: false,
            app_display: 0,
            focused: false,
        };
        let ctx = egui::Context::default();
        ctx.set_visuals(crate::brand::visuals());
        let frame = |g: &mut GuiState| {
            let out = ctx.run_ui(egui::RawInput::default(), |ui| g.ui(ui, &env));
            let text = screen_text(&out);
            out.drop_without_applying_deltas();
            text
        };
        let home = frame(&mut g);
        assert!(
            home.contains("Envoyer") && home.contains("Recevoir"),
            "{home}"
        );
        assert!(!home.contains("Mode avancé"), "{home}");
        assert!(home.contains("À propos"), "{home}");
        // Outils experts (activés depuis « À propos ») : l'écran Envoyer d'avant.
        g.screen = Screen::About;
        let about = frame(&mut g);
        assert!(about.contains("Outils experts"), "{about}");
        assert!(about.contains(&plain::version_line()), "{about}");
        g.advanced = true;
        g.screen = Screen::Send;
        let send = frame(&mut g);
        assert_eq!(g.effective_profile(), SendProfile::Fast);
        assert!(send.contains("Profil rapide FF1"), "{send}");
        assert!(send.contains("Démarrer l'émission plein écran"), "{send}");
        assert!(send.contains("Trame émise"), "{send}");
        assert!(send.contains("Fenêtre redimensionnable"), "{send}");
        assert!(send.contains("Programme de types"), "{send}");
        // Surface « Fenêtre » : préréglage 1280 × 720, trame et replis affichés avant
        // l'émission, aucune action déclenchée.
        g.surface_mode = SurfaceMode::Window;
        let win = frame(&mut g);
        assert!(
            win.contains("Démarrer l'émission dans une fenêtre"),
            "{win}"
        );
        assert!(win.contains("1280 × 720"), "{win}");
        assert!(win.contains("Repli"), "{win}");
        for word in ["prouvés", "Trame vue", "Fichier reçu", "Images"] {
            assert!(!win.contains(word), "{word} dans l'écran Envoyer (fenêtre)");
        }
        g.window_preset = None;
        g.window_free = (100, 100);
        assert_eq!(g.window_size(), FREE_MIN);
        g.window_preset = Some(0);
        g.surface_mode = SurfaceMode::FullScreen;
        for word in ["prouvés", "Trame vue", "Fichier reçu", "Images"] {
            assert!(!send.contains(word), "{word} dans l'écran Envoyer");
        }
        g.profile = SendProfile::P0;
        let p0 = frame(&mut g);
        assert!(p0.contains("Démarrer la diffusion plein écran"), "{p0}");
        g.screen = Screen::Receive;
        let recv = frame(&mut g);
        assert!(recv.contains("Démarrer la réception"), "{recv}");
        assert!(recv.contains("Seuil de pureté"), "{recv}");
        // Outils experts désactivés : le profil P0 choisi n'est plus émis, le parcours simple
        // émet le profil par défaut.
        g.advanced = false;
        assert_eq!(g.effective_profile(), SendProfile::Fast);
        assert_eq!(g.fast_settings(), FastForm::default().resolve());
        assert!(g.actions.is_empty());
        assert!(!g.recv.running());
    }

    /// Refus attendu du contrôle du parcours simple.
    fn refused(r: Result<(usize, SurfaceMode, FastPlan), Problem>) -> Problem {
        match r {
            Err(e) => e,
            Ok(_) => panic!("refus attendu"),
        }
    }

    /// Choix automatiques du parcours simple : l'écran de la fenêtre de l'application (repli :
    /// principal, puis premier), plein écran sur l'écran entier, réglages par défaut passés par
    /// la règle ; outils experts : les choix de l'utilisateur.
    #[test]
    fn simple_path_decides_screen_surface_and_settings() {
        let mut a = display(1280, 720, 60.0, Some(false));
        a.gdi_name = "A".into();
        a.primary = false;
        let mut b = display(3200, 2000, 120.0, Some(false));
        b.index = 1;
        b.gdi_name = "B".into();
        let both = [a.clone(), b.clone()];
        assert_eq!(crate::displays::auto_display(&both, Some("A")), 0);
        assert_eq!(crate::displays::auto_display(&both, Some("B")), 1);
        assert_eq!(crate::displays::auto_display(&both, Some("C")), 1);
        assert_eq!(crate::displays::auto_display(&both, None), 1);
        assert_eq!(crate::displays::auto_display(&[], None), 0);
        let s = || FastForm::default().resolve();
        let (i, mode, p) = simple_check(&both, 1, s()).unwrap();
        assert_eq!((i, mode), (1, SurfaceMode::FullScreen));
        assert!(p.fit.as_requested());
        // Écran 1280 × 720 : la trame qui tient, sans rien demander.
        let (i, _, p) = simple_check(&both, 0, s()).unwrap();
        assert_eq!((i, p.fit.frame), (0, (1264, 704)));
        assert!(!p.fit.warnings.is_empty());
        // Refus en langage courant.
        let mut hdr = b.clone();
        hdr.hdr_enabled = Some(true);
        let e = refused(simple_check(&[hdr], 1, s()));
        assert_eq!(e.text, plain::SCREEN_HDR);
        assert!(e.detail.contains("HDR"));
        let mut unknown = b.clone();
        unknown.refresh_hz_exact = None;
        unknown.refresh_hz_winit = None;
        let e = refused(simple_check(&[unknown], 1, s()));
        assert_eq!(e.text, plain::SCREEN_UNKNOWN);
        let tiny = display(400, 220, 60.0, Some(false));
        let e = refused(simple_check(&[tiny], 0, s()));
        assert_eq!(e.text, plain::SCREEN_TOO_SMALL);
        assert_eq!(refused(simple_check(&[], 0, s())).text, plain::NO_SCREEN);
        // Cible de l'émission : automatique hors outils experts, choisie sinon.
        let mut g = GuiState::new(Arc::new(|| {}), 0);
        g.display_idx = 0;
        g.surface_mode = SurfaceMode::Window;
        assert_eq!(
            g.send_target(&both, 1),
            Some((1, SurfaceMode::FullScreen, (3200, 2000)))
        );
        g.advanced = true;
        assert_eq!(
            g.send_target(&both, 1),
            Some((0, SurfaceMode::Window, WINDOW_PRESETS[0]))
        );
        // Le clic « Recevoir » arme la réception dans le parcours simple seulement.
        g.recv.cameras = Some(Ok(vec!["Caméra de test".into()]));
        g.go_receive();
        assert!(!g.recv.auto_start);
        g.advanced = false;
        g.go_receive();
        assert!(g.recv.auto_start && g.screen == Screen::Receive);
        g.recv.auto_start = false;
        assert!(!g.recv.running());
    }

    /// Fichier temporaire sous le répertoire cible (jamais dans le dépôt), supprimé à la fin.
    struct Tmp(PathBuf);

    impl Drop for Tmp {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    /// Parcours simple : chaque écran et chaque état, dessinés hors écran, n'emploient aucun
    /// mot interdit (hors « Détails », replié) ni le mot « prototype » ; les textes sont
    /// imprimés (liste du rendu).
    #[test]
    fn simple_path_screens_use_plain_words() {
        let dir = std::env::current_exe()
            .unwrap()
            .parent()
            .unwrap()
            .join(format!("vq-winsimple-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let tmp = Tmp(dir);
        let file = tmp.0.join("photo-vacances.jpg");
        std::fs::write(&file, vec![7u8; 1_900_000]).unwrap();

        let mut g = GuiState::new(Arc::new(|| {}), 0);
        // Accord lu et écrit dans le répertoire de test, jamais dans le dossier de données réel.
        g.consent = Consent::load(Some(tmp.0.join("accord.txt")));
        g.recv.cameras = Some(Ok(vec!["Caméra de test".into()]));
        let good = [display(3200, 2000, 120.0, Some(false))];
        let ctx = egui::Context::default();
        ctx.set_visuals(crate::brand::visuals());
        let focus = std::cell::Cell::new(true);
        let draw =
            |g: &mut GuiState, displays: &[DisplayInfo], live: Option<LiveStats>, name: &str| {
                let env = Env {
                    displays,
                    broadcasting: live.is_some(),
                    live,
                    app_display: 0,
                    focused: focus.get(),
                };
                let out = ctx.run_ui(egui::RawInput::default(), |ui| g.ui(ui, &env));
                let texts = plain::shapes_text(&out);
                out.drop_without_applying_deltas();
                println!("== {name}");
                for t in &texts {
                    println!("   {t}");
                }
                plain::assert_plain(&texts, name);
                // Application publiée : aucun écran du parcours simple ne la présente comme un
                // prototype (« Prototype de recherche. » retiré de l'écran À propos, IND-I2-24).
                for t in &texts {
                    assert!(!t.to_lowercase().contains("prototype"), "{name} : {t}");
                }
                texts.join("\n")
            };
        let t = draw(&mut g, &good, None, "Accueil");
        assert!(t.contains(plain::SEND), "{t}");
        // Sans capture pour ce système (macOS), l'accueil le dit au lieu de promettre la caméra.
        assert_eq!(
            t.contains(plain::RECEIVE_HINT),
            crate::system::FAMILY != crate::folders::Family::MacOs,
            "{t}"
        );
        assert!(t.contains(plain::ABOUT), "{t}");
        g.screen = Screen::About;
        let t = draw(&mut g, &good, None, "À propos (accord pas encore donné)");
        assert!(
            t.contains(plain::EXPERT_TOOLS) && t.contains(&plain::version_line()),
            "{t}"
        );
        assert!(t.contains(plain::CONSENT_MISSING), "{t}");
        g.screen = Screen::Send;
        let t = draw(&mut g, &good, None, "Envoyer : choisir un fichier");
        assert!(
            t.contains(plain::CHOOSE_FILE) && t.contains(plain::DROP_HINT),
            "{t}"
        );
        g.message = Some((true, "lecture : accès refusé (os error 5)".into()));
        let t = draw(&mut g, &good, None, "Envoyer : fichier illisible");
        assert!(
            t.contains(plain::PREP_FAILED) && t.contains(plain::DETAILS),
            "{t}"
        );
        assert!(!t.contains("os error"), "{t}");
        g.open_file(file.clone());
        let t = draw(&mut g, &good, None, "Envoyer : préparation");
        assert!(
            t.contains(plain::PREPARING) && t.contains(plain::CANCEL),
            "{t}"
        );
        assert!(t.contains("photo-vacances.jpg"), "{t}");
        let t0 = std::time::Instant::now();
        while g.ready.is_none() {
            assert!(t0.elapsed().as_secs() < 120, "préparation trop longue");
            std::thread::sleep(std::time::Duration::from_millis(20));
            g.poll();
        }
        assert_eq!(
            g.countdown,
            Countdown::Armed,
            "fichier choisi : rien d'autre à faire"
        );
        // Première émission sur ce poste : l'avertissement, validé une fois.
        let t = draw(&mut g, &good, None, "Envoyer : première émission");
        for w in [
            plain::FLICKER_WARNING,
            plain::FLICKER_ONCE,
            plain::UNDERSTOOD,
            plain::CANCEL,
            plain::WHERE_FULL_SCREEN,
            plain::DETAILS,
            "Durée estimée : au moins 5 s",
            "photo-vacances.jpg (1,9 Mo)",
        ] {
            assert!(t.contains(w), "{w} absent : {t}");
        }
        assert_eq!(
            t.contains(plain::SCREEN_MAY_SLEEP),
            crate::system::screen_may_sleep(),
            "{t}"
        );
        assert!(!t.contains("Mode avancé") && !t.contains("Surface"), "{t}");
        assert_eq!(g.countdown, Countdown::Armed);
        g.consent.accept().unwrap();
        // Fenêtre au second plan : le compte à rebours attend.
        focus.set(false);
        let t = draw(&mut g, &good, None, "Envoyer : fenêtre au second plan");
        assert!(t.contains(plain::CLICK_TO_START), "{t}");
        assert_eq!(g.countdown, Countdown::Armed);
        focus.set(true);
        let t = draw(&mut g, &good, None, "Envoyer : compte à rebours");
        for w in [plain::FLICKER_SOON, "Démarrage dans 3 s", plain::CANCEL] {
            assert!(t.contains(w), "{w} absent : {t}");
        }
        assert!(matches!(g.countdown, Countdown::Running(_)));
        assert!(
            !t.contains(plain::FLICKER_WARNING),
            "avertissement déjà validé : {t}"
        );
        focus.set(false);
        let t = draw(&mut g, &good, None, "Envoyer : compte à rebours interrompu");
        assert!(
            t.contains(plain::COUNTDOWN_INTERRUPTED) && t.contains(plain::START),
            "{t}"
        );
        assert_eq!(g.countdown, Countdown::Interrupted);
        focus.set(true);
        let mut hdr = good[0].clone();
        hdr.hdr_enabled = Some(true);
        let t = draw(&mut g, &[hdr], None, "Envoyer : écran HDR");
        assert!(
            t.contains(plain::SCREEN_HDR) && t.contains(plain::RETRY),
            "{t}"
        );
        let mut unknown = good[0].clone();
        unknown.refresh_hz_exact = None;
        unknown.refresh_hz_winit = None;
        let t = draw(&mut g, &[unknown], None, "Envoyer : écran illisible");
        assert!(t.contains(plain::SCREEN_UNKNOWN), "{t}");
        let tiny = [display(400, 220, 60.0, Some(false))];
        let t = draw(&mut g, &tiny, None, "Envoyer : écran trop petit");
        assert!(t.contains(plain::SCREEN_TOO_SMALL), "{t}");
        let t = draw(&mut g, &[], None, "Envoyer : aucun écran");
        assert!(t.contains(plain::NO_SCREEN), "{t}");
        let small = [display(1280, 720, 60.0, Some(false))];
        let t = draw(
            &mut g,
            &small,
            None,
            "Envoyer : petit écran (trame qui tient)",
        );
        assert!(
            t.contains(plain::WHERE_FULL_SCREEN) && !t.contains("Repli"),
            "{t}"
        );
        g.message = Some((true, "fenêtre plein écran : échec de création".into()));
        let t = draw(&mut g, &good, None, "Envoyer : démarrage impossible");
        assert!(t.contains(plain::START_FAILED), "{t}");
        g.message = None;
        g.screen = Screen::About;
        let t = draw(&mut g, &good, None, "À propos (accord donné)");
        assert!(
            t.contains(plain::CONSENT_GIVEN) && t.contains(plain::CONSENT_REVOKE),
            "{t}"
        );
        g.screen = Screen::Send;
        // Émission en cours (sans fenêtre : état publié simulé).
        g.fast_result = Some(Arc::new(Mutex::new(None)));
        let live = LiveStats {
            elapsed_s: 12.4,
            ..LiveStats::default()
        };
        let t = draw(
            &mut g,
            &good,
            Some(live.clone()),
            "Envoyer : émission en cours",
        );
        for w in [
            plain::SENDING,
            plain::INSTRUCTION,
            plain::STOP,
            plain::ESC_HINT,
            "Durée estimée : au moins",
        ] {
            assert!(t.contains(w), "{w} absent : {t}");
        }
        for w in ["prouvés", "Images", "Réception", "Visez"] {
            assert!(!t.contains(w), "{w} : l'émetteur est aveugle : {t}");
        }
        g.screen = Screen::Home;
        let t = draw(&mut g, &good, Some(live), "Accueil : émission en cours");
        assert!(t.contains(plain::HOME_SENDING), "{t}");
        g.screen = Screen::Send;
        // Fin d'émission (bilan absent ici : NOT RUN sans fenêtre).
        g.fast_result = None;
        g.on_fast_end(None, None);
        let t = draw(&mut g, &good, None, "Envoyer : émission arrêtée");
        for w in [
            plain::SEND_STOPPED,
            plain::SEND_AGAIN,
            plain::FINISH,
            plain::NO_RECEIPT,
        ] {
            assert!(t.contains(w), "{w} absent : {t}");
        }
        assert!(!t.contains(plain::SEND_PROBLEM), "{t}");
        g.message = Some((
            true,
            "Émission arrêtée : périphérique graphique perdu".into(),
        ));
        let t = draw(&mut g, &good, None, "Envoyer : émission interrompue");
        assert!(t.contains(plain::SEND_PROBLEM), "{t}");
        g.finish_send();
        assert!(g.ready.is_none() && g.prep.is_none() && g.screen == Screen::Home);
        // Recevoir ouvert sans le clic « Recevoir » : rien ne démarre.
        g.screen = Screen::Receive;
        let t = draw(&mut g, &good, None, "Recevoir : au repos");
        assert!(
            t.contains(plain::RECEIVE_IDLE) && t.contains(plain::START),
            "{t}"
        );
        assert!(g.actions.is_empty(), "{:?}", g.actions);
        assert!(!g.recv.running());
    }

    /// « Zéro appui » (décision du propriétaire du 2026-12-13) : première fois (accord exigé),
    /// fois suivantes (compte à rebours de 3 s puis émission demandée), annulation, perte du
    /// premier plan, accord retiré.
    #[test]
    fn countdown_starts_the_emission_without_any_press() {
        use std::time::{Duration, Instant};
        let d = crate::consent::tests::tmp("rebours");
        let mut g = GuiState::new(Arc::new(|| {}), 0);
        g.consent = Consent::load(Some(d.0.join("accord.txt")));
        let t0 = Instant::now();
        // Première fois : rien ne démarre sans « J'ai compris ».
        g.countdown = Countdown::Armed;
        assert_eq!(g.tick_countdown(t0, true, true), None);
        assert_eq!(g.countdown, Countdown::Armed);
        g.consent.accept().unwrap();
        // Fois suivantes : 3, 2, 1, puis l'émission est demandée, une seule fois.
        assert_eq!(g.tick_countdown(t0, true, true), Some(3));
        assert_eq!(
            g.tick_countdown(t0 + Duration::from_millis(900), true, true),
            Some(3)
        );
        assert_eq!(
            g.tick_countdown(t0 + Duration::from_millis(1500), true, true),
            Some(2)
        );
        assert_eq!(
            g.tick_countdown(t0 + Duration::from_millis(2999), true, true),
            Some(1)
        );
        assert!(g.actions.is_empty());
        assert_eq!(g.tick_countdown(t0 + COUNTDOWN, true, true), None);
        assert_eq!(g.actions, vec![Action::StartFast]);
        assert_eq!(g.countdown, Countdown::Off);
        assert_eq!(g.tick_countdown(t0 + COUNTDOWN * 2, true, true), None);
        assert_eq!(g.actions.len(), 1, "une seule demande");
        g.actions.clear();
        // Fenêtre au second plan : rien ne démarre ; perdu en cours : interrompu.
        g.countdown = Countdown::Armed;
        assert_eq!(g.tick_countdown(t0, false, true), None);
        assert_eq!(g.countdown, Countdown::Armed);
        assert_eq!(g.tick_countdown(t0, true, true), Some(3));
        assert_eq!(
            g.tick_countdown(t0 + Duration::from_secs(1), false, true),
            None
        );
        assert_eq!(g.countdown, Countdown::Interrupted);
        assert_eq!(
            g.tick_countdown(t0 + Duration::from_secs(9), true, true),
            None
        );
        assert!(g.actions.is_empty(), "interrompu : jamais relancé seul");
        // Rien de prêt (écran refusé, réception en cours) : attend.
        g.countdown = Countdown::Armed;
        assert_eq!(g.tick_countdown(t0, true, false), None);
        assert_eq!(g.countdown, Countdown::Armed);
        // Annuler : rien n'est émis, retour au choix du fichier.
        assert_eq!(g.tick_countdown(t0, true, true), Some(3));
        g.screen = Screen::Send;
        g.cancel_send();
        assert_eq!(g.countdown, Countdown::Off);
        assert!(g.ready.is_none() && g.screen == Screen::Send);
        assert_eq!(g.tick_countdown(t0 + COUNTDOWN, true, true), None);
        assert!(g.actions.is_empty());
        // Accord retiré pendant le compte à rebours : il revient à l'attente de l'accord.
        g.countdown = Countdown::Armed;
        assert_eq!(g.tick_countdown(t0, true, true), Some(3));
        g.consent.revoke().unwrap();
        assert_eq!(g.tick_countdown(t0 + COUNTDOWN, true, true), None);
        assert_eq!(g.countdown, Countdown::Armed);
        assert!(g.actions.is_empty());
        // Quitter l'écran Envoyer interrompt un compte à rebours.
        g.consent.accept().unwrap();
        assert_eq!(g.tick_countdown(Instant::now(), true, true), Some(3));
        g.screen = Screen::Home;
        let displays = [display(3200, 2000, 120.0, Some(false))];
        let env = Env {
            displays: &displays,
            live: None,
            broadcasting: false,
            app_display: 0,
            focused: true,
        };
        let ctx = egui::Context::default();
        let out = ctx.run_ui(egui::RawInput::default(), |ui| g.ui(ui, &env));
        out.drop_without_applying_deltas();
        assert_eq!(g.countdown, Countdown::Interrupted);
        assert!(g.actions.is_empty());
    }

    /// L'infobulle ne promet plus la suppression de l'attente finale.
    #[test]
    fn joint_hover_states_the_next_round_wait() {
        assert!(!JOINT_HOVER.contains("n'attend plus"));
        assert!(JOINT_HOVER.contains("attend le tour suivant"));
    }

    /// Images de l'écran de fin « Texte reçu » / « Lien reçu » (et de l'écran d'un fichier, pour
    /// comparaison), dessinées par le vrai rendu de l'application (egui sur wgpu, moteur du
    /// système : DirectX 12 sous Windows, Vulkan sous Linux, Metal sous macOS)
    /// dans une texture HORS ÉCRAN puis écrites en PNG : aucune fenêtre, aucune caméra, aucune
    /// émission ; rien n'est copié ni ouvert (gestes espions). Ignoré par défaut :
    /// `VQ_ECRAN_FIN_DIR=<dossier> cargo test -p vorqalux-desktop --bin vorqalux
    /// end_screens_render_to_png -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn end_screens_render_to_png() {
        use crate::received::{Content, Spy};
        use vorqalux_rx::delivered::classify_delivered;

        let dir = PathBuf::from(std::env::var("VQ_ECRAN_FIN_DIR").expect("VQ_ECRAN_FIN_DIR"));
        std::fs::create_dir_all(&dir).unwrap();
        let _turn = crate::gpu::tests::turn();
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
            backends: crate::system::GRAPHICS,
            ..wgpu::InstanceDescriptor::new_without_display_handle()
        });
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::LowPower,
            ..Default::default()
        }))
        .expect("carte graphique utilisable par le moteur du système");
        let (device, queue) =
            pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default()))
                .expect("périphérique");
        let format = wgpu::TextureFormat::Rgba8Unorm;
        // Fenêtre de l'application : 980 × 820 points ; échelle 1,25 (écran courant).
        let (pw, ph, ppp) = (980.0f32, 820.0f32, 1.25f32);
        let (w, h) = ((pw * ppp) as u32, (ph * ppp) as u32);

        let outcome = |name: &str, size: u64| vq_webcam_rx::rx::RunOutcome {
            code: 0,
            verdict: String::new(),
            stop_reason: String::new(),
            file: Some(vq_webcam_rx::rx::Delivered {
                path: PathBuf::from("Téléchargements").join("VORQALUX").join(name),
                safe_name: name.into(),
                size,
                sha256: "ab".repeat(32),
                manifest_sha256: "ab".repeat(32),
                manifest_ok: true,
                expected_ok: None,
            }),
            bilan: PathBuf::from("bilan.json"),
            capture_error: None,
            time_to_file_s: Some(4.0),
            ruler_purity: 0.7,
            images: 120,
            lost: 0,
            fps_measured: Some(30.0),
            status: "PASS".into(),
        };
        let core = |name: &str, b: &[u8]| Content::from_core(classify_delivered(name, b));
        let lorem = "Bonjour, voici les notes de la réunion de ce matin. ".repeat(600);
        let long_url = format!(
            "https://exemple.example/chemin/{}?q={}#fin",
            "segment-".repeat(60),
            "valeur%20".repeat(120)
        );
        // Bouton cliqué avant l'image, et réponse du système simulé.
        type Click = Option<(&'static str, bool)>;
        let cases: Vec<(&str, &str, Content, Click)> = vec![
            (
                "texte_court",
                "partage.txt",
                core(
                    "partage.txt",
                    "Rendez-vous demain à 18 h devant la gare.\nN'oublie pas les clés !\n"
                        .as_bytes(),
                ),
                None,
            ),
            (
                "texte_long",
                "notes-reunion.txt",
                core("notes-reunion.txt", lorem.as_bytes()),
                None,
            ),
            (
                "texte_caracteres_caches",
                "partage.txt",
                core(
                    "partage.txt",
                    "Facture\u{202E}fdp.exe\u{200B} ; famille 👨\u{200D}👩\u{200D}👧 ; \
                     étiquette\u{E0041}\u{E0042} ; fin de ligne seule\rici\n"
                        .as_bytes(),
                ),
                None,
            ),
            (
                "texte_avant_copier",
                "partage.txt",
                core("partage.txt", "Code de la porte : 4821B\n".as_bytes()),
                None,
            ),
            (
                "texte_apres_copier",
                "partage.txt",
                core("partage.txt", "Code de la porte : 4821B\n".as_bytes()),
                Some((plain::COPY, true)),
            ),
            (
                "texte_copie_impossible",
                "partage.txt",
                core("partage.txt", "Code de la porte : 4821B\n".as_bytes()),
                Some((plain::COPY, false)),
            ),
            (
                "lien_avant_copier",
                "partage.txt",
                core("partage.txt", b"https://example.com/"),
                None,
            ),
            (
                "lien_apres_copier",
                "partage.txt",
                core("partage.txt", b"https://example.com/"),
                Some((plain::COPY_ADDRESS, true)),
            ),
            (
                "lien",
                "Exemple de page.txt",
                core(
                    "Exemple de page.txt",
                    b"https://www.example.com/articles/2026/lumiere?ref=partage#haut\n",
                ),
                None,
            ),
            (
                "lien_hote_majuscule",
                "partage.txt",
                core("partage.txt", b"https://www.exampIe.com/Page\n"),
                None,
            ),
            (
                "lien_long",
                "partage.txt",
                core("partage.txt", long_url.as_bytes()),
                None,
            ),
            (
                "lien_non_ouvert",
                "partage.txt",
                core("partage.txt", b"https://example.com/"),
                Some((plain::OPEN_LINK, false)),
            ),
            (
                "fichier_ordinaire",
                "photo-vacances.jpg",
                Content::File,
                None,
            ),
        ];
        let mut renderer =
            egui_wgpu::Renderer::new(&device, format, egui_wgpu::RendererOptions::default());
        for (file, name, content, clicked) in cases {
            if file != "fichier_ordinaire" {
                assert!(!content.is_file(), "{file} : {content:?}");
            }
            let spy = Spy::new(clicked.is_none_or(|c| c.1));
            let mut g = GuiState::new(Arc::new(|| {}), 0);
            g.screen = Screen::Receive;
            g.recv.cameras = Some(Ok(vec!["Caméra intégrée".into()]));
            g.recv.gestures = Box::new(spy.clone());
            let size = match &content {
                Content::Text { text, .. } => text.len() as u64,
                Content::Link { url, .. } => url.len() as u64 + 1,
                Content::File => 1_900_000,
            };
            g.recv.last = Some(Ok(outcome(name, size)));
            g.recv.content = content;
            let ctx = egui::Context::default();
            ctx.set_visuals(crate::brand::visuals());
            let displays = [display(1920, 1080, 60.0, Some(false))];
            let env = Env {
                displays: &displays,
                broadcasting: false,
                live: None,
                app_display: 0,
                focused: true,
            };
            let mut raw = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(pw, ph),
                )),
                ..Default::default()
            };
            raw.viewports.insert(
                egui::ViewportId::ROOT,
                egui::ViewportInfo {
                    native_pixels_per_point: Some(ppp),
                    ..Default::default()
                },
            );
            let mut last = None;
            let mut texts = Vec::new();
            let mut center = None;
            for t in 0..6 {
                // Une image par seconde (horloge d'egui) : boutons actifs dès la deuxième ; clic
                // aux images 3 et 4, suite du geste sur la dernière, souris hors des boutons.
                raw.time = Some(f64::from(t));
                let press = |pos, pressed| egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: egui::Modifiers::NONE,
                };
                raw.events = match (t, center) {
                    (2, Some(p)) => vec![egui::Event::PointerMoved(p)],
                    (3, Some(p)) => vec![press(p, true), press(p, false)],
                    (4, Some(_)) => vec![egui::Event::PointerGone],
                    _ => Vec::new(),
                };
                let mut out = ctx.run_ui(raw.clone(), |ui| g.ui(ui, &env));
                for (id, deltas) in out.textures_delta.set.drain() {
                    for d in deltas {
                        renderer.update_texture(&device, &queue, id, &d);
                    }
                }
                texts = plain::shapes_text(&out);
                if let (None, Some((label, _))) = (center, clicked) {
                    center = out.shapes.iter().find_map(|c| match &c.shape {
                        egui::Shape::Text(s) if s.galley.text() == label => {
                            Some(c.shape.visual_bounding_rect().center())
                        }
                        _ => None,
                    });
                }
                let prims = ctx.tessellate(std::mem::take(&mut out.shapes), out.pixels_per_point);
                // Textures à libérer : gardées (essai court ; egui les libère après l'affichage).
                last = Some((prims, out.pixels_per_point));
            }
            let calls = usize::from(clicked.is_some());
            assert_eq!(spy.calls().len(), calls, "{file} : {:?}", spy.calls());
            let (prims, ppp_out) = last.unwrap();
            let target = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("vq-ecran-fin"),
                size: wgpu::Extent3d {
                    width: w,
                    height: h,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
                view_formats: &[],
            });
            let view = target.create_view(&wgpu::TextureViewDescriptor::default());
            let screen = egui_wgpu::ScreenDescriptor {
                size_in_pixels: [w, h],
                pixels_per_point: ppp_out,
            };
            let mut encoder =
                device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: None });
            let extra = renderer.update_buffers(&device, &queue, &mut encoder, &prims, &screen);
            {
                let pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("vq-ecran-fin"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &view,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    depth_stencil_attachment: None,
                    timestamp_writes: None,
                    occlusion_query_set: None,
                    multiview_mask: None,
                });
                renderer.render(&mut pass.forget_lifetime(), &prims, &screen);
            }
            let row = w * 4;
            let padded = row.div_ceil(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT)
                * wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
            let readback = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("vq-ecran-fin-lecture"),
                size: u64::from(padded) * u64::from(h),
                usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                mapped_at_creation: false,
            });
            encoder.copy_texture_to_buffer(
                wgpu::TexelCopyTextureInfo {
                    texture: &target,
                    mip_level: 0,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                wgpu::TexelCopyBufferInfo {
                    buffer: &readback,
                    layout: wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(padded),
                        rows_per_image: Some(h),
                    },
                },
                wgpu::Extent3d {
                    width: w,
                    height: h,
                    depth_or_array_layers: 1,
                },
            );
            queue.submit(extra.into_iter().chain([encoder.finish()]));
            let slice = readback.slice(..);
            slice.map_async(wgpu::MapMode::Read, |_| {});
            let _ = device.poll(wgpu::PollType::wait_indefinitely());
            let data = slice.get_mapped_range().expect("lecture du tampon GPU");
            let mut rgba = Vec::with_capacity((row * h) as usize);
            for y in 0..h as usize {
                let start = y * padded as usize;
                rgba.extend_from_slice(&data[start..start + row as usize]);
            }
            drop(data);
            readback.unmap();
            let path = dir.join(format!("{file}.png"));
            let mut enc = png::Encoder::new(
                std::io::BufWriter::new(std::fs::File::create(&path).unwrap()),
                w,
                h,
            );
            enc.set_color(png::ColorType::Rgba);
            enc.set_depth(png::BitDepth::Eight);
            enc.write_header().unwrap().write_image_data(&rgba).unwrap();
            println!("== {} ({w} × {h})", path.display());
            for t in &texts {
                let shown: String = t.chars().take(160).collect();
                println!("   {shown}");
            }
        }
    }
}
