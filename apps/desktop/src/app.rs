//! Boucle d'événements winit commune aux modes graphique, `send`, `displays` et `selftest`.
//!
//! Le thread principal possède toutes les fenêtres (création ET destruction) ; il relaie les
//! touches de la fenêtre de diffusion (Échap, Espace) vers le thread de rendu et tient la garde
//! anti-veille pendant toute la diffusion.

use std::path::PathBuf;
use std::sync::mpsc::{self, Sender};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use winit::application::ApplicationHandler;
use winit::event::{ElementState, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoopProxy};
use winit::keyboard::{Key, NamedKey};
use winit::monitor::MonitorHandle;
use winit::window::{Fullscreen, Window, WindowId};

use vorqalux_tx::p0::LaneSet;
use vorqalux_tx::{PolicyChoice, TxSession};

use crate::broadcast::{self, BroadcastParams, Command, LiveStats, Shared};
use crate::cadence::{Cadence, CadenceMode};
use crate::control::ControlWindow;
use crate::displays::{self, DisplayInfo};
use crate::fast_resizable::{FirstSegment, ResizableJob, SurfaceEvent};
use crate::fast_settings::FastSettings;
use crate::fast_window::{FastJob, FastWindowOutcome};
use crate::gui::{Action, Env, GuiState, Ready, Screen};
use crate::selftest::{self, SelftestOptions, SelftestReport};
use crate::system::KeepAwake;
use crate::txlog::{TxLogTarget, DEFAULT_MAX_MB};
use crate::window_surface::{SurfaceLive, SurfaceMode, Target, FREE_MIN};

/// Événements utilisateur de la boucle.
#[derive(Debug, Clone, Copy)]
pub enum UserEvent {
    /// Le thread de rendu a terminé ; son bilan est dans `Shared::end`.
    BroadcastEnded,
    /// Réveil (préparation, dialogue de fichier).
    Wake,
    /// Le système demande la fin de l'application (`crate::system::on_stop_request`).
    StopRequested,
}

/// Diffusion demandée en ligne de commande.
pub struct CliBroadcast {
    pub session: Option<TxSession>,
    pub display: Option<usize>,
    pub lanes: LaneSet,
    pub mode: CadenceMode,
    pub scale: Option<u32>,
    pub seconds: Option<f64>,
    pub overlay: bool,
    pub selftest: Option<SelftestOptions>,
    /// Journal par présentation (`--txlog`, `--txlog-max-mb`).
    pub txlog: Option<TxLogTarget>,
}

/// Diffusion du profil rapide FF1 demandée en ligne de commande (`send --profile fast`).
pub struct FastCli {
    pub session: Option<TxSession>,
    pub settings: FastSettings,
    pub display: Option<usize>,
    pub txlog: Option<TxLogTarget>,
    /// Bilan déposé par le fil de présentation.
    pub result: Arc<std::sync::Mutex<Option<FastWindowOutcome>>>,
}

pub enum Mode {
    Gui(Option<PathBuf>),
    Displays,
    Broadcast(Box<CliBroadcast>),
    Fast(Box<FastCli>),
}

/// Résultats exploités par `main` après la fin de la boucle.
#[derive(Default)]
pub struct Outcome {
    pub displays: Vec<DisplayInfo>,
    pub stats: Option<LiveStats>,
    pub selftest: Option<SelftestReport>,
    pub error: Option<String>,
    /// Écran maintenu allumé pendant l'émission ; `None` si elle n'a pas commencé. Windows : le système
    /// a accepté la demande. macOS : la demande a été faite, toujours vrai, rien n'est relu du
    /// système. Linux : le bureau a accepté la demande ; faux s'il refuse ou n'a pas ce service. Dans
    /// aucun cas une preuve que l'écran est resté allumé.
    pub keep_awake_ok: Option<bool>,
    pub params: Option<BroadcastParams>,
}

/// Délai laissé au thread de rendu pour s'arrêter après une demande d'arrêt. Au-delà, la
/// fenêtre plein écran est masquée et le processus se termine : une fenêtre sans bordure qui
/// couvre l'écran ne doit jamais rester ouverte parce qu'un appel graphique ne revient pas.
const STOP_GRACE: Duration = Duration::from_secs(3);

/// Délai laissé à la réception (écran Recevoir) pour finaliser sa session à la fermeture de
/// l'application ; au-delà, le processus se termine et le système rend la caméra.
const RECV_GRACE: Duration = Duration::from_secs(5);

/// Code de sortie quand le thread de rendu n'a pas répondu à l'arrêt dans [`STOP_GRACE`].
const EXIT_RENDER_STUCK: i32 = 3;

/// Vrai si l'arrêt demandé à `requested` n'a toujours pas abouti à `now`.
fn stop_overdue(requested: Option<Instant>, now: Instant, grace: Duration) -> bool {
    requested.is_some_and(|t| now.saturating_duration_since(t) >= grace)
}

/// Attend la fin d'un thread au plus `grace` ; `false` s'il tourne encore.
fn wait_finished<T>(handle: &JoinHandle<T>, grace: Duration) -> bool {
    let deadline = Instant::now() + grace;
    while !handle.is_finished() {
        if Instant::now() >= deadline {
            return false;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    true
}

/// Le thread de rendu ne répond plus : masque la fenêtre plein écran et termine le processus
/// (le thread bloqué possède la session ; rien d'autre n'est récupérable).
fn abandon_stuck_broadcast(window: &Window) -> ! {
    window.set_visible(false);
    eprintln!(
        "erreur : le thread de rendu n'a pas répondu à l'arrêt en {} s ; fenêtre fermée de force",
        STOP_GRACE.as_secs()
    );
    std::process::exit(EXIT_RENDER_STUCK);
}

/// Échec de démarrage : message et session rendue (pour pouvoir réessayer sans re-préparer).
type StartError = Box<(String, Option<TxSession>)>;

struct Active {
    window: Arc<Window>,
    cmd: Sender<Command>,
    shared: Shared,
    thread: Option<JoinHandle<()>>,
    _awake: KeepAwake,
    driver: Option<JoinHandle<SelftestReport>>,
    /// Paramètres P0 (`None` pour le profil rapide FF1).
    params: Option<BroadcastParams>,
    /// Espace met en pause / reprend (désactivé pendant l'auto-test, piloté par ses gels).
    pause_key: bool,
    /// Fenêtre d'émission redimensionnable : changements relayés au fil de présentation, et
    /// écran (nom GDI) qui l'affichait au dernier relais.
    surface_events: Option<Sender<SurfaceEvent>>,
    surface_gdi: Option<String>,
}

pub struct App {
    mode: Mode,
    instance: wgpu::Instance,
    proxy: EventLoopProxy<UserEvent>,
    monitors: Vec<(DisplayInfo, MonitorHandle)>,
    active: Option<Active>,
    control: Option<ControlWindow>,
    gui: Option<GuiState>,
    started: bool,
    next_paint: Option<Instant>,
    /// Instant de la première demande d'arrêt de la diffusion en cours (garde [`STOP_GRACE`]).
    stop_requested: Option<Instant>,
    pub outcome: Outcome,
}

impl App {
    pub fn new(mode: Mode, proxy: EventLoopProxy<UserEvent>) -> App {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
            backends: crate::system::GRAPHICS,
            ..wgpu::InstanceDescriptor::new_without_display_handle()
        });
        App {
            mode,
            instance,
            proxy,
            monitors: Vec::new(),
            active: None,
            control: None,
            gui: None,
            started: false,
            next_paint: None,
            stop_requested: None,
            outcome: Outcome::default(),
        }
    }

    fn display_infos(&self) -> Vec<DisplayInfo> {
        self.monitors.iter().map(|(d, _)| d.clone()).collect()
    }

    fn primary_index(&self) -> usize {
        self.monitors
            .iter()
            .position(|(d, _)| d.primary)
            .unwrap_or(0)
    }

    /// Écran sur lequel se trouve la fenêtre de l'application (parcours simple : l'émission y
    /// est faite) ; repli : l'écran principal.
    fn control_display(&self) -> usize {
        let gdi = self
            .control
            .as_ref()
            .and_then(|c| c.window.current_monitor())
            .map(|m| displays::native_id(&m));
        displays::auto_display(&self.display_infos(), gdi.as_deref())
    }

    /// Crée la fenêtre plein écran et lance le thread de rendu.
    fn start_broadcast(
        &mut self,
        event_loop: &ActiveEventLoop,
        session: TxSession,
        mut params: BroadcastParams,
        selftest: Option<SelftestOptions>,
    ) -> Result<(), StartError> {
        // Hors P0, cadences exactement 1:2:2:2 (voir `Cadence::for_schedule`).
        params.cadence = params.cadence.for_schedule(session.policy_choice());
        let Some((_, monitor)) = self
            .monitors
            .iter()
            .find(|(d, _)| d.index == params.display.index)
        else {
            return Err(Box::new((
                format!("écran {} introuvable", params.display.index),
                Some(session),
            )));
        };
        let attrs = crate::icon::with_icons(Window::default_attributes())
            .with_title("VORQALUX - diffusion")
            .with_decorations(false)
            .with_resizable(false)
            .with_position(monitor.position())
            .with_inner_size(monitor.size())
            .with_fullscreen(Some(Fullscreen::Borderless(Some(monitor.clone()))));
        let window = match event_loop.create_window(attrs) {
            Ok(w) => Arc::new(w),
            Err(e) => {
                return Err(Box::new((
                    format!("fenêtre plein écran : {e}"),
                    Some(session),
                )))
            }
        };
        window.set_cursor_visible(false);
        window.focus_window();
        let surface = match self.instance.create_surface(window.clone()) {
            Ok(s) => s,
            Err(e) => return Err(Box::new((format!("surface wgpu : {e}"), Some(session)))),
        };
        let (tx, rx) = mpsc::channel();
        let shared = Shared::new();
        let proxy = self.proxy.clone();
        let awake = KeepAwake::new();
        self.outcome.keep_awake_ok = Some(awake.is_active());
        let thread = broadcast::spawn(
            self.instance.clone(),
            window.clone(),
            surface,
            session,
            params.clone(),
            rx,
            shared.clone(),
            Box::new(move || {
                let _ = proxy.send_event(UserEvent::BroadcastEnded);
            }),
        );
        let thread = match thread {
            Ok(t) => t,
            Err(e) => return Err(Box::new((format!("thread de rendu : {e}"), None))),
        };
        let pause_key = selftest.is_none();
        let driver = selftest.map(|opts| {
            let (cmd, shared, display, lanes) = (
                tx.clone(),
                shared.clone(),
                params.display.clone(),
                params.lanes,
            );
            std::thread::Builder::new()
                .name("vq-tx-selftest".into())
                .spawn(move || selftest::drive(cmd, shared, display, lanes, opts))
                .expect("thread d'auto-test")
        });
        self.active = Some(Active {
            window,
            cmd: tx,
            shared,
            thread: Some(thread),
            _awake: awake,
            driver,
            params: Some(params),
            pause_key,
            surface_events: None,
            surface_gdi: None,
        });
        Ok(())
    }

    /// Profil rapide FF1 : contrôle l'écran choisi (taille, fréquence, HDR) et le format AVANT
    /// toute fenêtre, construit le producteur et la géométrie, puis crée la fenêtre plein écran
    /// sans bordure et lance le fil de présentation.
    fn start_fast(&mut self, event_loop: &ActiveEventLoop, b: &mut FastCli) -> Result<(), String> {
        let index = b.display.unwrap_or_else(|| self.primary_index());
        let Some((d, monitor)) = self
            .monitors
            .iter()
            .find(|(d, _)| d.index == index)
            .map(|(d, m)| (d.clone(), m.clone()))
        else {
            return Err(format!(
                "écran {index} introuvable ({} écrans)",
                self.monitors.len()
            ));
        };
        if d.hdr_enabled == Some(true) {
            return Err(format!(
                "HDR actif sur l'écran {index} : le profil rapide exige HDR coupé (les niveaux \
                 affichés ne seraient pas les octets émis)"
            ));
        }
        let hz = d.refresh_hz().ok_or("fréquence de l'écran inconnue")?;
        let session = b.session.take().ok_or("session absente")?;
        let (source, framing, _) = crate::fast_offscreen::source_for(
            session,
            d.width,
            d.height,
            &b.settings,
            crate::system::TX_PLATFORM,
        )?;
        let states_per_s = hz / f64::from(b.settings.hold);
        match &framing {
            crate::fast_settings::Framing::Single(format) => eprintln!(
                "  écran {} : trame FF1 {}×{}, M = {}, c = {}, code {}, {} blocs par état, \
                 {} symboles de données par état, {:.3} Hz, tenue {} → {:.3} états/s",
                d.index,
                format.width,
                format.height,
                format.module,
                format.cell_px,
                format.code,
                source.info.capacity.blocks,
                source.info.capacity.data_symbols,
                hz,
                b.settings.hold,
                states_per_s
            ),
            crate::fast_settings::Framing::Mixed {
                program,
                formats,
                capacities,
            } => {
                eprintln!(
                    "  écran {} : trame FF1 à types mêlés {}×{}, M = {}, {:.3} Hz, tenue {} → \
                     {:.3} états/s",
                    d.index,
                    formats[0].width,
                    formats[0].height,
                    formats[0].module,
                    hz,
                    b.settings.hold,
                    states_per_s
                );
                for l in crate::fast_settings::program_lines(
                    program,
                    capacities,
                    b.settings.epsilon,
                    states_per_s,
                ) {
                    eprintln!("  {l}");
                }
            }
        }
        let attrs = crate::icon::with_icons(Window::default_attributes())
            .with_title("VORQALUX - diffusion FF1")
            .with_decorations(false)
            .with_resizable(false)
            .with_position(monitor.position())
            .with_inner_size(monitor.size())
            .with_fullscreen(Some(Fullscreen::Borderless(Some(monitor.clone()))));
        let window = event_loop
            .create_window(attrs)
            .map(Arc::new)
            .map_err(|e| format!("fenêtre plein écran : {e}"))?;
        window.set_cursor_visible(false);
        window.focus_window();
        let surface = self
            .instance
            .create_surface(window.clone())
            .map_err(|e| format!("surface wgpu : {e}"))?;
        let (tx, rx) = mpsc::channel();
        let shared = Shared::new();
        let proxy = self.proxy.clone();
        let awake = KeepAwake::new();
        self.outcome.keep_awake_ok = Some(awake.is_active());
        let job = FastJob {
            source,
            settings: b.settings.clone(),
            display: d,
            hz,
            txlog: b.txlog.clone(),
            result: b.result.clone(),
        };
        let thread = crate::fast_window::spawn(
            self.instance.clone(),
            window.clone(),
            surface,
            job,
            rx,
            shared.clone(),
            Box::new(move || {
                let _ = proxy.send_event(UserEvent::BroadcastEnded);
            }),
        )
        .map_err(|e| format!("fil de présentation : {e}"))?;
        self.active = Some(Active {
            window,
            cmd: tx,
            shared,
            thread: Some(thread),
            _awake: awake,
            driver: None,
            params: None,
            pause_key: false,
            surface_events: None,
            surface_gdi: None,
        });
        Ok(())
    }

    /// Profil rapide FF1 dans une FENÊTRE redimensionnable : contrôle de l'écran et premier
    /// segment (trame de la règle pour la zone cliente demandée) AVANT toute fenêtre, puis
    /// fenêtre décorée, redimensionnable, centrée sur l'écran choisi, et fil de présentation
    /// `fast_resizable`. En cas d'échec, la session est rendue si elle n'a pas été consommée.
    #[allow(clippy::too_many_arguments)] // réglages indépendants, tous nommés
    fn start_fast_window(
        &mut self,
        event_loop: &ActiveEventLoop,
        session: TxSession,
        file: PathBuf,
        settings: FastSettings,
        display: usize,
        size: (u32, u32),
        live: Arc<std::sync::Mutex<SurfaceLive>>,
        result: Arc<std::sync::Mutex<Option<FastWindowOutcome>>>,
    ) -> Result<(), StartError> {
        let Some((d, monitor)) = self
            .monitors
            .iter()
            .find(|(d, _)| d.index == display)
            .map(|(d, m)| (d.clone(), m.clone()))
        else {
            return Err(Box::new((
                format!("écran {display} introuvable"),
                Some(session),
            )));
        };
        let target = Target {
            size,
            display: d.clone(),
        };
        let fit = match crate::window_surface::plan(&target, &settings) {
            Ok(f) => f,
            Err(e) => return Err(Box::new((e, Some(session)))),
        };
        let manifest_id = *session.manifest_id();
        let (source, _, _) = crate::fast_offscreen::source_for(
            session,
            u32::from(fit.frame.0),
            u32::from(fit.frame.1),
            &fit.settings,
            crate::system::TX_PLATFORM,
        )
        .map_err(|e| Box::new((e, None)))?;
        eprintln!(
            "  écran {} : fenêtre {} × {} px physiques, {}",
            d.index,
            size.0,
            size.1,
            fit.summary()
        );
        let pos = monitor.position();
        let msize = monitor.size();
        let x = pos.x + (i64::from(msize.width) - i64::from(size.0)).max(0) as i32 / 2;
        let y = pos.y + (i64::from(msize.height) - i64::from(size.1)).max(0) as i32 / 2;
        let attrs = crate::icon::with_icons(Window::default_attributes())
            .with_title("VORQALUX - émission FF1 (Échap : arrêt)")
            .with_resizable(true)
            .with_inner_size(winit::dpi::PhysicalSize::new(size.0, size.1))
            .with_min_inner_size(winit::dpi::PhysicalSize::new(FREE_MIN.0, FREE_MIN.1))
            .with_position(winit::dpi::PhysicalPosition::new(x, y));
        let window = event_loop
            .create_window(attrs)
            .map(Arc::new)
            .map_err(|e| Box::new((format!("fenêtre d'émission : {e}"), None)))?;
        window.focus_window();
        let surface = self
            .instance
            .create_surface(window.clone())
            .map_err(|e| Box::new((format!("surface wgpu : {e}"), None)))?;
        let (tx, rx) = mpsc::channel();
        let (etx, erx) = mpsc::channel();
        let shared = Shared::new();
        let proxy = self.proxy.clone();
        let awake = KeepAwake::new();
        self.outcome.keep_awake_ok = Some(awake.is_active());
        let job = ResizableJob {
            first: FirstSegment {
                target,
                fit,
                source,
            },
            file,
            manifest_id,
            settings,
            events: erx,
            live,
            result,
        };
        let thread = crate::fast_resizable::spawn(
            self.instance.clone(),
            window.clone(),
            surface,
            job,
            rx,
            shared.clone(),
            Box::new(move || {
                let _ = proxy.send_event(UserEvent::BroadcastEnded);
            }),
        )
        .map_err(|e| Box::new((format!("fil de présentation : {e}"), None)))?;
        self.active = Some(Active {
            window,
            cmd: tx,
            shared,
            thread: Some(thread),
            _awake: awake,
            driver: None,
            params: None,
            pause_key: false,
            surface_events: Some(etx),
            surface_gdi: Some(d.gdi_name),
        });
        Ok(())
    }

    /// Fenêtre d'émission redimensionnée, déplacée ou changée d'échelle : taille de la zone
    /// cliente et, si l'écran qui l'affiche a changé (ou son échelle), son inventaire relu
    /// (fréquence exacte, HDR), relayés au fil de présentation.
    fn relay_surface_change(&mut self, event_loop: &ActiveEventLoop, rescan: bool) {
        let Some(a) = self.active.as_ref() else {
            return;
        };
        if a.surface_events.is_none() {
            return;
        }
        let size = a.window.inner_size();
        let gdi = a.window.current_monitor().map(|m| displays::native_id(&m));
        let changed = gdi.is_some() && gdi != a.surface_gdi;
        let display = if changed || rescan {
            self.monitors = displays::enumerate(event_loop);
            gdi.as_ref().and_then(|g| {
                self.monitors
                    .iter()
                    .find(|(d, _)| &d.gdi_name == g)
                    .map(|(d, _)| d.clone())
            })
        } else {
            None
        };
        let Some(a) = self.active.as_mut() else {
            return;
        };
        if changed {
            a.surface_gdi = gdi;
        }
        if let Some(tx) = &a.surface_events {
            let _ = tx.send(SurfaceEvent {
                size: (size.width, size.height),
                display,
            });
        }
    }

    fn send(&self, c: Command) {
        if let Some(a) = &self.active {
            let _ = a.cmd.send(c);
        }
    }

    /// Demande l'arrêt de la diffusion et arme la garde : si le thread de rendu n'a pas fini
    /// dans [`STOP_GRACE`], `about_to_wait` ferme la fenêtre de force.
    fn request_stop(&mut self) {
        if self.active.is_some() {
            self.send(Command::Stop);
            self.stop_requested.get_or_insert_with(Instant::now);
        }
    }

    /// Fin de diffusion : récupère le bilan, détruit la fenêtre (thread principal).
    fn finish_broadcast(&mut self, event_loop: &ActiveEventLoop) {
        self.stop_requested = None;
        let Some(mut active) = self.active.take() else {
            return;
        };
        if let Some(t) = active.thread.take() {
            let _ = t.join();
        }
        let report = active.shared.end.lock().ok().and_then(|mut e| e.take());
        let selftest = active.driver.take().and_then(|d| d.join().ok());
        self.outcome.params = active.params.clone();
        drop(active); // détruit la fenêtre plein écran et rend la veille
        match &mut self.mode {
            Mode::Gui(_) => {
                let fast = self.gui.as_mut().and_then(|g| g.fast_result.take());
                if let (Some(gui), Some(slot)) = (self.gui.as_mut(), fast) {
                    // Profil rapide : la session a été consommée par le producteur FF1.
                    let out = slot.lock().ok().and_then(|mut r| r.take());
                    gui.on_fast_end(out, report.map(|r| r.stats));
                } else if let (Some(gui), Some(report)) = (self.gui.as_mut(), report) {
                    if let Some(ready) = gui.ready.as_mut() {
                        ready.session = report.session;
                        if ready.session.is_some() {
                            ready.resume_state = report.resume_state;
                        } else {
                            gui.message = Some((
                                true,
                                format!(
                                    "Diffusion arrêtée : {}. Préparez de nouveau le fichier.",
                                    report.stats.error.clone().unwrap_or_default()
                                ),
                            ));
                            gui.ready = None;
                        }
                    }
                    gui.last_end = Some(report.stats);
                }
                if let Some(c) = &self.control {
                    c.window.request_redraw();
                }
            }
            _ => {
                if let Some(r) = report {
                    self.outcome.error = r.stats.error.clone();
                    self.outcome.stats = Some(r.stats);
                }
                self.outcome.selftest = selftest;
                event_loop.exit();
            }
        }
    }

    #[allow(clippy::too_many_arguments)] // paramètres de diffusion indépendants, tous nommés
    fn params_for(
        &self,
        display: usize,
        lanes: LaneSet,
        mode: CadenceMode,
        scale: Option<u32>,
        seconds: Option<f64>,
        overlay: bool,
        resume: Option<Arc<Vec<u8>>>,
        txlog: Option<TxLogTarget>,
    ) -> Result<BroadcastParams, String> {
        let d = self
            .monitors
            .iter()
            .find(|(d, _)| d.index == display)
            .map(|(d, _)| d.clone())
            .ok_or_else(|| {
                format!(
                    "écran {display} introuvable ({} écrans)",
                    self.monitors.len()
                )
            })?;
        let hz = d.refresh_hz().ok_or("fréquence de l'écran inconnue")?;
        let cadence = Cadence::for_refresh(hz, mode).map_err(|e| e.to_string())?;
        if let Some(s) = scale {
            if s == 0 || s > d.max_scale {
                return Err(format!(
                    "échelle {s} hors de 1..={} pour cet écran",
                    d.max_scale
                ));
            }
        }
        Ok(BroadcastParams {
            display: d,
            cadence,
            lanes,
            scale,
            overlay,
            max_seconds: seconds,
            resume_state: resume,
            txlog,
        })
    }

    fn handle_gui_actions(&mut self, event_loop: &ActiveEventLoop) {
        let Some(gui) = self.gui.as_mut() else { return };
        let actions = std::mem::take(&mut gui.actions);
        for a in actions {
            match a {
                Action::PickFile => {
                    let Some(gui) = self.gui.as_mut() else { return };
                    gui.picking = true;
                    let slot = gui.picked.clone();
                    let proxy = self.proxy.clone();
                    std::thread::spawn(move || {
                        let r = rfd::FileDialog::new()
                            .set_title("Choisir un fichier à diffuser")
                            .pick_file();
                        let r = match r {
                            None => crate::system::file_dialog_missing().map_or(Ok(None), Err),
                            chosen => Ok(chosen),
                        };
                        if let Ok(mut s) = slot.lock() {
                            *s = Some(r);
                        }
                        let _ = proxy.send_event(UserEvent::Wake);
                    });
                }
                Action::RefreshDisplays => {
                    self.monitors = displays::enumerate(event_loop);
                }
                Action::StartFast => self.start_gui_fast(event_loop),
                Action::Pause => self.send(Command::Pause),
                Action::Resume => self.send(Command::Resume),
                Action::Stop => self.request_stop(),
                Action::Start => {
                    let Some(gui) = self.gui.as_mut() else { return };
                    if gui.recv.running() {
                        gui.message = Some((
                            true,
                            "Une réception est en cours : arrêtez-la avant d'émettre.".into(),
                        ));
                        continue;
                    }
                    let (display, lanes, mode, overlay) = (
                        gui.display_idx,
                        gui.lanes(),
                        gui.cadence_mode(),
                        gui.overlay,
                    );
                    let scale = (!gui.scale_auto).then_some(gui.scale);
                    let schedule = gui.schedule;
                    let Some(ready) = gui.ready.as_mut() else {
                        continue;
                    };
                    // Changement d'ordonnancement : nouvelle politique depuis son état
                    // initial, sans repréparer le fichier ; l'état de reprise de l'ancienne
                    // politique est abandonné.
                    let mut switch_error = None;
                    if let Some(s) = ready.session.as_mut() {
                        if s.policy_choice() != schedule {
                            match s.set_policy(schedule) {
                                Ok(()) => ready.resume_state = None,
                                Err(e) => switch_error = Some(e.to_string()),
                            }
                        }
                    }
                    if let Some(e) = switch_error {
                        gui.message = Some((true, e));
                        continue;
                    }
                    let resume = ready.resume_state.clone();
                    let params =
                        self.params_for(display, lanes, mode, scale, None, overlay, resume, None);
                    let Some(gui) = self.gui.as_mut() else { return };
                    let params = match params {
                        Ok(p) => p,
                        Err(e) => {
                            gui.message = Some((true, e));
                            continue;
                        }
                    };
                    let Some(session) = gui.ready.as_mut().and_then(|r| r.session.take()) else {
                        continue;
                    };
                    gui.message = None;
                    if let Err(err) = self.start_broadcast(event_loop, session, params, None) {
                        let (e, session) = *err;
                        if let Some(gui) = self.gui.as_mut() {
                            gui.message = Some((true, e));
                            match (gui.ready.as_mut(), session) {
                                (Some(r), Some(s)) => r.session = Some(s),
                                _ => gui.ready = None::<Ready>,
                            }
                        }
                    }
                }
            }
        }
    }

    /// Écran Envoyer, profil rapide : mêmes contrôles et même démarrage que `send --profile
    /// fast` ([`App::start_fast`]) ; la session préparée repart de l'état initial du carrousel
    /// (`PolicyChoice::P0Carousel`, comme la préparation de la ligne de commande).
    fn start_gui_fast(&mut self, event_loop: &ActiveEventLoop) {
        let (infos, app_display) = (self.display_infos(), self.control_display());
        let Some(gui) = self.gui.as_mut() else { return };
        if gui.recv.running() || self.active.is_some() {
            gui.message = Some((true, "Une réception ou une émission est en cours.".into()));
            return;
        }
        let settings = match gui.fast_settings() {
            Ok(s) => s,
            Err(e) => {
                gui.message = Some((true, e));
                return;
            }
        };
        let txlog = gui
            .advanced
            .then(|| gui.fast_form.txlog.clone())
            .flatten()
            .map(|p| TxLogTarget::new(p, DEFAULT_MAX_MB));
        // Outils experts : écran et surface choisis ; parcours simple : écran de la fenêtre de
        // l'application et politique `auto_surface` (plein écran).
        let Some((display, mode, size)) = gui.send_target(&infos, app_display) else {
            gui.message = Some((true, "aucun écran énuméré".into()));
            return;
        };
        if mode == SurfaceMode::Window {
            if txlog.is_some() || !settings.looped {
                gui.message = Some((
                    true,
                    "Fenêtre : le journal par présentation et l'émission d'un seul tour sont \
                     réservés au plein écran."
                        .into(),
                ));
                return;
            }
            self.start_gui_fast_window(event_loop, settings, display, size);
            return;
        }
        // Plein écran : trame de la règle sur l'écran entier (réglages demandés s'ils
        // tiennent, sinon replis dits sur l'écran Envoyer).
        let settings = match self
            .monitors
            .iter()
            .find(|(d, _)| d.index == display)
            .map(|(d, _)| crate::gui::fast_plan(d, Ok(settings), (d.width, d.height)))
        {
            Some(Ok(p)) => p.fit.settings,
            Some(Err(e)) => {
                if let Some(gui) = self.gui.as_mut() {
                    gui.message = Some((true, e));
                }
                return;
            }
            None => {
                if let Some(gui) = self.gui.as_mut() {
                    gui.message = Some((true, format!("écran {display} introuvable")));
                }
                return;
            }
        };
        let Some(gui) = self.gui.as_mut() else { return };
        let Some(ready) = gui.ready.as_mut() else {
            return;
        };
        if let Some(t) = &txlog {
            let check = if crate::prepare::same_file(&t.path, &ready.info.path) {
                Err(format!(
                    "journal {} : même fichier que le fichier à émettre, refusé",
                    t.path.display()
                ))
            } else {
                std::fs::File::create(&t.path)
                    .map(drop)
                    .map_err(|e| format!("journal {} : {e}", t.path.display()))
            };
            if let Err(e) = check {
                gui.message = Some((true, e));
                return;
            }
        }
        let Some(mut session) = ready.session.take() else {
            return;
        };
        if let Err(e) = session.set_policy(PolicyChoice::P0Carousel) {
            ready.session = Some(session);
            gui.message = Some((true, e.to_string()));
            return;
        }
        ready.resume_state = None;
        gui.message = None;
        let result = Arc::new(std::sync::Mutex::new(None));
        let mut job = FastCli {
            session: Some(session),
            settings,
            display: Some(display),
            txlog,
            result: result.clone(),
        };
        let r = self.start_fast(event_loop, &mut job);
        let Some(gui) = self.gui.as_mut() else { return };
        match r {
            Ok(()) => {
                gui.fast_result = Some(result);
                if !gui.advanced {
                    // Titre vu dans Alt+Tab et la barre des tâches : sans terme technique (le
                    // titre de la ligne de commande, partagé par `start_fast`, ne change pas).
                    if let Some(a) = &self.active {
                        a.window.set_title("VORQALUX - émission (Échap : arrêt)");
                    }
                }
            }
            Err(e) => {
                match (job.session.take(), gui.ready.as_mut()) {
                    (Some(s), Some(ready)) => ready.session = Some(s),
                    _ => {
                        // Session consommée avant l'échec : nouvelle préparation du fichier.
                        if let Some(r) = gui.ready.take() {
                            gui.open_file(r.info.path);
                        }
                    }
                }
                gui.message = Some((true, e));
            }
        }
    }

    /// Écran Envoyer, surface « Fenêtre » : la session préparée sert au premier segment ; les
    /// suivants repréparent le même fichier (même manifeste exigé).
    fn start_gui_fast_window(
        &mut self,
        event_loop: &ActiveEventLoop,
        settings: FastSettings,
        display: usize,
        size: (u32, u32),
    ) {
        let Some(gui) = self.gui.as_mut() else { return };
        let Some(ready) = gui.ready.as_mut() else {
            return;
        };
        let file = ready.info.path.clone();
        let Some(mut session) = ready.session.take() else {
            return;
        };
        if let Err(e) = session.set_policy(PolicyChoice::P0Carousel) {
            ready.session = Some(session);
            gui.message = Some((true, e.to_string()));
            return;
        }
        ready.resume_state = None;
        gui.message = None;
        let live = Arc::new(std::sync::Mutex::new(SurfaceLive::default()));
        let result = Arc::new(std::sync::Mutex::new(None));
        let r = self.start_fast_window(
            event_loop,
            session,
            file,
            settings,
            display,
            size,
            live.clone(),
            result.clone(),
        );
        let Some(gui) = self.gui.as_mut() else { return };
        match r {
            Ok(()) => {
                gui.fast_result = Some(result);
                gui.fast_live = Some(live);
                if !gui.advanced {
                    if let Some(a) = &self.active {
                        a.window.set_title("VORQALUX - émission (Échap : arrêt)");
                    }
                }
            }
            Err(err) => {
                let (e, session) = *err;
                match (session, gui.ready.as_mut()) {
                    (Some(s), Some(ready)) => ready.session = Some(s),
                    _ => {
                        if let Some(r) = gui.ready.take() {
                            gui.open_file(r.info.path);
                        }
                    }
                }
                gui.message = Some((true, e));
            }
        }
    }

    fn paint_control(&mut self, event_loop: &ActiveEventLoop) {
        let displays = self.display_infos();
        let app_display = self.control_display();
        let focused = self.control.as_ref().is_some_and(|c| c.window.has_focus());
        let live = self.active.as_ref().map(|a| a.shared.snapshot());
        let broadcasting = self.active.is_some();
        let (Some(control), Some(gui)) = (self.control.as_mut(), self.gui.as_mut()) else {
            return;
        };
        gui.poll();
        let env = Env {
            displays: &displays,
            live,
            broadcasting,
            app_display,
            focused,
        };
        let delay = control.frame(|ui| gui.ui(ui, &env));
        let busy = broadcasting || gui.prep.is_some() || gui.picking || gui.recv.busy();
        let delay = if busy {
            delay.min(Duration::from_millis(250))
        } else {
            delay
        };
        self.next_paint = (delay < Duration::from_secs(3600)).then(|| Instant::now() + delay);
        self.handle_gui_actions(event_loop);
    }
}

/// Thème de la charte graphique sur la fenêtre de contrôle.
fn apply_brand(control: &Option<ControlWindow>) {
    if let Some(c) = control {
        c.ctx().set_visuals(crate::brand::visuals());
    }
}

impl ApplicationHandler<UserEvent> for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.started {
            return;
        }
        self.started = true;
        self.monitors = displays::enumerate(event_loop);
        self.outcome.displays = self.display_infos();
        let mode = std::mem::replace(&mut self.mode, Mode::Displays);
        match mode {
            Mode::Displays => event_loop.exit(),
            Mode::Gui(initial) => {
                self.mode = Mode::Gui(None);
                let attrs = crate::icon::with_icons(Window::default_attributes())
                    .with_title("VORQALUX - Envoyer / Recevoir")
                    .with_inner_size(winit::dpi::LogicalSize::new(980.0, 820.0));
                let window = match event_loop.create_window(attrs) {
                    Ok(w) => Arc::new(w),
                    Err(e) => {
                        self.outcome.error = Some(format!("fenêtre : {e}"));
                        event_loop.exit();
                        return;
                    }
                };
                match ControlWindow::new(&self.instance, window) {
                    Ok(c) => self.control = Some(c),
                    Err(e) => {
                        self.outcome.error = Some(e);
                        event_loop.exit();
                        return;
                    }
                }
                let proxy = self.proxy.clone();
                let wake: Arc<dyn Fn() + Send + Sync> = Arc::new(move || {
                    let _ = proxy.send_event(UserEvent::Wake);
                });
                apply_brand(&self.control);
                let mut gui = GuiState::new(wake, self.primary_index());
                // Presse-papiers d'un texte ou d'un lien reçu : la fenêtre de l'application en
                // est la propriétaire (ADR 0019 ; appelé seulement sur un geste).
                gui.recv.gestures = Box::new(crate::received::SystemGestures {
                    window: self
                        .control
                        .as_ref()
                        .and_then(|c| crate::system::window_id(&c.window)),
                });
                if let Some(p) = initial {
                    gui.screen = Screen::Send;
                    gui.open_file(p);
                } else if let Some(p) = crate::recv::PRESET.get() {
                    gui.advanced = true;
                    gui.screen = Screen::Receive;
                    gui.recv.apply_preset(p);
                }
                self.gui = Some(gui);
            }
            Mode::Broadcast(mut b) => {
                let display = b.display.unwrap_or_else(|| self.primary_index());
                let params = self.params_for(
                    display,
                    b.lanes,
                    b.mode,
                    b.scale,
                    b.seconds,
                    b.overlay,
                    None,
                    b.txlog.clone(),
                );
                let params = match params {
                    Ok(p) => p,
                    Err(e) => {
                        self.outcome.error = Some(e);
                        event_loop.exit();
                        return;
                    }
                };
                let Some(session) = b.session.take() else {
                    event_loop.exit();
                    return;
                };
                let selftest = b.selftest.take();
                self.mode = Mode::Broadcast(b);
                if let Err(err) = self.start_broadcast(event_loop, session, params, selftest) {
                    self.outcome.error = Some(err.0);
                    event_loop.exit();
                }
            }
            Mode::Fast(mut b) => {
                let r = self.start_fast(event_loop, &mut b);
                self.mode = Mode::Fast(b);
                if let Err(e) = r {
                    self.outcome.error = Some(e);
                    event_loop.exit();
                }
            }
        }
    }

    fn user_event(&mut self, event_loop: &ActiveEventLoop, event: UserEvent) {
        match event {
            UserEvent::BroadcastEnded => self.finish_broadcast(event_loop),
            UserEvent::Wake => {
                if let Some(c) = &self.control {
                    c.window.request_redraw();
                }
            }
            // Comme la fermeture de la fenêtre : `exiting` arrête l'émission et la réception, ce qui
            // remet la webcam en état.
            UserEvent::StopRequested => {
                self.request_stop();
                event_loop.exit();
            }
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
        // Fenêtre de diffusion : seules Échap, Espace et la fermeture comptent.
        if self.active.as_ref().is_some_and(|a| a.window.id() == id) {
            match &event {
                WindowEvent::KeyboardInput { event: k, .. }
                    if k.state == ElementState::Pressed && !k.repeat =>
                {
                    match &k.logical_key {
                        Key::Named(NamedKey::Escape) => self.request_stop(),
                        Key::Named(NamedKey::Space)
                            if self.active.as_ref().is_some_and(|a| a.pause_key) =>
                        {
                            self.send(Command::TogglePause)
                        }
                        _ => {}
                    }
                }
                WindowEvent::CloseRequested => self.request_stop(),
                WindowEvent::Resized(_) | WindowEvent::Moved(_) => {
                    self.relay_surface_change(event_loop, false)
                }
                WindowEvent::ScaleFactorChanged { .. } => {
                    self.relay_surface_change(event_loop, true)
                }
                _ => {}
            }
            return;
        }
        let Some(control) = self.control.as_mut() else {
            return;
        };
        if control.window.id() != id {
            return;
        }
        match &event {
            WindowEvent::CloseRequested => {
                self.request_stop();
                event_loop.exit();
                return;
            }
            WindowEvent::HoveredFile(_) => {
                if let Some(g) = self.gui.as_mut() {
                    g.hovered = true;
                }
            }
            WindowEvent::HoveredFileCancelled => {
                if let Some(g) = self.gui.as_mut() {
                    g.hovered = false;
                }
            }
            WindowEvent::DroppedFile(path) => {
                if let Some(g) = self.gui.as_mut() {
                    g.hovered = false;
                    if self.active.is_none() {
                        g.open_file(path.clone());
                        if !g.advanced && g.screen == Screen::Home {
                            g.screen = Screen::Send;
                        }
                    }
                }
            }
            // Échap arrête aussi l'émission depuis la fenêtre de l'application.
            WindowEvent::KeyboardInput { event: k, .. }
                if self.active.is_some()
                    && k.state == ElementState::Pressed
                    && !k.repeat
                    && k.logical_key == Key::Named(NamedKey::Escape) =>
            {
                self.request_stop();
            }
            // Texte ou lien reçu : Entrée ou Espace maintenue compte pour un seul appui. egui
            // reconnaît lui-même les répétitions, sauf après une perte de focus (le navigateur
            // qui passe devant puis rend la main) : la répétition signalée par Windows s'arrête
            // ici.
            WindowEvent::KeyboardInput { event: k, .. }
                if k.repeat
                    && matches!(k.logical_key, Key::Named(NamedKey::Enter | NamedKey::Space))
                    && self.gui.as_ref().is_some_and(GuiState::shows_received) =>
            {
                return;
            }
            // Parcours simple : l'émission ira sur l'écran de cette fenêtre ; un écran branché
            // depuis le démarrage est inventorié dès que la fenêtre y arrive.
            WindowEvent::Moved(_) | WindowEvent::ScaleFactorChanged { .. } => {
                let gdi = self
                    .control
                    .as_ref()
                    .and_then(|c| c.window.current_monitor())
                    .map(|m| displays::native_id(&m));
                if gdi.is_some_and(|g| !self.monitors.iter().any(|(d, _)| d.gdi_name == g)) {
                    self.monitors = displays::enumerate(event_loop);
                }
                if let Some(c) = &self.control {
                    c.window.request_redraw();
                }
            }
            _ => {}
        }
        let Some(control) = self.control.as_mut() else {
            return;
        };
        let repaint = control.on_event(&event);
        if matches!(event, WindowEvent::RedrawRequested) {
            self.paint_control(event_loop);
        } else if repaint {
            control.window.request_redraw();
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        // Garde d'arrêt : la fin normale passe par `BroadcastEnded` bien avant l'échéance.
        let stop_deadline = match (&self.active, self.stop_requested) {
            (Some(a), Some(t)) => {
                if stop_overdue(Some(t), Instant::now(), STOP_GRACE) {
                    abandon_stuck_broadcast(&a.window);
                }
                Some(t + STOP_GRACE)
            }
            _ => None,
        };
        let mut wake = stop_deadline;
        if let Some(t) = self.next_paint {
            if Instant::now() >= t {
                self.next_paint = None;
                if let Some(c) = &self.control {
                    c.window.request_redraw();
                }
            } else {
                wake = Some(wake.map_or(t, |w| w.min(t)));
            }
        }
        event_loop.set_control_flow(match wake {
            Some(t) => ControlFlow::WaitUntil(t),
            None => ControlFlow::Wait,
        });
    }

    fn exiting(&mut self, _event_loop: &ActiveEventLoop) {
        // Arrêt propre si la boucle se termine pendant une diffusion (fermeture de la fenêtre).
        if let Some(mut a) = self.active.take() {
            let _ = a.cmd.send(Command::Stop);
            if let Some(t) = a.thread.take() {
                if !wait_finished(&t, STOP_GRACE) {
                    abandon_stuck_broadcast(&a.window);
                }
                let _ = t.join();
            }
            if let Some(r) = a.shared.end.lock().ok().and_then(|mut e| e.take()) {
                self.outcome.stats = Some(r.stats);
            }
            if let Some(d) = a.driver.take() {
                self.outcome.selftest = d.join().ok();
            }
        }
        // Réception en cours (écran Recevoir), après l'arrêt de toute diffusion : arrêt borné,
        // caméra fermée par son fil.
        if let Some(g) = self.gui.as_mut() {
            g.recv.shutdown(RECV_GRACE);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, Ordering};

    #[test]
    fn stop_guard_fires_only_after_the_grace_period() {
        let t0 = Instant::now();
        let grace = Duration::from_secs(3);
        assert!(!stop_overdue(None, t0 + Duration::from_secs(60), grace));
        assert!(!stop_overdue(Some(t0), t0, grace));
        assert!(!stop_overdue(
            Some(t0),
            t0 + Duration::from_millis(2999),
            grace
        ));
        assert!(stop_overdue(Some(t0), t0 + grace, grace));
        // Une horloge lue avant la demande ne déclenche rien.
        assert!(!stop_overdue(Some(t0 + grace), t0, grace));
    }

    #[test]
    fn wait_finished_is_bounded_on_a_stuck_thread() {
        let release = Arc::new(AtomicBool::new(false));
        let flag = release.clone();
        let stuck = std::thread::spawn(move || {
            while !flag.load(Ordering::Relaxed) {
                std::thread::sleep(Duration::from_millis(2));
            }
        });
        let t0 = Instant::now();
        assert!(!wait_finished(&stuck, Duration::from_millis(60)));
        let waited = t0.elapsed();
        assert!(waited >= Duration::from_millis(60), "{waited:?}");
        assert!(waited < Duration::from_secs(2), "{waited:?}");
        release.store(true, Ordering::Relaxed);
        assert!(wait_finished(&stuck, Duration::from_secs(5)));
        stuck.join().expect("thread de test");
    }
}
