//! Mesures côté capture (thread caméra) : compteurs cumulés et dernière géométrie.
//!
//! Tout est mesuré : durées par `Instant` autour de la démodulation, compteurs incrémentés à
//! chaque événement réel. Une grandeur jamais observée reste `None` (sérialisée `null`).

use serde::Serialize;
use vq_phy::demod::{CaptureReport, CaptureStatus, ScreenLock};

/// Cumul par voie des métriques du démodulateur.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct LaneCapture {
    /// Paquets à CRC valide rendus par le démodulateur.
    pub crc_ok: u64,
    /// Tuiles où RS + CRC a été tenté.
    pub attempted: u64,
    /// Tuiles où la voie a été détectée active (pilotes).
    pub tiles_active: u64,
    /// Octets corrigés par RS sur les paquets valides.
    pub rs_corrected_bytes: u64,
    /// Effacements déclarés sur les paquets valides.
    pub erasures: u64,
    /// Métriques de la dernière image verrouillée.
    pub last_snr: Option<f32>,
    pub last_contrast: Option<f32>,
    pub last_tiles_active: Option<u8>,
    pub crc_rate_cumulative: Option<f32>,
}

impl LaneCapture {
    /// Tentatives sans paquet valide (RS ou CRC en échec, indistinguables dans le rapport).
    pub fn rs_crc_failures(&self) -> u64 {
        self.attempted.saturating_sub(self.crc_ok)
    }
}

/// Tuiles suivies (P0 : 18 tuiles 32×32). Une tuile d'indice supérieur est comptée dans
/// [Telemetry::tiles_overflow], jamais ignorée en silence.
pub const MAX_TILES: usize = 18;

/// Cumul par tuile, pour chaque voie (indice `Lane::index()`), sur les images verrouillées.
///
/// Le démodulateur (`vq_phy::demod::TileMetrics`) rend par tuile et par voie le SNR (0 si la
/// voie est inactive) et le paquet valide éventuel, mais pas l'indicateur « RS tenté ». Les
/// échecs par tuile sont donc classés à partir du SNR et du seuil de décodage
/// `DemodConfig::min_decode_snr` :
///
/// * `rs_fail` : voie active, SNR ≥ seuil, aucun paquet valide — RS + CRC tenté et en échec
///   (exact pour H, V, D : leur somme sur les tuiles égale `LaneCapture::rs_crc_failures`) ;
/// * `low_snr` : voie active, SNR < seuil, aucun paquet valide — non tenté pour H, V, D ; pour
///   B, le repli par bandes de lignes a pu tenter RS (et échouer) sur ces tuiles.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct TileCapture {
    /// Images verrouillées où la tuile était (au moins en partie) dans le champ.
    pub frames_visible: u64,
    /// Paquets à CRC valide.
    pub valid: [u64; 4],
    pub rs_fail: [u64; 4],
    pub low_snr: [u64; 4],
}

/// Vue sérialisée d'une tuile (instantané `tiles[]` et ligne de trace `tiles`) ; tableaux
/// indexés B, H, V, D.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct TileView {
    pub tile: u8,
    pub frames_visible: u64,
    pub valid: [u64; 4],
    pub rs_fail: [u64; 4],
    pub low_snr: [u64; 4],
}

/// Géométrie du dernier verrouillage.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LockInfo {
    pub quad: [(f64, f64); 4],
    pub quad_display: [(f64, f64); 4],
    pub macro_cell_px: f64,
    pub residual_rms_px: f64,
    pub markers_mask: u8,
    pub tracked: bool,
    pub display_quadrant_deg: u16,
    pub screen_angle_deg: f64,
    /// Instant de l'image (ms, horloge monotone de la session).
    pub at_ms: u64,
    /// Dimensions et rotation du plan où le quadrilatère a été mesuré.
    pub width: u32,
    pub height: u32,
    pub rotation_deg: u16,
    /// Tuiles ayant rendu au moins un paquet valide.
    pub tiles_with_packets: u8,
}

impl LockInfo {
    fn of(lock: &ScreenLock, report: &CaptureReport, at_ms: u64, dims: (u32, u32, u16)) -> Self {
        let tiles_with_packets = report
            .tiles
            .iter()
            .filter(|t| t.decoded.iter().any(|&d| d))
            .count() as u8;
        LockInfo {
            quad: lock.quad,
            quad_display: lock.quad_display,
            macro_cell_px: lock.macro_cell_px,
            residual_rms_px: lock.residual_rms_px,
            markers_mask: lock.markers_mask,
            tracked: lock.tracked,
            display_quadrant_deg: lock.display_quadrant_deg,
            screen_angle_deg: lock.screen_angle_deg,
            at_ms,
            width: dims.0,
            height: dims.1,
            rotation_deg: dims.2,
            tiles_with_packets,
        }
    }
}

/// Compteurs cumulés et dernières valeurs observées côté capture.
#[derive(Debug, Clone, Default)]
pub struct Telemetry {
    /// Images démodulées (entrée valide).
    pub frames_processed: u64,
    pub frames_locked: u64,
    pub frames_no_screen: u64,
    /// Images refusées avant démodulation (géométrie, tampon).
    pub frames_invalid: u64,
    /// Images reçues pendant la pause (non démodulées).
    pub frames_paused: u64,
    /// Images abandonnées : une autre démodulation était en cours.
    pub frames_busy: u64,
    /// Images démodulées dont les paquets ont été abandonnés (file d'ingestion pleine).
    pub frames_backlog_dropped: u64,
    pub packets_backlog_dropped: u64,
    /// Paniques du démodulateur rattrapées (démodulateur réinitialisé).
    pub demod_panics: u64,
    /// Lots remis à la file d'ingestion.
    pub batches_sent: u64,
    pub lanes: [LaneCapture; 4],
    /// Cumul par tuile et par voie (images verrouillées).
    pub tiles: [TileCapture; MAX_TILES],
    /// Tuiles rapportées au-delà de [MAX_TILES] (0 en P0).
    pub tiles_overflow: u64,
    /// Durée de démodulation : somme, maximum (ns) et nombre d'images mesurées.
    pub proc_ns_sum: u64,
    pub proc_ns_max: u64,
    /// Instants (ms de session) de la première et de la dernière image démodulée.
    pub first_frame_ms: Option<u64>,
    pub last_frame_ms: Option<u64>,
    /// Premier verrouillage (ms de session) et nombre de passages « non verrouillé → verrouillé ».
    pub first_lock_ms: Option<u64>,
    pub lock_acquisitions: u64,
    /// Durée de la dernière perte d'écran suivie d'un verrouillage (ms).
    pub last_relock_ms: Option<u64>,
    pub locked_now: bool,
    /// Instant de la dernière image non verrouillée suivant un verrouillage (début de la perte).
    lost_since_ms: Option<u64>,
    pub last_lock: Option<LockInfo>,
    /// Dernière image démodulée : dimensions et métadonnées caméra.
    pub last_dims: Option<(u32, u32, u16)>,
    pub last_exposure_ns: Option<u64>,
    pub last_iso: Option<u32>,
    pub last_frame_duration_ns: Option<u64>,
    pub last_readout_skew_ns: Option<u64>,
    /// Dernier horodatage capteur et intervalles d'images manquants qu'il révèle
    /// (`round(Δt / frameDuration) − 1` quand la durée de frame est connue).
    pub last_sensor_ts_ns: Option<u64>,
    pub timestamp_gap_frames: u64,
    /// Horodatages capteur non croissants (signalés, jamais corrigés).
    pub timestamp_regressions: u64,
    /// Dernier refus d'entrée (message), pour diagnostic.
    pub last_frame_error: Option<String>,
}

impl Telemetry {
    /// Cumule les métriques par tuile d'une image verrouillée (voir [TileCapture]).
    pub fn record_tiles(&mut self, report: &CaptureReport, min_decode_snr: f64) {
        for (i, tm) in report.tiles.iter().enumerate() {
            let Some(t) = self.tiles.get_mut(i) else {
                self.tiles_overflow += 1;
                continue;
            };
            if tm.visible {
                t.frames_visible += 1;
            }
            for l in 0..4 {
                if tm.decoded[l] {
                    t.valid[l] += 1;
                } else if tm.snr[l] > 0.0 {
                    if f64::from(tm.snr[l]) >= min_decode_snr {
                        t.rs_fail[l] += 1;
                    } else {
                        t.low_snr[l] += 1;
                    }
                }
            }
        }
    }

    /// Comptabilise une image démodulée.
    pub fn record_frame(
        &mut self,
        report: &CaptureReport,
        now_ms: u64,
        proc_ns: u64,
        meta: (&super::FrameInput, u16),
    ) {
        let (input, rotation) = meta;
        self.frames_processed += 1;
        self.first_frame_ms.get_or_insert(now_ms);
        self.last_frame_ms = Some(now_ms);
        self.proc_ns_sum = self.proc_ns_sum.saturating_add(proc_ns);
        self.proc_ns_max = self.proc_ns_max.max(proc_ns);
        self.last_dims = Some((input.width, input.height, rotation));
        self.last_exposure_ns = input.exposure_ns;
        self.last_iso = input.iso;
        self.last_frame_duration_ns = input.frame_duration_ns;
        self.last_readout_skew_ns = input.readout_skew_ns;
        if let Some(ts) = input.timestamp_ns {
            if let Some(prev) = self.last_sensor_ts_ns {
                if ts <= prev {
                    self.timestamp_regressions += 1;
                } else if let Some(fd) = input.frame_duration_ns.filter(|&d| d > 0) {
                    let gaps = ((ts - prev) as f64 / fd as f64).round() as u64;
                    self.timestamp_gap_frames += gaps.saturating_sub(1);
                }
            }
            self.last_sensor_ts_ns = Some(ts);
        }
        for (i, m) in report.lanes.iter().enumerate() {
            let l = &mut self.lanes[i];
            l.crc_ok += u64::from(m.crc_ok);
            l.attempted += u64::from(m.tiles_attempted);
            l.tiles_active += u64::from(m.tiles_active);
        }
        for o in &report.observations {
            let l = &mut self.lanes[o.lane.index()];
            l.rs_corrected_bytes += o.rs_corrected as u64;
            l.erasures += o.erasures as u64;
        }
        match (&report.status, &report.lock) {
            (CaptureStatus::Locked, Some(lock)) => {
                self.frames_locked += 1;
                if !self.locked_now {
                    self.lock_acquisitions += 1;
                    if self.first_lock_ms.is_none() {
                        self.first_lock_ms = Some(now_ms);
                    }
                    if let Some(t) = self.lost_since_ms.take() {
                        self.last_relock_ms = Some(now_ms.saturating_sub(t));
                    }
                }
                self.locked_now = true;
                for (i, m) in report.lanes.iter().enumerate() {
                    let l = &mut self.lanes[i];
                    l.last_snr = Some(m.snr);
                    l.last_contrast = Some(m.contrast);
                    l.last_tiles_active = Some(m.tiles_active);
                    l.crc_rate_cumulative = Some(m.crc_rate_cumulative);
                }
                self.last_lock = Some(LockInfo::of(
                    lock,
                    report,
                    now_ms,
                    (input.width, input.height, rotation),
                ));
            }
            _ => {
                self.frames_no_screen += 1;
                if self.locked_now {
                    self.lost_since_ms = Some(now_ms);
                }
                self.locked_now = false;
            }
        }
    }

    /// Durée moyenne de démodulation (ms), `None` avant la première image.
    pub fn proc_ms_avg(&self) -> Option<f64> {
        (self.frames_processed > 0)
            .then(|| self.proc_ns_sum as f64 / self.frames_processed as f64 / 1e6)
    }

    pub fn proc_ms_max(&self) -> Option<f64> {
        (self.frames_processed > 0).then(|| self.proc_ns_max as f64 / 1e6)
    }

    /// Cumul par tuile (voir [TileCapture]).
    pub fn tile_views(&self) -> Vec<TileView> {
        self.tiles
            .iter()
            .enumerate()
            .map(|(i, t)| TileView {
                tile: i as u8,
                frames_visible: t.frames_visible,
                valid: t.valid,
                rs_fail: t.rs_fail,
                low_snr: t.low_snr,
            })
            .collect()
    }

    /// Voies actives (pilotes) dans la dernière image verrouillée.
    pub fn active_lanes(&self) -> [bool; 4] {
        std::array::from_fn(|i| self.lanes[i].last_tiles_active.is_some_and(|n| n > 0))
    }
}
