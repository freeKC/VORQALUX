//! Interface graphique : accueil Envoyer / Recevoir (kit graphique de la charte, `brand`), écran
//! Envoyer, écran Recevoir (`recv`), et « Mode avancé » pour les paramètres scientifiques.
//!
//! Écran Envoyer, trois zones (DOSSIER §9) : (a) fichier : zone de dépôt + « Choisir un
//! fichier » ; (b) préparation en thread de fond (progression réelle, annulation, empreintes,
//! géométrie) ; (c) émission. Parcours simple : profil rapide FF1-H des séances physiques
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
use crate::displays::DisplayInfo;
use crate::fast_form::{FastForm, DEFAULT_PROFILE_TEXT};
use crate::fast_settings::FastSettings;
use crate::fast_window::FastWindowOutcome;
use crate::prepare::{FileInfo, PrepJob};
use crate::recv::RecvState;
use crate::window_surface::{
    plan, type_lines, SurfaceLive, SurfaceMode, Target, FREE_MAX, FREE_MIN, WINDOW_PRESETS,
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

/// Écran affiché.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    Home,
    Send,
    Receive,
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
    /// Réglages demandés (profil des séances ou Mode avancé).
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
    settings: Result<FastSettings, String>,
    size: (u32, u32),
) -> Result<FastPlan, String> {
    let settings = settings?;
    let fit = plan(
        &Target {
            size,
            display: d.clone(),
        },
        &settings,
    )?;
    let mut lines = vec![fit.summary()];
    lines.extend(type_lines(&fit));
    Ok(FastPlan {
        hz: fit.hz,
        states_per_s: fit.states_per_s,
        settings,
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
    pub picked: Arc<Mutex<Option<Option<PathBuf>>>>,
    pub actions: Vec<Action>,
    pub last_end: Option<LiveStats>,
    pub vrr: Option<bool>,
    /// Écran affiché.
    pub screen: Screen,
    /// Mode avancé (paramètres scientifiques).
    pub advanced: bool,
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
    wake: Arc<dyn Fn() + Send + Sync>,
}

/// Données externes nécessaires au dessin.
pub struct Env<'a> {
    pub displays: &'a [DisplayInfo],
    pub live: Option<LiveStats>,
    pub broadcasting: bool,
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
            actions: Vec::new(),
            last_end: None,
            vrr: crate::win32::vrr_user_setting(),
            screen: Screen::Home,
            advanced: false,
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

    /// Réglages du profil rapide : ceux des séances hors mode avancé, ceux du formulaire sinon.
    pub fn fast_settings(&self) -> Result<FastSettings, String> {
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
        self.last_end = None;
    }

    /// Avance les travaux de fond (préparation, dialogue de fichier).
    pub fn poll(&mut self) {
        // Réception : issue relevée même si l'écran Recevoir n'est pas affiché.
        self.recv.poll();
        let picked = self.picked.lock().ok().and_then(|mut p| p.take());
        if let Some(choice) = picked {
            self.picking = false;
            if let Some(path) = choice {
                self.open_file(path);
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
                        })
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

    pub fn ui(&mut self, ui: &mut egui::Ui, env: &Env<'_>) {
        ui.painter()
            .rect_filled(ui.max_rect(), 0.0, brand::DEEP_SPACE);
        egui::Frame::new().inner_margin(16).show(ui, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                self.header(ui, env);
                ui.add_space(8.0);
                match self.screen {
                    Screen::Home => self.home(ui, env),
                    Screen::Send => self.send_screen(ui, env),
                    Screen::Receive => {
                        let advanced = self.advanced;
                        ui.heading(RichText::new("Recevoir").strong().color(Color32::WHITE));
                        self.recv.ui(ui, advanced, env.broadcasting);
                    }
                }
                if self.screen != Screen::Receive {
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

    /// Bandeau : symbole, nom, navigation, mode avancé (figé pendant une émission ou une
    /// réception).
    fn header(&mut self, ui: &mut egui::Ui, env: &Env<'_>) {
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
            ui.selectable_value(&mut self.screen, Screen::Send, "Envoyer");
            ui.selectable_value(&mut self.screen, Screen::Receive, "Recevoir");
            ui.separator();
            let busy = env.broadcasting || self.recv.running();
            ui.add_enabled(
                !busy,
                egui::Checkbox::new(&mut self.advanced, "Mode avancé"),
            )
            .on_hover_text("Paramètres scientifiques : profils, trame, capture.");
        });
        ui.separator();
    }

    /// Accueil : deux actions, Envoyer et Recevoir.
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
                RichText::new("Les données voyagent par la lumière.")
                    .size(16.0)
                    .color(brand::PHOTON_BLUE),
            );
            ui.add_space(24.0);
            let big = |t: &str| {
                egui::Button::new(RichText::new(t).size(22.0).strong())
                    .min_size(egui::Vec2::new(240.0, 60.0))
            };
            if ui.add(big("Envoyer")).clicked() {
                self.screen = Screen::Send;
            }
            ui.label(
                RichText::new("Un fichier, affiché sur cet écran pour une caméra.")
                    .color(brand::MUTED_DARK),
            );
            ui.add_space(12.0);
            if ui.add(big("Recevoir")).clicked() {
                self.screen = Screen::Receive;
            }
            ui.label(
                RichText::new("Un fichier, filmé par une webcam de cet ordinateur.")
                    .color(brand::MUTED_DARK),
            );
            ui.add_space(20.0);
            let busy = env.broadcasting || self.recv.running();
            ui.add_enabled(
                !busy,
                egui::Checkbox::new(
                    &mut self.advanced,
                    "Mode avancé : paramètres scientifiques (profils, trame, capture)",
                ),
            );
            ui.add_space(8.0);
            ui.small(
                RichText::new(
                    "Aucun réseau, aucun retour : l'émetteur ne sait jamais ce qui a été reçu.",
                )
                .color(brand::MUTED_DARK),
            );
            if env.broadcasting {
                ui.colored_label(
                    brand::WARNING,
                    "Émission en cours : Échap l'arrête immédiatement.",
                );
            }
        });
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
                    for w in &p.fit.warnings {
                        ui.colored_label(brand::WARNING, format!("Repli : {w}"));
                    }
                    if window && (size.0 > d.width || size.1 > d.height) {
                        ui.colored_label(
                            brand::WARNING,
                            "Fenêtre plus grande que l'écran : Windows la réduira ; la trame \
                             suivra la zone cliente réelle.",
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
        // Écran 1280 × 720 : plus refusé, la trame qui tient est émise et les replis sont dits.
        let small = fast_plan(&display(1280, 720, 60.0, Some(false)), s(), (1280, 720)).unwrap();
        assert_eq!(small.fit.frame, (1280, 720));
        assert!(!small.fit.warnings.is_empty());
        // Fenêtre 960 × 540 sur l'écran 3200 × 2000.
        let w = fast_plan(&display(3200, 2000, 120.0, Some(false)), s(), (960, 540)).unwrap();
        assert_eq!(w.fit.frame, (960, 540));
        // Fenêtre trop petite : refus motivé.
        assert!(fast_plan(&display(3200, 2000, 120.0, Some(false)), s(), (400, 220)).is_err());
        let hdr = fast_plan(&display(3200, 2000, 120.0, Some(true)), s(), (3200, 2000));
        assert!(hdr.err().is_some_and(|e| e.contains("HDR")));
    }

    /// Texte affiché par une image de l'interface (formes de texte).
    fn screen_text(out: &egui::FullOutput) -> String {
        out.shapes
            .iter()
            .filter_map(|c| match &c.shape {
                egui::Shape::Text(t) => Some(t.galley.text().to_string()),
                _ => None,
            })
            .collect::<Vec<_>>()
            .join(
                "
",
            )
    }

    /// Chaque écran se dessine sans fenêtre ni GPU (contexte egui hors écran), sans action
    /// déclenchée, sans réception démarrée ; le parcours simple d'Envoyer est le profil rapide et
    /// n'affiche aucune information de réception.
    #[test]
    fn screens_draw_headless_and_send_shows_no_reception_data() {
        let mut g = GuiState::new(Arc::new(|| {}), 0);
        g.recv.cameras = Some(Ok(vec!["Caméra de test".into()]));
        let displays = [display(3200, 2000, 120.0, Some(false))];
        let env = Env {
            displays: &displays,
            live: None,
            broadcasting: false,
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
        assert!(home.contains("Mode avancé"), "{home}");
        g.screen = Screen::Send;
        let send = frame(&mut g);
        assert_eq!(g.effective_profile(), SendProfile::Fast);
        assert!(send.contains("Profil rapide FF1-H"), "{send}");
        assert!(send.contains("Démarrer l'émission plein écran"), "{send}");
        assert!(send.contains("Trame émise"), "{send}");
        assert!(send.contains("Fenêtre redimensionnable"), "{send}");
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
        g.advanced = true;
        let adv = frame(&mut g);
        assert!(adv.contains("Programme de types"), "{adv}");
        g.profile = SendProfile::P0;
        let p0 = frame(&mut g);
        assert!(p0.contains("Démarrer la diffusion plein écran"), "{p0}");
        // Hors mode avancé, le profil P0 choisi n'est plus émis : le parcours simple reste FF1.
        g.advanced = false;
        assert_eq!(g.effective_profile(), SendProfile::Fast);
        assert_eq!(g.fast_settings(), FastForm::default().resolve());
        g.screen = Screen::Receive;
        let recv = frame(&mut g);
        assert!(recv.contains("Démarrer la réception"), "{recv}");
        assert!(g.actions.is_empty());
        assert!(!g.recv.running());
    }

    /// L'infobulle ne promet plus la suppression de l'attente finale.
    #[test]
    fn joint_hover_states_the_next_round_wait() {
        assert!(!JOINT_HOVER.contains("n'attend plus"));
        assert!(JOINT_HOVER.contains("attend le tour suivant"));
    }
}
