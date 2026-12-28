//! Émission du profil rapide FF1 dans une FENÊTRE redimensionnable (écran Envoyer, surface
//! « Fenêtre ») : fil de présentation dédié, VSync (Fifo, latence 1), chaîne d'échange à la
//! taille EXACTE de la zone cliente (pixels physiques), trame FF1 de la règle de la façade
//! (`vorqalux_tx::runtime::surface`) dessinée au pixel près au centre ([`PlacedLumaPipeline`]),
//! le reste noir. Le chemin plein écran (`fast_window`) n'est pas modifié.
//!
//! Un SEGMENT est une émission à trame fixe : producteur et rendu ([`FastSource`]), pré-calcul
//! ([`FastPipeline`]), comptes ([`Presenter`]). Changement de taille de la zone cliente, d'écran,
//! d'échelle ou de fréquence ([`crate::window_surface::Driver`]) : le segment cesse AUSSITÔT (image
//! noire, aucune image étirée ni mi-dessinée : la trame n'est dessinée que si la chaîne
//! d'échange a la taille pour laquelle elle a été construite), puis, la taille stable depuis
//! [`crate::window_surface::DEBOUNCE`], un nouveau segment est construit sur un fil à part et émet le
//! MÊME fichier : même manifeste (contrôlé), même étiquette, compteur d'état qui CONTINUE (en
//! session mêlée, le tour de départ du carrousel en dépend : symboles neufs ; à un type, le
//! carrousel repart de son tour 0). La fréquence de l'écran est relue à chaque segment (cadence
//! nominale du nouvel écran ; cadence mesurée remise à zéro).
//!
//! Limites (dites aussi par le retour du lot) : la session d'émission ne pouvant pas être
//! reprise d'un producteur FF1 (`vq-sched` n'a pas d'`into_session`), chaque nouveau segment
//! repréparé le fichier (SHA-256 et Merkle, même manifeste exigé) sur son fil de construction,
//! pendant l'image noire ; le journal par présentation (`--txlog`) et l'émission bornée à un
//! tour (`--single-pass`) restent réservés au plein écran.
//!
//! NOT RUN : aucune fenêtre n'a été ouverte par le lot ; la logique de décision est testée sans
//! fenêtre (`crate::window_surface`), le dessin placé l'est sur GPU hors écran (`fast_gpu`).

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use vorqalux_tx::runtime::surface::SurfaceFit;
use vorqalux_tx::{PolicyChoice, TxConfig, TxSession};
use winit::window::{Window, WindowLevel};

use crate::broadcast::{Command, EndReport, GpuInfo, LiveStats, Phase as LivePhase, Shared};
use crate::displays::DisplayInfo;
use crate::fast_args::FastRequest;
use crate::fast_gpu::PlacedLumaPipeline;
use crate::fast_present::{PresentSummary, Presenter, StateMeta};
use crate::fast_prod::{EndReason, Event, FastPipeline, FastSource, Next};
use crate::fast_window::FastWindowOutcome;
use crate::gpu::choose_target_format;
use crate::system;
use crate::window_surface::{
    merge_presents, plan, type_lines, Driver, Phase, SurfaceLive, Target, DEBOUNCE,
};

/// Nature recopiée dans le bilan.
pub const NATURE: &str = "fenêtre redimensionnable";

/// Changement observé par la boucle d'événements (fil principal) sur la fenêtre d'émission.
#[derive(Debug, Clone)]
pub struct SurfaceEvent {
    /// Zone cliente (pixels physiques).
    pub size: (u32, u32),
    /// Écran qui affiche la fenêtre, s'il a changé ou s'il est connu.
    pub display: Option<DisplayInfo>,
}

/// Premier segment, construit avant la fenêtre (mêmes contrôles que le plein écran).
pub struct FirstSegment {
    pub target: Target,
    pub fit: SurfaceFit,
    pub source: FastSource,
}

/// Travail confié au fil de présentation de la fenêtre.
pub struct ResizableJob {
    pub first: FirstSegment,
    /// Fichier émis (repréparé à chaque nouveau segment) et identité de son manifeste.
    pub file: PathBuf,
    pub manifest_id: [u8; 32],
    /// Émission DEMANDÉE (tenue et trame refaites à chaque segment, pour son écran et sa taille).
    pub request: FastRequest,
    pub events: Receiver<SurfaceEvent>,
    pub live: Arc<Mutex<SurfaceLive>>,
    pub result: Arc<Mutex<Option<FastWindowOutcome>>>,
}

/// Lance le fil de présentation (même contrat que `fast_window::spawn`).
pub fn spawn(
    instance: wgpu::Instance,
    window: Arc<Window>,
    surface: wgpu::Surface<'static>,
    job: ResizableJob,
    commands: Receiver<Command>,
    shared: Shared,
    on_end: Box<dyn FnOnce() + Send>,
) -> std::io::Result<JoinHandle<()>> {
    std::thread::Builder::new()
        .name("vq-ff1-surface".into())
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
                    s.error = Some(format!("fil de la fenêtre d'émission interrompu : {msg}"));
                    s.phase = LivePhase::Ended;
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

/// Construction d'un segment sur un fil à part.
struct Build {
    fit: SurfaceFit,
    handle: JoinHandle<Result<FastSource, String>>,
}

/// Erreur d'un segment qui arrête toute l'émission (fichier changé, session arrêtée).
const FATAL: &str = "émission arrêtée : ";

/// Prépare de nouveau le fichier (même manifeste exigé), puis producteur et rendu de la trame.
fn spawn_build(
    file: PathBuf,
    manifest_id: [u8; 32],
    fit: SurfaceFit,
    counter: Option<u32>,
    cancel: Arc<AtomicBool>,
) -> std::io::Result<Build> {
    let mut settings = fit.settings.clone();
    if counter.is_some() {
        settings.initial_counter = counter;
    }
    let (w, h) = (u32::from(fit.frame.0), u32::from(fit.frame.1));
    let handle = std::thread::Builder::new()
        .name("vq-ff1-segment".into())
        .spawn(move || {
            let session = TxSession::open(
                &file,
                &TxConfig {
                    policy: PolicyChoice::P0Carousel,
                    ..TxConfig::default()
                },
                &mut |_, _| {},
                &cancel,
            )
            .map_err(|e| format!("{FATAL}nouvelle préparation de {} : {e}", file.display()))?;
            if *session.manifest_id() != manifest_id {
                return Err(format!(
                    "{FATAL}le fichier {} a changé depuis sa préparation (autre manifeste)",
                    file.display()
                ));
            }
            crate::fast_offscreen::source_for(session, w, h, &settings, system::TX_PLATFORM)
                .map(|(s, _, _)| s)
        })?;
    Ok(Build { fit, handle })
}

/// Segment en cours d'émission.
struct Segment {
    fit: SurfaceFit,
    luma: PlacedLumaPipeline,
    pipeline: FastPipeline,
    presenter: Presenter,
    front: usize,
    back: Option<StateMeta>,
    /// Un état est à l'écran (sinon : image noire en attendant le premier).
    shown: bool,
    ended: Option<EndReason>,
}

struct Totals {
    presents: PresentSummary,
    acquire_failures: u64,
    /// États retirés du pré-calcul (borne `--states`).
    fetched: u64,
    /// Compteur du prochain état : le segment suivant le continue.
    next_counter: Option<u32>,
    segments: u32,
    transitions: u32,
}

/// Programme et tenue d'un segment (affichage).
fn schedule(fit: &SurfaceFit) -> String {
    format!(
        "ff1 {} tenue {} (fenêtre)",
        fit.program_text(),
        fit.settings.hold
    )
}

fn fr(v: f64, d: usize) -> String {
    format!("{v:.d$}").replace('.', ",")
}

fn present_thread(
    instance: wgpu::Instance,
    window: Arc<Window>,
    surface: wgpu::Surface<'static>,
    job: ResizableJob,
    commands: Receiver<Command>,
    shared: &Shared,
) -> LiveStats {
    let ResizableJob {
        first,
        file,
        manifest_id,
        request,
        events,
        live,
        result,
    } = job;
    let settings = first.fit.settings.clone();
    let mut stats = LiveStats {
        display: first.target.display.label(),
        schedule: schedule(&first.fit),
        nominal_hz: first.fit.hz,
        ..LiveStats::default()
    };
    let mut out = FastWindowOutcome {
        nature: NATURE,
        display: first.target.display.label(),
        refresh_hz: first.fit.hz,
        hold: settings.hold,
        nominal_states_per_s: first.fit.states_per_s,
        emission: first.source.info.clone(),
        end_reason: None,
        stopped_by: String::new(),
        presents: PresentSummary::default(),
        acquire_failures: 0,
        gpu: None,
        present_thread_priority_raised: false,
        precalc_priority_raised: false,
        cpu_s: None,
        warnings: settings.warnings(),
        txlog: None,
        error: None,
    };
    let publish = |stats: &LiveStats| {
        if let Ok(mut s) = shared.stats.lock() {
            *s = stats.clone();
        }
    };
    let set_live = |f: &dyn Fn(&mut SurfaceLive)| {
        if let Ok(mut l) = live.lock() {
            f(&mut l);
        }
    };
    let finish = |mut stats: LiveStats, mut out: FastWindowOutcome, error: Option<String>| {
        stats.error = error.clone();
        stats.phase = LivePhase::Ended;
        out.error = error;
        if let Ok(mut s) = shared.stats.lock() {
            *s = stats.clone();
        }
        if let Ok(mut r) = result.lock() {
            *r = Some(out);
        }
        stats
    };
    publish(&stats);

    // --- Adaptateur et périphérique (comme le plein écran).
    let display0 = first.target.display.clone();
    let adapters = pollster::block_on(instance.enumerate_adapters(crate::system::GRAPHICS));
    let driving = display0.adapter_pci.and_then(|(ven, dev)| {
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
            Err(e) => {
                return finish(
                    stats,
                    out,
                    Some(format!("aucun adaptateur graphique compatible : {e}")),
                )
            }
        },
    };
    let adapter_drives_output = driving.is_some();
    drop(adapters);
    let (device, queue) =
        match pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("vq-tx-ff1-surface"),
            ..Default::default()
        })) {
            Ok(dq) => dq,
            Err(e) => return finish(stats, out, Some(format!("périphérique graphique : {e}"))),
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
        let e = format!(
            "aucun format 8 bits non sRGB proposé par la surface : {:?}",
            caps.formats
        );
        return finish(stats, out, Some(e));
    };
    if !caps.present_modes.contains(&wgpu::PresentMode::Fifo) {
        return finish(
            stats,
            out,
            Some("mode de présentation Fifo (VSync) indisponible".into()),
        );
    }
    let color_space = if caps
        .color_spaces(format)
        .contains(wgpu::SurfaceColorSpaces::SRGB)
    {
        wgpu::SurfaceColorSpace::Srgb
    } else {
        wgpu::SurfaceColorSpace::Auto
    };
    let mut config = wgpu::SurfaceConfiguration {
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        format,
        color_space,
        width: 0,
        height: 0,
        present_mode: wgpu::PresentMode::Fifo,
        desired_maximum_frame_latency: 1,
        alpha_mode: wgpu::CompositeAlphaMode::Opaque,
        view_formats: vec![],
    };
    // Chaîne d'échange à la taille EXACTE de la zone cliente (0 : fenêtre réduite, rien).
    let configure = |config: &mut wgpu::SurfaceConfiguration, size: (u32, u32)| {
        if size.0 > 0 && size.1 > 0 && (config.width, config.height) != size {
            config.width = size.0;
            config.height = size.1;
            surface.configure(&device, config);
        }
    };
    let client = window.inner_size();
    configure(&mut config, (client.width, client.height));
    if let Some(e) = take_gpu_error() {
        return finish(
            stats,
            out,
            Some(format!("configuration de la surface refusée : {e}")),
        );
    }
    if std::env::var_os("VQ_NO_TOPMOST").is_none() {
        window.set_window_level(WindowLevel::AlwaysOnTop);
        window.focus_window();
    }
    let info = adapter.get_info();
    let hdr = surface
        .display_hdr_info(&adapter)
        .coarse
        .and_then(|c| c.high_dynamic_range);
    let mut warnings = settings.warnings();
    warnings.extend(display0.warnings(system::vrr_user_setting()));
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
    warnings.push(
        "fenêtre : image composée par le bureau Windows (cadence et états prolongés jamais \
         mesurés en fenêtre ; seul le plein écran a été filmé)"
            .into(),
    );
    let gpu = GpuInfo {
        adapter: info.name.clone(),
        backend: format!("{:?}", info.backend),
        device_type: format!("{:?}", info.device_type),
        surface_format: format!("{format:?}"),
        color_space: format!("{color_space:?}"),
        present_mode: "Fifo".into(),
        frame_latency: 1,
        adapter_drives_output,
        surface_size: (config.width, config.height),
        window_size: (client.width, client.height),
        hdr_active: hdr,
    };
    stats.gpu = Some(gpu.clone());
    out.gpu = Some(gpu);
    out.warnings = warnings;

    // --- Décisions : la première cible est celle construite avant la fenêtre ; si la zone
    // cliente réelle diffère (échelle, écran trop petit), elle est abandonnée et refaite.
    let now = Instant::now();
    let mut driver = Driver::new(first.target.clone(), now, DEBOUNCE);
    driver.building(first.target.key());
    let mut ready: Option<(SurfaceFit, FastSource)> = Some((first.fit, first.source));
    let actual = Target {
        size: (client.width, client.height),
        display: first.target.display.clone(),
    };
    if driver.observe(actual, now) {
        // Zone cliente autre que prévue : la première construction est abandonnée.
        ready = None;
    }
    let cancel = Arc::new(AtomicBool::new(false));
    let mut build: Option<Build> = None;
    let mut discarded: Vec<JoinHandle<Result<FastSource, String>>> = Vec::new();
    let mut seg: Option<Segment> = None;
    let mut totals = Totals {
        presents: PresentSummary::default(),
        acquire_failures: 0,
        fetched: 0,
        next_counter: None,
        segments: 0,
        transitions: 0,
    };
    let mut error: Option<String> = None;
    let mut stopped_by = String::new();
    let mut ended: Option<EndReason> = None;
    let mut t_first: Option<u64> = None;
    let mut last_publish = Instant::now();
    let prio = system::raise_current_thread_priority(true);
    out.present_thread_priority_raised = prio;
    let cpu0 = system::process_cpu_time();
    stats.phase = LivePhase::Running;
    publish(&stats);

    // Fin d'un segment : comptes cumulés, pré-calcul arrêté, compteur à continuer.
    let end_segment = |s: Segment, totals: &mut Totals| {
        let mut s = s;
        s.presenter.finish();
        merge_presents(&mut totals.presents, &s.presenter.summary());
        drop(s.pipeline);
    };

    loop {
        if let Some(e) = take_gpu_error() {
            error = Some(format!("erreur graphique : {e}"));
            break;
        }
        let mut stop = false;
        loop {
            match commands.try_recv() {
                Ok(Command::Stop) => stop = true,
                Ok(_) => {}
                Err(mpsc::TryRecvError::Empty) => break,
                Err(mpsc::TryRecvError::Disconnected) => {
                    stop = true;
                    break;
                }
            }
        }
        if stop {
            stopped_by = "Échap, bouton ou fermeture de la fenêtre".into();
            break;
        }
        if let (Some(max), Some(t0)) = (settings.max_seconds, t_first) {
            if system::now_ns().saturating_sub(t0) as f64 >= max * 1e9 {
                stopped_by = format!("durée de {max} s atteinte");
                break;
            }
        }
        let now = Instant::now();
        // 1. Changements de la fenêtre : événements du fil principal, puis taille réelle.
        let mut targets: Vec<Target> = events
            .try_iter()
            .map(|ev| Target {
                size: ev.size,
                display: ev
                    .display
                    .unwrap_or_else(|| driver.latest().display.clone()),
            })
            .collect();
        let client = window.inner_size();
        let client = (client.width, client.height);
        if client != driver.latest().size {
            targets.push(Target {
                size: client,
                display: driver.latest().display.clone(),
            });
        }
        for t in targets {
            if driver.observe(t, now) {
                totals.transitions += 1;
                if let Some(s) = seg.take() {
                    end_segment(s, &mut totals);
                }
                if let Some(b) = build.take() {
                    discarded.push(b.handle);
                }
                ready = None;
            }
        }
        configure(&mut config, client);
        // 2. Taille stable : plan de la trame, construction sur un fil à part.
        if build.is_none() && ready.is_none() {
            if let Some(t) = driver.due(now).cloned() {
                match plan(&t, &request) {
                    Ok(fit) => {
                        match spawn_build(
                            file.clone(),
                            manifest_id,
                            fit,
                            totals.next_counter,
                            cancel.clone(),
                        ) {
                            Ok(b) => {
                                driver.building(t.key());
                                build = Some(b);
                            }
                            Err(e) => {
                                error = Some(format!("fil de construction : {e}"));
                                break;
                            }
                        }
                    }
                    Err(e) => {
                        set_live(&|l| l.note = Some(e.clone()));
                        driver.suspend(t.key(), e);
                    }
                }
            }
        }
        if build.as_ref().is_some_and(|b| b.handle.is_finished()) {
            if let Some(b) = build.take() {
                match b.handle.join() {
                    Ok(Ok(src)) => ready = Some((b.fit, src)),
                    Ok(Err(e)) if e.starts_with(FATAL) => {
                        error = Some(e);
                        break;
                    }
                    Ok(Err(e)) => {
                        set_live(&|l| l.note = Some(e.clone()));
                        driver.fail(e);
                    }
                    Err(_) => {
                        error = Some("fil de construction interrompu".into());
                        break;
                    }
                }
            }
        }
        // 3. Construction prête : nouveau segment, si elle vaut pour la taille actuelle de la
        // chaîne d'échange.
        if let Some((fit, src)) = ready.take() {
            if (config.width, config.height) == fit.surface && driver.built() {
                let info = src.info.clone();
                let luma = PlacedLumaPipeline::new(
                    &device,
                    &queue,
                    format,
                    u32::from(fit.frame.0),
                    u32::from(fit.frame.1),
                    fit.origin,
                );
                let remaining = settings
                    .max_states
                    .map(|n| n.saturating_sub(totals.fetched));
                match FastPipeline::spawn(src, remaining) {
                    Ok(pipeline) => {
                        out.precalc_priority_raised |= pipeline.priority_raised();
                        totals.segments += 1;
                        let hold = fit.settings.hold;
                        stats.nominal_hz = fit.hz;
                        stats.schedule = schedule(&fit);
                        out.hold = hold;
                        out.refresh_hz = fit.hz;
                        out.nominal_states_per_s = fit.states_per_s;
                        out.display = driver.latest().display.label();
                        out.emission = info.clone();
                        let (fit_text, types, fallbacks) =
                            (fit.summary(), type_lines(&fit), fit.warnings.clone());
                        let (seg_n, tr_n, label) = (
                            totals.segments,
                            totals.transitions,
                            driver.latest().display.label(),
                        );
                        set_live(&|l| {
                            l.fit = Some(fit_text.clone());
                            l.types = types.clone();
                            l.fallbacks = fallbacks.clone();
                            l.segments = seg_n;
                            l.transitions = tr_n;
                            l.display = label.clone();
                            l.note = None;
                        });
                        seg = Some(Segment {
                            presenter: Presenter::new(hold, fit.hz, true),
                            fit,
                            luma,
                            pipeline,
                            front: 0,
                            back: None,
                            shown: false,
                            ended: None,
                        });
                    }
                    Err(e) => {
                        error = Some(format!("pré-calcul : {e}"));
                        break;
                    }
                }
            } else {
                // Cible ou chaîne d'échange changées pendant la construction : résultat
                // abandonné, nouvelle construction quand la taille est stable.
                driver.wait();
            }
        }
        discarded.retain(|h| !h.is_finished());
        // 4. Segment : état suivant quand la tenue est atteinte, sinon prolongation.
        let mut underflow = false;
        let mut seg_error: Option<String> = None;
        if let Some(s) = seg.as_mut() {
            let fetch = |ev: Next, slot: usize, s: &mut Segment, totals: &mut Totals| match ev {
                Next::Ready(Event::State(st)) => {
                    let t = Instant::now();
                    s.luma.upload(&queue, slot, &st.luma);
                    let mut meta = StateMeta::of(&st);
                    meta.upload_ms = Some(t.elapsed().as_secs_f64() * 1e3);
                    totals.fetched += 1;
                    totals.next_counter = Some(st.counter.wrapping_add(1));
                    s.pipeline.recycle(st.luma);
                    Ok(Some(meta))
                }
                Next::Ready(Event::End(r)) => {
                    s.ended = Some(r);
                    Ok(None)
                }
                Next::Ready(Event::Failed(e)) => Err(format!("émission arrêtée : {e}")),
                Next::Pending => Ok(None),
                Next::Closed => Err("fil de pré-calcul arrêté".into()),
            };
            if !s.shown {
                match fetch(s.pipeline.try_next(), 0, s, &mut totals) {
                    Ok(Some(meta)) => {
                        let u = meta.upload_ms;
                        s.presenter.switch_to(meta);
                        if let Some(u) = u {
                            s.presenter.set_upload_ms(u);
                        }
                        s.front = 0;
                        s.shown = true;
                    }
                    Ok(None) => {}
                    Err(e) => seg_error = Some(e),
                }
            } else {
                if s.presenter.needs_next() {
                    match s.back.take() {
                        Some(meta) => {
                            s.front ^= 1;
                            s.presenter.switch_to(meta);
                        }
                        None if s.ended.is_some() => {
                            ended = s.ended;
                        }
                        None => underflow = true,
                    }
                }
                if s.back.is_none() && s.ended.is_none() && seg_error.is_none() {
                    match fetch(s.pipeline.try_next(), s.front ^ 1, s, &mut totals) {
                        Ok(m) => s.back = m,
                        Err(e) => seg_error = Some(e),
                    }
                }
            }
        }
        if let Some(e) = seg_error {
            error = Some(e);
            break;
        }
        if let Some(r) = ended {
            stopped_by = r.label().to_string();
            break;
        }
        // 5. Dessin : fenêtre réduite, rien ; sinon fond noir et, si un état est prêt et que la
        // chaîne d'échange a la taille du segment, la trame au pixel près.
        if config.width == 0 || config.height == 0 {
            std::thread::sleep(Duration::from_millis(16));
            continue;
        }
        let frame = match surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(t)
            | wgpu::CurrentSurfaceTexture::Suboptimal(t) => t,
            wgpu::CurrentSurfaceTexture::Timeout | wgpu::CurrentSurfaceTexture::Occluded => {
                totals.acquire_failures += 1;
                std::thread::sleep(Duration::from_millis(2));
                continue;
            }
            wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                totals.acquire_failures += 1;
                let c = window.inner_size();
                config.width = 0;
                configure(&mut config, (c.width, c.height));
                continue;
            }
            wgpu::CurrentSurfaceTexture::Validation => {
                error = Some("erreur de validation de la surface".into());
                break;
            }
        };
        let now_ns = system::now_ns();
        let drawn = seg.as_ref().filter(|s| {
            s.shown
                && (frame.texture.width(), frame.texture.height()) == s.fit.surface
                && (config.width, config.height) == s.fit.surface
        });
        let view = frame
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("vq-ff1-surface-frame"),
        });
        {
            let pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("vq-ff1-surface-frame"),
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
            if let Some(s) = drawn {
                s.luma.draw(&mut pass, s.front);
            }
        }
        let was_drawn = drawn.is_some();
        queue.submit([encoder.finish()]);
        window.pre_present_notify();
        queue.present(frame);
        if was_drawn {
            if let Some(s) = seg.as_mut() {
                s.presenter.on_present(now_ns, underflow);
            }
            if t_first.is_none() {
                t_first = Some(now_ns);
            }
        }
        if last_publish.elapsed() >= Duration::from_millis(100) {
            last_publish = Instant::now();
            let mut p = totals.presents.clone();
            if let Some(s) = seg.as_ref() {
                merge_presents(&mut p, &s.presenter.summary());
            }
            stats.presents = p.presents;
            stats.pipeline_underflows = p.underflow_presents;
            stats.late_presents = p.late_presents;
            stats.missed_refreshes_est = p.missed_refreshes_est;
            stats.acquire_failures = totals.acquire_failures;
            stats.elapsed_s = p.span_s;
            stats.logical_frames = p.states_presented;
            publish(&stats);
            let state = match driver.phase() {
                Phase::Running(_) if seg.as_ref().is_some_and(|s| s.shown) => {
                    format!(
                        "Émission : trame {} × {} au centre de {} × {}",
                        seg.as_ref().map_or(0, |s| s.fit.frame.0),
                        seg.as_ref().map_or(0, |s| s.fit.frame.1),
                        client.0,
                        client.1
                    )
                }
                Phase::Running(_) | Phase::Building(_) => {
                    "Transition : nouvelle trame en préparation (image noire)".into()
                }
                Phase::Waiting => "Transition : taille en cours de changement (image noire)".into(),
                Phase::Suspended(_, why) => format!("Suspendue (image noire) : {why}"),
            };
            let (tr_n, hz) = (totals.transitions, driver.latest().display.refresh_hz());
            set_live(&|l| {
                l.state = state.clone();
                l.client = client;
                l.transitions = tr_n;
                if let Some(hz) = hz {
                    if l.display.is_empty() {
                        l.display = format!("{} Hz", fr(hz, 2));
                    }
                }
            });
        }
    }

    // --- Fin : segment, fils de construction (annulés), bilan.
    cancel.store(true, Ordering::Relaxed);
    if let Some(s) = seg.take() {
        end_segment(s, &mut totals);
    }
    drop(ready);
    // Construction en cours : préparation annulée ; un fil encore occupé (producteur, géométrie)
    // est détaché plutôt qu'attendu, pour que l'arrêt reste immédiat.
    for h in discarded.into_iter().chain(build.take().map(|b| b.handle)) {
        if h.is_finished() {
            let _ = h.join();
        }
    }
    let p = totals.presents.clone();
    stats.presents = p.presents;
    stats.pipeline_underflows = p.underflow_presents;
    stats.late_presents = p.late_presents;
    stats.missed_refreshes_est = p.missed_refreshes_est;
    stats.acquire_failures = totals.acquire_failures;
    stats.elapsed_s = p.span_s;
    stats.logical_frames = p.states_presented;
    if p.span_s > 0.0 {
        stats.measured_hz_mean = (p.presents.saturating_sub(1)) as f64 / p.span_s;
    }
    let cpu = system::process_cpu_time()
        .zip(cpu0)
        .map(|(a, b)| a.saturating_sub(b).as_secs_f64());
    stats.cpu_s = cpu;
    out.cpu_s = cpu;
    out.presents = p;
    out.end_reason = ended;
    out.acquire_failures = totals.acquire_failures;
    out.stopped_by = if error.is_some() {
        "erreur".into()
    } else {
        stopped_by
    };
    let (seg_n, tr_n) = (totals.segments, totals.transitions);
    set_live(&|l| {
        l.state = "Terminée".into();
        l.segments = seg_n;
        l.transitions = tr_n;
    });
    drop(surface);
    drop(window);
    finish(stats, out, error)
}
