//! Diffusion plein écran : thread de rendu dédié, VSync (Fifo), pipeline optique exact.
//!
//! Le thread de boucle d'événements (winit) crée la fenêtre plein écran sans bordure et sa
//! surface, puis confie tout le reste à un thread de rendu : adaptateur/périphérique wgpu,
//! [`FramePipeline`] de vq-sched (pré-calcul borné sur un autre thread), modulateur, mesure de
//! cadence. Chaque itération de la boucle de rendu présente UNE image :
//!
//! 1. si la diffusion n'est pas en pause, retrait non bloquant de la présentation logique
//!    suivante ; si rien n'est prêt, l'image précédente est re-présentée (état prolongé, aucun
//!    paquet sauté) ;
//! 2. acquisition du tampon d'échange (bloque jusqu'au rafraîchissement, Fifo, latence 1) ;
//! 3. dessin de tout l'écran (canvas + fond 0,5) et du bandeau d'informations dans la marge ;
//! 4. présentation.
//!
//! La cadence mesurée est celle des libérations du tampon d'échange (intervalle entre deux
//! acquisitions successives), pas un horodatage matériel de présentation : wgpu n'expose pas
//! les statistiques DXGI de présentation. Un intervalle supérieur à 1,5 période nominale est
//! compté comme présentation en retard (l'image précédente est restée affichée plus longtemps).
//! L'accès brut à la chaîne d'échange (`Surface::as_hal` puis `IDXGISwapChain::GetFrameStatistics`)
//! exigerait du code `unsafe` hors de `win32.rs` et n'a pas pu être éprouvé sans plein écran :
//! il n'est pas utilisé.
//!
//! Instrumentation (docs/TRACE_FUNNEL.md §6.2) : chaque présentation réelle est comptée par
//! [`EmissionRecorder`] (horodatage `QueryPerformanceCounter` de l'acquisition) et, avec
//! `--txlog`, déposée sans attente dans la file bornée du journal ([`TxLog`]). Une présentation
//! logique retirée de la file n'est comptée qu'une fois effectivement présentée ; si
//! l'acquisition du tampon échoue, elle est présentée à l'itération suivante (avant : une autre
//! était retirée et la précédente jamais montrée).
//!
//! L'émetteur est aveugle : rien ici ne reflète la progression d'un récepteur.

use std::collections::VecDeque;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde::Serialize;
use vq_phy::Modulator;
use vq_sched::{Broadcaster, FramePipeline, Lane, LaneSet, PipelineEvent, TickFrame, TxSession};
use winit::window::{Window, WindowLevel};

use crate::cadence::Cadence;
use crate::displays::DisplayInfo;
use crate::emission::{
    Emission, EmissionMeta, EmissionRecorder, EmissionSource, PresentKind, UtcAnchor,
};
use crate::gpu::{choose_target_format, OpticalPipeline};
use crate::layout::Placement;
use crate::overlay::Overlay;
use crate::txlog::{StartLine, TxLog, TxLogSummary, TxLogTarget};
use crate::win32;

/// Profondeur de pré-calcul (DOSSIER §9 : 2 à 4 états préparés au maximum).
pub const PIPELINE_DEPTH: usize = 4;

/// Paramètres d'une diffusion.
#[derive(Debug, Clone)]
pub struct BroadcastParams {
    pub display: DisplayInfo,
    pub cadence: Cadence,
    pub lanes: LaneSet,
    /// Échelle imposée (`None` : maximale).
    pub scale: Option<u32>,
    /// Bandeau d'informations dans la marge inférieure.
    pub overlay: bool,
    /// Arrêt automatique après ce temps de diffusion (tests).
    pub max_seconds: Option<f64>,
    /// Reprise : état de session sauvegardé à la dernière présentation affichée.
    pub resume_state: Option<Arc<Vec<u8>>>,
    /// Journal par présentation (JSONL), facultatif.
    pub txlog: Option<TxLogTarget>,
}

/// Commandes envoyées au thread de rendu.
#[derive(Debug)]
pub enum Command {
    TogglePause,
    Pause,
    Resume,
    Stop,
    /// Met en pause et répond, après au moins 4 présentations identiques, avec l'état affiché.
    Freeze(Sender<Frozen>),
}

/// État figé à l'écran (auto-test).
#[derive(Debug, Clone)]
pub struct Frozen {
    pub frame: Arc<TickFrame>,
    pub placement: Placement,
    /// Présentations du même état depuis le gel.
    pub held_presents: u64,
}

/// Phase de la diffusion.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize)]
pub enum Phase {
    #[default]
    Starting,
    Running,
    Paused,
    Ended,
}

/// Informations sur la chaîne de rendu effectivement obtenue.
#[derive(Debug, Clone, Default, Serialize)]
pub struct GpuInfo {
    pub adapter: String,
    pub backend: String,
    pub device_type: String,
    pub surface_format: String,
    pub color_space: String,
    pub present_mode: String,
    pub frame_latency: u32,
    /// Vrai si l'adaptateur de rendu est celui qui pilote la sortie (identifiants PCI).
    pub adapter_drives_output: bool,
    pub surface_size: (u32, u32),
    pub window_size: (u32, u32),
    /// HDR actif sur la sortie (DXGI `ColorSpace`) ; `None` : non vérifiable.
    pub hdr_active: Option<bool>,
}

/// Statistiques d'intervalle entre présentations.
#[derive(Debug, Clone, Default, Serialize)]
pub struct IntervalStats {
    pub count: u64,
    pub min_ms: f64,
    pub p50_ms: f64,
    pub p99_ms: f64,
    pub p999_ms: f64,
    pub max_ms: f64,
}

/// Vue d'une voie (compteurs côté émetteur uniquement).
#[derive(Debug, Clone, Default, Serialize)]
pub struct LaneView {
    pub lane: String,
    pub active: bool,
    pub states_per_s: f64,
    pub hold: u32,
    pub cycles: u64,
    pub current_block: Option<u32>,
    pub slots: u64,
    pub packets: u64,
    pub prolonged: u64,
}

/// Statistiques publiées par le thread de rendu (lecture par l'interface et la CLI).
#[derive(Debug, Clone, Default, Serialize)]
pub struct LiveStats {
    pub phase: Phase,
    pub display: String,
    /// Ordonnancement d'émission (`PolicyChoice::name`, ADR 0010).
    pub schedule: String,
    /// Temps écoulé depuis la première présentation (pauses comprises), s.
    pub elapsed_s: f64,
    /// Temps passé en pause, s.
    pub paused_s: f64,
    /// Images présentées (tampons d'échange remis à `present`).
    pub presents: u64,
    /// Présentations logiques consommées (chacune présentée exactement une fois).
    pub logical_frames: u64,
    /// Présentations où aucune présentation logique n'était prête : état prolongé.
    pub pipeline_underflows: u64,
    /// Présentations pendant la pause.
    pub paused_presents: u64,
    /// Intervalles d'acquisition > 1,5 période nominale.
    pub late_presents: u64,
    /// Rafraîchissements manqués estimés : somme de round(intervalle / période) − 1.
    pub missed_refreshes_est: u64,
    /// Acquisitions sans tampon (fenêtre masquée, délai).
    pub acquire_failures: u64,
    pub nominal_hz: f64,
    /// Cadence mesurée sur la dernière seconde.
    pub measured_hz_recent: f64,
    /// Cadence mesurée moyenne depuis le départ.
    pub measured_hz_mean: f64,
    pub intervals: IntervalStats,
    pub lanes: Vec<LaneView>,
    /// Débit émis théorique (payload 32 o/paquet, toutes voies actives), o/s.
    pub payload_bytes_per_s: f64,
    /// Après slots manifeste, o/s.
    pub data_bytes_per_s: f64,
    /// Part source K/(K+R), o/s.
    pub source_bytes_per_s: f64,
    /// Temps CPU du processus depuis le départ de la diffusion, s.
    pub cpu_s: Option<f64>,
    pub gpu: Option<GpuInfo>,
    pub scale: u32,
    pub canvas_rect: (u32, u32, u32, u32),
    pub info_band: Option<(u32, u32, u32, u32)>,
    pub error: Option<String>,
    /// Débit brut affiché mesuré (mots de code de 96 o, toutes voies) sur la durée active
    /// (pauses exclues), o/s ; `None` avant deux présentations.
    pub brut_affiche_octet_s: Option<f64>,
    /// Charge utile émise mesurée (manifeste + données, 32 o par paquet), o/s.
    pub charge_utile_emise_octet_s: Option<f64>,
    /// Charge utile des symboles sources émis (ESI < K), o/s.
    pub source_emise_octet_s: Option<f64>,
    /// Débit brut affiché sur la dernière seconde environ, o/s.
    pub brut_affiche_recent_octet_s: Option<f64>,
    /// Charge utile émise sur la dernière seconde environ, o/s.
    pub charge_utile_recent_octet_s: Option<f64>,
    /// Bilan du journal par présentation (`--txlog`).
    pub txlog: Option<TxLogSummary>,
    /// Objet `emission` (écrit au premier niveau du bilan JSON, pas dans `stats`).
    #[serde(skip)]
    pub emission: Option<Emission>,
}

impl LiveStats {
    /// Écart relatif (%) entre cadence mesurée moyenne et nominale, après 3 s de mesure.
    pub fn cadence_deviation_pct(&self) -> Option<f64> {
        (self.intervals.count as f64 >= 3.0 * self.nominal_hz && self.nominal_hz > 0.0)
            .then(|| 100.0 * (self.measured_hz_mean - self.nominal_hz) / self.nominal_hz)
    }

    /// Avertissement si la cadence réelle s'écarte de la nominale de plus de 2 % : fréquence
    /// variable, écran dynamique ou rendu trop lent. Rien n'est supposé : c'est une mesure.
    pub fn cadence_warning(&self) -> Option<String> {
        let d = self.cadence_deviation_pct()?;
        (d.abs() > 2.0).then(|| {
            let fr = |v: f64, n: usize| format!("{v:.n$}").replace('.', ",");
            format!(
                "Cadence mesurée {} Hz, écart {}{} % avec la nominale {} Hz : fréquence variable, mode dynamique de l'écran ou présentations manquées.",
                fr(self.measured_hz_mean, 2),
                if d >= 0.0 { "+" } else { "" },
                fr(d, 1),
                fr(self.nominal_hz, 2)
            )
        })
    }
}

/// Bilan rendu au thread principal à la fin de la diffusion.
pub struct EndReport {
    pub stats: LiveStats,
    /// Session récupérée (absente si elle s'est arrêtée sur une erreur).
    pub session: Option<TxSession>,
    /// État de reprise de la dernière présentation affichée.
    pub resume_state: Option<Arc<Vec<u8>>>,
}

/// Canaux partagés entre le thread principal et le thread de rendu.
#[derive(Clone)]
pub struct Shared {
    pub stats: Arc<Mutex<LiveStats>>,
    pub end: Arc<Mutex<Option<EndReport>>>,
}

impl Shared {
    pub fn new() -> Shared {
        Shared {
            stats: Arc::new(Mutex::new(LiveStats::default())),
            end: Arc::new(Mutex::new(None)),
        }
    }

    pub fn snapshot(&self) -> LiveStats {
        self.stats.lock().map(|s| s.clone()).unwrap_or_default()
    }
}

/// Histogramme d'intervalles par pas de 0,05 ms jusqu'à 200 ms (mémoire bornée).
struct Histogram {
    bins: Vec<u64>,
    count: u64,
    min: f64,
    max: f64,
}

const BIN_MS: f64 = 0.05;

impl Histogram {
    fn new() -> Histogram {
        Histogram {
            bins: vec![0; 4001],
            count: 0,
            min: f64::INFINITY,
            max: 0.0,
        }
    }

    fn push(&mut self, ms: f64) {
        let i = ((ms / BIN_MS) as usize).min(self.bins.len() - 1);
        self.bins[i] += 1;
        self.count += 1;
        self.min = self.min.min(ms);
        self.max = self.max.max(ms);
    }

    fn quantile(&self, q: f64) -> f64 {
        if self.count == 0 {
            return 0.0;
        }
        let target = ((self.count as f64) * q).ceil().max(1.0) as u64;
        let mut acc = 0;
        for (i, &n) in self.bins.iter().enumerate() {
            acc += n;
            if acc >= target {
                return (i as f64 + 0.5) * BIN_MS;
            }
        }
        self.max
    }

    fn stats(&self) -> IntervalStats {
        IntervalStats {
            count: self.count,
            min_ms: if self.count == 0 { 0.0 } else { self.min },
            p50_ms: self.quantile(0.5),
            p99_ms: self.quantile(0.99),
            p999_ms: self.quantile(0.999),
            max_ms: self.max,
        }
    }
}

/// Lance le thread de rendu. `window` et `surface` ont été créés sur le thread principal.
/// À la fin, le thread libère sa référence à la fenêtre et à la surface, dépose le bilan dans
/// `shared.end` puis appelle `on_end` (réveil de la boucle d'événements).
#[allow(clippy::too_many_arguments)] // ressources distinctes transférées au thread de rendu
pub fn spawn(
    instance: wgpu::Instance,
    window: Arc<Window>,
    surface: wgpu::Surface<'static>,
    session: TxSession,
    params: BroadcastParams,
    commands: Receiver<Command>,
    shared: Shared,
    on_end: Box<dyn FnOnce() + Send>,
) -> std::io::Result<std::thread::JoinHandle<()>> {
    std::thread::Builder::new()
        .name("vq-tx-render".into())
        .spawn(move || {
            // Une panique du thread de rendu (bibliothèque graphique, pilote) ne doit JAMAIS
            // laisser la fenêtre plein écran ouverte sans personne pour la fermer : elle est
            // rattrapée, convertie en bilan d'erreur, et `on_end` est toujours appelé.
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                render_thread(
                    instance, window, surface, session, params, commands, &shared,
                )
            }));
            let report = result.unwrap_or_else(|payload| {
                let msg = payload
                    .downcast_ref::<String>()
                    .cloned()
                    .or_else(|| payload.downcast_ref::<&str>().map(|m| (*m).to_string()))
                    .unwrap_or_else(|| "cause inconnue".into());
                let mut stats = shared
                    .stats
                    .lock()
                    .map(|s| s.clone())
                    .unwrap_or_else(|e| e.into_inner().clone());
                stats.error = Some(format!("thread de rendu interrompu : {msg}"));
                stats.phase = Phase::Ended;
                EndReport {
                    stats,
                    session: None,
                    resume_state: None,
                }
            });
            *shared.stats.lock().unwrap_or_else(|e| e.into_inner()) = report.stats.clone();
            *shared.end.lock().unwrap_or_else(|e| e.into_inner()) = Some(report);
            on_end();
        })
}

fn lane_name(l: Lane) -> &'static str {
    match l {
        Lane::B => "B",
        Lane::H => "H",
        Lane::V => "V",
        Lane::D => "D",
    }
}

struct Ctx<'a> {
    stats: LiveStats,
    shared: &'a Shared,
}

impl Ctx<'_> {
    fn fail(mut self, msg: String, session: Option<TxSession>) -> EndReport {
        self.stats.error = Some(msg);
        self.stats.phase = Phase::Ended;
        if let Ok(mut s) = self.shared.stats.lock() {
            *s = self.stats.clone();
        }
        EndReport {
            stats: self.stats,
            session,
            resume_state: None,
        }
    }

    fn publish(&self) {
        if let Ok(mut s) = self.shared.stats.lock() {
            *s = self.stats.clone();
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn render_thread(
    instance: wgpu::Instance,
    window: Arc<Window>,
    surface: wgpu::Surface<'static>,
    session: TxSession,
    params: BroadcastParams,
    commands: Receiver<Command>,
    shared: &Shared,
) -> EndReport {
    let mut ctx = Ctx {
        stats: LiveStats {
            display: params.display.label(),
            schedule: session.policy_choice().name(),
            nominal_hz: params.cadence.refresh_hz,
            ..LiveStats::default()
        },
        shared,
    };
    ctx.publish();

    // --- Adaptateur : de préférence le GPU qui pilote physiquement la sortie (évite la copie
    // entre adaptateurs d'un portable hybride), sinon n'importe quel GPU compatible.
    let adapters = pollster::block_on(instance.enumerate_adapters(wgpu::Backends::DX12));
    let driving = params.display.adapter_pci.and_then(|(ven, dev)| {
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
                return ctx.fail(
                    format!("aucun adaptateur graphique compatible : {e}"),
                    Some(session),
                )
            }
        },
    };
    let adapter_drives_output = driving.is_some();
    drop(adapters);
    let (device, queue) =
        match pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("vq-tx-broadcast"),
            ..Default::default()
        })) {
            Ok(dq) => dq,
            Err(e) => return ctx.fail(format!("périphérique graphique : {e}"), Some(session)),
        };
    // Les erreurs de validation de wgpu paniquent par défaut ; elles sont ici mémorisées puis
    // traitées comme une fin de diffusion en erreur (fenêtre fermée, code de sortie non nul).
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
        return ctx.fail(
            format!(
                "aucun format 8 bits non sRGB proposé par la surface : {:?}",
                caps.formats
            ),
            Some(session),
        );
    };
    if !caps.present_modes.contains(&wgpu::PresentMode::Fifo) {
        return ctx.fail(
            "mode de présentation Fifo (VSync) indisponible".into(),
            Some(session),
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

    // --- Taille physique : la fenêtre plein écran doit couvrir exactement l'écran choisi.
    let want = (params.display.width, params.display.height);
    let deadline = Instant::now() + Duration::from_secs(3);
    let mut size = window.inner_size();
    while (size.width, size.height) != want && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(10));
        size = window.inner_size();
    }
    if (size.width, size.height) != want {
        return ctx.fail(
            format!(
                "la fenêtre plein écran mesure {}×{} px au lieu de {}×{} px physiques \
                 (mise à l'échelle DPI ou plein écran refusé)",
                size.width, size.height, want.0, want.1
            ),
            Some(session),
        );
    }
    let placement = match Placement::new(want.0, want.1, params.scale) {
        Ok(p) => p,
        Err(e) => return ctx.fail(format!("placement du canvas : {e}"), Some(session)),
    };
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
        return ctx.fail(
            format!("configuration de la surface refusée : {e}"),
            Some(session),
        );
    }
    // Toujours au premier plan : une fenêtre créée par un processus qui n'a pas le focus peut
    // s'ouvrir DERRIÈRE la fenêtre active (verrou de premier plan de Windows) et la diffusion
    // serait masquée sans que rien ne le signale. Le niveau est appliqué APRÈS la création de
    // la chaîne d'échange : demandé à la création de la fenêtre, DXGI refuse la chaîne
    // (DXGI_ERROR_INVALID_CALL, constaté sur les deux GPU de la machine de test).
    if std::env::var_os("VQ_NO_TOPMOST").is_none() {
        window.set_window_level(WindowLevel::AlwaysOnTop);
        window.focus_window();
    }
    let info = adapter.get_info();
    let hdr = surface
        .display_hdr_info(&adapter)
        .coarse
        .and_then(|c| c.high_dynamic_range);
    ctx.stats.gpu = Some(GpuInfo {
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
    });
    let c = placement.layout.canvas_rect();
    ctx.stats.scale = placement.layout.scale;
    ctx.stats.canvas_rect = (c.x, c.y, c.w, c.h);
    ctx.stats.info_band = placement.info_band.map(|b| (b.x, b.y, b.w, b.h));

    // --- Instrumentation : identification, compteurs de présentation, journal facultatif.
    let meta = EmissionMeta::for_session(
        &session,
        params.cadence.refresh_hz,
        EmissionSource::Materiel,
    );
    // Une seule ancre UTC, QPC et horloge murale lus l'un juste après l'autre : elle sert au
    // bilan (`utc_start`, `utc_end`) et à la ligne `start` du journal (`utc_ref`, `t_ns_ref`).
    let anchor = UtcAnchor::capture(win32::qpc_ns);
    let mut recorder = EmissionRecorder::new(params.cadence.refresh_hz, params.lanes);
    recorder.anchor_utc(anchor);
    let mut txlog = match &params.txlog {
        Some(target) => {
            let start = StartLine::new(
                &meta,
                &session,
                &params.cadence,
                params.lanes,
                params.display.label(),
                anchor.t_ns,
                Some(anchor.utc),
                target.max_bytes,
            );
            let path = &target.path;
            match TxLog::create(
                path,
                crate::txlog::DEFAULT_CAPACITY,
                target.max_bytes,
                start,
            ) {
                Ok(l) => Some(l),
                Err(e) => {
                    return ctx.fail(format!("journal {} : {e}", path.display()), Some(session))
                }
            }
        }
        None => None,
    };

    // --- Diffuseur et pré-calcul.
    let bconfig = params.cadence.broadcast_config(params.lanes);
    let broadcaster = match &params.resume_state {
        Some(state) => Broadcaster::resume(session, bconfig, state),
        None => Broadcaster::new(session, bconfig),
    };
    let broadcaster = match broadcaster {
        Ok(b) => b,
        Err(e) => return ctx.fail(format!("diffuseur : {e}"), None),
    };
    let rate = broadcaster.theoretical_rate();
    ctx.stats.payload_bytes_per_s = rate.payload_bytes_per_s;
    ctx.stats.data_bytes_per_s = rate.data_bytes_per_s;
    ctx.stats.source_bytes_per_s = rate.source_bytes_per_s;
    let mut pipeline = match FramePipeline::spawn(broadcaster, PIPELINE_DEPTH) {
        Ok(p) => p,
        Err(e) => return ctx.fail(format!("pré-calcul : {e}"), None),
    };
    // Amorçage : première présentation logique (bloquant borné, avant le premier affichage).
    let mut current: Arc<TickFrame> = match pipeline.next_timeout(Duration::from_secs(10)) {
        PipelineEvent::Frame(f) => f,
        other => {
            let msg = format!("pré-calcul initial : {other:?}");
            let session = pipeline.stop().ok().map(Broadcaster::into_session);
            return ctx.fail(msg, session);
        }
    };
    let prime_deadline = Instant::now() + Duration::from_millis(500);
    while pipeline.ready() < PIPELINE_DEPTH && Instant::now() < prime_deadline {
        std::thread::sleep(Duration::from_millis(1));
    }

    let mut modulator = Modulator::new();
    modulator.render(&current.state);
    let optical = OpticalPipeline::new(&device, format);
    optical.set_layout(&queue, &placement.layout);
    optical.upload(&queue, modulator.srgb8());
    let mut overlay = match (params.overlay, placement.info_band) {
        (true, Some(band)) => Some(Overlay::new(&device, format, want, band)),
        _ => None,
    };
    let mut last_presented = Arc::clone(&current);

    // --- Boucle de présentation.
    let period = 1.0 / params.cadence.refresh_hz;
    let mut hist = Histogram::new();
    let mut recent: std::collections::VecDeque<Instant> = std::collections::VecDeque::new();
    let mut last_acquire: Option<Instant> = None;
    let mut first_present: Option<Instant> = None;
    let mut paused = false;
    let mut pause_started: Option<Instant> = None;
    let mut paused_total = Duration::ZERO;
    let mut freeze: Option<(Sender<Frozen>, u64)> = None;
    let mut consumed_first = false;
    // Présentation logique retirée mais pas encore présentée (acquisition échouée).
    let mut awaiting = false;
    // Échantillons (t_ns, octets de mots de code, charge utile) pour les débits récents.
    let mut rate_samples: VecDeque<(u64, u64, u64)> = VecDeque::with_capacity(32);
    let mut last_publish = Instant::now();
    let mut last_overlay = Instant::now() - Duration::from_secs(1);
    let cpu0 = win32::process_cpu_time();
    let mut error: Option<String> = None;
    let lanes_active: Vec<Lane> = params.lanes.iter().collect();

    ctx.stats.phase = Phase::Running;
    loop {
        // Commandes.
        if let Some(e) = take_gpu_error() {
            error = Some(format!("erreur graphique : {e}"));
            break;
        }
        let mut stop = false;
        loop {
            match commands.try_recv() {
                Ok(Command::Stop) => stop = true,
                Ok(Command::Pause) => paused = true,
                Ok(Command::Resume) => {
                    paused = false;
                    freeze = None;
                }
                Ok(Command::TogglePause) => paused = !paused,
                Ok(Command::Freeze(reply)) => {
                    paused = true;
                    freeze = Some((reply, 0));
                }
                Err(mpsc::TryRecvError::Empty) => break,
                Err(mpsc::TryRecvError::Disconnected) => {
                    stop = true;
                    break;
                }
            }
        }
        match (paused, pause_started) {
            (true, None) => pause_started = Some(Instant::now()),
            (false, Some(t)) => {
                paused_total += t.elapsed();
                pause_started = None;
            }
            _ => {}
        }
        if stop {
            break;
        }
        if let (Some(max), Some(t0)) = (params.max_seconds, first_present) {
            if t0.elapsed().as_secs_f64() >= max {
                break;
            }
        }

        // 1. Présentation logique suivante (jamais bloquant). Les compteurs ne sont mis à jour
        //    qu'après la présentation effective (étape 4).
        let kind = if awaiting {
            // Retirée à une itération précédente dont l'acquisition a échoué : la montrer.
            PresentKind::New
        } else if !consumed_first {
            // La première présentation logique a été retirée à l'amorçage.
            consumed_first = true;
            awaiting = true;
            PresentKind::New
        } else if paused {
            PresentKind::Paused
        } else {
            match pipeline.try_next() {
                PipelineEvent::Frame(f) => {
                    if f.updated.iter().any(|&u| u) {
                        modulator.render(&f.state);
                        optical.upload(&queue, modulator.srgb8());
                    }
                    current = f;
                    awaiting = true;
                    PresentKind::New
                }
                PipelineEvent::Pending => PresentKind::Underflow,
                PipelineEvent::Failed(e) => {
                    error = Some(format!("émission arrêtée : {e}"));
                    break;
                }
                PipelineEvent::Closed => {
                    error = Some("thread de pré-calcul arrêté".into());
                    break;
                }
            }
        };

        // Bandeau d'informations (≈ 4 fois par seconde).
        if let Some(ov) = overlay.as_mut() {
            if last_overlay.elapsed() >= Duration::from_millis(250) {
                last_overlay = Instant::now();
                ov.set_text(
                    &device,
                    &queue,
                    &overlay_lines(&ctx.stats, &current, paused, &lanes_active),
                );
            }
        }

        // 2. Acquisition du tampon (bloque jusqu'au rafraîchissement).
        let frame = match surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(t)
            | wgpu::CurrentSurfaceTexture::Suboptimal(t) => t,
            wgpu::CurrentSurfaceTexture::Timeout | wgpu::CurrentSurfaceTexture::Occluded => {
                ctx.stats.acquire_failures += 1;
                std::thread::sleep(Duration::from_millis(2));
                continue;
            }
            wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                ctx.stats.acquire_failures += 1;
                surface.configure(&device, &config);
                continue;
            }
            wgpu::CurrentSurfaceTexture::Validation => {
                error = Some("erreur de validation de la surface".into());
                break;
            }
        };
        let now = Instant::now();
        let now_ns = win32::qpc_ns();
        if let Some(prev) = last_acquire {
            let dt = now.duration_since(prev).as_secs_f64();
            hist.push(dt * 1000.0);
            if dt > 1.5 * period {
                ctx.stats.late_presents += 1;
                ctx.stats.missed_refreshes_est += ((dt / period).round() as u64).saturating_sub(1);
            }
        }
        last_acquire = Some(now);

        // 3. Dessin.
        let view = frame
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("vq-tx-frame"),
        });
        if let Some(ov) = overlay.as_mut() {
            ov.prepare(&device, &queue, &mut encoder);
        }
        {
            let pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("vq-tx-frame"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        // Tout l'écran est réécrit par le triangle plein écran.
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
            optical.draw(&mut pass);
            if let Some(ov) = overlay.as_ref() {
                ov.paint(&mut pass);
            }
        }
        queue.submit([encoder.finish()]);
        if let Some(ov) = overlay.as_mut() {
            ov.after_submit();
        }
        window.pre_present_notify();
        queue.present(frame);
        let done_ns = win32::qpc_ns();
        ctx.stats.presents += 1;
        last_presented = Arc::clone(&current);
        let t0 = *first_present.get_or_insert(now);

        // 4. Comptes de la présentation effective et journal (sans attente ni allocation).
        if kind == PresentKind::New {
            awaiting = false;
        }
        let mut record = recorder.on_present(now_ns, kind, paused, &current);
        if let Some(log) = txlog.as_mut() {
            record.work_ns = Some(done_ns.saturating_sub(now_ns));
            log.push(&record);
        }
        ctx.stats.logical_frames = recorder.logical_frames();
        ctx.stats.pipeline_underflows = recorder.pipeline_underflows();
        ctx.stats.paused_presents = recorder.presentations_paused();

        // Gel demandé : répondre après 4 présentations du même état.
        if let Some((reply, held)) = freeze.as_mut() {
            *held += 1;
            if *held >= 4 {
                let _ = reply.send(Frozen {
                    frame: Arc::clone(&current),
                    placement,
                    held_presents: *held,
                });
                freeze = None;
            }
        }

        // Cadence mesurée.
        recent.push_back(now);
        while recent
            .front()
            .is_some_and(|t| now.duration_since(*t) > Duration::from_secs(1))
        {
            recent.pop_front();
        }
        if last_publish.elapsed() >= Duration::from_millis(100) {
            last_publish = Instant::now();
            update_stats(
                &mut ctx.stats,
                &hist,
                &recent,
                first_present.zip(last_acquire),
                t0,
                paused,
                paused_total + pause_started.map_or(Duration::ZERO, |t| t.elapsed()),
                &current,
                &params,
                cpu0,
            );
            let dropped = txlog.as_ref().map_or(0, TxLog::dropped);
            update_rates(
                &mut ctx.stats,
                &recorder,
                &meta,
                dropped,
                &mut rate_samples,
                now_ns,
            );
            ctx.publish();
        }
    }

    // --- Fin : récupérer la session, l'état de reprise, publier le bilan.
    let total_paused = paused_total + pause_started.map_or(Duration::ZERO, |t| t.elapsed());
    if let Some(t0) = first_present {
        update_stats(
            &mut ctx.stats,
            &hist,
            &recent,
            first_present.zip(last_acquire),
            t0,
            false,
            total_paused,
            &current,
            &params,
            cpu0,
        );
    }
    // Bilan d'émission final, puis ligne `end` et fermeture du journal.
    let dropped = txlog.as_ref().map_or(0, TxLog::dropped);
    let now_ns = win32::qpc_ns();
    update_rates(
        &mut ctx.stats,
        &recorder,
        &meta,
        dropped,
        &mut rate_samples,
        now_ns,
    );
    if let (Some(log), Some(e)) = (txlog.take(), ctx.stats.emission.as_mut()) {
        let summary = log.finish(e);
        e.journal_truncated = summary.journal_truncated;
        ctx.stats.txlog = Some(summary);
    }
    let resume_state = Some(Arc::clone(&last_presented.resume_state));
    let session = match pipeline.stop() {
        Ok(b) if error.is_none() => Some(b.into_session()),
        Ok(_) => None,
        Err(e) => {
            error.get_or_insert(format!("arrêt du pré-calcul : {e}"));
            None
        }
    };
    // La fenêtre doit être détruite par le thread qui l'a créée : on libère ici nos références.
    drop(overlay);
    drop(surface);
    drop(window);
    ctx.stats.error = error;
    ctx.stats.phase = Phase::Ended;
    ctx.publish();
    EndReport {
        stats: ctx.stats,
        session,
        resume_state,
    }
}

#[allow(clippy::too_many_arguments)]
fn update_stats(
    s: &mut LiveStats,
    hist: &Histogram,
    recent: &std::collections::VecDeque<Instant>,
    span: Option<(Instant, Instant)>,
    t0: Instant,
    paused: bool,
    paused_total: Duration,
    current: &TickFrame,
    params: &BroadcastParams,
    cpu0: Option<Duration>,
) {
    s.phase = if paused {
        Phase::Paused
    } else {
        Phase::Running
    };
    s.elapsed_s = t0.elapsed().as_secs_f64();
    s.paused_s = paused_total.as_secs_f64();
    s.intervals = hist.stats();
    if recent.len() >= 2 {
        let span = recent
            .back()
            .zip(recent.front())
            .map(|(b, f)| b.duration_since(*f).as_secs_f64())
            .unwrap_or(0.0);
        if span > 0.0 {
            s.measured_hz_recent = (recent.len() - 1) as f64 / span;
        }
    }
    if let Some((first, last)) = span {
        let secs = last.duration_since(first).as_secs_f64();
        if hist.count > 0 && secs > 0.0 {
            // Intervalles mesurés / durée qu'ils couvrent (première → dernière acquisition).
            s.measured_hz_mean = hist.count as f64 / secs;
        }
    }
    s.cpu_s = cpu0
        .zip(win32::process_cpu_time())
        .map(|(a, b)| b.saturating_sub(a).as_secs_f64());
    let c = &current.counters;
    s.lanes = Lane::ALL
        .iter()
        .map(|&l| {
            let i = l.index();
            LaneView {
                lane: lane_name(l).into(),
                active: params.lanes.contains(l),
                states_per_s: params.cadence.states_per_s(l),
                hold: params.cadence.hold(l),
                cycles: c.cycles[i],
                current_block: c.current_block[i],
                slots: c.slots[i],
                packets: c.packets[i],
                prolonged: c.prolonged[i],
            }
        })
        .collect();
}

/// Débits mesurés côté émetteur (jamais de réception) : globaux sur la durée active (objet
/// `emission`) et récents sur environ une seconde d'échantillons de publication (≈ 10 par s).
fn update_rates(
    s: &mut LiveStats,
    recorder: &EmissionRecorder,
    meta: &EmissionMeta,
    journal_dropped: u64,
    samples: &mut VecDeque<(u64, u64, u64)>,
    now_ns: u64,
) {
    let e = recorder.emission(meta, journal_dropped);
    s.brut_affiche_octet_s = e.brut_affiche_octet_s;
    s.charge_utile_emise_octet_s = e.charge_utile_emise_octet_s;
    s.source_emise_octet_s = e.source_emise_octet_s;
    s.emission = Some(e);
    let (codeword, payload) = recorder.displayed_bytes();
    samples.push_back((now_ns, codeword, payload));
    // Garder le plus récent échantillon âgé d'au moins 1 s comme origine.
    while samples.len() > 2 && now_ns.saturating_sub(samples[1].0) >= 1_000_000_000 {
        samples.pop_front();
    }
    let recent = samples.front().and_then(|&(t0, c0, p0)| {
        let dt = now_ns.saturating_sub(t0) as f64 / 1e9;
        (dt >= 0.5).then(|| {
            (
                codeword.saturating_sub(c0) as f64 / dt,
                payload.saturating_sub(p0) as f64 / dt,
            )
        })
    });
    s.brut_affiche_recent_octet_s = recent.map(|r| r.0);
    s.charge_utile_recent_octet_s = recent.map(|r| r.1);
}

fn mmss(s: f64) -> String {
    let t = s.max(0.0) as u64;
    format!("{:02}:{:02}:{:02}", t / 3600, (t / 60) % 60, t % 60)
}

/// Lignes du bandeau : uniquement des informations d'émission (jamais de « reçu »).
fn overlay_lines(s: &LiveStats, current: &TickFrame, paused: bool, lanes: &[Lane]) -> Vec<String> {
    let c = &current.counters;
    let lane_txt: Vec<String> = lanes
        .iter()
        .map(|&l| {
            let i = l.index();
            format!(
                "{} cycle {} bloc {}",
                lane_name(l),
                c.cycles[i],
                c.current_block[i].map_or("—".into(), |b| b.to_string())
            )
        })
        .collect();
    vec![
        format!(
            "VORQALUX · émission P0{} · cadence mesurée {:.2} Hz (nominale {:.2}) · en retard : {} · écoulé {}",
            if paused { " · EN PAUSE" } else { "" },
            s.measured_hz_recent,
            s.nominal_hz,
            s.late_presents,
            mmss(s.elapsed_s)
        )
        .replace('.', ","),
        format!(
            "{} · débit émis théorique {:.1} ko/s (données {:.1} ko/s)",
            lane_txt.join(" · "),
            s.payload_bytes_per_s / 1000.0,
            s.data_bytes_per_s / 1000.0
        )
        .replace('.', ","),
        "Échap : arrêter · Espace : pause / reprise · l'émetteur ne connaît pas la réception".into(),
    ]
}

/// Attente bornée d'une réponse de gel.
pub fn wait_frozen(rx: &Receiver<Frozen>, timeout: Duration) -> Option<Frozen> {
    rx.recv_timeout(timeout).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn histogram_quantiles() {
        let mut h = Histogram::new();
        for _ in 0..990 {
            h.push(8.33);
        }
        for _ in 0..10 {
            h.push(16.67);
        }
        let s = h.stats();
        assert_eq!(s.count, 1000);
        assert!((s.p50_ms - 8.325).abs() < 0.03, "{}", s.p50_ms);
        assert!((s.p99_ms - 8.325).abs() < 0.03);
        assert!((s.p999_ms - 16.675).abs() < 0.03);
        assert!((s.max_ms - 16.67).abs() < 1e-9);
        h.push(1000.0);
        assert_eq!(h.stats().max_ms, 1000.0);
    }
}
