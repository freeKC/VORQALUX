//! Essai CROISÉ des deux produits du profil rapide FF1 dans la suite de non-régression (relecture
//! adverse des lots L5 et L6) : fichier → VRAI émetteur `vorqalux-tx send --profile fast
//! --offscreen --store raw --txlog` (binaire de ce paquet, carrousel continu par défaut, compteur
//! initial proche du rebouclage sur 32 bits) → caméra SYNTHÉTIQUE `fast-synth --emitted` (lot L6,
//! canal `vq-sim` non calibré) arrivée en cours d'émission → jeu `vqlab-capture-1` → récepteur
//! hors ligne `fast-decode --expect-sha256` → fichier, SHA-256 identique.
//!
//! Contrairement à `--verify` de l'émetteur (même producteur, même rendu : contrôle de plomberie),
//! ce test fait relire les images RÉELLEMENT produites par l'émetteur par un récepteur
//! indépendant de son rendu (front, bandeau, étalonnage, LDPC, ingestion, fontaine) : une erreur
//! du producteur d'états ou du rendu le fait échouer. SIMULATION : il valide la chaîne logicielle,
//! pas le canal optique.
//!
//! Petit format (écran 1280 × 800, M = 8, c = 2 ; capteur 1408 × 880), un chunk, code 3 :
//! ≈ 30 Mo d'images de l'émetteur et ≈ 60 Mo de jeu filmé au plus, supprimés par le garde.

use std::path::{Path, PathBuf};
use std::process::Command;

use vorqalux_cli::fastdecode::{self, FastDecodeOptions};
use vorqalux_cli::fastsynth::{self, states_needed, FastSynthOptions};
use vq_fast::ff1::{Ff1CodeSet, Ff1Format};
use vq_sched::{FastConfig, FastParams};

/// Répertoire de travail sous CARGO_TARGET_TMPDIR, supprimé même si le test échoue.
struct Work(PathBuf);

impl Drop for Work {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn source(path: &Path, len: usize) -> String {
    let mut x = 0x9E37_79B9_7F4A_7C15u64;
    let data: Vec<u8> = (0..len)
        .map(|_| {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            (x >> 24) as u8
        })
        .collect();
    std::fs::write(path, &data).unwrap();
    use sha2::{Digest, Sha256};
    Sha256::digest(&data)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

#[test]
fn real_emitter_offscreen_synthetic_camera_late_arrival_fast_decode_pass() {
    let w = Work(
        PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
            .join(format!("vq-ff1-croise-{}", std::process::id())),
    );
    let _ = std::fs::remove_dir_all(&w.0);
    std::fs::create_dir_all(&w.0).unwrap();
    let src = w.0.join("source.bin");
    let sha = source(&src, 200 * 1024);
    let format = Ff1Format {
        width: 1280,
        height: 800,
        module: 8,
        cell_px: 2,
        code: 3,
    };
    let cap = format.capacity_in(Ff1CodeSet::Decided).unwrap();
    let mut config = FastConfig::with_epsilon(0.10);
    config.window = 128;
    let params = FastParams {
        chunk_count: 1,
        k: 1024,
        m: cap.symbols_per_block as u32,
        blocks_per_state: cap.blocks as u32,
        config,
    };
    // Caméra arrivée 0,5 s (7,5 états) après la première image : seule l'émission continue
    // (défaut) permet de finir ; marge de 6 états.
    let arrival_s = 0.5;
    let from = (arrival_s * 15.0_f64).floor() as u64;
    let need = states_needed(params, from, 10_000).unwrap();
    let states = from + need + 6;

    // 1. Vrai émetteur, chemin hors écran, carrousel continu (défaut, sans --loop).
    let tx = w.0.join("tx");
    let txlog = w.0.join("tx.jsonl");
    let out = Command::new(env!("CARGO_BIN_EXE_vorqalux-tx"))
        .args([
            "send",
            src.to_str().unwrap(),
            "--profile",
            "fast",
            "--code",
            "3",
            "--module",
            "8",
            "--offscreen",
            tx.to_str().unwrap(),
            "--screen",
            "1280x800",
            "--store",
            "raw",
            "--states",
            &states.to_string(),
            "--initial-counter",
            "4294967290",
            "--txlog",
            txlog.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    let so = String::from_utf8_lossy(&out.stdout);
    assert!(
        out.status.success(),
        "{so}\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(so.contains("carrousel continu"), "{so}");

    // 2. Caméra synthétique sur les images exactes de l'émetteur, présentation par présentation.
    let capture = w.0.join("cap");
    let mut o = FastSynthOptions::new(capture.clone());
    o.emitted = Some(tx.clone());
    o.emitted_txlog = Some(txlog.clone());
    o.sensor = Some((1408, 880));
    o.yaw_deg = 2.0;
    o.pitch_deg = -1.5;
    o.start_s = arrival_s;
    let syn = fastsynth::run(&o, &mut std::io::sink()).unwrap();
    assert!(syn.emitted_images_checked > 0);
    std::fs::remove_file(tx.join("states.raw")).unwrap();

    // 3. Récepteur hors ligne, SHA-256 attendu.
    let r = fastdecode::run(
        &FastDecodeOptions {
            capture: capture.clone(),
            out: w.0.join("dec"),
            report: None,
            experimental_codes: false,
            expect_sha256: Some(fastdecode::parse_sha256(&sha).unwrap()),
            tag: None,
            frames: None,
            stop_when_complete: false,
            force: false,
            progress_every: 0,
            ruler_purity: None,
        },
        &mut std::io::sink(),
    )
    .unwrap();
    println!(
        "essai croisé : {} images, {} états décodés, {} / {} blocs, {:.1} Kio/s utiles (SIMULATION)",
        r.frames,
        r.states_decoded,
        r.blocks_decoded,
        r.blocks_shown,
        r.useful_kio_s.unwrap_or(f64::NAN)
    );
    assert_eq!(r.status, "PASS", "{}", r.reason);
    assert_eq!(r.sha256_out.as_deref(), Some(sha.as_str()));
    assert_eq!(r.expected_match, Some(true));
    // Le premier état décodé est postérieur à l'arrivée ; le compteur a rebouclé sur 32 bits.
    let first = r.counter_first.unwrap();
    assert!(
        first.wrapping_sub(4_294_967_290) >= from as u32 - 1,
        "{first}"
    );
    assert_eq!(r.epochs, 1);
}
