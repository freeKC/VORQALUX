//! `inspect FILE` : préparation réelle (SHA-256 + Merkle en flux) et paramètres P0 du fichier,
//! avec la durée THÉORIQUE d'un cycle complet de chaque voie (aucune perte, aucun récepteur).

use std::path::Path;
use std::time::Instant;

use serde::Serialize;
use vq_phy::profile::TILE_COUNT;
use vq_phy::Lane;
use vq_sched::policy::{FRAGMENTS, MANIFEST_PERIOD};
use vq_sched::TxSession;

use crate::common::{hex, lane_name, CliError};

/// Durée théorique d'un cycle d'une voie.
#[derive(Debug, Clone, Serialize)]
pub struct LaneCycle {
    pub lane: String,
    /// Présentations pendant lesquelles un état de la voie est tenu.
    pub hold_presentations: u32,
    /// Paquets par seconde (18 tuiles × fréquence / tenue).
    pub packets_per_s: f64,
    /// Slots d'un cycle complet (C·(K+R)·8 fragments + 1 slot manifeste sur 16).
    pub cycle_slots: u64,
    /// Durée d'un cycle complet à la fréquence nominale, sans perte (s).
    pub cycle_seconds: f64,
    /// Durée d'émission du manifeste complet (8 fragments, 1 slot sur 16) (s).
    pub manifest_seconds: f64,
}

/// Rapport d'inspection.
#[derive(Debug, Clone, Serialize)]
pub struct InspectReport {
    pub name: String,
    pub file_size: u64,
    pub file_sha256: String,
    /// C : nombre de chunks de 256 Kio.
    pub chunk_count: u32,
    /// d = ceil(log2(C)).
    pub merkle_depth: u32,
    pub merkle_root: String,
    /// F = 262144 + 32·d.
    pub record_len: u64,
    /// K = ceil(F/256).
    pub k: u32,
    /// R = ceil(K/4).
    pub r: u32,
    pub manifest_id: String,
    pub tag: String,
    pub refresh_hz: u32,
    pub lanes: Vec<LaneCycle>,
    /// Temps de préparation mesuré (SHA-256 + Merkle), en secondes.
    pub prepare_seconds: f64,
    pub note: String,
}

/// Tenues P0 (B, détails) pour une fréquence de rafraîchissement : 10 états/s pour B,
/// 20 états/s pour H/V/D (DOSSIER §4.3). Seules les fréquences multiples de 20 Hz donnent des
/// tenues entières.
pub fn holds_for_refresh(refresh_hz: u32) -> Result<(u32, u32), CliError> {
    if refresh_hz == 0 || refresh_hz % 20 != 0 || refresh_hz > 480 {
        return Err(CliError::Usage(format!(
            "fréquence {refresh_hz} Hz : multiple de 20 Hz attendu (60, 120…) pour des tenues entières"
        )));
    }
    Ok((refresh_hz / 10, refresh_hz / 20))
}

/// Slots d'un cycle complet d'une voie : C·(K+R)·8 fragments de données, plus un slot
/// manifeste tous les 16 (le slot 0 mod 16 est réservé).
pub fn cycle_slots(chunk_count: u32, k: u32, r: u32) -> u64 {
    let data = u64::from(chunk_count) * u64::from(k + r) * u64::from(FRAGMENTS);
    // 15 slots de données sur 16.
    (data * MANIFEST_PERIOD).div_ceil(MANIFEST_PERIOD - 1)
}

pub fn run(path: &Path, refresh_hz: u32) -> Result<InspectReport, CliError> {
    let (hold_b, hold_d) = holds_for_refresh(refresh_hz)?;
    let t = Instant::now();
    let session = TxSession::open_default(path)?;
    let prepare_seconds = t.elapsed().as_secs_f64();
    let m = session.manifest();
    let g = session.geometry();
    let slots = cycle_slots(m.chunk_count, g.k(), g.repair_count());
    let lanes = Lane::ALL
        .iter()
        .map(|&lane| {
            let hold = if lane == Lane::B { hold_b } else { hold_d };
            let pps = TILE_COUNT as f64 * f64::from(refresh_hz) / f64::from(hold);
            LaneCycle {
                lane: lane_name(lane).into(),
                hold_presentations: hold,
                packets_per_s: pps,
                cycle_slots: slots,
                cycle_seconds: slots as f64 / pps,
                manifest_seconds: (MANIFEST_PERIOD * u64::from(FRAGMENTS)) as f64 / pps,
            }
        })
        .collect();
    Ok(InspectReport {
        name: m.name.clone(),
        file_size: m.file_size,
        file_sha256: hex(&m.file_sha256),
        chunk_count: m.chunk_count,
        merkle_depth: m.merkle_depth(),
        merkle_root: hex(&m.merkle_root),
        record_len: m.record_len(),
        k: m.symbols_per_block(),
        r: g.repair_count(),
        manifest_id: hex(session.manifest_id()),
        tag: hex(&m.tag()),
        refresh_hz,
        lanes,
        prepare_seconds,
        note: "durées théoriques à la fréquence nominale, sans perte ni récepteur : ce ne sont pas des mesures".into(),
    })
}

/// Rendu texte.
pub fn print(r: &InspectReport, out: &mut dyn std::io::Write) -> std::io::Result<()> {
    writeln!(out, "fichier       : {}", r.name)?;
    writeln!(out, "taille        : {} octets", r.file_size)?;
    writeln!(out, "SHA-256       : {}", r.file_sha256)?;
    writeln!(out, "C (chunks)    : {}", r.chunk_count)?;
    writeln!(out, "d (Merkle)    : {}", r.merkle_depth)?;
    writeln!(out, "racine Merkle : {}", r.merkle_root)?;
    writeln!(out, "F (record)    : {} octets", r.record_len)?;
    writeln!(out, "K / R         : {} / {}", r.k, r.r)?;
    writeln!(out, "manifest_id   : {}", r.manifest_id)?;
    writeln!(out, "tag           : {}", r.tag)?;
    writeln!(out, "préparation   : {:.3} s (mesurée)", r.prepare_seconds)?;
    writeln!(
        out,
        "cycles théoriques à {} Hz (sans perte, pas une mesure) :",
        r.refresh_hz
    )?;
    for l in &r.lanes {
        writeln!(
            out,
            "  voie {} : tenue {} prés., {:.0} paquets/s, cycle {} slots = {:.1} s, manifeste {:.2} s",
            l.lane, l.hold_presentations, l.packets_per_s, l.cycle_slots, l.cycle_seconds, l.manifest_seconds
        )?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn holds_and_cycle() {
        assert_eq!(holds_for_refresh(60).unwrap(), (6, 3));
        assert_eq!(holds_for_refresh(120).unwrap(), (12, 6));
        assert!(holds_for_refresh(50).is_err());
        assert!(holds_for_refresh(0).is_err());
        // C = 4, K = 1025, R = 257 : même formule que les tests de vq-sched.
        assert_eq!(
            cycle_slots(4, 1025, 257),
            (4 * 1282 * 8 * 16u64).div_ceil(15)
        );
    }
}
