//! Banc du lot L8a (récepteur temps réel FF1, ADR 0012 D6) sur un jeu `vqlab-capture-1`, sur UN
//! fil (mode séquentiel de `vq-fast` : aucun travail confié au pool `rayon`).
//!
//! ```text
//! cargo run --release -p vq-fast --example ff1_rt -- <commande> --capture DIR [options]
//! ```
//!
//! - `stages` : coût par étage de la chaîne de `Ff1Receiver`, rejouée par ses pièces publiques
//!   (`Ff1Front::process`, `Ff1Assembly::push_frame`, `Ff1DecodeStage::prepare`, LDPC) :
//!   marqueurs, bandeaux, règles, recalage, échantillonnage, égalisation (par image),
//!   assemblage (par image), combinaison + étalonnage + π⁻¹ (par état ; étalonnage et π⁻¹ aussi
//!   à part), LDPC par état avec mémoire de lots GARDÉE (fil du pipeline) et NEUVE à chaque état
//!   (chemin hors ligne). Options : `--tracking` (suivi des marqueurs), `--register-every N`
//!   (recalage amorti), `--frames a..b` (rangs), `--experimental-codes`, `--repeat R`,
//!   `--out FICHIER.json`. Empreinte des blocs décodés (FNV-1a 64 bits de (compteur, époque,
//!   rang, itérations, charge)) : identité du décodage entre deux réglages.
//! - `markers` : détection complète contre suivi par région sur chaque image (`--stride k`) :
//!   durées, écart des coins (pixels capteur), déplacement des marqueurs d'une image à l'autre
//!   (dérive réelle). Sert aussi sur les images du labo (mêmes marqueurs 0..3, module 20).
//!
//! Durées : horloge murale du fil, machine telle qu'elle est (à étiqueter par l'appelant :
//! session verrouillée ou non, charge).

use std::fs::File;
use std::io::{BufRead, BufReader, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::time::Instant;

use vq_fast::ff1::front::select_markers;
use vq_fast::ff1::{
    DecodeJob, Ff1Assembly, Ff1CodeSet, Ff1DecodeStage, Ff1Front, Ff1ReceiverConfig, LdpcWorker,
    MarkerTracker, StateDecoded, TrackingOptions,
};
use vq_fast::front::{FrameInput, Locator, Sensor};
use vq_fast::par::serial_scope;
use vq_phy::detect::MarkerDetection;

struct Record {
    index: u64,
    ts: Option<i64>,
    offset: u64,
    dropped: u64,
}

fn field(line: &str, key: &str) -> Option<String> {
    let k = format!("\"{key}\":");
    let i = line.find(&k)? + k.len();
    let rest = line[i..].trim_start();
    let end = rest.find([',', '}']).unwrap_or(rest.len());
    Some(rest[..end].trim().to_string())
}

struct Capture {
    w: usize,
    h: usize,
    records: Vec<Record>,
    luma: File,
}

fn open(dir: &Path) -> Capture {
    let meta = std::fs::read_to_string(dir.join("meta.json")).expect("meta.json");
    let num = |k: &str| -> usize {
        let one = meta.replace('\n', " ");
        field(&one, k).and_then(|v| v.parse().ok()).expect(k)
    };
    let (w, h) = (num("width"), num("height"));
    let f = BufReader::new(File::open(dir.join("frames.jsonl")).expect("frames.jsonl"));
    let records = f
        .lines()
        .map_while(Result::ok)
        .filter(|l| !l.trim().is_empty())
        .map(|l| Record {
            index: field(&l, "index").and_then(|v| v.parse().ok()).unwrap_or(0),
            ts: field(&l, "sensor_timestamp_ns").and_then(|v| v.parse().ok()),
            offset: field(&l, "luma_offset")
                .and_then(|v| v.parse().ok())
                .expect("luma_offset"),
            dropped: field(&l, "dropped_before")
                .and_then(|v| v.parse().ok())
                .unwrap_or(0),
        })
        .collect();
    let luma = File::open(dir.join("luma.raw")).expect("luma.raw");
    Capture {
        w,
        h,
        records,
        luma,
    }
}

impl Capture {
    fn read(&mut self, k: usize, buf: &mut Vec<u8>) {
        buf.resize(self.w * self.h, 0);
        self.luma
            .seek(SeekFrom::Start(self.records[k].offset))
            .expect("seek");
        self.luma.read_exact(buf).expect("lecture du plan");
    }
}

struct Args {
    cmd: String,
    capture: PathBuf,
    out: Option<PathBuf>,
    etats: Option<PathBuf>,
    tracking: bool,
    register_every: u32,
    range: (usize, usize),
    stride: usize,
    repeat: usize,
    experimental: bool,
}

fn args() -> Args {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let get = |k: &str| {
        a.iter()
            .position(|x| x == k)
            .and_then(|i| a.get(i + 1).cloned())
    };
    let has = |k: &str| a.iter().any(|x| x == k);
    let range = get("--frames")
        .map(|s| {
            let (x, y) = s.split_once("..").expect("--frames a..b");
            (x.parse().unwrap_or(0), y.parse().unwrap_or(usize::MAX))
        })
        .unwrap_or((0, usize::MAX));
    Args {
        cmd: a.first().cloned().unwrap_or_default(),
        capture: PathBuf::from(get("--capture").expect("--capture DIR")),
        out: get("--out").map(PathBuf::from),
        etats: get("--etats").map(PathBuf::from),
        tracking: has("--tracking"),
        register_every: get("--register-every")
            .and_then(|s| s.parse().ok())
            .unwrap_or(1),
        range,
        stride: get("--stride").and_then(|s| s.parse().ok()).unwrap_or(1),
        repeat: get("--repeat").and_then(|s| s.parse().ok()).unwrap_or(1),
        experimental: has("--experimental-codes"),
    }
}

#[derive(Default)]
struct Series(Vec<f64>);

impl Series {
    fn push(&mut self, v: f64) {
        self.0.push(v);
    }
    fn json(&self) -> String {
        let mut v = self.0.clone();
        if v.is_empty() {
            return "{\"n\":0}".into();
        }
        v.sort_by(f64::total_cmp);
        let q = |p: f64| v[((v.len() - 1) as f64 * p).round() as usize];
        let mean = v.iter().sum::<f64>() / v.len() as f64;
        format!(
            "{{\"n\":{},\"mean\":{:.4},\"p50\":{:.4},\"p95\":{:.4},\"max\":{:.4}}}",
            v.len(),
            mean,
            q(0.5),
            q(0.95),
            v[v.len() - 1]
        )
    }
}

fn ms(t: Instant) -> f64 {
    t.elapsed().as_secs_f64() * 1e3
}

/// FNV-1a 64 bits.
fn fnv(h: &mut u64, bytes: &[u8]) {
    for &b in bytes {
        *h ^= u64::from(b);
        *h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
}

fn fingerprint(h: &mut u64, st: &StateDecoded) {
    fnv(h, &st.report.counter.to_le_bytes());
    fnv(h, &st.report.epoch.to_le_bytes());
    for b in &st.blocks {
        fnv(h, &(b.index as u64).to_le_bytes());
        fnv(h, &b.iterations.to_le_bytes());
        fnv(h, &b.payload);
    }
}

fn stages(a: &Args) -> String {
    let mut cap = open(&a.capture);
    let codes = if a.experimental {
        Ff1CodeSet::WithExperimental
    } else {
        Ff1CodeSet::Decided
    };
    let mut cfg = Ff1ReceiverConfig {
        codes,
        ..Ff1ReceiverConfig::default()
    };
    if a.tracking {
        cfg.front.tracking = TrackingOptions::enabled();
    }
    cfg.front.register_every = a.register_every.max(1);
    let n = cap.records.len();
    let (lo, hi) = (a.range.0.min(n), a.range.1.min(n));
    let names = [
        "marqueurs",
        "bandeaux",
        "regles",
        "recalage",
        "echantillonnage",
        "egalisation",
    ];
    let mut front_s: Vec<Series> = (0..6).map(|_| Series::default()).collect();
    let (mut front_tot, mut asm, mut prep, mut calib, mut deint, mut ldpc_kept, mut ldpc_fresh) = (
        Series::default(),
        Series::default(),
        Series::default(),
        Series::default(),
        Series::default(),
        Series::default(),
        Series::default(),
    );
    let mut tracked_marker = Series::default();
    let mut full_marker = Series::default();
    let mut fp = 0xcbf2_9ce4_8422_2325u64;
    let (mut states, mut blocks, mut decoded, mut ref_cells, mut ref_agree, mut iters) =
        (0u64, 0u64, 0u64, 0u64, 0u64, 0u64);
    let mut buf = Vec::new();
    let mut tracking = None;
    // Lignes « etats.csv » (17 premières colonnes de `fast-decode`) : comparaison au pipeline.
    let mut etats = String::from(
        "compteur,epoque,code,mire,etiquette,images,cellules_observees,cellules,\
         references_accord,blocs,decodes,non_convergents,crc_faux,effaces,entete_rejete,\
         iterations_moyennes,iterations_max\n",
    );
    for _ in 0..a.repeat.max(1) {
        let mut front = Ff1Front::with_codes(cfg.front, cfg.codes);
        let mut assembly = Ff1Assembly::new(cfg);
        let mut stage = Ff1DecodeStage::new(cfg.pilot, cfg.combine);
        let mut worker = LdpcWorker::new();
        let mut run = |jobs: Vec<DecodeJob>,
                       fp: &mut u64,
                       stage: &mut Ff1DecodeStage,
                       worker: &mut LdpcWorker| {
            for job in jobs {
                let t = Instant::now();
                let p = stage.prepare(&job);
                let dt = ms(t);
                let Some(p) = p else { continue };
                prep.push(dt);
                calib.push(p.report().calib_ms);
                deint.push(p.report().deinterleave_ms);
                let fresh = p.clone();
                let t = Instant::now();
                let st = p.finish_with(worker, None);
                ldpc_kept.push(ms(t));
                let t = Instant::now();
                let st2 = fresh.finish();
                ldpc_fresh.push(ms(t));
                assert_eq!(st.blocks, st2.blocks, "LDPC : mémoire gardée ≠ neuve");
                fingerprint(fp, &st);
                let r = &st.report;
                let tried = r.blocks.saturating_sub(r.lost_erased).max(1);
                let tag: String = st.session.tag.iter().map(|b| format!("{b:02x}")).collect();
                etats += &format!(
                    "{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{:.2},{}\n",
                    r.counter,
                    r.epoch,
                    st.session.format.code,
                    u8::from(st.session.mire()),
                    tag,
                    r.frames,
                    r.observed_cells,
                    r.data_cells,
                    r.reference_agreeing,
                    r.blocks,
                    r.decoded,
                    r.lost_not_converged,
                    r.lost_crc,
                    r.lost_erased,
                    r.rejected_header,
                    r.iterations as f64 / tried as f64,
                    r.iterations_max
                );
                states += 1;
                blocks += st.report.blocks as u64;
                decoded += st.report.decoded as u64;
                ref_cells += st.report.reference_cells as u64;
                ref_agree += st.report.reference_agreeing as u64;
                iters += st.report.iterations;
            }
        };
        for k in lo..hi {
            cap.read(k, &mut buf);
            let r = &cap.records[k];
            let input = FrameInput {
                index: r.index,
                ts: r.ts,
                dropped_before: r.dropped,
                luma: &buf,
                width: cap.w,
                height: cap.h,
            };
            let mut out = front.process(&input);
            let t = &out.times;
            let v = [
                t.locate_ms,
                t.header_ms,
                t.ruler_ms,
                t.register_ms,
                t.sample_ms,
                t.equalize_ms,
            ];
            for (s, x) in front_s.iter_mut().zip(v) {
                s.push(x);
            }
            front_tot.push(v.iter().sum());
            if out.locate_mode.is_full() {
                full_marker.push(t.locate_ms);
            } else {
                tracked_marker.push(t.locate_ms);
            }
            let t = Instant::now();
            let step = assembly.push_frame(&mut out, r.ts);
            asm.push(ms(t));
            run(step.jobs, &mut fp, &mut stage, &mut worker);
        }
        let jobs = assembly.flush();
        run(jobs, &mut fp, &mut stage, &mut worker);
        tracking = Some(front.tracking_stats());
    }
    if let Some(p) = &a.etats {
        std::fs::write(p, &etats).expect("écriture de --etats");
    }
    let tr = tracking.unwrap_or_default();
    let mut j = String::from("{\n");
    j += &format!(
        "\"capture\":\"{}\",\"frames\":[{lo},{hi}],\"repeat\":{},\"tracking\":{},\"register_every\":{},\n",
        a.capture.display().to_string().replace('\\', "/"),
        a.repeat,
        a.tracking,
        a.register_every
    );
    for (nm, s) in names.iter().zip(&front_s) {
        j += &format!("\"{nm}_ms\":{},\n", s.json());
    }
    j += &format!("\"marqueurs_suivis_ms\":{},\n", tracked_marker.json());
    j += &format!("\"marqueurs_complets_ms\":{},\n", full_marker.json());
    j += &format!("\"front_ms\":{},\n", front_tot.json());
    j += &format!("\"assemblage_ms\":{},\n", asm.json());
    j += &format!(
        "\"combinaison_etalonnage_desentrelacement_ms\":{},\n",
        prep.json()
    );
    j += &format!("\"etalonnage_ms\":{},\n", calib.json());
    j += &format!("\"desentrelacement_ms\":{},\n", deint.json());
    j += &format!("\"ldpc_memoire_gardee_ms\":{},\n", ldpc_kept.json());
    j += &format!("\"ldpc_memoire_neuve_ms\":{},\n", ldpc_fresh.json());
    j += &format!(
        "\"suivi\":{{\"suivies\":{},\"complete_non_verrouille\":{},\"complete_controle\":{},\"repli_perdu\":{},\"repli_incoherent\":{},\"controle_deplace\":{}}},\n",
        tr.tracked, tr.full_not_locked, tr.full_control, tr.full_lost, tr.full_incoherent, tr.control_moved
    );
    j += &format!(
        "\"etats\":{states},\"blocs\":{blocks},\"blocs_decodes\":{decoded},\"blocs_perdus\":{},\"cellules_reference\":{ref_cells},\"erreurs_dures_reference\":{},\"taux_erreur_reference\":{:.6},\"iterations_moyennes\":{:.4},\n",
        blocks - decoded,
        ref_cells - ref_agree,
        if ref_cells > 0 { (ref_cells - ref_agree) as f64 / ref_cells as f64 } else { 0.0 },
        if blocks > 0 { iters as f64 / blocks as f64 } else { 0.0 }
    );
    j += &format!("\"empreinte_blocs\":\"{fp:016x}\"\n}}\n");
    j
}

fn max_corner_diff(
    a: &[Option<MarkerDetection>; 4],
    b: &[Option<MarkerDetection>; 4],
) -> Option<f64> {
    let mut m = 0f64;
    for (x, y) in a.iter().zip(b) {
        match (x, y) {
            (Some(x), Some(y)) => {
                for (p, q) in x.corners.iter().zip(&y.corners) {
                    m = m.max((p.0 - q.0).abs()).max((p.1 - q.1).abs());
                }
            }
            (None, None) => {}
            _ => return None,
        }
    }
    Some(m)
}

fn markers(a: &Args) -> String {
    let mut cap = open(&a.capture);
    let n = cap.records.len();
    let (lo, hi) = (a.range.0.min(n), a.range.1.min(n));
    let mut locator = Locator::default();
    let mut tracker = MarkerTracker::new(TrackingOptions::enabled());
    let mut tl = Locator::default();
    let (mut full_ms, mut track_ms, mut track_only_ms, mut drift, mut diff) = (
        Series::default(),
        Series::default(),
        Series::default(),
        Series::default(),
        Series::default(),
    );
    let (mut frames, mut full4, mut mismatch_sets, mut nonzero) = (0u64, 0u64, 0u64, 0u64);
    let mut prev: Option<[Option<MarkerDetection>; 4]> = None;
    let mut buf = Vec::new();
    let mut k = lo;
    while k < hi {
        cap.read(k, &mut buf);
        let Some(sensor) = Sensor::new(&buf, cap.w, cap.h) else {
            k += a.stride.max(1);
            continue;
        };
        frames += 1;
        let t = Instant::now();
        locator.detect(&sensor);
        let full = select_markers(locator.candidates());
        full_ms.push(ms(t));
        let t = Instant::now();
        let (tracked, mode) = tracker.locate(&mut tl, &sensor);
        let dt = ms(t);
        track_ms.push(dt);
        if !mode.is_full() {
            track_only_ms.push(dt);
        }
        if full.iter().all(Option::is_some) {
            full4 += 1;
        }
        match max_corner_diff(&full, &tracked) {
            Some(d) => {
                diff.push(d);
                if d > 0.0 {
                    nonzero += 1;
                }
            }
            None => mismatch_sets += 1,
        }
        if let Some(p) = &prev {
            for (x, y) in full.iter().zip(p) {
                if let (Some(x), Some(y)) = (x, y) {
                    let (c, d) = (x.center(), y.center());
                    drift.push((c.0 - d.0).hypot(c.1 - d.1));
                }
            }
        }
        prev = (a.stride == 1).then_some(full);
        k += a.stride.max(1);
    }
    let st = tracker.stats();
    format!(
        "{{\n\"capture\":\"{}\",\"frames\":{frames},\"stride\":{},\"images_4_marqueurs\":{full4},\n\
         \"detection_complete_ms\":{},\n\"suivi_ms_toutes_images\":{},\n\"suivi_ms_images_suivies\":{},\n\
         \"ecart_coins_px\":{},\"images_ecart_non_nul\":{nonzero},\"images_ensembles_differents\":{mismatch_sets},\n\
         \"deplacement_marqueur_image_a_image_px\":{},\n\
         \"suivi\":{{\"suivies\":{},\"complete_non_verrouille\":{},\"complete_controle\":{},\"repli_perdu\":{},\"repli_incoherent\":{},\"controle_deplace\":{}}}\n}}\n",
        a.capture.display().to_string().replace('\\', "/"),
        a.stride,
        full_ms.json(),
        track_ms.json(),
        track_only_ms.json(),
        diff.json(),
        drift.json(),
        st.tracked,
        st.full_not_locked,
        st.full_control,
        st.full_lost,
        st.full_incoherent,
        st.control_moved
    )
}

fn main() {
    let a = args();
    let out = serial_scope(|| match a.cmd.as_str() {
        "stages" => stages(&a),
        "markers" => markers(&a),
        _ => {
            eprintln!("usage : ff1_rt stages|markers --capture DIR [--out F.json] [--tracking] [--register-every N] [--frames a..b] [--stride k] [--repeat R]");
            std::process::exit(64);
        }
    });
    match &a.out {
        Some(p) => {
            let mut f = File::create(p).expect("création de --out");
            f.write_all(out.as_bytes()).expect("écriture");
        }
        None => print!("{out}"),
    }
}
