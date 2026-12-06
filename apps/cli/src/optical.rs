//! Chemin optique côté réception, commun à `sim` et `decode-frames` : rapport du
//! démodulateur → paquets validés (RS + CRC) → récepteur, avec métriques par voie.

use serde::Serialize;
use vq_phy::demod::{CaptureReport, CaptureStatus, DemodConfig};
use vq_phy::profile::TILE_COUNT;
use vq_phy::Lane;
use vq_rx::PhyCounters;

use crate::common::{lane_name, CliError};
use crate::rxdrive::RxDriver;

/// Métriques du démodulateur d'une voie, cumulées sur les captures.
#[derive(Debug, Clone, Default, Serialize)]
pub struct LaneDemodStats {
    pub lane: String,
    /// Tuiles où la voie a été détectée active par les pilotes.
    pub tiles_active: u64,
    /// Tuiles où RS a été tenté.
    pub tiles_attempted: u64,
    /// Paquets à CRC valide rendus par le démodulateur.
    pub crc_ok: u64,
    /// Tentatives sans paquet valide (RS ou CRC en échec).
    pub rs_failures: u64,
    /// Octets corrigés par RS sur les paquets valides.
    pub rs_corrected_bytes: u64,
    /// Couples (tuile, voie) actifs d'images verrouillées, sous le seuil de SNR de décodage et
    /// sans paquet valide (même classement que la télémétrie du récepteur Android).
    pub low_snr: u64,
}

/// Cumul par tuile d'images verrouillées, tableaux indexés B, H, V, D. Même forme JSON que la
/// ligne `tiles` de la trace du récepteur Android (`TileView`) : `rs_fail` = voie active, SNR
/// au-dessus du seuil de décodage, aucun paquet valide ; `low_snr` = voie active sous le seuil.
#[derive(Debug, Clone, Copy, Default, Serialize, PartialEq, Eq)]
pub struct TileCounts {
    pub tile: u8,
    pub frames_visible: u64,
    pub valid: [u64; 4],
    pub rs_fail: [u64; 4],
    pub low_snr: [u64; 4],
}

/// Métriques optiques cumulées.
#[derive(Debug, Clone, Default, Serialize)]
pub struct OpticalStats {
    pub captures: u64,
    pub locked: u64,
    pub no_screen: u64,
    pub invalid_input: u64,
    /// Numéro de la première capture verrouillée.
    pub first_lock_seq: Option<u64>,
    pub lanes: [LaneDemodStats; 4],
    /// Temps de démodulation cumulé (horloge murale, s).
    pub demod_seconds: f64,
    /// Cumul par tuile (lignes `tiles` de la trace) ; hors des rapports JSON.
    #[serde(skip)]
    pub tiles: [TileCounts; TILE_COUNT],
    /// Seuil de SNR de décodage du démodulateur (classement `rs_fail` / `low_snr`).
    #[serde(skip)]
    pub min_decode_snr: f64,
}

impl OpticalStats {
    pub fn new() -> OpticalStats {
        OpticalStats {
            lanes: std::array::from_fn(|i| LaneDemodStats {
                lane: Lane::from_index(i).map(lane_name).unwrap_or("?").into(),
                ..LaneDemodStats::default()
            }),
            tiles: std::array::from_fn(|i| TileCounts {
                tile: i as u8,
                ..TileCounts::default()
            }),
            min_decode_snr: DemodConfig::default().min_decode_snr,
            ..OpticalStats::default()
        }
    }

    /// Compteurs cumulés de l'étage capture/PHY de l'entonnoir (docs/TRACE_FUNNEL.md §2.1).
    /// `unreadable` : images remises mais illisibles avant démodulation (fichier invalide d'un
    /// rejeu), comptées dans `frames_seen` seulement. La CLI remet au récepteur tous les paquets
    /// valides : `packets_dropped` vaut 0.
    pub fn phy_counters(&self, unreadable: u64) -> PhyCounters {
        let sum = |f: fn(&LaneDemodStats) -> u64| self.lanes.iter().map(f).sum::<u64>();
        PhyCounters {
            frames_seen: self.captures + unreadable,
            frames_demodulated: self.captures.saturating_sub(self.invalid_input),
            frames_locked: self.locked,
            lane_tiles_active: sum(|l| l.tiles_active),
            rs_attempts: sum(|l| l.tiles_attempted),
            packets_valid: sum(|l| l.crc_ok),
            rs_failures: sum(|l| l.rs_failures),
            low_snr: sum(|l| l.low_snr),
            rs_corrected_bytes: sum(|l| l.rs_corrected_bytes),
            packets_dropped: 0,
        }
    }

    /// Instantané des cumuls par tuile (ligne `tiles` de la trace).
    pub fn tiles_view(&self) -> Vec<TileCounts> {
        self.tiles.to_vec()
    }

    pub fn crc_ok_total(&self) -> u64 {
        self.lanes.iter().map(|l| l.crc_ok).sum()
    }

    pub fn rs_failures_total(&self) -> u64 {
        self.lanes.iter().map(|l| l.rs_failures).sum()
    }
}

/// Comptabilise un rapport de capture et remet ses paquets au récepteur. Retourne vrai si la
/// capture est la première verrouillée.
pub fn ingest_report(
    driver: &mut RxDriver,
    report: &CaptureReport,
    stats: &mut OpticalStats,
) -> Result<bool, CliError> {
    stats.captures += 1;
    stats.demod_seconds += report.timings.total.as_secs_f64();
    let mut first_lock = false;
    match &report.status {
        CaptureStatus::Locked => {
            stats.locked += 1;
            if stats.first_lock_seq.is_none() {
                stats.first_lock_seq = Some(report.seq);
                first_lock = true;
            }
        }
        CaptureStatus::NoScreen { .. } => stats.no_screen += 1,
        CaptureStatus::InvalidInput(_) => stats.invalid_input += 1,
    }
    if matches!(report.status, CaptureStatus::Locked) {
        for (i, tm) in report.tiles.iter().enumerate() {
            let Some(t) = stats.tiles.get_mut(i) else {
                continue;
            };
            if tm.visible {
                t.frames_visible += 1;
            }
            for l in 0..4 {
                if tm.decoded[l] {
                    t.valid[l] += 1;
                } else if tm.snr[l] > 0.0 {
                    if f64::from(tm.snr[l]) >= stats.min_decode_snr {
                        t.rs_fail[l] += 1;
                    } else {
                        t.low_snr[l] += 1;
                        stats.lanes[l].low_snr += 1;
                    }
                }
            }
        }
    }
    for (i, m) in report.lanes.iter().enumerate() {
        let l = &mut stats.lanes[i];
        l.tiles_active += u64::from(m.tiles_active);
        l.tiles_attempted += u64::from(m.tiles_attempted);
        l.crc_ok += u64::from(m.crc_ok);
        l.rs_failures += u64::from(m.tiles_attempted.saturating_sub(m.crc_ok));
    }
    for o in &report.observations {
        stats.lanes[o.lane.index()].rs_corrected_bytes += o.rs_corrected as u64;
        driver.ingest(o.lane, &o.packet)?;
    }
    Ok(first_lock)
}
