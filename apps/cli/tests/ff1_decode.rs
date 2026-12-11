//! Lot L6 de l'ADR 0012 : tests de bout en bout du récepteur hors ligne `fast-decode` sur des
//! jeux `vqlab-capture-1` écrits par la caméra SYNTHÉTIQUE `fast-synth` (canal `vq-sim`, non
//! calibré sur le matériel : SIMULATION, ces tests valident la CHAÎNE LOGICIELLE [bandeau,
//! bourrage, brouillage, π, LDPC, ingestion, fontaine, SHA-256], pas le canal).
//!
//! Petit format (écran 1280 × 800, M = 8, c = 2 ; capteur 1408 × 880, 1,047 px capteur par px
//! écran) : fichier → états (producteur du lot L4) → rendu FF1 → caméra → jeu sur disque →
//! lecture en flux → récepteur → `vq-rx` → fichier, SHA-256 identique, pour les codes 0, 1 et 3 ;
//! tenue 6 (20 états/s) et arrivée en cours de route ; 10 % d'images perdues ; captures sans
//! fichier (bruit, mire) → « rien reçu » ; jeu tronqué ; `--expect-sha256` faux ; codes
//! expérimentaux refusés par défaut.
//! Session étrangère en tête de capture (relecture adverse du lot L6) : avec `--expect-sha256` ou
//! `--tag`, la session attendue est retenue ; sans critère, la règle du premier manifeste
//! s'applique (limite écrite).
//! Les tests s'exécutent l'un après l'autre (verrou) et suppriment leurs jeux aussitôt, même en
//! cas d'échec (garde) : au plus ≈ 170 Mo sur disque à la fois, ≈ 400 Mo écrits au total.

mod common;

use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use common::{run, s, temp_dir};
use vorqalux_cli::fastdecode::{self, FastDecodeOptions, FastDecodeReport, FrameRange};
use vorqalux_cli::fastsynth::{self, states_needed, FastSynthOptions, SynthContent};
use vq_fast::ff1::{Ff1CodeSet, Ff1Format};
use vq_sched::{FastConfig, FastParams};

/// Un seul jeu à la fois (disque et processeur).
static LOCK: Mutex<()> = Mutex::new(());

fn lock() -> std::sync::MutexGuard<'static, ()> {
    LOCK.lock().unwrap_or_else(|e| e.into_inner())
}

/// Répertoire de test supprimé même si le test échoue (relecture adverse : un échec laissait
/// jusqu'à ≈ 110 Mo dans CARGO_TARGET_TMPDIR).
struct Cleanup(PathBuf);

impl Drop for Cleanup {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Concatène deux jeux : `a` puis `b` (index, `luma_offset` et horodatages de `b` décalés après
/// la dernière image de `a`), dans `out`.
fn concat_captures(a: &Path, b: &Path, out: &Path) {
    std::fs::create_dir_all(out).unwrap();
    let meta: serde_json::Value =
        serde_json::from_slice(&std::fs::read(a.join("meta.json")).unwrap()).unwrap();
    let plane = meta["width"].as_u64().unwrap() * meta["height"].as_u64().unwrap();
    let mut lines = Vec::new();
    let mut last_ts = 0i64;
    for (k, dir) in [a, b].into_iter().enumerate() {
        let f = std::fs::File::open(dir.join("frames.jsonl")).unwrap();
        let mut first: Option<i64> = None;
        let base = last_ts + 33_333_333;
        for l in std::io::BufReader::new(f).lines() {
            let mut v: serde_json::Value = serde_json::from_str(&l.unwrap()).unwrap();
            let ts = v["sensor_timestamp_ns"].as_i64().unwrap();
            let ts = if k == 0 {
                ts
            } else {
                base + ts - *first.get_or_insert(ts)
            };
            last_ts = ts;
            let i = lines.len() as u64;
            v["index"] = i.into();
            v["luma_offset"] = (i * plane).into();
            v["sensor_timestamp_ns"] = ts.into();
            lines.push(v.to_string());
        }
    }
    std::fs::write(out.join("frames.jsonl"), lines.join("\n") + "\n").unwrap();
    let mut raw = std::fs::File::create(out.join("luma.raw")).unwrap();
    for dir in [a, b] {
        std::io::copy(
            &mut std::fs::File::open(dir.join("luma.raw")).unwrap(),
            &mut raw,
        )
        .unwrap();
    }
    raw.flush().unwrap();
    let mut m = meta.clone();
    m["frame_count"] = (lines.len() as u64).into();
    std::fs::write(out.join("meta.json"), m.to_string()).unwrap();
}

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

/// États nécessaires sans perte (un chunk) depuis l'état `from`, puis durée filmée avec une
/// marge de `extra` états.
fn seconds_for(o: &FastSynthOptions, from: u64, extra: f64) -> f64 {
    let set = if o.experimental_codes {
        Ff1CodeSet::WithExperimental
    } else {
        Ff1CodeSet::Decided
    };
    let cap = o.format.capacity_in(set).unwrap();
    let p = FastParams {
        chunk_count: 1,
        k: 1024,
        m: cap.symbols_per_block as u32,
        blocks_per_state: cap.blocks as u32,
        config: FastConfig::with_epsilon(o.epsilon),
    };
    let n = states_needed(p, from, 100_000).unwrap() as f64;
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

fn check_pass(r: &FastDecodeReport, sha: &str, tag: &str) {
    assert_eq!(r.status, "PASS", "{}", r.reason);
    assert_eq!(r.sha256_out.as_deref(), Some(sha));
    assert_eq!(r.sha256_manifest.as_deref(), Some(sha));
    assert_eq!(r.tag.as_deref(), Some(tag));
    assert_eq!(r.sha_match, Some(true));
    assert!(r.useful_kio_s.is_some_and(|v| v > 0.0));
    assert!(r.blocks_decoded <= r.blocks_shown);
    assert_eq!(r.epochs, 1);
    let csvs = [
        "images.csv",
        "etats.csv",
        "codes.csv",
        "progression.csv",
        "summary.txt",
        "summary.json",
    ];
    for f in csvs {
        assert!(Path::new(&r.report_dir).join(f).is_file(), "{f}");
    }
}

/// Code 0 (réglage S), TENUE 6 (20 états/s, 1,5 image par état : décision 3 de l'ADR 0012, la
/// tenue n'est pas connue du récepteur), récepteur arrivé 1 s après le début de l'émission.
#[test]
fn code0_hold6_mid_stream_arrival_reconstructs_the_file() {
    let _g = lock();
    let dir = temp_dir("ff1-c0");
    let _clean = Cleanup(dir.clone());
    let cap = dir.join("cap");
    let mut o = small(&cap, 0);
    o.hold = 6;
    o.start_s = 1.0;
    o.seconds = Some(seconds_for(&o, 20, 8.0));
    let syn = fastsynth::run(&o, &mut std::io::sink()).unwrap();
    assert_eq!(syn.first_state_filmed, 20);
    let r = fastdecode::run(&decode(&cap, &dir.join("dec")), &mut std::io::sink()).unwrap();
    println!(
        "code 0, tenue 6, arrivée à 1 s : {} images, {} / {} blocs, {} états, {:.3} états/s mesurés, {:.3} s, {:.1} Kio/s utiles",
        r.frames,
        r.blocks_decoded,
        r.blocks_shown,
        r.states_decoded,
        r.states_per_s.unwrap_or(f64::NAN),
        r.seconds_useful_to_complete.unwrap_or(f64::NAN),
        r.useful_kio_s.unwrap_or(f64::NAN)
    );
    // Cadence mesurée par la pente des compteurs du bandeau (20 états/s nominaux).
    assert!(r.states_per_s.is_some_and(|v| (v - 20.0).abs() < 1.0));
    check_pass(
        &r,
        syn.source_sha256.as_deref().unwrap(),
        syn.tag.as_deref().unwrap(),
    );
    // Le premier état décodé est postérieur à l'arrivée de la caméra.
    let first = r.counter_first.unwrap();
    assert!(
        first.wrapping_sub(0x7FFF_FFF0) >= 19,
        "premier compteur {first:#x}"
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

/// Code 1 (réglage R), 10 % d'images perdues, déclarées par `dropped_before`.
#[test]
fn code1_with_ten_percent_dropped_frames_reconstructs_the_file() {
    let _g = lock();
    let dir = temp_dir("ff1-c1");
    let _clean = Cleanup(dir.clone());
    let cap = dir.join("cap");
    let mut o = small(&cap, 1);
    o.drop = 0.10;
    o.seed = 7;
    o.seconds = Some(seconds_for(&o, 0, 12.0));
    let syn = fastsynth::run(&o, &mut std::io::sink()).unwrap();
    assert!(syn.frames_dropped > 0);
    let r = fastdecode::run(&decode(&cap, &dir.join("dec")), &mut std::io::sink()).unwrap();
    println!(
        "code 1, 10 % d'images perdues : {} images ({} perdues), {} / {} blocs, {} états jamais décodés, {:.1} Kio/s utiles",
        r.frames,
        r.dropped_before_total,
        r.blocks_decoded,
        r.blocks_shown,
        r.states_missing,
        r.useful_kio_s.unwrap_or(f64::NAN)
    );
    assert_eq!(r.dropped_before_total, syn.frames_dropped);
    check_pass(
        &r,
        syn.source_sha256.as_deref().unwrap(),
        syn.tag.as_deref().unwrap(),
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

/// Code 3 (réglage T) : transfert complet, puis sur le même jeu : session étrangère en tête de
/// capture (choix par `--expect-sha256` et par `--tag`, règle du premier manifeste sans critère),
/// `--expect-sha256` faux (aucune session : code 2 ; avec `--tag` : FAIL, code 3), sous-plage
/// d'images (incomplet), jeu tronqué (incomplet, signalé, sans panique).
#[test]
fn code3_roundtrip_then_wrong_sha_subrange_and_truncation() {
    let _g = lock();
    let dir = temp_dir("ff1-c3");
    let _clean = Cleanup(dir.clone());
    let cap = dir.join("cap");
    let mut o = small(&cap, 3);
    o.seconds = Some(seconds_for(&o, 0, 6.0));
    let syn = fastsynth::run(&o, &mut std::io::sink()).unwrap();
    let sha = syn.source_sha256.clone().unwrap();
    let mut d = decode(&cap, &dir.join("dec"));
    d.expect_sha256 = Some(fastdecode::parse_sha256(&sha).unwrap());
    let r = fastdecode::run(&d, &mut std::io::sink()).unwrap();
    println!(
        "code 3 : {} images, {} / {} blocs, {:.3} s, {:.1} Kio/s utiles, NET calculé {:.1}",
        r.frames,
        r.blocks_decoded,
        r.blocks_shown,
        r.seconds_useful_to_complete.unwrap_or(f64::NAN),
        r.useful_kio_s.unwrap_or(f64::NAN),
        r.net_calc_kio_s.unwrap_or(f64::NAN)
    );
    check_pass(&r, &sha, syn.tag.as_deref().unwrap());
    assert_eq!(r.expected_match, Some(true));
    // Même sortie sans --force : refus propre (magasin existant).
    assert!(fastdecode::run(&d, &mut std::io::sink()).is_err());

    // Session ÉTRANGÈRE en tête de capture : 0,4 s d'une autre émission (autre fichier, autre
    // étiquette, incomplète) puis la capture du fichier attendu.
    let other = dir.join("autre");
    let mut oa = small(&other, 3);
    oa.gen_seed = 99;
    oa.initial_counter = Some(17);
    oa.seconds = Some(0.4);
    let syn_a = fastsynth::run(&oa, &mut std::io::sink()).unwrap();
    assert_ne!(syn_a.tag, syn.tag);
    let both = dir.join("autre-puis-attendu");
    concat_captures(&other, &cap, &both);
    std::fs::remove_dir_all(&other).unwrap();
    // Avec --expect-sha256 : la session attendue est retenue, l'autre listée.
    let mut d2 = decode(&both, &dir.join("dec-both-sha"));
    d2.expect_sha256 = Some(fastdecode::parse_sha256(&sha).unwrap());
    let r2 = fastdecode::run(&d2, &mut std::io::sink()).unwrap();
    // (Deux sessions : le front change d'époque, `check_pass` ne s'applique pas tel quel.)
    assert_eq!(r2.status, "PASS", "{}", r2.reason);
    assert_eq!(r2.sha256_out.as_deref(), Some(sha.as_str()));
    assert_eq!(r2.tag.as_deref(), syn.tag.as_deref());
    assert_eq!(r2.foreign_manifests, 1, "{:?}", r2.foreign_manifest_list);
    assert_eq!(
        r2.foreign_manifest_list[0].file_sha256,
        syn_a.source_sha256.clone().unwrap()
    );
    // Avec --tag : même chose.
    let mut d3 = decode(&both, &dir.join("dec-both-tag"));
    d3.tag = Some(fastdecode::parse_tag(syn.tag.as_deref().unwrap()).unwrap());
    let r3 = fastdecode::run(&d3, &mut std::io::sink()).unwrap();
    assert_eq!(r3.status, "PASS", "{}", r3.reason);
    assert_eq!(r3.sha256_out.as_deref(), Some(sha.as_str()));
    // Sans critère : premier manifeste (l'autre émission, incomplète), limite connue ; le
    // manifeste attendu est listé avec son empreinte.
    let r4 = fastdecode::run(
        &decode(&both, &dir.join("dec-both-first")),
        &mut std::io::sink(),
    )
    .unwrap();
    assert_eq!(r4.status, "INCOMPLETE", "{}", r4.reason);
    assert!(r4
        .foreign_manifest_list
        .iter()
        .any(|f| f.file_sha256 == sha));
    std::fs::remove_dir_all(&both).unwrap();

    // --expect-sha256 faux : aucun manifeste ne porte cette empreinte, aucune session n'est
    // confirmée (code de retour 2) et le manifeste vu est listé avec son vrai SHA-256.
    let wrong = "0".repeat(64);
    let out = run(&[
        "fast-decode",
        "--capture",
        &s(&cap),
        "--out",
        &s(&dir.join("dec-wrong")),
        "--expect-sha256",
        &wrong,
        "--progress-every",
        "0",
    ]);
    let txt = String::from_utf8_lossy(&out.stdout);
    assert_eq!(out.status.code(), Some(2), "{txt}");
    assert!(
        txt.contains("aucun manifeste conforme") && txt.contains(&sha),
        "{txt}"
    );
    // Réglages des fils et lecture anticipée du rejeu cadencé (lot L8b) sans --realtime :
    // refusés (erreur d'usage, code 64) au lieu d'être ignorés en silence.
    for extra in [
        ["--pin", "p-cores"],
        ["--pin-front", "0"],
        ["--thread-priority", "above"],
        ["--read-ahead", "8"],
    ] {
        let mut args = vec![
            "fast-decode".to_string(),
            "--capture".into(),
            s(&cap),
            "--out".into(),
            s(&dir.join("dec-pin-sans-rt")),
            "--progress-every".into(),
            "0".into(),
        ];
        args.extend(extra.iter().map(|x| x.to_string()));
        let refs: Vec<&str> = args.iter().map(String::as_str).collect();
        let out = run(&refs);
        let err = String::from_utf8_lossy(&out.stderr);
        assert_eq!(out.status.code(), Some(64), "{extra:?} : {err}");
        assert!(err.contains("--realtime"), "{extra:?} : {err}");
    }
    let out = run(&[
        "fast-decode",
        "--capture",
        &s(&cap),
        "--out",
        &s(&dir.join("dec-hq-sans-rt")),
        "--high-qos",
    ]);
    assert_eq!(out.status.code(), Some(64));
    // Session choisie par --tag, fichier publié différent de --expect-sha256 : binaire, code
    // de retour 3 (FAIL).
    let out = run(&[
        "fast-decode",
        "--capture",
        &s(&cap),
        "--out",
        &s(&dir.join("dec-wrong-tag")),
        "--tag",
        syn.tag.as_deref().unwrap(),
        "--expect-sha256",
        &wrong,
        "--progress-every",
        "0",
    ]);
    let txt = String::from_utf8_lossy(&out.stdout);
    assert_eq!(out.status.code(), Some(3), "{txt}");
    assert!(
        txt.contains("FAIL") && txt.contains("--expect-sha256"),
        "{txt}"
    );

    // Sous-plage : les 6 premières images ne suffisent pas.
    let mut d = decode(&cap, &dir.join("dec-range"));
    d.frames = Some(FrameRange::parse("0..6").unwrap());
    let r = fastdecode::run(&d, &mut std::io::sink()).unwrap();
    assert_eq!(r.frames, 6);
    assert_eq!(r.status, "INCOMPLETE", "{}", r.reason);

    // Jeu tronqué : luma.raw coupé au milieu d'une image, dernière ligne de frames.jsonl
    // incomplète.
    let plane = 1408u64 * 880;
    let f = std::fs::OpenOptions::new()
        .write(true)
        .open(cap.join("luma.raw"))
        .unwrap();
    f.set_len(plane * 8 + plane / 2).unwrap();
    drop(f);
    let mut lines = std::fs::read_to_string(cap.join("frames.jsonl")).unwrap();
    lines.push_str("{\"index\": 99999, \"sensor_timesta");
    std::fs::write(cap.join("frames.jsonl"), lines).unwrap();
    let r = fastdecode::run(&decode(&cap, &dir.join("dec-trunc")), &mut std::io::sink()).unwrap();
    assert_eq!(r.frames, 8);
    assert!(r.truncated.is_some());
    assert_eq!(r.status, "INCOMPLETE", "{}", r.reason);
    assert!(r.warnings.iter().any(|w| w.contains("tronqué")));
    std::fs::remove_dir_all(&dir).unwrap();
}

/// Captures sans fichier : bruit seul et trame FF1 en mode mire → « rien reçu » (code 5) ;
/// méta incohérente → erreur propre (code 1).
#[test]
fn captures_without_a_file_report_nothing_received() {
    let _g = lock();
    let dir = temp_dir("ff1-rien");
    let _clean = Cleanup(dir.clone());
    // Bruit seul (aucune trame).
    let noise = dir.join("bruit");
    let mut o = small(&noise, 1);
    o.content = SynthContent::Noise;
    o.sensor = Some((640, 400));
    o.seconds = Some(0.5);
    fastsynth::run(&o, &mut std::io::sink()).unwrap();
    let out = run(&[
        "fast-decode",
        "--capture",
        &s(&noise),
        "--out",
        &s(&dir.join("dec-bruit")),
        "--json",
    ]);
    let txt = String::from_utf8_lossy(&out.stdout);
    assert_eq!(out.status.code(), Some(5), "{txt}");
    let j: serde_json::Value = serde_json::from_str(&txt).unwrap();
    assert_eq!(j["status"], "NOTHING_RECEIVED");
    assert_eq!(j["frames_locked"], 0);

    // Autre contenu : trame FF1 en mode mire (états décodés, aucun bloc de fichier).
    let mire = dir.join("mire");
    let mut o = small(&mire, 1);
    o.content = SynthContent::Mire;
    o.seconds = Some(0.6);
    fastsynth::run(&o, &mut std::io::sink()).unwrap();
    let r = fastdecode::run(&decode(&mire, &dir.join("dec-mire")), &mut std::io::sink()).unwrap();
    assert_eq!(r.status, "NOTHING_RECEIVED", "{}", r.reason);
    assert!(r.frames_locked > 0);
    assert!(r.states_mire > 0 && r.states_mire == r.states_decoded);
    assert_eq!(r.ingest.symbols, 0);
    std::fs::remove_dir_all(&mire).unwrap();

    // Méta incohérente : erreur, pas de panique.
    std::fs::write(
        noise.join("meta.json"),
        r#"{"format":"vqlab-capture-1","width":0,"height":400}"#,
    )
    .unwrap();
    let out = run(&[
        "fast-decode",
        "--capture",
        &s(&noise),
        "--out",
        &s(&dir.join("dec-meta")),
    ]);
    assert_eq!(out.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&out.stderr).contains("incohérentes"));
    std::fs::remove_dir_all(&dir).unwrap();
}

/// Codes expérimentaux (4 à 6) : refusés par défaut (rien reçu), admis par
/// `--experimental-codes` (décision 1 de l'ADR 0012).
#[test]
fn experimental_codes_are_refused_by_default() {
    let _g = lock();
    let dir = temp_dir("ff1-exp");
    let _clean = Cleanup(dir.clone());
    let cap = dir.join("cap");
    let mut o = small(&cap, 4);
    o.experimental_codes = true;
    o.seconds = Some(0.6);
    fastsynth::run(&o, &mut std::io::sink()).unwrap();
    let r = fastdecode::run(&decode(&cap, &dir.join("dec")), &mut std::io::sink()).unwrap();
    assert_eq!(r.status, "NOTHING_RECEIVED", "{}", r.reason);
    assert_eq!(r.states_decoded, 0);
    let mut d = decode(&cap, &dir.join("dec-exp"));
    d.experimental_codes = true;
    let r = fastdecode::run(&d, &mut std::io::sink()).unwrap();
    assert!(r.states_decoded > 0 && r.blocks_decoded > 0, "{}", r.reason);
    assert!(r.codes.iter().all(|c| c.code == 4));
    std::fs::remove_dir_all(&dir).unwrap();
}

/// Lot L8a : rejeu CADENCÉ (`fast-decode --realtime`) d'un jeu en petit format. Sans
/// surcharge (file d'entrée large, dégradation coupée) et aux réglages du mode hors ligne (sans
/// suivi, recalage à chaque image), les états décodés sont exactement ceux de `fast-decode`
/// (17 premières colonnes de `etats.csv`) ; aux réglages temps réel par défaut (suivi, recalage
/// amorti, dégradation active, ×4 : surcharge probable en debug), seuls des INVARIANTS
/// indépendants de la vitesse de la machine sont exigés (comptes d'images et d'états qui se
/// recoupent, 5 fils, aucun fil en panique, rapport écrit) : le statut du fichier dépend du
/// minutage et n'est pas exigé.
#[test]
fn realtime_replay_matches_the_offline_decoder() {
    use vorqalux_cli::fastrealtime::{self, RealtimeOptions};
    let _g = lock();
    let dir = temp_dir("ff1-rt");
    let _clean = Cleanup(dir.clone());
    let cap = dir.join("cap");
    let mut o = small(&cap, 1);
    o.seed = 3;
    o.seconds = Some(seconds_for(&o, 0, 6.0));
    let syn = fastsynth::run(&o, &mut std::io::sink()).unwrap();
    let sha = syn.source_sha256.clone().unwrap();
    let off =
        fastdecode::run(&decode(&cap, &dir.join("hors-ligne")), &mut std::io::sink()).unwrap();
    check_pass(&off, &sha, syn.tag.as_deref().unwrap());
    let cols = |p: &Path| -> Vec<String> {
        std::fs::read_to_string(p)
            .unwrap()
            .lines()
            .map(|l| l.split(',').take(17).collect::<Vec<_>>().join(","))
            .collect()
    };
    let strict = RealtimeOptions {
        speed: 2.0,
        tracking: false,
        register_every: 1,
        input_queue: 4096,
        degrade: false,
        ..RealtimeOptions::default()
    };
    let r = fastrealtime::run(
        &decode(&cap, &dir.join("strict")),
        &strict,
        &mut std::io::sink(),
    )
    .unwrap();
    assert_eq!(r.status, "PASS", "{}", r.reason);
    assert_eq!(r.sha256_out.as_deref(), Some(sha.as_str()));
    assert_eq!(r.refused_queue_full, 0);
    assert_eq!(
        cols(&Path::new(&r.report_dir).join("etats.csv")),
        cols(&Path::new(&off.report_dir).join("etats.csv"))
    );
    let frames_all = r.frames_read;
    // Invariants (vrais quelle que soit la charge de la machine).
    let invariants = |r: &fastrealtime::RealtimeReport| {
        assert_eq!(r.frames_read, frames_all);
        assert_eq!(r.submitted, r.frames_read);
        assert_eq!(r.refused_invalid, 0);
        assert_eq!(r.accepted + r.refused_queue_full, r.submitted);
        assert_eq!(r.frames_processed + r.evicted_predicted_covered, r.accepted);
        assert!(r.lost_consecutive <= r.refused_queue_full + r.evicted_predicted_covered);
        assert_eq!(
            r.states_closed,
            r.states_decoded
                + r.abandoned_before_calibration
                + r.abandoned_before_ldpc
                + r.states_undecodable,
            "{}",
            r.reason
        );
        assert_eq!(
            r.states_lost,
            r.abandoned_before_calibration + r.abandoned_before_ldpc + r.states_never_seen
        );
        assert_eq!(r.realtime_held, r.states_lost == 0);
        assert!(r.block_loss >= r.block_loss_decoded_states - 1e-12);
        // Si le fichier est relu, c'est le bon.
        if r.status == "PASS" {
            assert_eq!(r.sha256_out.as_deref(), Some(sha.as_str()));
        }
        assert!(
            r.warnings.iter().all(|w| !w.contains("paniqué")),
            "{:?}",
            r.warnings
        );
        assert!(r.thread_busy.len() == 5, "{:?}", r.thread_busy);
        assert!(Path::new(&r.report_dir).join("summary.json").is_file());
    };
    // Chemin rapide non épinglé (×4), avec la lecture anticipée du banc (lot L8b).
    let fast = RealtimeOptions {
        speed: 4.0,
        read_ahead: 8,
        ..RealtimeOptions::default()
    };
    let r = fastrealtime::run(
        &decode(&cap, &dir.join("rapide")),
        &fast,
        &mut std::io::sink(),
    )
    .unwrap();
    assert!(r.pinning.is_none());
    assert_eq!(r.read_ahead, 8);
    invariants(&r);
    // Lot L8b : tous les fils épinglés sur le cœur où tourne le fil du test (donc dans
    // l'affinité du processus, quelle qu'elle soit), via `fast-decode --realtime --pin-front C
    // --pin-calib C --pin-ldpc C`.
    let here = vorqalux_cli::affinity::current_cpu();
    let c = here.unwrap_or(0);
    let threads = fastrealtime::ThreadOptions {
        front: Some(vec![c]),
        calib: Some(vec![c]),
        ldpc: Some(vec![c]),
        ..fastrealtime::ThreadOptions::default()
    };
    let r = fastrealtime::run_with(
        &decode(&cap, &dir.join("rapide-epingle")),
        &RealtimeOptions {
            read_ahead: 0,
            ..fast
        },
        &threads,
        &mut std::io::sink(),
    )
    .unwrap();
    let pin = r.pinning.as_ref().expect("épinglage rapporté");
    assert_eq!(pin.threads.len(), 5, "{:?}", pin.threads);
    assert!(pin.shares_cpus);
    if here.is_some() && cfg!(any(windows, target_os = "linux", target_os = "android")) {
        for t in &pin.threads {
            assert_eq!(t.cpus, vec![c], "{}", t.name);
            assert!(t.errors.is_empty(), "{} : {:?}", t.name, t.errors);
            assert_eq!(t.observed_cpu, Some(c), "{}", t.name);
        }
    }
    invariants(&r);
    std::fs::remove_dir_all(&dir).unwrap();
}
