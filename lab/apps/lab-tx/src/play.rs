//! Thread de présentation : VSync (Fifo, latence 1), une image par rafraîchissement.
//!
//! Chaque itération présente UNE image :
//!
//! 1. acquisition du tampon d'échange (bloque jusqu'à sa libération par la VSync) ; l'instant
//!    QPC et l'intervalle depuis l'acquisition précédente sont mesurés : un intervalle de plus
//!    de 1,5 période nominale est une présentation « en retard » (l'image précédente est restée
//!    affichée plus longtemps, `round(intervalle / période) − 1` rafraîchissements manqués) ;
//! 2. si l'état courant a reçu ses `tenue` présentations, retrait NON BLOQUANT de l'état suivant
//!    préparé ; s'il n'est pas prêt, l'état courant est re-présenté (prolongation journalisée) ;
//! 3. dessin de la tranche de l'anneau (copie exacte), soumission, présentation ;
//! 4. lecture des statistiques DXGI, ligne de journal.
//!
//! Un état n'est jamais sauté ni raccourci : les états arrivent dans l'ordre de la liste de
//! lecture (`seq` sans trou, vérifié) et chacun est présenté au moins `tenue` fois. Seule la
//! durée peut s'allonger (retards, état suivant non prêt), et chaque allongement est journalisé.
//!
//! L'émetteur est aveugle : rien ici ne dépend d'une réception.

use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde::Serialize;
use vq_lab_core::render::FrameRenderer;
use winit::window::{Window, WindowLevel};

use crate::displays::DisplayInfo;
use crate::dxgi::{FrameStats, SwapChainProbe};
use crate::gpu::{choose_target_format, open_device, LabGpu};
use crate::producer::{
    frame_kind, panic_message, PlayItem, PresentClock, Producer, ProducerConfig, ProducerMsg,
    ReadyFrame,
};
use crate::stats::{Histogram, Quantiles};
use crate::txlog::{PresentRecord, StateRecord, TxLog, TXLOG_FORMAT};
use crate::win32;

/// Paramètres d'une émission.
#[derive(Clone)]
pub struct PlayConfig {
    pub display: DisplayInfo,
    /// Fenêtre normale de cette taille (essais), au lieu du plein écran.
    pub windowed: Option<(u32, u32)>,
    pub renderer: Arc<FrameRenderer>,
    pub campaign_path: String,
    pub list: Vec<PlayItem>,
    pub tours: Option<u64>,
    pub seconds: Option<f64>,
    /// Amorce (s) : premier état tenu avant le début de la séquence.
    pub lead_in_s: f64,
    pub jobs: usize,
    pub slots: usize,
    pub log_path: Option<PathBuf>,
    /// Avertissements de l'écran et de la campagne (consignés dans le journal).
    pub warnings: Vec<String>,
    pub render_threads: usize,
}

/// Commandes vers le thread de présentation.
#[derive(Debug)]
pub enum Command {
    Stop,
    /// Fige l'état affiché et répond après 4 présentations identiques.
    Freeze(Sender<Frozen>),
    Resume,
}

/// État figé (auto-test).
#[derive(Debug, Clone, Copy)]
pub struct Frozen {
    pub seq: u64,
    pub cond: u16,
    pub state: u32,
    pub present: u64,
    pub held_presents: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize)]
pub enum Phase {
    #[default]
    Starting,
    Running,
    Ended,
}

/// Vue courante, publiée à chaque présentation (auto-test).
#[derive(Debug, Clone, Default)]
pub struct Live {
    pub phase: Phase,
    pub presents: u64,
    pub seq: u64,
    pub cond: u16,
    pub state: u32,
    pub error: Option<String>,
}

/// Chaîne de rendu effectivement obtenue.
#[derive(Debug, Clone, Default, Serialize)]
pub struct GpuInfo {
    pub adapter: String,
    pub backend: String,
    pub device_type: String,
    pub surface_format: String,
    pub color_space: String,
    pub present_mode: String,
    pub frame_latency: u32,
    /// L'adaptateur de rendu est celui qui pilote la sortie (identifiants PCI).
    pub adapter_drives_output: bool,
    pub surface_size: (u32, u32),
    /// HDR actif sur la sortie (DXGI via wgpu) ; `None` : non vérifiable.
    pub hdr_active: Option<bool>,
    pub swap_chain_stats: bool,
}

/// Bilan par condition.
#[derive(Debug, Clone, Default, Serialize)]
pub struct CondSummary {
    pub cond: u16,
    pub label: String,
    pub hold: u32,
    pub kind: String,
    pub states_shown: u64,
    pub states_prolonged: u64,
    pub underflow_presents: u64,
    pub missed_refreshes_est: u64,
    pub render_ms: Quantiles,
    pub upload_ms: Quantiles,
}

/// Bilan DXGI (compteurs du pilote / de DWM, indicatifs).
#[derive(Debug, Clone, Default, Serialize)]
pub struct DxgiSummary {
    pub first: Option<FrameStats>,
    pub last: Option<FrameStats>,
    /// Lectures retenues (compteurs non nuls, hors amorce).
    pub valid_reads: u64,
    pub failed_reads: u64,
    pub last_error: Option<String>,
    /// `last.present_count − first.present_count`.
    pub presents_elapsed: Option<i64>,
    /// `last.present_refresh_count − first.present_refresh_count`.
    pub refreshes_elapsed: Option<i64>,
    /// Différence : rafraîchissements où l'image n'a pas changé alors qu'une présentation
    /// était attendue (estimation DXGI des rafraîchissements manqués). Fait foi contre
    /// `missed_refreshes_est` (intervalles d'acquisition), qui compte aussi les retards absorbés
    /// par la file de présentation sans image répétée.
    pub missed_refreshes_dxgi: Option<i64>,
    /// Nombre d'augmentations de `present_refresh_count − present_count` entre deux lectures
    /// successives (épisodes de rafraîchissements manqués selon DXGI).
    pub glitches: u64,
}

/// Bilan d'émission.
#[derive(Debug, Clone, Default, Serialize)]
pub struct Summary {
    pub display: String,
    pub campaign: String,
    pub campaign_tag: String,
    pub screen: (u32, u32),
    pub windowed: bool,
    /// Cadence utilisée pour l'ordonnancement et écrite dans les en-têtes (centièmes de Hz).
    pub refresh_hz_used: f64,
    pub play_list: Vec<PlayItem>,
    pub elapsed_s: f64,
    pub presents: u64,
    pub states_shown: u64,
    pub tours_completed: u64,
    /// Toujours 0 : vérification que chaque état succède exactement au précédent.
    pub skipped_states: u64,
    pub states_prolonged: u64,
    pub underflow_presents: u64,
    pub frozen_presents: u64,
    /// Présentations d'amorce (premier état tenu avant la séquence, hors statistiques).
    pub lead_in_presents: u64,
    /// Présentations en retard pendant l'amorce (non comptées dans `late_presents`).
    pub lead_in_late_presents: u64,
    pub late_presents: u64,
    pub missed_refreshes_est: u64,
    pub acquire_failures: u64,
    pub nominal_hz: f64,
    pub measured_hz_mean: f64,
    pub intervals: Quantiles,
    pub render_ms: Quantiles,
    pub upload_ms: Quantiles,
    /// Plus petit nombre d'états prêts d'avance observé au passage à l'état suivant.
    pub min_ready_at_switch: Option<usize>,
    pub conditions: Vec<CondSummary>,
    pub dxgi: DxgiSummary,
    pub cpu_s: Option<f64>,
    pub render_threads: usize,
    pub jobs: usize,
    pub slots: usize,
    pub thread_priority_raised: bool,
    pub gpu: Option<GpuInfo>,
    pub warnings: Vec<String>,
    pub log_lines: Option<u64>,
    pub stopped_by: String,
    pub error: Option<String>,
}

impl Summary {
    /// Écart relatif (%) entre cadence mesurée et nominale, après 3 s de mesure.
    pub fn cadence_deviation_pct(&self) -> Option<f64> {
        (self.intervals.count as f64 >= 3.0 * self.nominal_hz && self.nominal_hz > 0.0)
            .then(|| 100.0 * (self.measured_hz_mean - self.nominal_hz) / self.nominal_hz)
    }
}

/// Canaux partagés entre le thread principal, le pilote d'auto-test et le thread de rendu.
#[derive(Clone, Default)]
pub struct Shared {
    pub live: Arc<Mutex<Live>>,
    pub end: Arc<Mutex<Option<Summary>>>,
}

impl Shared {
    pub fn snapshot(&self) -> Live {
        self.live.lock().map(|s| s.clone()).unwrap_or_default()
    }
}

/// Lance le thread de présentation. À la fin, il libère la fenêtre et la surface, dépose le
/// bilan dans `shared.end` puis appelle `on_end` (réveil de la boucle d'événements). Une panique
/// est rattrapée et convertie en bilan d'erreur : la fenêtre plein écran est toujours fermée.
pub fn spawn(
    instance: wgpu::Instance,
    window: Arc<Window>,
    surface: wgpu::Surface<'static>,
    cfg: PlayConfig,
    commands: Receiver<Command>,
    shared: Shared,
    on_end: Box<dyn FnOnce() + Send>,
) -> std::io::Result<std::thread::JoinHandle<()>> {
    std::thread::Builder::new()
        .name("vq-lab-tx-present".into())
        .spawn(move || {
            let base = Summary {
                display: cfg.display.label(),
                ..Summary::default()
            };
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                present_thread(instance, window, surface, cfg, commands, &shared)
            }));
            let summary = result.unwrap_or_else(|p| Summary {
                error: Some(format!(
                    "thread de présentation interrompu : {}",
                    panic_message(&p)
                )),
                stopped_by: "panique".into(),
                ..base
            });
            if let Ok(mut l) = shared.live.lock() {
                l.phase = Phase::Ended;
                l.error = summary.error.clone();
            }
            *shared.end.lock().unwrap_or_else(|e| e.into_inner()) = Some(summary);
            on_end();
        })
}

/// Rang de la présentation courante dans l'affichage de l'état (`PresentRecord::repeat`). Pendant
/// un gel, le compteur de gel s'ajoute ; un gel survenu pendant l'amorce (aucune présentation ni
/// gel compté) donne 0 au lieu d'un débordement (`0 + 0 − 1` : panique en profil dev, 4 294 967 295
/// dans le journal en release).
pub fn repeat_index(presents: u32, frozen_count: u32, frozen: bool) -> u32 {
    if frozen {
        (presents + frozen_count).saturating_sub(1)
    } else {
        presents
    }
}

/// État en cours d'affichage.
struct Current {
    f: ReadyFrame,
    presents: u32,
    underflow: u32,
    frozen: u32,
    missed: u32,
    /// Rafraîchissements manqués détectés alors que l'état n'avait été présenté qu'une fois :
    /// avec une file DXGI de profondeur 1, l'image restée affichée peut encore être celle de
    /// l'état PRÉCÉDENT (imputation incertaine à ±1 état).
    missed_at_boundary: u32,
    first_present: u64,
    last_present: u64,
    qpc_first: i64,
    qpc_last: i64,
}

impl Current {
    fn new(f: ReadyFrame) -> Current {
        Current {
            f,
            presents: 0,
            underflow: 0,
            frozen: 0,
            missed: 0,
            missed_at_boundary: 0,
            first_present: 0,
            last_present: 0,
            qpc_first: 0,
            qpc_last: 0,
        }
    }

    /// Bilan de l'état. `stopping` : l'émission s'arrête sur lui ; s'il n'a pas reçu sa tenue,
    /// il est « coupé » (`truncated`) et jamais compté prolongé.
    fn record(&self, stopping: bool) -> StateRecord {
        let truncated = stopping && self.presents < self.f.hold;
        let prolonged = !truncated && (self.presents > self.f.hold || self.missed > 0);
        StateRecord {
            kind: "state",
            seq: self.f.item.seq,
            tour: self.f.item.tour,
            cond: self.f.item.cond,
            state: self.f.item.state,
            hold: self.f.hold,
            presents: self.presents,
            underflow_presents: self.underflow,
            frozen_presents: self.frozen,
            missed_est: self.missed,
            refreshes_est: self.presents + self.frozen + self.missed,
            prolonged,
            missed_at_boundary: self.missed_at_boundary,
            prolonged_uncertain: prolonged
                && self.underflow == 0
                && self.presents <= self.f.hold
                && self.missed_at_boundary > 0,
            truncated,
            first_present: self.first_present,
            last_present: self.last_present,
            qpc_first: self.qpc_first,
            qpc_last: self.qpc_last,
            qpc_ready: self.f.qpc_ready,
            render_ms: self.f.render_ms,
            upload_ms: self.f.upload_ms,
        }
    }
}

struct CondAcc {
    s: CondSummary,
    render: Histogram,
    upload: Histogram,
}

fn hex(code: u32) -> String {
    format!("0x{code:08X}")
}

#[allow(clippy::too_many_lines)]
fn present_thread(
    instance: wgpu::Instance,
    window: Arc<Window>,
    surface: wgpu::Surface<'static>,
    cfg: PlayConfig,
    commands: Receiver<Command>,
    shared: &Shared,
) -> Summary {
    let r = &cfg.renderer;
    let mut sum = Summary {
        display: cfg.display.label(),
        campaign: format!("{} ({})", r.campaign.name, cfg.campaign_path),
        campaign_tag: format!("{:08X}", r.campaign.tag()),
        screen: (r.layout.width, r.layout.height),
        windowed: cfg.windowed.is_some(),
        refresh_hz_used: r.refresh_hz,
        play_list: cfg.list.clone(),
        nominal_hz: r.refresh_hz,
        render_threads: cfg.render_threads,
        jobs: cfg.jobs,
        slots: cfg.slots,
        warnings: cfg.warnings.clone(),
        stopped_by: "erreur".into(),
        ..Summary::default()
    };
    let fail = |mut sum: Summary, msg: String| {
        sum.error = Some(msg);
        sum
    };
    sum.thread_priority_raised = win32::raise_current_thread_priority();

    // --- Adaptateur : de préférence le GPU qui pilote physiquement la sortie.
    let adapters = pollster::block_on(instance.enumerate_adapters(wgpu::Backends::DX12));
    let driving = cfg.display.adapter_pci.and_then(|(ven, dev)| {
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
            Err(e) => return fail(sum, format!("aucun adaptateur graphique compatible : {e}")),
        },
    };
    let adapter_drives_output = driving.is_some();
    drop(adapters);
    let (device, queue, gpu_error) = match open_device(&adapter, "vq-lab-tx") {
        Ok(d) => d,
        Err(e) => return fail(sum, e),
    };
    let caps = surface.get_capabilities(&adapter);
    let Some(format) = choose_target_format(&caps.formats) else {
        return fail(
            sum,
            format!(
                "aucun format 8 bits non sRGB proposé par la surface : {:?}",
                caps.formats
            ),
        );
    };
    if !caps.present_modes.contains(&wgpu::PresentMode::Fifo) {
        return fail(sum, "mode de présentation Fifo (VSync) indisponible".into());
    }
    let color_space = if caps
        .color_spaces(format)
        .contains(wgpu::SurfaceColorSpaces::SRGB)
    {
        wgpu::SurfaceColorSpace::Srgb
    } else {
        wgpu::SurfaceColorSpace::Auto
    };

    // --- Taille : la fenêtre doit mesurer exactement la cible (plein écran : l'écran physique).
    let want = (r.layout.width, r.layout.height);
    let deadline = Instant::now() + Duration::from_secs(3);
    let mut size = window.inner_size();
    while (size.width, size.height) != want && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(10));
        size = window.inner_size();
    }
    if (size.width, size.height) != want {
        return fail(
            sum,
            format!(
                "la fenêtre mesure {}×{} px au lieu de {}×{} px physiques \
                 (mise à l'échelle DPI ou plein écran refusé)",
                size.width, size.height, want.0, want.1
            ),
        );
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
    if let Some(e) = gpu_error.take() {
        return fail(sum, format!("configuration de la surface refusée : {e}"));
    }
    // Toujours au premier plan (plein écran seulement) : appliqué APRÈS la création de la
    // chaîne d'échange ; demandé à la création de la fenêtre, DXGI refuse la chaîne
    // (DXGI_ERROR_INVALID_CALL, constaté par vorqalux-tx sur les deux GPU du poste).
    if cfg.windowed.is_none() && std::env::var_os("VQ_NO_TOPMOST").is_none() {
        window.set_window_level(WindowLevel::AlwaysOnTop);
        window.focus_window();
    }
    let mut probe = SwapChainProbe::from_surface(&surface);
    let info = adapter.get_info();
    let hdr = surface
        .display_hdr_info(&adapter)
        .coarse
        .and_then(|c| c.high_dynamic_range);
    if hdr == Some(true) {
        sum.warnings
            .push("DXGI signale une sortie HDR pour la chaîne d'échange.".into());
    }
    sum.gpu = Some(GpuInfo {
        adapter: info.name.clone(),
        backend: format!("{:?}", info.backend),
        device_type: format!("{:?}", info.device_type),
        surface_format: format!("{format:?}"),
        color_space: format!("{color_space:?}"),
        present_mode: "Fifo".into(),
        frame_latency: 1,
        adapter_drives_output,
        surface_size: want,
        hdr_active: hdr,
        swap_chain_stats: probe.is_some(),
    });
    if !adapter_drives_output {
        sum.warnings.push(
            "GPU de rendu de repli : peut-être autre que celui qui pilote la sortie \
             (copie entre adaptateurs, retards probables)."
                .into(),
        );
    }

    // --- Anneau de textures et préparation.
    let need_gray = cfg
        .list
        .iter()
        .any(|i| frame_kind(&r.campaign, i.cond) == crate::gpu::FrameKind::Gray);
    let need_color = cfg
        .list
        .iter()
        .any(|i| frame_kind(&r.campaign, i.cond) == crate::gpu::FrameKind::Color);
    let gpu = LabGpu::new(
        &device, format, want.0, want.1, cfg.slots, need_gray, need_color,
    );
    let log = match &cfg.log_path {
        Some(p) => match TxLog::create(p) {
            Ok(l) => l,
            Err(e) => return fail(sum, format!("journal {} : {e}", p.display())),
        },
        None => TxLog::disabled(),
    };
    let qpc_freq = win32::qpc_frequency();
    log.record_flush(&serde_json::json!({
        "type": "start",
        "format": TXLOG_FORMAT,
        "qpc_frequency": qpc_freq,
        "qpc_start": win32::qpc_now(),
        "campaign": {
            "name": r.campaign.name,
            "file": cfg.campaign_path,
            "seed": r.campaign.seed,
            "tag": format!("{:08X}", r.campaign.tag()),
            "conditions": r.campaign.conditions.iter().enumerate().map(|(i, c)| serde_json::json!({
                "cond": i, "label": c.label, "modulation": c.modulation, "cell_px": c.cell_px,
                "levels": c.level_count(), "channels": format!("{:?}", c.channels),
                "hold": c.hold, "states": r.schedule.states[i],
            })).collect::<Vec<_>>(),
        },
        "screen": [want.0, want.1],
        "windowed": cfg.windowed.is_some(),
        "refresh_hz_used": r.refresh_hz,
        "header_refresh_centi_hz": (r.refresh_hz * 100.0).round() as u32,
        "display": cfg.display,
        "warnings": sum.warnings,
        "gpu": sum.gpu,
        "play_list": cfg.list,
        "tours": cfg.tours,
        "seconds": cfg.seconds,
        "lead_in_presents": (cfg.lead_in_s.max(0.0) * r.refresh_hz).round() as u64,
        "render_threads": cfg.render_threads,
        "jobs": cfg.jobs,
        "slots": cfg.slots,
        "thread_priority_raised": sum.thread_priority_raised,
    }));
    // Cadence des chargements de textures : un chargement juste après chaque présentation.
    let clock = PresentClock::default();
    let producer = match Producer::spawn(
        r.clone(),
        gpu.ring.clone(),
        queue.clone(),
        ProducerConfig {
            list: cfg.list.clone(),
            tours: cfg.tours,
            jobs: cfg.jobs,
            pace: Some(clock.clone()),
        },
    ) {
        Ok(p) => p,
        Err(e) => return fail(sum, format!("thread de préparation : {e}")),
    };
    // Amorçage : premier état (attente bornée), puis remplissage de l'anneau.
    let first = match producer.next_timeout(Duration::from_secs(60)) {
        Ok(ProducerMsg::Frame(f)) => f,
        Ok(ProducerMsg::Failed(e)) => return fail(sum, e),
        Ok(ProducerMsg::End) => return fail(sum, "liste de lecture vide".into()),
        Err(e) => return fail(sum, format!("préparation initiale : {e}")),
    };
    let prime_deadline = Instant::now() + Duration::from_secs(5);
    while producer.ready() + 2 < cfg.slots && Instant::now() < prime_deadline {
        std::thread::sleep(Duration::from_millis(2));
    }

    let mut conds: Vec<CondAcc> = r
        .campaign
        .conditions
        .iter()
        .enumerate()
        .map(|(i, c)| CondAcc {
            s: CondSummary {
                cond: i as u16,
                label: c.label.clone(),
                hold: c.hold,
                kind: format!("{:?}", frame_kind(&r.campaign, i as u16)),
                ..CondSummary::default()
            },
            render: Histogram::new(),
            upload: Histogram::new(),
        })
        .collect();
    let mut render_all = Histogram::new();
    let mut upload_all = Histogram::new();
    let mut account = |f: &ReadyFrame, conds: &mut Vec<CondAcc>| {
        render_all.push(f.render_ms);
        upload_all.push(f.upload_ms);
        let c = &mut conds[usize::from(f.item.cond)];
        c.render.push(f.render_ms);
        c.upload.push(f.upload_ms);
    };
    account(&first, &mut conds);
    let mut cur = Current::new(first);

    // --- Boucle de présentation.
    let period_s = 1.0 / r.refresh_hz;
    let mut hist = Histogram::new();
    let mut last_qpc: Option<i64> = None;
    // Début de la mesure de cadence : acquisition précédant le premier intervalle compté.
    let mut span_start: Option<i64> = None;
    // Amorce : le premier état est présenté `lead_n` fois avant le début de la séquence
    // (stabilisation de la composition, mise au point de la caméra) ; ces présentations sont
    // journalisées (`lead_in`) mais exclues des statistiques de régime.
    let lead_n = (cfg.lead_in_s.max(0.0) * r.refresh_hz).round() as u64;
    let mut present_idx = 0u64;
    let mut seq_started = false;
    let mut frozen = false;
    let mut freeze: Option<(Sender<Frozen>, u64)> = None;
    let mut error: Option<String> = None;
    let mut stopped_by = String::from("Échap / arrêt demandé");
    let cpu0 = win32::process_cpu_time();
    let t_start = Instant::now();
    let mut dx = DxgiSummary::default();
    let mut last_dxgi_err: Option<u32> = None;
    let mut finished_tours = false;

    if let Ok(mut l) = shared.live.lock() {
        l.phase = Phase::Running;
    }
    'present: loop {
        if let Some(e) = gpu_error.take() {
            error = Some(format!("erreur graphique : {e}"));
            break;
        }
        loop {
            match commands.try_recv() {
                Ok(Command::Stop) => break 'present,
                Ok(Command::Freeze(reply)) => {
                    frozen = true;
                    freeze = Some((reply, 0));
                }
                Ok(Command::Resume) => {
                    frozen = false;
                    freeze = None;
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => break 'present,
            }
        }
        if let Some(max) = cfg.seconds {
            if t_start.elapsed().as_secs_f64() >= max {
                stopped_by = format!("durée --seconds {max} atteinte");
                break;
            }
        }

        // 1. Acquisition du tampon (bloque jusqu'au rafraîchissement).
        let frame = match surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(t)
            | wgpu::CurrentSurfaceTexture::Suboptimal(t) => t,
            wgpu::CurrentSurfaceTexture::Timeout | wgpu::CurrentSurfaceTexture::Occluded => {
                sum.acquire_failures += 1;
                std::thread::sleep(Duration::from_millis(2));
                continue;
            }
            wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                sum.acquire_failures += 1;
                surface.configure(&device, &config);
                probe = SwapChainProbe::from_surface(&surface);
                continue;
            }
            wgpu::CurrentSurfaceTexture::Validation => {
                error = Some("erreur de validation de la surface".into());
                break;
            }
        };
        let qpc = win32::qpc_now();
        let mut interval_ms = None;
        let mut late = false;
        let mut missed = 0u32;
        let lead = present_idx < lead_n;
        if let Some(prev) = last_qpc {
            let dt = (qpc - prev) as f64 / qpc_freq as f64;
            interval_ms = Some(dt * 1e3);
            if dt > 1.5 * period_s {
                late = true;
                missed = ((dt / period_s).round() as u32).saturating_sub(1);
            }
            if lead {
                sum.lead_in_late_presents += u64::from(late);
            } else {
                span_start.get_or_insert(prev);
                hist.push(dt * 1e3);
                if late {
                    sum.late_presents += 1;
                    sum.missed_refreshes_est += u64::from(missed);
                    // Imputé à l'état de la présentation précédente (`cur`). Avec une file de
                    // profondeur 1, l'image restée à l'écran peut être celle de l'état d'avant
                    // quand `cur` n'a été présenté qu'une fois : imputation incertaine à ±1 état
                    // aux frontières (`missed_at_boundary`, `prolonged_uncertain`) ; l'outil
                    // d'analyse du journal tranche par `present_id` et `PresentRefreshCount`.
                    cur.missed += missed;
                    if cur.presents <= 1 {
                        cur.missed_at_boundary += missed;
                    }
                }
            }
        }
        last_qpc = Some(qpc);

        // 2. État suivant (jamais bloquant).
        let mut underflow = false;
        if lead {
            sum.lead_in_presents += 1;
        } else if frozen {
            cur.frozen += 1;
            sum.frozen_presents += 1;
        } else if cur.presents >= cur.f.hold {
            let ready_now = producer.ready();
            match producer.try_next() {
                Ok(ProducerMsg::Frame(f)) => {
                    sum.min_ready_at_switch = Some(
                        sum.min_ready_at_switch
                            .map_or(ready_now, |m| m.min(ready_now)),
                    );
                    if f.item.seq != cur.f.item.seq + 1 {
                        sum.skipped_states += f.item.seq.saturating_sub(cur.f.item.seq + 1);
                        log.record(&serde_json::json!({
                            "type": "skip", "after_seq": cur.f.item.seq, "next_seq": f.item.seq,
                        }));
                    }
                    finish_state(&cur, &mut sum, &mut conds, &log, false);
                    producer.release(cur.f.slot);
                    account(&f, &mut conds);
                    cur = Current::new(f);
                }
                Ok(ProducerMsg::End) => {
                    finish_state(&cur, &mut sum, &mut conds, &log, false);
                    finished_tours = true;
                    stopped_by = format!("{} tour(s) terminé(s)", cfg.tours.unwrap_or(0));
                    break;
                }
                Ok(ProducerMsg::Failed(e)) => {
                    error = Some(format!("préparation : {e}"));
                    break;
                }
                Err(TryRecvError::Empty) => {
                    underflow = true;
                    cur.underflow += 1;
                    sum.underflow_presents += 1;
                }
                Err(TryRecvError::Disconnected) => {
                    error = Some("thread de préparation arrêté".into());
                    break;
                }
            }
        }

        // 3. Dessin, soumission, présentation.
        let view = frame
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("vq-lab-tx-present"),
        });
        gpu.encode(&mut encoder, &view, cur.f.slot, cur.f.kind);
        queue.submit([encoder.finish()]);
        window.pre_present_notify();
        queue.present(frame);
        let qpc_presented = win32::qpc_now();
        clock.tick();
        // Repères pour les outils externes (lab-run.sh attend la première image avant de lancer
        // la capture) : lignes vidées sur disque aussitôt, EMETTEUR.md §7.
        let is_first = present_idx == 0;
        let seq_start = !seq_started && !lead && !frozen;
        if is_first || seq_start {
            let unix_ms = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_millis() as u64);
            for (kind, on) in [("first_present", is_first), ("sequence_start", seq_start)] {
                if !on {
                    continue;
                }
                log.record_flush(&serde_json::json!({
                    "type": kind,
                    "present": present_idx,
                    "qpc_acquired": qpc,
                    "qpc_presented": qpc_presented,
                    "unix_ms": unix_ms,
                    "seq": cur.f.item.seq,
                    "cond": cur.f.item.cond,
                    "state": cur.f.item.state,
                    "label": r.campaign.conditions[usize::from(cur.f.item.cond)].label,
                    "lead_in": lead,
                    "lead_in_presents": lead_n,
                }));
                eprintln!(
                    "lab-tx : {} (présentation {present_idx}, condition {} état {}, unix_ms {unix_ms})",
                    if kind == "first_present" {
                        "première image présentée"
                    } else {
                        "début de la séquence (fin de l'amorce)"
                    },
                    cur.f.item.cond,
                    cur.f.item.state
                );
            }
            seq_started |= seq_start;
        }
        let repeat = repeat_index(cur.presents, cur.frozen, frozen);
        if !frozen && !lead {
            if cur.presents == 0 {
                cur.first_present = present_idx;
                cur.qpc_first = qpc;
            }
            cur.presents += 1;
        }
        cur.last_present = present_idx;
        cur.qpc_last = qpc;

        // 4. Statistiques DXGI et journal.
        let present_id = probe.as_ref().and_then(|p| p.last_present_count().ok());
        let (dxgi, dxgi_error) = match probe.as_ref().map(|p| p.frame_statistics()) {
            Some(Ok(s)) => {
                // Au démarrage, DXGI rend des compteurs nuls : ils ne servent pas de référence.
                if s.present_refresh_count != 0 && !lead {
                    dx.valid_reads += 1;
                    dx.first.get_or_insert(s);
                    if let Some(p) = dx.last {
                        let off = |f: FrameStats| {
                            i64::from(f.present_refresh_count) - i64::from(f.present_count)
                        };
                        if off(s) > off(p) {
                            dx.glitches += 1;
                        }
                    }
                    dx.last = Some(s);
                }
                (Some(s), None)
            }
            Some(Err(code)) => {
                dx.failed_reads += 1;
                if last_dxgi_err != Some(code) {
                    last_dxgi_err = Some(code);
                    dx.last_error = Some(hex(code));
                }
                (None, Some(hex(code)))
            }
            None => (None, None),
        };
        log.record(&PresentRecord {
            kind: "present",
            present: present_idx,
            qpc_acquired: qpc,
            qpc_presented,
            seq: cur.f.item.seq,
            cond: cur.f.item.cond,
            state: cur.f.item.state,
            repeat,
            interval_ms,
            late,
            missed_est: missed,
            underflow,
            frozen,
            lead_in: lead,
            ready: producer.ready(),
            present_id,
            dxgi,
            dxgi_error,
        });
        present_idx += 1;
        sum.presents = present_idx;

        if let Some((reply, held)) = freeze.as_mut() {
            *held += 1;
            if *held >= 4 {
                let _ = reply.send(Frozen {
                    seq: cur.f.item.seq,
                    cond: cur.f.item.cond,
                    state: cur.f.item.state,
                    present: present_idx - 1,
                    held_presents: *held,
                });
                freeze = None;
            }
        }
        if let Ok(mut l) = shared.live.lock() {
            l.presents = present_idx;
            l.seq = cur.f.item.seq;
            l.cond = cur.f.item.cond;
            l.state = cur.f.item.state;
        }
    }
    if !finished_tours && error.is_none() && cur.presents > 0 {
        // État interrompu par l'arrêt : bilan partiel, marqué `truncated` s'il n'a pas reçu sa
        // tenue (jamais compté prolongé ; exclu des rapports de durée de l'analyse).
        finish_state(&cur, &mut sum, &mut conds, &log, true);
    }

    // --- Bilan.
    sum.elapsed_s = t_start.elapsed().as_secs_f64();
    sum.intervals = hist.quantiles();
    if let (Some(a), Some(b)) = (span_start, last_qpc) {
        let secs = (b - a) as f64 / qpc_freq as f64;
        if hist.count() > 0 && secs > 0.0 {
            sum.measured_hz_mean = hist.count() as f64 / secs;
        }
    }
    sum.render_ms = render_all.quantiles();
    sum.upload_ms = upload_all.quantiles();
    sum.tours_completed = if finished_tours {
        cfg.tours.unwrap_or(0)
    } else {
        cur.f.item.tour
    };
    if let (Some(a), Some(b)) = (dx.first, dx.last) {
        let p = i64::from(b.present_count) - i64::from(a.present_count);
        let rr = i64::from(b.present_refresh_count) - i64::from(a.present_refresh_count);
        dx.presents_elapsed = Some(p);
        dx.refreshes_elapsed = Some(rr);
        dx.missed_refreshes_dxgi = Some(rr - p);
    }
    sum.dxgi = dx;
    sum.conditions = conds
        .into_iter()
        .filter(|c| c.s.states_shown > 0)
        .map(|mut c| {
            c.s.render_ms = c.render.quantiles();
            c.s.upload_ms = c.upload.quantiles();
            c.s
        })
        .collect();
    sum.cpu_s = cpu0
        .zip(win32::process_cpu_time())
        .map(|(a, b)| b.saturating_sub(a).as_secs_f64());
    sum.stopped_by = if error.is_some() {
        "erreur".into()
    } else {
        stopped_by
    };
    sum.error = error;
    if let Some(e) = &sum.error {
        log.record(&serde_json::json!({"type": "error", "message": e}));
    }
    if let Some(d) = sum.cadence_deviation_pct() {
        if d.abs() > 2.0 {
            sum.warnings.push(format!(
                "Cadence mesurée {:.3} Hz, écart {d:+.2} % avec la nominale {:.3} Hz : fréquence \
                 variable, mode dynamique de l'écran ou présentations manquées.",
                sum.measured_hz_mean, sum.nominal_hz
            ));
        }
    }
    let mut end_record = serde_json::to_value(&sum).unwrap_or_default();
    if let Some(o) = end_record.as_object_mut() {
        o.insert("type".into(), "end".into());
        o.insert("qpc_end".into(), win32::qpc_now().into());
    }
    log.record(&end_record);
    producer.stop();
    sum.log_lines = log.finish().ok().filter(|_| cfg.log_path.is_some());
    // La fenêtre doit être détruite par le thread qui l'a créée : on libère nos références.
    drop(probe);
    drop(gpu);
    drop(surface);
    drop(window);
    sum
}

fn finish_state(
    cur: &Current,
    sum: &mut Summary,
    conds: &mut [CondAcc],
    log: &TxLog,
    stopping: bool,
) {
    let rec = cur.record(stopping);
    sum.states_shown += 1;
    let c = &mut conds[usize::from(cur.f.item.cond)].s;
    c.states_shown += 1;
    c.underflow_presents += u64::from(cur.underflow);
    c.missed_refreshes_est += u64::from(cur.missed);
    if rec.prolonged {
        sum.states_prolonged += 1;
        c.states_prolonged += 1;
    }
    log.record(&rec);
}

/// Attente bornée d'une réponse de gel.
pub fn wait_frozen(rx: &mpsc::Receiver<Frozen>, timeout: Duration) -> Option<Frozen> {
    rx.recv_timeout(timeout).ok()
}

#[cfg(test)]
mod tests {
    use super::repeat_index;

    #[test]
    fn repeat_index_never_underflows_during_lead_in_freeze() {
        // Relecture : gel de l'auto-test pendant l'amorce → `cur.presents + cur.frozen − 1`
        // valait 0 + 0 − 1 sur un u32.
        assert_eq!(repeat_index(0, 0, true), 0);
        assert_eq!(repeat_index(3, 2, true), 4);
        assert_eq!(repeat_index(3, 0, false), 3);
    }
}
