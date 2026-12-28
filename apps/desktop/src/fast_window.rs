//! Diffusion plein écran du profil rapide FF1 (ADR 0012, lot L5) : fil de présentation dédié
//! (priorité « la plus haute »), VSync (Fifo, latence 1), image luma à la résolution native
//! ([`LumaPipeline`], ou [`PlacedLumaPipeline`] si la trame laisse une marge noire), même nombre de
//! rafraîchissements pour chaque état, états préparés d'avance par [`FastPipeline`] (le même que le
//! chemin hors écran), comptes et journal par état ([`Presenter`], [`Ff1TxLog`]).
//!
//! Boucle, une itération par rafraîchissement :
//! 1. si l'état affiché a reçu sa tenue : passer à l'état suivant, DÉJÀ écrit dans l'autre
//!    texture ; s'il n'est pas prêt, re-présenter l'état courant (prolongé, aucun état sauté) ;
//! 2. acquisition du tampon d'échange (bloque jusqu'au rafraîchissement) ;
//! 3. dessin de tout l'écran, soumission, présentation ;
//! 4. si l'autre texture est libre : retrait non bloquant de l'état suivant et écriture
//!    immédiate dans cette texture (la copie dispose de toute la tenue).
//!
//! NOT RUN dans le lot L5 : ce chemin est compilé mais n'a jamais été exécuté (aucune fenêtre
//! ouverte par l'agent) ; cadence réelle, états prolongés et affichage exact sur l'écran A sont
//! à mesurer avec l'utilisateur. Comme pour P0, la cadence est celle des libérations du tampon
//! d'échange (wgpu n'expose pas les statistiques DXGI) : les manqués sont une ESTIMATION.

use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde::Serialize;
use winit::window::{Window, WindowLevel};

use crate::broadcast::{Command, EndReport, GpuInfo, LiveStats, Phase, Shared};
use crate::displays::DisplayInfo;
use crate::fast_gpu::{LumaPipeline, PlacedLumaPipeline};
use crate::fast_log::{Ff1TxLog, Ff1TxLogSummary};
use crate::fast_offscreen::start_line;
use crate::fast_present::{PresentSummary, Presenter, StateMeta};
use crate::fast_prod::{EmissionInfo, EndReason, Event, FastPipeline, FastSource, Next};
use crate::fast_settings::FastSettings;
use crate::gpu::choose_target_format;
use crate::system;
use crate::txlog::TxLogTarget;

/// Nature recopiée dans le bilan et le journal.
pub const NATURE: &str = "écran";

/// Travail confié au fil de présentation.
pub struct FastJob {
    pub source: FastSource,
    /// Coin de la trame dans l'écran.
    pub origin: (u32, u32),
    pub settings: FastSettings,
    pub display: DisplayInfo,
    pub hz: f64,
    pub txlog: Option<TxLogTarget>,
    /// Bilan déposé à la fin (lu par `main`).
    pub result: Arc<Mutex<Option<FastWindowOutcome>>>,
}

/// Bilan de la diffusion plein écran.
#[derive(Debug, Clone, Serialize)]
pub struct FastWindowOutcome {
    pub nature: &'static str,
    pub display: String,
    pub refresh_hz: f64,
    pub hold: u32,
    pub nominal_states_per_s: f64,
    pub emission: EmissionInfo,
    pub end_reason: Option<EndReason>,
    /// Cause de l'arrêt : fin de la production, durée, Échap ou erreur.
    pub stopped_by: String,
    pub presents: PresentSummary,
    pub acquire_failures: u64,
    pub gpu: Option<GpuInfo>,
    pub present_thread_priority_raised: bool,
    pub precalc_priority_raised: bool,
    pub cpu_s: Option<f64>,
    pub warnings: Vec<String>,
    pub txlog: Option<Ff1TxLogSummary>,
    pub error: Option<String>,
}

/// Image à l'écran : trame de la taille de l'écran, ou placée au centre d'un fond noir.
enum Image {
    Full(LumaPipeline),
    Placed(PlacedLumaPipeline),
}

impl Image {
    fn upload(&self, queue: &wgpu::Queue, slot: usize, luma: &[u8]) {
        match self {
            Image::Full(p) => p.upload(queue, slot, luma),
            Image::Placed(p) => p.upload(queue, slot, luma),
        }
    }

    fn draw(&self, pass: &mut wgpu::RenderPass<'_>, slot: usize) {
        match self {
            Image::Full(p) => p.draw(pass, slot),
            Image::Placed(p) => p.draw(pass, slot),
        }
    }
}

/// Lance le fil de présentation (même contrat que `broadcast::spawn` : fenêtre et surface
/// créées sur le fil principal, bilan dans `shared.end`, puis `on_end`).
pub fn spawn(
    instance: wgpu::Instance,
    window: Arc<Window>,
    surface: wgpu::Surface<'static>,
    job: FastJob,
    commands: Receiver<Command>,
    shared: Shared,
    on_end: Box<dyn FnOnce() + Send>,
) -> std::io::Result<std::thread::JoinHandle<()>> {
    std::thread::Builder::new()
        .name("vq-ff1-present".into())
        .spawn(move || {
            let result = job.result.clone();
            let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                present_thread(instance, window, surface, job, commands, &shared)
            }));
            let stats = match r {
                Ok(s) => s,
                Err(payload) => {
                    let msg = payload
                        .downcast_ref::<String>()
                        .cloned()
                        .or_else(|| payload.downcast_ref::<&str>().map(|m| (*m).to_string()))
                        .unwrap_or_else(|| "cause inconnue".into());
                    let mut s = shared
                        .stats
                        .lock()
                        .map(|s| s.clone())
                        .unwrap_or_else(|e| e.into_inner().clone());
                    s.error = Some(format!("fil de présentation FF1 interrompu : {msg}"));
                    s.phase = Phase::Ended;
                    if let Ok(mut out) = result.lock() {
                        if let Some(o) = out.as_mut() {
                            o.error = s.error.clone();
                        }
                    }
                    s
                }
            };
            *shared.stats.lock().unwrap_or_else(|e| e.into_inner()) = stats.clone();
            *shared.end.lock().unwrap_or_else(|e| e.into_inner()) = Some(EndReport {
                stats,
                session: None,
                resume_state: None,
            });
            on_end();
        })
}

struct Run<'a> {
    stats: LiveStats,
    shared: &'a Shared,
    out: FastWindowOutcome,
    result: Arc<Mutex<Option<FastWindowOutcome>>>,
}

impl Run<'_> {
    fn publish(&self) {
        if let Ok(mut s) = self.shared.stats.lock() {
            *s = self.stats.clone();
        }
    }

    fn end(mut self, error: Option<String>) -> LiveStats {
        self.stats.error = error.clone();
        self.stats.phase = Phase::Ended;
        self.out.error = error;
        self.publish();
        if let Ok(mut r) = self.result.lock() {
            *r = Some(self.out);
        }
        self.stats
    }
}

fn present_thread(
    instance: wgpu::Instance,
    window: Arc<Window>,
    surface: wgpu::Surface<'static>,
    job: FastJob,
    commands: Receiver<Command>,
    shared: &Shared,
) -> LiveStats {
    let FastJob {
        source,
        origin,
        settings,
        display,
        hz,
        txlog,
        result,
    } = job;
    let hold = settings.hold;
    let mut warnings = settings.warnings();
    warnings.extend(display.warnings(system::vrr_user_setting()));
    let mut run = Run {
        stats: LiveStats {
            display: display.label(),
            schedule: match &source.info.program {
                None => format!("ff1 code {} tenue {hold}", source.info.format.code),
                Some(p) => format!("ff1 programme {} tenue {hold}", p.text),
            },
            nominal_hz: hz,
            ..LiveStats::default()
        },
        shared,
        out: FastWindowOutcome {
            nature: NATURE,
            display: display.label(),
            refresh_hz: hz,
            hold,
            nominal_states_per_s: hz / f64::from(hold),
            emission: source.info.clone(),
            end_reason: None,
            stopped_by: String::new(),
            presents: PresentSummary::default(),
            acquire_failures: 0,
            gpu: None,
            present_thread_priority_raised: false,
            precalc_priority_raised: false,
            cpu_s: None,
            warnings: Vec::new(),
            txlog: None,
            error: None,
        },
        result,
    };
    run.publish();

    // --- Adaptateur : de préférence le GPU qui pilote la sortie (comme P0).
    let adapters = pollster::block_on(instance.enumerate_adapters(crate::system::GRAPHICS));
    let driving = display.adapter_pci.and_then(|(ven, dev)| {
        adapters.iter().find(|a| {
            let i = a.get_info();
            i.vendor == ven && i.device == dev && a.is_surface_supported(&surface)
        })
    });
    let adapter = match driving {
        Some(a) => a.clone(),
        None => match pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::None,
            compatible_surface: Some(&surface),
            ..Default::default()
        })) {
            Ok(a) => a,
            Err(e) => return run.end(Some(format!("aucun adaptateur graphique compatible : {e}"))),
        },
    };
    let adapter_drives_output = driving.is_some();
    drop(adapters);
    let (device, queue) =
        match pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("vq-tx-ff1"),
            ..Default::default()
        })) {
            Ok(dq) => dq,
            Err(e) => return run.end(Some(format!("périphérique graphique : {e}"))),
        };
    let gpu_error: Arc<Mutex<Option<String>>> = Arc::new(Mutex::new(None));
    {
        let slot = gpu_error.clone();
        device.on_uncaptured_error(Arc::new(move |e: wgpu::Error| {
            let mut s = slot.lock().unwrap_or_else(|p| p.into_inner());
            if s.is_none() {
                *s = Some(e.to_string());
            }
        }));
    }
    let take_gpu_error = move || gpu_error.lock().unwrap_or_else(|p| p.into_inner()).take();
    let caps = surface.get_capabilities(&adapter);
    let Some(format) = choose_target_format(&caps.formats) else {
        return run.end(Some(format!(
            "aucun format 8 bits non sRGB proposé par la surface : {:?}",
            caps.formats
        )));
    };
    if !caps.present_modes.contains(&wgpu::PresentMode::Fifo) {
        return run.end(Some(
            "mode de présentation Fifo (VSync) indisponible".into(),
        ));
    }
    let color_space = if caps
        .color_spaces(format)
        .contains(wgpu::SurfaceColorSpaces::SRGB)
    {
        wgpu::SurfaceColorSpace::Srgb
    } else {
        wgpu::SurfaceColorSpace::Auto
    };

    // --- Taille : fenêtre plein écran = écran, qui contient la trame FF1, pixel pour pixel.
    let f = source.info.format;
    let want = (display.width, display.height);
    let (w, h) = (u32::from(f.width), u32::from(f.height));
    if origin.0 + w > want.0 || origin.1 + h > want.1 {
        return run.end(Some(format!(
            "trame FF1 {w}×{h} en ({}, {}) hors de l'écran {}×{}",
            origin.0, origin.1, want.0, want.1
        )));
    }
    let deadline = Instant::now() + Duration::from_secs(3);
    let mut size = window.inner_size();
    while (size.width, size.height) != want && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(10));
        size = window.inner_size();
    }
    if (size.width, size.height) != want {
        return run.end(Some(format!(
            "la fenêtre plein écran mesure {}×{} px au lieu de {}×{} px physiques \
             (mise à l'échelle DPI ou plein écran refusé) : la trame FF1 exige pixel d'écran = \
             pixel de texture",
            size.width, size.height, want.0, want.1
        )));
    }
    let config = wgpu::SurfaceConfiguration {
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        format,
        color_space,
        width: want.0,
        height: want.1,
        present_mode: wgpu::PresentMode::Fifo,
        desired_maximum_frame_latency: 1,
        alpha_mode: wgpu::CompositeAlphaMode::Opaque,
        view_formats: vec![],
    };
    surface.configure(&device, &config);
    if let Some(e) = take_gpu_error() {
        return run.end(Some(format!("configuration de la surface refusée : {e}")));
    }
    // Premier plan APRÈS la chaîne d'échange (voir `broadcast.rs`).
    if std::env::var_os("VQ_NO_TOPMOST").is_none() {
        window.set_window_level(WindowLevel::AlwaysOnTop);
        window.focus_window();
    }
    let info = adapter.get_info();
    let hdr = surface
        .display_hdr_info(&adapter)
        .coarse
        .and_then(|c| c.high_dynamic_range);
    if hdr == Some(true) {
        warnings.push(
            "HDR ACTIF d'après la surface : les niveaux affichés ne sont pas les octets émis \
             (HDR non géré par le profil rapide)"
                .into(),
        );
    }
    if !adapter_drives_output {
        warnings.push("GPU de repli : peut-être autre que celui qui pilote la sortie".into());
    }
    let gpu = GpuInfo {
        adapter: info.name.clone(),
        backend: format!("{:?}", info.backend),
        device_type: format!("{:?}", info.device_type),
        surface_format: format!("{format:?}"),
        color_space: format!("{color_space:?}"),
        present_mode: "Fifo".into(),
        frame_latency: 1,
        adapter_drives_output,
        surface_size: want,
        window_size: (size.width, size.height),
        hdr_active: hdr,
    };
    run.stats.gpu = Some(gpu.clone());
    run.out.gpu = Some(gpu);
    for w in &warnings {
        eprintln!("  ! {w}");
    }
    run.out.warnings = warnings.clone();

    // --- Journal, texture, pré-calcul.
    let anchor_ns = system::now_ns();
    let utc = crate::emission::utc_rfc3339(std::time::SystemTime::now());
    let mut log = match &txlog {
        Some(t) => match Ff1TxLog::create(
            &t.path,
            t.max_bytes,
            &start_line(
                NATURE,
                &source.info,
                hold,
                hz,
                display.label(),
                anchor_ns,
                Some(utc),
                &warnings,
                system::TX_PLATFORM,
            ),
        ) {
            Ok(l) => Some(l),
            Err(e) => return run.end(Some(format!("journal {} : {e}", t.path.display()))),
        },
        None => None,
    };
    let luma = if (w, h) == want {
        Image::Full(LumaPipeline::new(&device, format, w, h))
    } else {
        Image::Placed(PlacedLumaPipeline::new(
            &device, &queue, format, w, h, origin,
        ))
    };
    let pipeline = match FastPipeline::spawn(source, settings.max_states) {
        Ok(p) => p,
        Err(e) => return run.end(Some(format!("pré-calcul : {e}"))),
    };
    let mut presenter = Presenter::new(hold, hz, true);
    let mut acquire_failures = 0u64;
    let mut front = 0usize;
    let mut back: Option<StateMeta> = None;
    let mut ended: Option<EndReason> = None;
    let mut error: Option<String> = None;
    let mut stopped_by = String::new();

    // Retrait d'un état et écriture dans l'emplacement `slot`.
    let fetch = |ev: Next,
                 slot: usize,
                 back: &mut Option<StateMeta>,
                 ended: &mut Option<EndReason>|
     -> Result<(), String> {
        match ev {
            Next::Ready(Event::State(st)) => {
                let t = Instant::now();
                luma.upload(&queue, slot, &st.luma);
                let mut meta = StateMeta::of(&st);
                meta.upload_ms = Some(t.elapsed().as_secs_f64() * 1e3);
                pipeline.recycle(st.luma);
                *back = Some(meta);
                Ok(())
            }
            Next::Ready(Event::End(r)) => {
                *ended = Some(r);
                Ok(())
            }
            Next::Ready(Event::Failed(e)) => Err(format!("émission arrêtée : {e}")),
            Next::Pending => Ok(()),
            Next::Closed => Err("fil de pré-calcul arrêté".into()),
        }
    };
    // Amorçage : premier état (bloquant borné, avant le premier affichage), puis le suivant.
    if let Err(e) = fetch(
        pipeline.next_timeout(Duration::from_secs(60)),
        0,
        &mut back,
        &mut ended,
    ) {
        return run.end(Some(e));
    }
    let Some(first) = back.take() else {
        return run.end(Some(match ended {
            Some(r) => format!("aucun état à présenter ({})", r.label()),
            None => "pré-calcul initial : aucun état en 60 s".into(),
        }));
    };
    let first_upload = first.upload_ms;
    presenter.switch_to(first);
    if let Some(u) = first_upload {
        presenter.set_upload_ms(u);
    }
    if ended.is_none() {
        if let Err(e) = fetch(
            pipeline.next_timeout(Duration::from_secs(10)),
            1,
            &mut back,
            &mut ended,
        ) {
            return run.end(Some(e));
        }
    }
    let prio = system::raise_current_thread_priority(true);
    run.out.present_thread_priority_raised = prio;
    run.out.precalc_priority_raised = pipeline.priority_raised();
    let cpu0 = system::process_cpu_time();
    let mut t_first: Option<u64> = None;
    let mut last_publish = Instant::now();
    run.stats.phase = Phase::Running;
    run.publish();

    loop {
        if let Some(e) = take_gpu_error() {
            error = Some(format!("erreur graphique : {e}"));
            break;
        }
        let mut stop = false;
        loop {
            match commands.try_recv() {
                Ok(Command::Stop) => stop = true,
                // Profil rapide : ni pause ni gel (un état figé n'apporte rien au récepteur).
                Ok(Command::Freeze(_))
                | Ok(Command::Pause)
                | Ok(Command::Resume)
                | Ok(Command::TogglePause) => {}
                Err(mpsc::TryRecvError::Empty) => break,
                Err(mpsc::TryRecvError::Disconnected) => {
                    stop = true;
                    break;
                }
            }
        }
        if stop {
            stopped_by = "Échap ou fermeture de la fenêtre".into();
            break;
        }
        if let (Some(max), Some(t0)) = (settings.max_seconds, t_first) {
            if system::now_ns().saturating_sub(t0) as f64 >= max * 1e9 {
                stopped_by = format!("durée de {max} s atteinte");
                break;
            }
        }
        // 1. Tenue atteinte : état suivant (déjà dans l'autre texture) ou prolongation.
        let mut underflow = false;
        if presenter.needs_next() {
            match back.take() {
                Some(meta) => {
                    front ^= 1;
                    if let (Some(rec), Some(l)) = (presenter.switch_to(meta), log.as_mut()) {
                        l.line(&rec, false);
                    }
                }
                None if ended.is_some() => {
                    stopped_by = ended.map_or(String::new(), |r| r.label().to_string());
                    break;
                }
                None => underflow = true,
            }
        }
        // 2. Acquisition (bloque jusqu'au rafraîchissement).
        let frame = match surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(t)
            | wgpu::CurrentSurfaceTexture::Suboptimal(t) => t,
            wgpu::CurrentSurfaceTexture::Timeout | wgpu::CurrentSurfaceTexture::Occluded => {
                acquire_failures += 1;
                std::thread::sleep(Duration::from_millis(2));
                continue;
            }
            wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                acquire_failures += 1;
                surface.configure(&device, &config);
                continue;
            }
            wgpu::CurrentSurfaceTexture::Validation => {
                error = Some("erreur de validation de la surface".into());
                break;
            }
        };
        let now_ns = system::now_ns();
        // 3. Dessin et présentation.
        let view = frame
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("vq-ff1-frame"),
        });
        {
            let pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("vq-ff1-frame"),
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
            let mut pass = pass.forget_lifetime();
            luma.draw(&mut pass, front);
        }
        queue.submit([encoder.finish()]);
        window.pre_present_notify();
        queue.present(frame);
        let done_ns = system::now_ns();
        presenter.on_present(now_ns, underflow);
        if t_first.is_none() {
            t_first = Some(now_ns);
            let unix_ms = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_millis() as u64);
            if let Some(l) = log.as_mut() {
                l.line(
                    &serde_json::json!({
                        "type": "first_present",
                        "present": 0,
                        "t_acquired_ns": now_ns,
                        "t_presented_ns": done_ns,
                        "unix_ms": unix_ms,
                        "seq": presenter.current_seq(),
                    }),
                    true,
                );
            }
            eprintln!("vorqalux : première image FF1 présentée (unix_ms {unix_ms})");
        }
        // 4. Emplacement libre : écrire l'état suivant dès qu'il est prêt.
        if back.is_none() && ended.is_none() {
            if let Err(e) = fetch(pipeline.try_next(), front ^ 1, &mut back, &mut ended) {
                error = Some(e);
                break;
            }
        }
        if last_publish.elapsed() >= Duration::from_millis(100) {
            last_publish = Instant::now();
            let s = presenter.summary();
            run.stats.presents = s.presents;
            run.stats.pipeline_underflows = s.underflow_presents;
            run.stats.late_presents = s.late_presents;
            run.stats.missed_refreshes_est = s.missed_refreshes_est;
            run.stats.acquire_failures = acquire_failures;
            run.stats.elapsed_s = s.span_s;
            run.stats.logical_frames = s.states_presented;
            run.publish();
        }
    }

    // --- Fin.
    if let (Some(rec), Some(l)) = (presenter.finish(), log.as_mut()) {
        l.line(&rec, false);
    }
    drop(pipeline);
    let s = presenter.summary();
    run.stats.presents = s.presents;
    run.stats.pipeline_underflows = s.underflow_presents;
    run.stats.late_presents = s.late_presents;
    run.stats.missed_refreshes_est = s.missed_refreshes_est;
    run.stats.acquire_failures = acquire_failures;
    run.stats.elapsed_s = s.span_s;
    run.stats.logical_frames = s.states_presented;
    if s.span_s > 0.0 {
        run.stats.measured_hz_mean = (s.presents.saturating_sub(1)) as f64 / s.span_s;
    }
    let cpu = system::process_cpu_time()
        .zip(cpu0)
        .map(|(a, b)| a.saturating_sub(b).as_secs_f64());
    run.stats.cpu_s = cpu;
    run.out.cpu_s = cpu;
    run.out.presents = s;
    run.out.end_reason = ended;
    run.out.acquire_failures = acquire_failures;
    run.out.stopped_by = if error.is_some() {
        "erreur".into()
    } else {
        stopped_by
    };
    if let Some(l) = log.take() {
        run.out.txlog = Some(l.finish(&serde_json::json!({
            "type": "end",
            "nature": NATURE,
            "end_reason": run.out.end_reason,
            "stopped_by": run.out.stopped_by,
            "presents": run.out.presents,
            "acquire_failures": acquire_failures,
            "error": error,
        })));
    }
    drop(luma);
    drop(surface);
    drop(window);
    run.end(error)
}
