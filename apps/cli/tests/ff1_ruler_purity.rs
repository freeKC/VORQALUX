//! REC-H-01 et outil de mesure d'ACC-03 : options `fast-decode --ruler-purity` (pureté minimale
//! des règles latérales) et `--blocks-csv` (relevé par bloc), sur un jeu de la caméra
//! SYNTHÉTIQUE `fast-synth` en petit format, flouté (SIMULATION : ces tests valident la chaîne
//! logicielle, pas le canal).
//!
//! - `--ruler-purity 0.70` (valeur du défaut du récepteur FF1 depuis la décision du 2026-12-12) :
//!   décodage, résumé et rapport JSON identiques au décodage sans l'option ;
//! - `--ruler-purity 0.95` (ancien défaut) : la valeur atteint le front (moins de rangées propres
//!   qu'au défaut sur ce jeu flouté), hors ligne comme dans le rejeu cadencé (mêmes états), et
//!   elle est rapportée ;
//! - `--blocks-csv` : sans effet sur le décodage ; une ligne par bloc affiché, cohérente avec
//!   `etats.csv`.

mod common;

use std::path::{Path, PathBuf};

use common::temp_dir;
use vorqalux_cli::fastdecode::{
    self, FastDecodeOptions, FastDecodeReport, FastDecodeTypes, BLOCKS_CSV, BLOCKS_CSV_HEADER,
};
use vorqalux_cli::fastrealtime::{self, RealtimeOptions};
use vorqalux_cli::fastsynth::{self, states_needed, FastSynthOptions};
use vq_fast::ff1::{Ff1CodeSet, Ff1Format};
use vq_sched::{FastConfig, FastParams};

/// Répertoire de test supprimé même si le test échoue.
struct Cleanup(PathBuf);

impl Drop for Cleanup {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Réglages de `small` de `tests/ff1_decode.rs` (écran 1280 × 800, M = 8, c = 2), flou fort.
fn blurred(capture: &Path, blur: f64) -> FastSynthOptions {
    let mut o = FastSynthOptions::new(capture.to_path_buf());
    o.format = Ff1Format {
        width: 1280,
        height: 800,
        module: 8,
        cell_px: 2,
        code: 1,
    };
    o.sensor = Some((1408, 880));
    o.yaw_deg = 2.0;
    o.pitch_deg = -1.5;
    o.blur = blur;
    o.size = Some(32 * 1024);
    o.initial_counter = Some(0x7FFF_FFF0);
    o.seed = 11;
    let cap = o.format.capacity_in(Ff1CodeSet::Decided).unwrap();
    let p = FastParams {
        chunk_count: 1,
        k: 1024,
        m: cap.symbols_per_block as u32,
        blocks_per_state: cap.blocks as u32,
        config: FastConfig::with_epsilon(o.epsilon),
    };
    let n = states_needed(p, 0, 100_000).unwrap() as f64;
    o.seconds = Some((n + 6.0) * f64::from(o.hold) / o.refresh_hz);
    o
}

fn decode(capture: &Path, out: &Path, purity: Option<f32>) -> FastDecodeOptions {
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
        ruler_purity: purity,
    }
}

fn read(p: &Path) -> String {
    std::fs::read_to_string(p).unwrap_or_else(|e| panic!("{}: {e}", p.display()))
}

/// Colonnes de `etats.csv` hors durées (17 premières).
fn states(dir: &Path) -> Vec<String> {
    read(&dir.join("rapport/etats.csv"))
        .lines()
        .map(|l| l.split(',').take(17).collect::<Vec<_>>().join(","))
        .collect()
}

/// Somme de la colonne `rangees_propres` (fraction de rangées propres) de `images.csv`.
fn clean_rows(dir: &Path) -> f64 {
    let text = read(&dir.join("rapport/images.csv"));
    let mut lines = text.lines();
    let head: Vec<&str> = lines.next().unwrap().split(',').collect();
    let k = head.iter().position(|c| *c == "rangees_propres").unwrap();
    lines
        .map(|l| l.split(',').nth(k).unwrap().parse::<f64>().unwrap())
        .sum()
}

fn run_typed(o: &FastDecodeOptions, blocks_csv: bool) -> FastDecodeReport {
    let t = FastDecodeTypes {
        blocks_csv,
        ..FastDecodeTypes::default()
    };
    fastdecode::run_typed(o, &t, None, &mut std::io::sink()).unwrap()
}

#[test]
fn ruler_purity_reaches_the_front_and_blocks_csv_matches_the_states() {
    let dir = temp_dir("ff1-purete");
    let _clean = Cleanup(dir.clone());
    let cap = dir.join("cap");
    let syn = fastsynth::run(&blurred(&cap, 1.1), &mut std::io::sink()).unwrap();
    let sha = syn.source_sha256.clone().unwrap();
    let out = |n: &str| dir.join(n);
    let def = run_typed(&decode(&cap, &out("defaut"), None), false);
    let same = run_typed(&decode(&cap, &out("070"), Some(0.70)), false);
    let high = run_typed(&decode(&cap, &out("095"), Some(0.95)), false);
    let (c_def, c_high) = (clean_rows(&out("defaut")), clean_rows(&out("095")));
    eprintln!(
        "rangées propres : défaut {c_def}, 0.95 {c_high} ; blocs décodés {} / {}",
        def.blocks_decoded, high.blocks_decoded
    );
    for r in [&def, &same, &high] {
        assert_eq!(r.sha256_out.as_deref(), Some(sha.as_str()), "{}", r.reason);
    }
    // 0.70 donné = défaut : mêmes états, mêmes rangées, ni ligne de résumé ni champ JSON.
    assert_eq!(states(&out("070")), states(&out("defaut")));
    assert_eq!(clean_rows(&out("070")), c_def);
    assert!(def.ruler_purity.is_none() && same.ruler_purity.is_none());
    for n in ["defaut", "070"] {
        assert!(!read(&out(n).join("rapport/summary.txt")).contains("pureté des règles"));
        assert!(!read(&out(n).join("rapport/summary.json")).contains("ruler_purity"));
        assert!(!read(&out(n).join("rapport/summary.json")).contains("blocks_csv"));
        assert!(!out(n).join("rapport").join(BLOCKS_CSV).exists());
    }
    // 0.95 (ancien défaut) : la valeur atteint le front (moins de rangées propres), elle est
    // rapportée.
    assert!(c_high < c_def, "rangées propres : {c_high} ≥ {c_def}");
    assert_eq!(high.ruler_purity.map(f32::to_bits), Some(0.95f32.to_bits()));
    assert!(read(&out("095").join("rapport/summary.txt"))
        .contains("pureté des règles latérales : 0.95 (--ruler-purity"));
    assert!(read(&out("095").join("rapport/summary.json")).contains("\"ruler_purity\": 0.95"));
    // Rejeu cadencé strict (réglages du hors ligne, aucune perte) : mêmes états qu'hors ligne à
    // 0.95, valeur rapportée.
    let rt = fastrealtime::run(
        &decode(&cap, &out("rt095"), Some(0.95)),
        &RealtimeOptions {
            speed: 2.0,
            tracking: false,
            register_every: 1,
            input_queue: 4096,
            degrade: false,
            ..RealtimeOptions::default()
        },
        &mut std::io::sink(),
    )
    .unwrap();
    assert_eq!(rt.ruler_purity.map(f32::to_bits), Some(0.95f32.to_bits()));
    assert_eq!(
        rt.sha256_out.as_deref(),
        Some(sha.as_str()),
        "{}",
        rt.reason
    );
    let mut a = states(&out("rt095"));
    let mut b = states(&out("095"));
    a.sort();
    b.sort();
    assert_eq!(a, b, "rejeu cadencé et hors ligne à 0.95");
    // --blocks-csv : décodage inchangé, une ligne par bloc affiché.
    let with = run_typed(&decode(&cap, &out("blocs"), None), true);
    assert_eq!(states(&out("blocs")), states(&out("defaut")));
    assert_eq!(
        (with.blocks_shown, with.blocks_decoded),
        (def.blocks_shown, def.blocks_decoded)
    );
    assert!(read(&out("blocs").join("rapport/summary.txt")).contains("--blocks-csv"));
    let text = read(&out("blocs").join("rapport").join(BLOCKS_CSV));
    let mut lines = text.lines();
    assert_eq!(lines.next(), Some(BLOCKS_CSV_HEADER));
    let rows: Vec<Vec<&str>> = lines.map(|l| l.split(',').collect()).collect();
    assert_eq!(rows.len() as u64, def.blocks_shown);
    let decoded: Vec<&Vec<&str>> = rows.iter().filter(|r| r[4] == "decode").collect();
    assert_eq!(decoded.len() as u64, def.blocks_decoded);
    assert!(decoded.iter().all(|r| r[5].parse::<u32>().unwrap() >= 1));
    assert!(rows
        .iter()
        .filter(|r| r[4] != "decode")
        .all(|r| r[5].is_empty()));
    // Par état : rangs 0..blocs, décodés et itérations bornés par etats.csv.
    let etats = read(&out("blocs").join("rapport/etats.csv"));
    for st in etats.lines().skip(1) {
        let f: Vec<&str> = st.split(',').collect();
        let (counter, epoch, blocks, dec) = (f[0], f[1], f[9], f[10]);
        let mine: Vec<&Vec<&str>> = rows
            .iter()
            .filter(|r| r[0] == counter && r[1] == epoch)
            .collect();
        assert_eq!(mine.len().to_string(), blocks, "état {counter}");
        for (j, r) in mine.iter().enumerate() {
            assert_eq!(r[3], j.to_string(), "état {counter}");
            assert_eq!(r[7], f[8], "accord des références, état {counter}");
        }
        let n_dec = mine.iter().filter(|r| r[4] == "decode").count();
        assert_eq!(n_dec.to_string(), dec, "état {counter}");
        let it_dec: u64 = mine
            .iter()
            .filter(|r| r[4] == "decode")
            .map(|r| r[5].parse::<u64>().unwrap())
            .sum();
        let it_state: u64 = mine.first().map_or(0, |r| r[8].parse().unwrap());
        assert!(it_dec <= it_state, "état {counter}");
    }
}
