//! Corpus commun du croisement des liaisons (niveau N3 de
//! `docs/product/INTEROPERABILITY_PLAN.md`) : les mêmes images jouées par Rust, par l'interface C,
//! par le SDK Kotlin (JVM) et par le module WebAssembly de réception, chacun comparant ce qu'il a
//! décodé à la même référence figée, `corpus_n3.txt`.
//!
//! * Images : états FF1 rendus par le moteur d'émission de la façade `vorqalux-tx`, une image par
//!   état montré (caméra identité : SIMULATION, valide la chaîne logicielle, pas le canal
//!   optique), au format « vqframes ». Elles ne sont pas dans le dépôt (1 Mo par image) :
//!   l'émission est déterministe, elles sont refaites à chaque essai, et chaque liaison contrôle
//!   leur SHA-256 contre la référence avant de comparer quoi que ce soit.
//! * Empreintes de décodage : définitions de `runtime::fast` (`FingerprintInfo`), refaites ici sur
//!   les états du récepteur hors ligne `Ff1Receiver`, donc par un autre chemin que la session.
//!
//! Générateur en ligne de commande, pour les liaisons hors de Rust :
//! `cargo run -p vorqalux-capi-rx --example corpus_n3 -- DOSSIER`.

#![allow(dead_code)]

use std::fmt::Write as _;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use facade::ff1::{
    ff1_limits, Ff1CodeSet, Ff1Ingest, Ff1Receiver, Ff1ReceiverConfig, FrameInput, StateDecoded,
};
use facade::runtime::fast::{
    state_line, FastConfig, FastFinal, FastFrame, FastSession, FastSubmit,
};
use facade::Receiver;
use sha2::{Digest, Sha256};
use vorqalux_tx::runtime::host::engine::{PixelFormat, Stage, TxEngine, Vsync};
use vorqalux_tx::runtime::TxPlatform;

use crate::ccomp;

pub const W: u32 = 1280;
pub const H: u32 = 800;
const HZ: f64 = 120.0;
/// Écart entre deux images (ns), le même pour toutes les liaisons.
pub const FRAME_NS: i64 = 8_333_333;

/// Configuration de la réception en Rust, celle que le programme C passe par `vqrx_config` :
/// consentement manuel, budget de 1 Gio, réglages avancés, empreintes de décodage.
pub const CONFIG: &str = r#"{"input_queue": 4096, "degrade": false, "fingerprint": true,
    "accept": "manual", "disk_budget_bytes": 1073741824}"#;

/// Un cas du corpus.
pub struct Case {
    pub id: &'static str,
    /// Nom du fichier émis.
    pub name: &'static str,
    pub size: usize,
    /// Images perdues et images abîmées (voir [`damage`]).
    pub losses: bool,
}

pub const CASES: [Case; 3] = [
    // Petit contenu (ADR 0022) : moins d'un chunk, fini avant 1024 symboles.
    Case {
        id: "petit",
        name: "petit.bin",
        size: 10_240,
        losses: false,
    },
    // Deux chunks de 262 144 octets.
    Case {
        id: "deux-chunks",
        name: "deux-chunks.bin",
        size: 300_000,
        losses: false,
    },
    Case {
        id: "pertes",
        name: "pertes.bin",
        size: 100_000,
        losses: true,
    },
];

pub fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

/// Contenu d'essai (xorshift64), le même pour une même taille.
pub fn source(size: usize) -> Vec<u8> {
    let mut s = 0x5EED_C0DE_u64;
    (0..size)
        .map(|_| {
            s ^= s << 13;
            s ^= s >> 7;
            s ^= s << 17;
            (s >> 24) as u8
        })
        .collect()
}

/// Pertes du cas `pertes`, selon le rang `n` (dès 1) de l'état montré : un état sur cinq n'est pas
/// vu (rend `false`) ; un sur trois a, loin des bords (marqueurs et bandeaux intacts), une part de
/// ses pixels remplacée par du bruit. Cette part change d'un état à l'autre, autour de ce que le
/// code correcteur supporte : états entiers, états à blocs perdus et états perdus se mêlent.
pub fn damage(n: u64, luma: &mut [u8]) -> bool {
    if n % 5 == 4 {
        return false;
    }
    if n % 3 == 2 {
        let share = 600 + 5 * ((n / 3) % 12) as u32; // sur 1000
        let margin = 100;
        let mut x = 0x9E37_79B9_u32 ^ n as u32;
        for row in luma
            .chunks_exact_mut(W as usize)
            .skip(margin)
            .take(H as usize - 2 * margin)
        {
            for p in &mut row[margin..W as usize - margin] {
                x ^= x << 13;
                x ^= x >> 17;
                x ^= x << 5;
                if (x >> 8) % 1000 < share {
                    *p = x as u8;
                }
            }
        }
    }
    true
}

/// Émet `data` et écrit les états montrés dans `out` (format vqframes) : jusqu'au fichier complet
/// pour un récepteur hors ligne (n états), puis jusqu'à `total(n)` états. `see` voit chaque état
/// montré (rang dès 1) et peut l'abîmer ; `false` : image perdue, ni écrite ni reçue. Rend le
/// nombre d'images écrites.
pub fn emit_frames(
    name: &str,
    data: &[u8],
    out: &Path,
    rx_dir: &Path,
    total: impl Fn(u64) -> u64,
    mut see: impl FnMut(u64, &mut [u8]) -> bool,
) -> u64 {
    let engine = TxEngine::new(TxPlatform::PORTABLE);
    let info = engine.prepare_bytes(name, data.to_vec()).unwrap();
    let settings = r#"{"program":null,"code":1,"cell":2,"module":8,"render_threads":1,
        "initial_counter":4294967200}"#;
    let screen = format!(r#"{{"width":{W},"height":{H},"refresh_hz":{HZ}}}"#);
    let start = engine.start(settings, &screen, None).unwrap();
    assert_eq!((start.frame_width, start.frame_height), (W, H));
    let mut f = std::io::BufWriter::new(std::fs::File::create(out).unwrap());
    ccomp::vqframes_header(&mut f, W, H).unwrap();
    let mut pending = vec![0u8; (W * H) as usize];
    let mut rx = Ff1Receiver::new(Ff1ReceiverConfig::default());
    let store = Receiver::open(rx_dir, ff1_limits(start.emission.window)).unwrap();
    let mut ing = Ff1Ingest::new(store, Ff1CodeSet::Decided);
    let (mut shown, mut written, mut staged) = (0u64, 0u64, false);
    let mut complete_at = None::<u64>;
    let mut t = 1_000_000_000u64;
    while complete_at.is_none_or(|n| shown < total(n)) {
        if !staged {
            match engine
                .stage(
                    &mut pending,
                    PixelFormat::Luma8,
                    Some(Duration::from_secs(60)),
                )
                .unwrap()
            {
                Stage::Staged(_) => {
                    assert!(engine.commit().unwrap());
                    staged = true;
                }
                s => panic!("état attendu : {s:?}"),
            }
        }
        match engine.on_vsync(t).unwrap() {
            Vsync::Show => {
                staged = false;
                shown += 1;
                if see(shown, &mut pending) {
                    written += 1;
                    f.write_all(&pending).unwrap();
                    if complete_at.is_none() {
                        let step = rx.push_frame(&FrameInput {
                            index: written,
                            ts: Some(t as i64),
                            dropped_before: 0,
                            luma: &pending,
                            width: W as usize,
                            height: H as usize,
                        });
                        for st in &step.states {
                            ing.ingest_state(st);
                        }
                        let r = ing.receiver_mut();
                        r.set_time(shown);
                        if let Some(m) = r.pending_manifest() {
                            r.confirm(m.manifest_id).unwrap();
                        }
                        r.run_until_idle().unwrap();
                        if r.chunk_counts().verified == info.chunk_count {
                            complete_at = Some(shown);
                        }
                    }
                }
            }
            Vsync::Keep => {}
            v => panic!("rafraîchissement inattendu : {v:?}"),
        }
        t += (1e9 / HZ) as u64;
        assert!(shown < 5_000, "fichier jamais complet");
    }
    engine.finish("fin des images").unwrap();
    f.flush().unwrap();
    written
}

/// Réception par la session Rust de la façade : images une à une (traitement attendu après chaque
/// image), accord à la première offre vue, finalisation.
pub fn receive_in_rust(frames: &Path, store: &Path) -> FastFinal {
    let (w, h, images) = ccomp::read_vqframes(frames);
    let s = FastSession::create(store, CONFIG).unwrap();
    let mut agreed = false;
    for (i, img) in images.iter().enumerate() {
        let r = s.submit(&FastFrame {
            luma: img,
            width: w,
            height: h,
            row_stride: w,
            pixel_stride: 1,
            timestamp_ns: Some(i as i64 * FRAME_NS),
            frame_number: Some(i as u64),
            dropped_before: None,
        });
        assert_eq!(r, FastSubmit::Accepted);
        let t0 = Instant::now();
        loop {
            let v = s.snapshot().unwrap();
            if v.frames.processed >= v.frames.accepted || t0.elapsed() > Duration::from_secs(60) {
                if !agreed {
                    if let Some(m) = v.pending_manifest {
                        s.confirm(&m.manifest_id).unwrap();
                        agreed = true;
                    }
                }
                break;
            }
            std::thread::sleep(Duration::from_millis(2));
        }
    }
    assert!(agreed, "aucune offre vue");
    s.finalize().unwrap()
}

pub fn frames_path(dir: &Path, case: &Case) -> PathBuf {
    dir.join(format!("{}.vqframes", case.id))
}

/// Écrit dans `dir` les images du cas (deux états de plus que le fichier complet : le dernier état
/// d'un flux reste ouvert jusqu'à la fin du flux, il ne doit rien porter d'indispensable).
pub fn generate(case: &Case, dir: &Path) -> PathBuf {
    let out = frames_path(dir, case);
    let rx = tempfile::Builder::new()
        .prefix("rx-hors-ligne-")
        .tempdir_in(dir)
        .unwrap();
    let see = |n: u64, luma: &mut [u8]| !case.losses || damage(n, luma);
    emit_frames(
        case.name,
        &source(case.size),
        &out,
        rx.path(),
        |n| n + 2,
        see,
    );
    out
}

/// Les six champs d'empreinte de décodage d'une liaison (`snapshot.fingerprint` du bilan), sous la
/// forme des lignes de la référence, sans le nom du cas.
pub const FINGERPRINT_KEYS: [&str; 6] = [
    "states",
    "blocks_shown",
    "blocks_decoded",
    "decode_sha256",
    "blocks_sha256",
    "states_sha256",
];

/// Empreintes d'un bilan JSON (`FastFinal`, `vqrx_result_json`) : lignes `clé valeur`.
pub fn fingerprint_lines(result: &serde_json::Value) -> String {
    let f = &result["snapshot"]["fingerprint"];
    FINGERPRINT_KEYS
        .iter()
        .map(|k| match &f[*k] {
            serde_json::Value::String(v) => format!("{k} {v}\n"),
            v => format!("{k} {v}\n"),
        })
        .collect()
}

#[derive(Default)]
struct Hashes {
    decode: Sha256,
    blocks: Sha256,
    text: Sha256,
    states: u64,
    shown: u64,
    decoded: u64,
}

impl Hashes {
    fn add(&mut self, st: &StateDecoded) {
        let r = &st.report;
        let le = |h: &mut Sha256, v: u64| h.update(v.to_le_bytes());
        self.states += 1;
        self.shown += r.blocks as u64;
        self.decoded += st.blocks.len() as u64;
        for v in [
            u64::from(r.counter),
            u64::from(r.epoch),
            r.blocks as u64,
            r.decoded as u64,
            r.lost_not_converged as u64,
            r.lost_crc as u64,
            r.lost_erased as u64,
            r.rejected_header as u64,
        ] {
            le(&mut self.decode, v);
        }
        for b in &st.blocks {
            for v in [
                u64::from(r.counter),
                u64::from(r.epoch),
                b.index as u64,
                u64::from(b.iterations),
            ] {
                le(&mut self.blocks, v);
            }
            self.blocks.update(&b.payload);
            le(&mut self.decode, b.index as u64);
            self.decode.update(&b.payload);
        }
        self.text.update(state_line(st).as_bytes());
    }
}

/// Décodage par le récepteur hors ligne, aux réglages optiques de la session : lignes des
/// empreintes (fin de flux comprise), puis `cumul_par_image` : après chaque image, avant la fin de
/// flux, « états/blocs affichés/blocs décodés » cumulés.
pub fn decode_offline(frames: &Path) -> (String, String) {
    let (w, h, images) = ccomp::read_vqframes(frames);
    let config = FastConfig::parse(CONFIG).unwrap();
    let mut rx = Ff1Receiver::new(config.realtime().receiver);
    let mut sums = Hashes::default();
    let mut per_image = Vec::new();
    for (i, luma) in images.iter().enumerate() {
        let step = rx.push_frame(&FrameInput {
            index: i as u64,
            ts: Some(i as i64 * FRAME_NS),
            dropped_before: 0,
            luma,
            width: w as usize,
            height: h as usize,
        });
        step.states.iter().for_each(|st| sums.add(st));
        per_image.push(format!("{}/{}/{}", sums.states, sums.shown, sums.decoded));
    }
    rx.flush().iter().for_each(|st| sums.add(st));
    let lines = format!(
        "states {}\nblocks_shown {}\nblocks_decoded {}\ndecode_sha256 {}\nblocks_sha256 {}\n\
         states_sha256 {}\n",
        sums.states,
        sums.shown,
        sums.decoded,
        hex(&sums.decode.finalize()),
        hex(&sums.blocks.finalize()),
        hex(&sums.text.finalize()),
    );
    (lines, per_image.join(" "))
}

/// Ce que Rust trouve pour un cas dont les images sont dans `dir` : ses lignes de la référence.
/// Panique si la session et le récepteur hors ligne ne rendent pas les mêmes empreintes, ou si le
/// fichier reçu n'est pas le fichier émis.
pub fn play_in_rust(case: &Case, dir: &Path) -> String {
    let frames = frames_path(dir, case);
    let want = hex(&Sha256::digest(source(case.size)));
    let store = tempfile::Builder::new()
        .prefix("magasin-rust-")
        .tempdir_in(dir)
        .unwrap();
    let done = receive_in_rust(&frames, store.path());
    assert_eq!(done.status, "PASS", "{} : {}", case.id, done.reason);
    let file = done.final_file.as_ref().unwrap();
    assert_eq!(file.sha256, want, "{} : fichier reçu", case.id);
    let session = fingerprint_lines(&serde_json::to_value(&done).unwrap());
    let (offline, per_image) = decode_offline(&frames);
    assert_eq!(
        session, offline,
        "{} : session, récepteur hors ligne",
        case.id
    );
    let bytes = std::fs::read(&frames).unwrap();
    let images = (bytes.len() - 16) / (W * H) as usize;
    let mut out = String::new();
    let id = case.id;
    for line in [
        format!("images {images}"),
        format!("images_sha256 {}", hex(&Sha256::digest(&bytes))),
        format!("nom {}", case.name),
        format!("taille {}", case.size),
        format!("sha256 {want}"),
    ]
    .iter()
    .map(String::as_str)
    .chain(session.lines())
    .chain([format!("cumul_par_image {per_image}").as_str()])
    {
        writeln!(out, "{id}.{line}").unwrap();
    }
    out
}

/// Référence figée, la seule que lisent les quatre essais.
pub fn reference_path() -> PathBuf {
    ccomp::capi_dir().join("testsupport/corpus_n3.txt")
}

pub const REFERENCE_HEADER: &str = "\
# Corpus commun du croisement des liaisons (N3) : référence des empreintes de décodage.
# Engendrée par Rust, ne pas modifier à la main :
#   cargo run -p vorqalux-capi-rx --example corpus_n3 -- DOSSIER --figer
# Lignes « cas.clé valeur » ; sens des clés : crates/capi/README.md, « Corpus commun ».
";

/// Lignes de la référence pour un cas.
pub fn reference_of(case: &Case) -> String {
    let path = reference_path();
    let text =
        std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{} : {e}", path.display()));
    let prefix = format!("{}.", case.id);
    text.lines()
        .filter(|l| l.starts_with(&prefix))
        .fold(String::new(), |s, l| s + l + "\n")
}
