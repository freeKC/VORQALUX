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
use vorqalux_tx::TxSession;

use crate::broadcast::{self, BroadcastParams, Command, LiveStats, Shared};
use crate::cadence::{Cadence, CadenceMode};
use crate::control::ControlWindow;
use crate::displays::{self, DisplayInfo};
use crate::fast_settings::FastSettings;
use crate::fast_window::{FastJob, FastWindowOutcome};
use crate::gui::{Action, Env, GuiState, Ready};
use crate::selftest::{self, SelftestOptions, SelftestReport};
use crate::txlog::TxLogTarget;
use crate::win32::KeepAwake;

/// Événements utilisateur de la boucle.
#[derive(Debug, Clone, Copy)]
pub enum UserEvent {
    /// Le thread de rendu a terminé ; son bilan est dans `Shared::end`.
    BroadcastEnded,
    /// Réveil (préparation, dialogue de fichier).
    Wake,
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
    pub keep_awake_ok: Option<bool>,
    pub params: Option<BroadcastParams>,
}

/// Délai laissé au thread de rendu pour s'arrêter après une demande d'arrêt. Au-delà, la
/// fenêtre plein écran est masquée et le processus se termine : une fenêtre sans bordure qui
/// couvre l'écran ne doit jamais rester ouverte parce qu'un appel graphique ne revient pas.
const STOP_GRACE: Duration = Duration::from_secs(3);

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
            backends: wgpu::Backends::DX12,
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
        let attrs = Window::default_attributes()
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
            crate::win32::TX_PLATFORM,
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
        let attrs = Window::default_attributes()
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
        });
        Ok(())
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
                if let (Some(gui), Some(report)) = (self.gui.as_mut(), report) {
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
                        if let Ok(mut s) = slot.lock() {
                            *s = Some(r);
                        }
                        let _ = proxy.send_event(UserEvent::Wake);
                    });
                }
                Action::RefreshDisplays => {
                    self.monitors = displays::enumerate(event_loop);
                }
                Action::Pause => self.send(Command::Pause),
                Action::Resume => self.send(Command::Resume),
                Action::Stop => self.request_stop(),
                Action::Start => {
                    let Some(gui) = self.gui.as_mut() else { return };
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

    fn paint_control(&mut self, event_loop: &ActiveEventLoop) {
        let displays = self.display_infos();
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
        };
        let delay = control.frame(|ui| gui.ui(ui, &env));
        let busy = broadcasting || gui.prep.is_some() || gui.picking;
        let delay = if busy {
            delay.min(Duration::from_millis(250))
        } else {
            delay
        };
        self.next_paint = (delay < Duration::from_secs(3600)).then(|| Instant::now() + delay);
        self.handle_gui_actions(event_loop);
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
                let attrs = Window::default_attributes()
                    .with_title("VORQALUX - émetteur")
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
                let mut gui = GuiState::new(wake, self.primary_index());
                if let Some(p) = initial {
                    gui.open_file(p);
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
                    }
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
