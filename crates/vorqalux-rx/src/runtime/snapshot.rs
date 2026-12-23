//! Instantané JSON de `nativeSnapshotJson` (contrat documenté dans `kotlin/NativeCore.kt`).
//!
//! Uniquement des états et compteurs réels ; une grandeur non disponible est `null`.

use serde::Serialize;
use vq_rx::{
    ChunkCounts, ChunkState, Counters, Funnel, FunnelGeometry, ManifestInfo, Progress, RxState,
};

use super::framedump::DumpStatus;
use super::funnel::FunnelRatesView;
use super::rxcore::{LaneRx, RxCore};
use super::telemetry::{Telemetry, TileView};
use super::util::{hex, lane_name_at};
use super::window::WINDOW_MS;

/// Une session RECEIVING sans écran verrouillé depuis ce délai, alors que des images arrivent,
/// est affichée LOST.
pub const LOST_AFTER_MS: u64 = 2_000;
/// Des images sont considérées « en cours d'arrivée » si la dernière date de moins de ce délai.
pub const FRAMES_LIVE_MS: u64 = 1_000;

/// Nom normatif d'un état du récepteur (DOSSIER §8.1).
pub fn state_name(s: RxState) -> &'static str {
    match s {
        RxState::Searching => "SEARCHING",
        RxState::ManifestPending => "MANIFEST_PENDING",
        RxState::AwaitConfirmation => "AWAIT_CONFIRMATION",
        RxState::Receiving => "RECEIVING",
        RxState::FinalVerify => "FINAL_VERIFY",
        RxState::Complete => "COMPLETE",
        RxState::Paused => "PAUSED",
        RxState::LowStorage => "LOW_STORAGE",
        RxState::Error => "ERROR",
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct ManifestView {
    pub manifest_id: String,
    /// Nom assaini (jamais un chemin), celui du fichier final.
    pub safe_name: String,
    pub file_size: u64,
    pub chunk_count: u32,
    pub file_sha256: String,
    /// Une session persistée existe pour ce manifest_id (confirmer = reprendre).
    pub resumable: bool,
    /// Espace requis pour accepter : taille + plafond des temporaires.
    pub required_disk_bytes: u64,
    /// Refusé localement par `nativeReject` (plus proposé pendant la vie du handle).
    pub rejected: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct ProgressView {
    pub verified_bytes: u64,
    pub file_size: u64,
    /// `verified_bytes / file_size` ; fichier vide : 1 seulement après SHA-256 et publication.
    pub fraction: Option<f64>,
    pub chunk_count: u32,
    /// Symboles à réunir pour tout le fichier : K par chunk, moins le bourrage connu du dernier (ABI
    /// 2.5, `vq_rx::Progress` ; ADR 0022).
    pub symbols_needed: u64,
    /// Symboles utiles détenus : Σ min(symboles complets du chunk, besoin du chunk), reprise depuis le
    /// magasin comprise (ABI 2.5). Égal à `symbols_needed` ne veut pas dire fichier reçu.
    pub symbols_useful: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct ChunkMapView {
    pub chunks_per_cell: u32,
    pub cells: u32,
    /// Pire état de chaque cellule, un caractère par cellule : `M` manquant, `P` partiel,
    /// `D` en décodage, `V` vérifié, `Q` quarantaine.
    pub worst: String,
    /// Chunks vérifiés par cellule.
    pub verified: Vec<u32>,
}

#[derive(Debug, Clone, Serialize)]
pub struct LaneView {
    pub lane: &'static str,
    /// Paquets à CRC valide (démodulateur), cumul.
    pub packets_valid: u64,
    pub packets_valid_per_s_5s: Option<f64>,
    /// Tentatives RS sans paquet valide (RS ou CRC en échec), cumul.
    pub rs_crc_failures: u64,
    pub attempts: u64,
    pub crc_rate_5s: Option<f64>,
    /// Taux cumulé de CRC valides du démodulateur (dernière image verrouillée).
    pub crc_rate_cumulative: Option<f32>,
    /// SNR et contraste de la dernière image verrouillée.
    pub snr: Option<f32>,
    pub contrast: Option<f32>,
    pub tiles_active_last: Option<u8>,
    pub active: bool,
    pub rs_corrected_bytes: u64,
    pub erasures: u64,
    /// Classement par le récepteur des paquets de cette voie.
    pub rx: LaneRx,
}

#[derive(Debug, Clone, Serialize)]
pub struct ThroughputView {
    pub window_ms: u64,
    /// Octets vérifiés par seconde sur la fenêtre (même session), dents de scie normales
    /// (commits par chunk de 256 Kio).
    pub verified_bytes_per_s_5s: Option<f64>,
    /// Octets vérifiés pendant ce handle / temps actif depuis le rattachement de la session.
    pub verified_bytes_per_s_avg: Option<f64>,
    /// Octets vérifiés par l'optique pendant ce handle (hors octets repris du disque).
    pub optical_verified_bytes: Option<u64>,
    /// Octets déjà vérifiés au rattachement (reprise).
    pub resumed_verified_bytes: Option<u64>,
    pub new_symbols_per_s_5s: Option<f64>,
    pub new_fragment_bytes_per_s_5s: Option<f64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct TimeView {
    pub since_create_ms: u64,
    /// Depuis la première image démodulée.
    pub wall_ms: Option<u64>,
    /// Temps de réception active : depuis la première image, pauses exclues.
    pub active_ms: u64,
    /// Temps actif depuis le rattachement de la session courante.
    pub session_active_ms: Option<u64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ScreenView {
    pub locked: bool,
    pub last_lock_age_ms: Option<u64>,
    /// Coins de l'écran émetteur (haut-gauche, haut-droit, bas-droit, bas-gauche) dans le plan
    /// Y fourni (pixels, centre du pixel à i + 0,5).
    pub quad: Option<[[f64; 2]; 4]>,
    /// Les mêmes coins après la rotation d'affichage `rotation_deg`.
    pub quad_display: Option<[[f64; 2]; 4]>,
    pub image_width: Option<u32>,
    pub image_height: Option<u32>,
    pub rotation_deg: Option<u16>,
    /// Taille projetée d'une macro-cellule au centre de l'écran (pixels capteur).
    pub macro_cell_px: Option<f64>,
    pub residual_rms_px: Option<f64>,
    pub markers_mask: Option<u8>,
    pub tracked: Option<bool>,
    pub display_quadrant_deg: Option<u16>,
    pub screen_angle_deg: Option<f64>,
    pub tiles_with_packets: Option<u8>,
    pub time_to_lock_ms: Option<u64>,
    pub last_relock_ms: Option<u64>,
    pub lock_acquisitions: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct FramesView {
    pub processed: u64,
    pub locked: u64,
    pub no_screen: u64,
    pub invalid: u64,
    pub busy_dropped: u64,
    pub backlog_dropped: u64,
    pub packets_backlog_dropped: u64,
    pub paused_ignored: u64,
    pub demod_panics: u64,
    /// Lots de paquets en attente d'ingestion.
    pub backlog_batches: u64,
    pub timestamp_gap_frames: u64,
    pub timestamp_regressions: u64,
    pub fps_processing_5s: Option<f64>,
    /// Images traitées par seconde d'horloge capteur (horodatages fournis).
    pub fps_capture_sensor_5s: Option<f64>,
    pub proc_ms_avg: Option<f64>,
    pub proc_ms_max: Option<f64>,
    pub proc_ms_avg_5s: Option<f64>,
    pub last_width: Option<u32>,
    pub last_height: Option<u32>,
    pub last_rotation_deg: Option<u16>,
    pub last_exposure_ns: Option<u64>,
    pub last_iso: Option<u32>,
    pub last_frame_duration_ns: Option<u64>,
    pub last_readout_skew_ns: Option<u64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct StorageView {
    pub temp_disk_bytes: u64,
    pub temp_disk_cap: u64,
    pub prebuffer_symbols: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct CountersView {
    pub packets_valid: u64,
    pub fragments_new: u64,
    pub fragments_duplicate: u64,
    pub symbols_new: u64,
    pub symbols_duplicate: u64,
    pub fragment_conflicts: u64,
    pub symbol_conflicts: u64,
    pub quarantines: u64,
    pub rs_crc_failures: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct FinalView {
    pub path: String,
    pub size: u64,
    pub sha256: String,
    pub safe_name: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct ProcessView {
    pub rss_bytes: Option<u64>,
    pub cpu_time_ns: Option<u64>,
    pub thermal_status: Option<&'static str>,
    pub trace_active: bool,
}

/// Instantané complet.
#[derive(Debug, Clone, Serialize)]
pub struct Snapshot {
    pub abi: u32,
    /// État affiché : celui du récepteur, sauf LOST (écran perdu pendant RECEIVING) et prise
    /// en compte des refus locaux.
    pub state: &'static str,
    pub rx_state: &'static str,
    pub paused: bool,
    pub error: Option<String>,
    pub background_error: Option<String>,
    pub last_rejection: Option<String>,
    pub last_frame_error: Option<String>,
    pub pending_manifest: Option<ManifestView>,
    pub manifest: Option<ManifestView>,
    pub progress: Option<ProgressView>,
    pub chunks: ChunkCounts,
    pub chunk_map: ChunkMapView,
    pub lanes: Vec<LaneView>,
    pub active_lanes: Vec<&'static str>,
    pub throughput: ThroughputView,
    pub time: TimeView,
    pub screen: ScreenView,
    pub frames: FramesView,
    pub storage: StorageView,
    pub counters: CountersView,
    pub rx_counters: Counters,
    pub final_file: Option<FinalView>,
    pub process: ProcessView,
    /// Cumul par tuile et par voie sur les images verrouillées (P0 : 18 tuiles) : paquets
    /// valides, échecs RS/CRC (SNR ≥ seuil de décodage) et voies actives sous le seuil.
    pub tiles: Vec<TileView>,
    /// Tuiles rapportées au-delà des 18 suivies (0 en P0).
    pub tiles_overflow: u64,
    /// Enregistreur d'images caméra : en cours, sinon bilan du dernier ; null si jamais lancé.
    pub frame_dump: Option<DumpStatus>,
    /// Entonnoir cumulé de la capture aux octets vérifiés (docs/TRACE_FUNNEL.md §2), même objet
    /// que le champ `funnel` des lignes `progress` de la trace.
    pub funnel: Funnel,
    /// Débits et rendements de l'entonnoir (docs/TRACE_FUNNEL.md §4) : instantanés (5 s) et
    /// moyens de la session active (du rattachement, ou du premier accrochage, jusqu'à la
    /// complétion).
    pub funnel_rates: FunnelRatesView,
}

fn manifest_view(core: &RxCore, m: &ManifestInfo) -> ManifestView {
    let limits = core.rx.limits();
    ManifestView {
        manifest_id: hex(&m.manifest_id),
        safe_name: m.safe_name.clone(),
        file_size: m.file_size,
        chunk_count: m.chunk_count,
        file_sha256: hex(&m.file_sha256),
        resumable: m.resumable,
        required_disk_bytes: m.file_size.saturating_add(limits.temp_cap_for(m.file_size)),
        rejected: core.is_rejected(&m.manifest_id),
    }
}

fn chunk_letter(s: ChunkState) -> char {
    match s {
        ChunkState::Missing => 'M',
        ChunkState::Partial => 'P',
        ChunkState::Decoding => 'D',
        ChunkState::Verified => 'V',
        ChunkState::Quarantined => 'Q',
    }
}

fn quad(q: [(f64, f64); 4]) -> [[f64; 2]; 4] {
    q.map(|(x, y)| [x, y])
}

/// Entrées du calcul (relevées sous les verrous par l'appelant).
pub(crate) struct Inputs<'a> {
    pub core: &'a RxCore,
    pub progress: &'a Progress,
    pub tele: &'a Telemetry,
    pub now_ms: u64,
    pub paused: bool,
    pub dump: Option<DumpStatus>,
}

/// État affiché (voir [`Snapshot::state`]).
pub(crate) fn display_state(i: &Inputs<'_>) -> &'static str {
    if i.core.fatal.is_some() {
        return "ERROR";
    }
    let p = i.progress;
    let mut st = p.state;
    if st == RxState::AwaitConfirmation
        && p.pending_manifest
            .as_ref()
            .is_some_and(|m| i.core.is_rejected(&m.manifest_id))
    {
        // Manifeste refusé : on revient à l'état de la session active, sinon à la recherche.
        st = match &p.manifest {
            Some(_) if p.final_file.is_some() => RxState::Complete,
            Some(_) if p.chunks.verified == p.chunk_count => RxState::FinalVerify,
            Some(_) => RxState::Receiving,
            None => RxState::Searching,
        };
    }
    if st == RxState::Receiving {
        let t = i.tele;
        let live = t
            .last_frame_ms
            .is_some_and(|f| i.now_ms.saturating_sub(f) <= FRAMES_LIVE_MS);
        let since = t
            .last_lock
            .map(|l| l.at_ms)
            .or(t.first_frame_ms)
            .unwrap_or(i.now_ms);
        if live && !t.locked_now && i.now_ms.saturating_sub(since) >= LOST_AFTER_MS {
            return "LOST";
        }
    }
    state_name(st)
}

/// Construit l'instantané.
pub(crate) fn build(i: &Inputs<'_>, since_create_ms: u64, backlog_batches: u64) -> Snapshot {
    let core = i.core;
    let p = i.progress;
    let t = i.tele;
    let rates = core.window.rates(&core.sample(i.now_ms, t, p));
    let funnel = core.funnel(p, t);
    let geometry = FunnelGeometry::v1_p0();
    let funnel_rates = FunnelRatesView {
        window_ms: WINDOW_MS,
        geometry,
        instant: core.funnel_history.instant(i.now_ms, &funnel, &geometry),
        average: core
            .funnel_history
            .average(core.active_ms_at(i.now_ms, t), &funnel, &geometry),
        average_basis: core.funnel_history.basis(),
        average_since_ms: core.funnel_history.average_since_ms(),
        average_until_ms: core.funnel_history.average_until_ms(),
    };
    let active = t.active_lanes();
    let lanes: Vec<LaneView> = (0..4)
        .map(|k| {
            let l = &t.lanes[k];
            LaneView {
                lane: lane_name_at(k),
                packets_valid: l.crc_ok,
                packets_valid_per_s_5s: rates.lane_packets_per_s[k],
                rs_crc_failures: l.rs_crc_failures(),
                attempts: l.attempted,
                crc_rate_5s: rates.lane_crc_rate[k],
                crc_rate_cumulative: l.crc_rate_cumulative,
                snr: l.last_snr,
                contrast: l.last_contrast,
                tiles_active_last: l.last_tiles_active,
                active: active[k],
                rs_corrected_bytes: l.rs_corrected_bytes,
                erasures: l.erasures,
                rx: core.lanes[k],
            }
        })
        .collect();
    let per_cell = p.chunk_map.first().map(|c| c.count).unwrap_or(0);
    let chunk_map = ChunkMapView {
        chunks_per_cell: per_cell,
        cells: p.chunk_map.len() as u32,
        worst: p.chunk_map.iter().map(|c| chunk_letter(c.worst)).collect(),
        verified: p.chunk_map.iter().map(|c| c.verified).collect(),
    };
    let optical = core.optical_progress(p);
    let lock = t.last_lock;
    let progress = p.manifest.as_ref().map(|_| ProgressView {
        verified_bytes: p.verified_bytes,
        file_size: p.file_size,
        fraction: Some(if p.file_size == 0 {
            if p.final_file.is_some() {
                1.0
            } else {
                0.0
            }
        } else {
            p.verified_bytes as f64 / p.file_size as f64
        }),
        chunk_count: p.chunk_count,
        symbols_needed: p.symbols_needed,
        symbols_useful: p.symbols_useful,
    });
    let error = core
        .fatal
        .as_ref()
        .map(|m| format!("récepteur hors d'usage après une panique : {m}"))
        .or_else(|| p.error.clone());
    Snapshot {
        abi: crate::runtime::ABI_VERSION,
        state: display_state(i),
        rx_state: state_name(p.state),
        paused: i.paused,
        error,
        background_error: core.last_error.clone(),
        last_rejection: p.last_rejection.clone(),
        last_frame_error: t.last_frame_error.clone(),
        pending_manifest: p.pending_manifest.as_ref().map(|m| manifest_view(core, m)),
        manifest: p.manifest.as_ref().map(|m| manifest_view(core, m)),
        progress,
        chunks: p.chunks,
        chunk_map,
        active_lanes: (0..4).filter(|&k| active[k]).map(lane_name_at).collect(),
        lanes,
        throughput: ThroughputView {
            window_ms: WINDOW_MS,
            verified_bytes_per_s_5s: rates.verified_bytes_per_s,
            verified_bytes_per_s_avg: optical
                .filter(|&(_, ms)| ms > 0)
                .map(|(b, ms)| b as f64 / (ms as f64 / 1000.0)),
            optical_verified_bytes: optical.map(|(b, _)| b),
            resumed_verified_bytes: core.attach.map(|a| a.verified_at_attach),
            new_symbols_per_s_5s: rates.new_symbols_per_s,
            new_fragment_bytes_per_s_5s: rates.new_fragment_bytes_per_s,
        },
        time: TimeView {
            since_create_ms,
            wall_ms: t.first_frame_ms.map(|f| i.now_ms.saturating_sub(f)),
            active_ms: core.active_ms,
            session_active_ms: optical.map(|(_, ms)| ms),
        },
        screen: ScreenView {
            locked: t.locked_now,
            last_lock_age_ms: lock.map(|l| i.now_ms.saturating_sub(l.at_ms)),
            quad: lock.map(|l| quad(l.quad)),
            quad_display: lock.map(|l| quad(l.quad_display)),
            image_width: lock.map(|l| l.width),
            image_height: lock.map(|l| l.height),
            rotation_deg: lock.map(|l| l.rotation_deg),
            macro_cell_px: lock.map(|l| l.macro_cell_px),
            residual_rms_px: lock.map(|l| l.residual_rms_px),
            markers_mask: lock.map(|l| l.markers_mask),
            tracked: lock.map(|l| l.tracked),
            display_quadrant_deg: lock.map(|l| l.display_quadrant_deg),
            screen_angle_deg: lock.map(|l| l.screen_angle_deg),
            tiles_with_packets: lock.map(|l| l.tiles_with_packets),
            time_to_lock_ms: t
                .first_lock_ms
                .zip(t.first_frame_ms)
                .map(|(l, f)| l.saturating_sub(f)),
            last_relock_ms: t.last_relock_ms,
            lock_acquisitions: t.lock_acquisitions,
        },
        frames: FramesView {
            processed: t.frames_processed,
            locked: t.frames_locked,
            no_screen: t.frames_no_screen,
            invalid: t.frames_invalid,
            busy_dropped: t.frames_busy,
            backlog_dropped: t.frames_backlog_dropped,
            packets_backlog_dropped: t.packets_backlog_dropped,
            paused_ignored: t.frames_paused,
            demod_panics: t.demod_panics,
            backlog_batches,
            timestamp_gap_frames: t.timestamp_gap_frames,
            timestamp_regressions: t.timestamp_regressions,
            fps_processing_5s: rates.fps_processing,
            fps_capture_sensor_5s: rates.fps_capture_sensor,
            proc_ms_avg: t.proc_ms_avg(),
            proc_ms_max: t.proc_ms_max(),
            proc_ms_avg_5s: rates.proc_ms_avg,
            last_width: t.last_dims.map(|d| d.0),
            last_height: t.last_dims.map(|d| d.1),
            last_rotation_deg: t.last_dims.map(|d| d.2),
            last_exposure_ns: t.last_exposure_ns,
            last_iso: t.last_iso,
            last_frame_duration_ns: t.last_frame_duration_ns,
            last_readout_skew_ns: t.last_readout_skew_ns,
        },
        storage: StorageView {
            temp_disk_bytes: p.temp_disk_bytes,
            temp_disk_cap: p.temp_disk_cap,
            prebuffer_symbols: p.prebuffer_symbols,
        },
        counters: CountersView {
            packets_valid: t.lanes.iter().map(|l| l.crc_ok).sum(),
            fragments_new: p.counters.fragments_new,
            fragments_duplicate: p.counters.fragments_duplicate,
            symbols_new: p.counters.symbols_unique,
            symbols_duplicate: p.counters.symbols_duplicate,
            fragment_conflicts: p.counters.fragment_conflicts,
            symbol_conflicts: p.counters.symbol_conflicts,
            quarantines: p.counters.quarantines,
            rs_crc_failures: t.lanes.iter().map(|l| l.rs_crc_failures()).sum(),
        },
        rx_counters: p.counters.clone(),
        final_file: p.final_file.as_ref().map(|f| FinalView {
            path: f.path.to_string_lossy().into_owned(),
            size: f.size,
            sha256: hex(&f.sha256),
            safe_name: f.safe_name.clone(),
        }),
        process: ProcessView {
            rss_bytes: vq_sys::sysprobe::rss_bytes(),
            cpu_time_ns: vq_sys::sysprobe::process_cpu_time_ns(),
            thermal_status: core.thermal_status.and_then(super::trace::thermal_name),
            trace_active: core.trace.is_some(),
        },
        tiles: t.tile_views(),
        tiles_overflow: t.tiles_overflow,
        frame_dump: i.dump.clone(),
        funnel,
        funnel_rates,
    }
}
