//! Lot L8c : option EXPÉRIMENTALE `fast-decode --neighbor-eq` (égaliseur à voisinage aveugle
//! avant l'étalonnage), sur un jeu de la caméra SYNTHÉTIQUE `fast-synth` en petit format
//! (SIMULATION : ces tests valident la chaîne logicielle, pas le canal).
//!
//! - hors ligne avec l'option : fichier reconstruit, SHA-256 identique, option rapportée ;
//! - rejeu CADENCÉ avec l'option (`--realtime --neighbor-eq`), sans surcharge et aux réglages du
//!   mode hors ligne : mêmes états que le hors ligne AVEC l'option (17 premières colonnes de
//!   `etats.csv`), comme `realtime_replay_matches_the_offline_decoder` (option coupée), et
//!   DIFFÉRENTS de l'option coupée (l'égaliseur est bien actif) ;
//! - option acceptée par le binaire, hors ligne et avec `--realtime`.

mod common;

use std::path::{Path, PathBuf};

use common::{run, s, temp_dir};
use vorqalux_cli::fastdecode::{self, FastDecodeOptions, FastDecodeReport};
use vorqalux_cli::fastrealtime::{self, RealtimeOptions};
use vorqalux_cli::fastsynth::{self, states_needed, FastSynthOptions};
use vq_fast::ff1::{Ff1CodeSet, Ff1Format, NeighborEqConfig};
use vq_sched::{FastConfig, FastParams};

/// Répertoire de test supprimé même si le test échoue.
struct Cleanup(PathBuf);

impl Drop for Cleanup {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Mêmes réglages que `small` de `tests/ff1_decode.rs` (écran 1280 × 800, M = 8, c = 2).
fn small(capture: &Path, code: u8) -> FastSynthOptions {
    let mut o = FastSynthOptions::new(capture.to_path_buf());
    o.format = Ff1Format {
        width: 1280,
        height: 800,
        module: 8,
        cell_px: 2,
        code,
    };
    o.sensor = Some((1408, 880));
    o.yaw_deg = 2.0;
    o.pitch_deg = -1.5;
    o.size = Some(200 * 1024);
    o.initial_counter = Some(0x7FFF_FFF0);
    o
}

fn seconds_for(o: &FastSynthOptions, extra: f64) -> f64 {
    let cap = o.format.capacity_in(Ff1CodeSet::Decided).unwrap();
    let p = FastParams {
        chunk_count: 1,
        k: 1024,
        m: cap.symbols_per_block as u32,
        blocks_per_state: cap.blocks as u32,
        config: FastConfig::with_epsilon(o.epsilon),
    };
    let n = states_needed(p, 0, 100_000).unwrap() as f64;
    (n + extra) * f64::from(o.hold) / o.refresh_hz
}

fn decode(capture: &Path, out: &Path) -> FastDecodeOptions {
    FastDecodeOptions {
        capture: capture.to_path_buf(),
        out: out.to_path_buf(),
        report: None,
        experimental_codes: false,
        expect_sha256: None,
        tag: None,
        frames: None,
        stop_when_complete: false,
        force: false,
        progress_every: 0,
        ruler_purity: None,
    }
}

fn check_pass(r: &FastDecodeReport, sha: &str) {
    assert_eq!(r.status, "PASS", "{}", r.reason);
    assert_eq!(r.sha256_out.as_deref(), Some(sha));
}

/// 17 premières colonnes de `etats.csv` (hors durées).
fn cols(p: &Path) -> Vec<String> {
    std::fs::read_to_string(p)
        .unwrap()
        .lines()
        .map(|l| l.split(',').take(17).collect::<Vec<_>>().join(","))
        .collect()
}

#[test]
fn neighbor_eq_offline_and_realtime_agree() {
    let dir = temp_dir("ff1-egal");
    let _clean = Cleanup(dir.clone());
    let cap = dir.join("cap");
    let mut o = small(&cap, 1);
    o.seed = 5;
    o.seconds = Some(seconds_for(&o, 6.0));
    let syn = fastsynth::run(&o, &mut std::io::sink()).unwrap();
    let sha = syn.source_sha256.clone().unwrap();
    // Hors ligne, option coupée puis activée.
    let off =
        fastdecode::run(&decode(&cap, &dir.join("hors-ligne")), &mut std::io::sink()).unwrap();
    check_pass(&off, &sha);
    assert!(!off.neighbor_eq);
    let on = fastdecode::run_with(
        &decode(&cap, &dir.join("hors-ligne-egal")),
        Some(NeighborEqConfig::default()),
        &mut std::io::sink(),
    )
    .unwrap();
    check_pass(&on, &sha);
    assert!(on.neighbor_eq);
    assert_eq!(on.states_decoded, off.states_decoded);
    // Option invalide refusée.
    let bad = NeighborEqConfig {
        rx: 0,
        ..NeighborEqConfig::default()
    };
    assert!(fastdecode::run_with(
        &decode(&cap, &dir.join("hors-ligne-invalide")),
        Some(bad),
        &mut std::io::sink()
    )
    .is_err());
    // Rejeu cadencé strict avec l'option : mêmes états que le hors ligne avec l'option.
    let strict = RealtimeOptions {
        speed: 2.0,
        tracking: false,
        register_every: 1,
        input_queue: 4096,
        degrade: false,
        neighbor_eq: true,
        ..RealtimeOptions::default()
    };
    let r = fastrealtime::run(
        &decode(&cap, &dir.join("strict-egal")),
        &strict,
        &mut std::io::sink(),
    )
    .unwrap();
    assert_eq!(r.status, "PASS", "{}", r.reason);
    assert!(r.neighbor_eq);
    assert_eq!(r.sha256_out.as_deref(), Some(sha.as_str()));
    assert_eq!(r.refused_queue_full, 0);
    let rt_on = cols(&Path::new(&r.report_dir).join("etats.csv"));
    assert_eq!(rt_on, cols(&Path::new(&on.report_dir).join("etats.csv")));
    // L'égaliseur est bien actif (hors ligne et en temps réel) : l'accord des références ou les
    // itérations changent par rapport à l'option coupée.
    assert_ne!(rt_on, cols(&Path::new(&off.report_dir).join("etats.csv")));
    // Le binaire accepte l'option, hors ligne et avec --realtime.
    for (name, extra) in [
        ("cli-hl", vec!["--neighbor-eq"]),
        (
            "cli-rt",
            vec![
                "--neighbor-eq",
                "--realtime",
                "--speed",
                "4",
                "--no-degrade",
            ],
        ),
    ] {
        let out_dir = dir.join(name);
        let mut args = vec![
            "fast-decode",
            "--capture",
            &cap_s(&cap),
            "--out",
            &cap_s(&out_dir),
            "--progress-every",
            "0",
        ]
        .into_iter()
        .map(String::from)
        .collect::<Vec<_>>();
        args.extend(extra.iter().map(|x| x.to_string()));
        let refs: Vec<&str> = args.iter().map(String::as_str).collect();
        let out = run(&refs);
        let txt = String::from_utf8_lossy(&out.stdout);
        assert!(
            txt.contains("égaliseur à voisinage : ACTIVÉ"),
            "{name} : {txt}\n{}",
            String::from_utf8_lossy(&out.stderr)
        );
        assert_ne!(out.status.code(), Some(64), "{name} : {txt}");
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

fn cap_s(p: &Path) -> String {
    s(p)
}
