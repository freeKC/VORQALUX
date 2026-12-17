//! Boucle d'événements winit : inventaire des écrans, création et destruction de la fenêtre
//! d'émission (thread principal), relais d'Échap vers le thread de présentation, garde
//! anti-veille pendant toute l'émission.

use std::path::PathBuf;
use std::sync::mpsc::{self, Sender};
use std::sync::Arc;
use std::thread::JoinHandle;

use vq_lab_core::render::FrameRenderer;
use vq_lab_core::{Campaign, ModulationRegistry};
use winit::application::ApplicationHandler;
use winit::dpi::{PhysicalPosition, PhysicalSize};
use winit::event::{ElementState, WindowEvent};
use winit::event_loop::{ActiveEventLoop, EventLoopProxy};
use winit::keyboard::{Key, NamedKey};
use winit::monitor::MonitorHandle;
use winit::window::{Fullscreen, Window, WindowId};

use crate::displays::{self, DisplayInfo};
use crate::play::{self, Command, PlayConfig, Shared, Summary};
use crate::producer::{play_list, PlayItem};
use crate::selftest::{self, SelftestOptions, SelftestReport};
use crate::win32::{self, KeepAwake};

/// Événements utilisateur de la boucle.
#[derive(Debug, Clone, Copy)]
pub enum UserEvent {
    /// Le thread de présentation a terminé ; son bilan est dans `Shared::end`.
    Ended,
}

/// Émission demandée en ligne de commande.
pub struct PlayRequest {
    pub campaign: Campaign,
    pub campaign_path: String,
    pub display: Option<usize>,
    pub windowed: Option<(u32, u32)>,
    pub from: Option<String>,
    pub to: Option<String>,
    pub tours: Option<u64>,
    pub seconds: Option<f64>,
    pub lead_in_s: f64,
    pub refresh_override: Option<f64>,
    pub jobs: usize,
    pub slots: usize,
    pub log_path: Option<PathBuf>,
    pub render_threads: usize,
    /// Auto-test : conditions visées (la liste de lecture est alors construite par l'auto-test).
    pub selftest: Option<SelftestOptions>,
}

pub enum Mode {
    Displays,
    Play(Box<PlayRequest>),
}

/// Résultats exploités par `main` après la fin de la boucle.
#[derive(Default)]
pub struct Outcome {
    pub displays: Vec<DisplayInfo>,
    pub summary: Option<Summary>,
    pub selftest: Option<SelftestReport>,
    pub error: Option<String>,
    pub keep_awake_ok: Option<bool>,
    /// Commande d'analyse suggérée (écran et cadence réellement utilisés).
    pub analyze_hint: Option<String>,
}

struct Active {
    window: Arc<Window>,
    cmd: Sender<Command>,
    shared: Shared,
    thread: Option<JoinHandle<()>>,
    driver: Option<JoinHandle<SelftestReport>>,
    _awake: KeepAwake,
}

pub struct App {
    mode: Mode,
    instance: wgpu::Instance,
    proxy: EventLoopProxy<UserEvent>,
    active: Option<Active>,
    started: bool,
    pub outcome: Outcome,
}

/// Cadence utilisée pour l'ordonnancement : la fréquence de l'écran arrondie au centième de Hz,
/// c'est-à-dire exactement la valeur écrite dans les en-têtes (l'analyse reconstruit ainsi le
/// même ordonnancement à partir des seules images).
pub fn header_refresh(hz: f64) -> f64 {
    (hz * 100.0).round() / 100.0
}

/// Émission préparée pour un écran : moteur de rendu, liste de lecture, avertissements,
/// commande d'analyse suggérée.
pub struct Prepared {
    pub renderer: Arc<FrameRenderer>,
    pub list: Vec<PlayItem>,
    pub warnings: Vec<String>,
    pub hint: String,
}

/// Construit le moteur de rendu et la liste de lecture pour l'écran choisi.
pub fn prepare(req: &PlayRequest, display: &DisplayInfo) -> Result<Prepared, String> {
    let (w, h) = req.windowed.unwrap_or((display.width, display.height));
    let hz = match req.refresh_override {
        Some(f) => f,
        None => display
            .refresh_hz()
            .ok_or("fréquence de l'écran inconnue (option --refresh)")?,
    };
    let refresh = header_refresh(hz);
    let registry = registry();
    let renderer = FrameRenderer::new(&req.campaign, &registry, w, h, refresh)
        .map_err(|e| format!("campagne sur {w}×{h} à {refresh} Hz : {e}"))?;
    let list = match &req.selftest {
        Some(o) => selftest::play_list(&renderer, &o.conditions)?,
        None => play_list(&renderer, req.from.as_deref(), req.to.as_deref())?,
    };
    let mut warnings = display.warnings(win32::vrr_user_setting());
    if req.windowed.is_some() {
        warnings.push(format!(
            "Mode fenêtré {w}×{h} (essai) : composition DWM, cadence non représentative d'une \
             émission plein écran."
        ));
    }
    if req.refresh_override.is_some() {
        warnings.push(format!(
            "Cadence imposée par --refresh ({refresh} Hz) au lieu de celle de l'écran ({:?} Hz).",
            display.refresh_hz()
        ));
    }
    if let Some(d) = &req.campaign.display {
        if (d.width, d.height) != (w, h) {
            warnings.push(format!(
                "La campagne vise {}×{} ; affichage à {w}×{h} : passer --screen {w}x{h} à \
                 l'analyse.",
                d.width, d.height
            ));
        }
        if (d.refresh_hz - refresh).abs() > 1e-6 {
            warnings.push(format!(
                "La campagne vise {} Hz ; ordonnancement à {refresh} Hz (en-têtes) : passer \
                 --refresh {refresh} à l'analyse (sinon le champ display de la campagne prime).",
                d.refresh_hz
            ));
        }
    }
    let hint = format!(
        "vqlab analyze <captures> --campaign {} --screen {w}x{h} --refresh {refresh} --out <res>",
        req.campaign_path
    );
    Ok(Prepared {
        renderer: Arc::new(renderer),
        list,
        warnings,
        hint,
    })
}

/// Registre des modulations connues de l'émetteur. Les greffons (Haar P0/P1…) doivent y être
/// enregistrés pour être émis.
pub fn registry() -> ModulationRegistry {
    ModulationRegistry::default()
}

impl App {
    pub fn new(mode: Mode, proxy: EventLoopProxy<UserEvent>) -> App {
        App {
            mode,
            instance: crate::gpu::dx12_instance(),
            proxy,
            active: None,
            started: false,
            outcome: Outcome::default(),
        }
    }

    fn start(
        &mut self,
        event_loop: &ActiveEventLoop,
        monitors: &[(DisplayInfo, MonitorHandle)],
        req: PlayRequest,
    ) -> Result<(), String> {
        let index = req
            .display
            .unwrap_or_else(|| monitors.iter().position(|(d, _)| d.primary).unwrap_or(0));
        let Some((display, monitor)) = monitors.iter().find(|(d, _)| d.index == index) else {
            return Err(format!(
                "écran {index} introuvable ({} écrans, voir `lab-tx displays`)",
                monitors.len()
            ));
        };
        let Prepared {
            renderer,
            list,
            warnings,
            hint,
        } = prepare(&req, display)?;
        self.outcome.analyze_hint = Some(hint);
        for w in &warnings {
            eprintln!("  ! {w}");
        }
        let attrs = match req.windowed {
            None => Window::default_attributes()
                .with_title("VORQALUX Optical Lab - émission")
                .with_decorations(false)
                .with_resizable(false)
                .with_position(monitor.position())
                .with_inner_size(monitor.size())
                .with_fullscreen(Some(Fullscreen::Borderless(Some(monitor.clone())))),
            // Fenêtre d'essai : normale, non prioritaire, sans prise de focus.
            Some((w, h)) => Window::default_attributes()
                .with_title("VORQALUX Optical Lab - essai fenêtré (Échap pour arrêter)")
                .with_resizable(false)
                .with_active(false)
                .with_position(PhysicalPosition::new(
                    monitor.position().x + 40,
                    monitor.position().y + 40,
                ))
                .with_inner_size(PhysicalSize::new(w, h)),
        };
        let window = Arc::new(
            event_loop
                .create_window(attrs)
                .map_err(|e| format!("fenêtre : {e}"))?,
        );
        if req.windowed.is_none() {
            window.set_cursor_visible(false);
            window.focus_window();
        } else {
            // Fenêtre d'essai : coins carrés, sinon DWM masque les coins de la zone cliente.
            use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
            if let Ok(h) = window.window_handle() {
                if let RawWindowHandle::Win32(w) = h.as_raw() {
                    win32::disable_rounded_corners(w.hwnd.get());
                }
            }
        }
        let surface = self
            .instance
            .create_surface(window.clone())
            .map_err(|e| format!("surface wgpu : {e}"))?;
        let cfg = PlayConfig {
            display: display.clone(),
            windowed: req.windowed,
            renderer: renderer.clone(),
            campaign_path: req.campaign_path.clone(),
            list,
            tours: req.tours,
            seconds: req.seconds,
            lead_in_s: req.lead_in_s,
            jobs: req.jobs,
            slots: req.slots,
            log_path: req.log_path.clone(),
            warnings,
            render_threads: req.render_threads,
        };
        let (tx, rx) = mpsc::channel();
        let shared = Shared::default();
        let proxy = self.proxy.clone();
        let awake = KeepAwake::new();
        self.outcome.keep_awake_ok = Some(awake.is_active());
        let thread = play::spawn(
            self.instance.clone(),
            window.clone(),
            surface,
            cfg,
            rx,
            shared.clone(),
            Box::new(move || {
                let _ = proxy.send_event(UserEvent::Ended);
            }),
        )
        .map_err(|e| format!("thread de présentation : {e}"))?;
        let driver = req.selftest.map(|mut opts| {
            // Zone capturée : l'écran (plein écran) ou la zone cliente de la fenêtre d'essai.
            opts.capture_origin = Some(match req.windowed {
                None => (display.x, display.y),
                Some(_) => window
                    .inner_position()
                    .map(|p| (p.x, p.y))
                    .unwrap_or((display.x, display.y)),
            });
            let (cmd, shared, display) = (tx.clone(), shared.clone(), display.clone());
            std::thread::Builder::new()
                .name("vq-lab-tx-selftest".into())
                .spawn(move || selftest::drive(cmd, shared, display, renderer, opts))
                .expect("thread d'auto-test")
        });
        self.active = Some(Active {
            window,
            cmd: tx,
            shared,
            thread: Some(thread),
            driver,
            _awake: awake,
        });
        Ok(())
    }

    fn send(&self, c: Command) {
        if let Some(a) = &self.active {
            let _ = a.cmd.send(c);
        }
    }

    /// Fin d'émission : récupère le bilan et détruit la fenêtre (thread principal).
    fn finish(&mut self, event_loop: &ActiveEventLoop) {
        if let Some(mut a) = self.active.take() {
            if let Some(t) = a.thread.take() {
                let _ = t.join();
            }
            if let Some(s) = a.shared.end.lock().ok().and_then(|mut e| e.take()) {
                self.outcome.error = s.error.clone();
                self.outcome.summary = Some(s);
            }
            self.outcome.selftest = a.driver.take().and_then(|d| d.join().ok());
            drop(a); // détruit la fenêtre et rend la veille
        }
        event_loop.exit();
    }
}

impl ApplicationHandler<UserEvent> for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.started {
            return;
        }
        self.started = true;
        let monitors = displays::enumerate(event_loop);
        self.outcome.displays = monitors.iter().map(|(d, _)| d.clone()).collect();
        match std::mem::replace(&mut self.mode, Mode::Displays) {
            Mode::Displays => event_loop.exit(),
            Mode::Play(req) => {
                if let Err(e) = self.start(event_loop, &monitors, *req) {
                    self.outcome.error = Some(e);
                    event_loop.exit();
                }
            }
        }
    }

    fn user_event(&mut self, event_loop: &ActiveEventLoop, event: UserEvent) {
        match event {
            UserEvent::Ended => self.finish(event_loop),
        }
    }

    fn window_event(&mut self, _event_loop: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
        if !self.active.as_ref().is_some_and(|a| a.window.id() == id) {
            return;
        }
        match &event {
            WindowEvent::KeyboardInput { event: k, .. }
                if k.state == ElementState::Pressed
                    && !k.repeat
                    && k.logical_key == Key::Named(NamedKey::Escape) =>
            {
                self.send(Command::Stop)
            }
            WindowEvent::CloseRequested => self.send(Command::Stop),
            _ => {}
        }
    }

    fn exiting(&mut self, _event_loop: &ActiveEventLoop) {
        // Arrêt propre si la boucle se termine pendant une émission.
        if let Some(mut a) = self.active.take() {
            let _ = a.cmd.send(Command::Stop);
            if let Some(t) = a.thread.take() {
                let _ = t.join();
            }
            if let Some(s) = a.shared.end.lock().ok().and_then(|mut e| e.take()) {
                self.outcome.summary = Some(s);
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

    #[test]
    fn header_refresh_is_the_written_value() {
        assert_eq!(header_refresh(119.99988), 120.0);
        assert_eq!(header_refresh(74.973), 74.97);
        assert_eq!(header_refresh(59.94006), 59.94);
    }
}
