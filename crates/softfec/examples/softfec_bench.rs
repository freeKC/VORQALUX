//! Banc de `vq-softfec` (SYNTHÉTIQUE : canal BI-AWGN simulé ; rien de physique).
//!
//! ```text
//! cargo run --release -p vq-softfec --example softfec_bench -- <commande> [options]
//!
//!   speed      --out DIR [--passes 5] [--n N]      débit sur UN fil : flottant, entier, bloc
//!   threshold  --out DIR [--n N] [--blocks A,B]    seuils BLER 1 % flottant / entier, perte en dB
//!   grid       --out DIR [--n N] [--blocks A,B]    passage à 1 % interpolé, IC bootstrap apparié
//!   floor      --out DIR [--n N] [--blocks A,B]    plancher apparié (+0,5 / +1 dB), McNemar, poids
//!   integrity  --out DIR [--n N] [--blocks A,B]    blocs faux arrêtés par le CRC / rendus bons
//!   degenerate --out DIR                           LLR nuls, saturés faux, moitié effacés
//!   tune       --out DIR [--n N]                   choix de l'échelle des LLR (graine de réglage)
//!   ff1        --out DIR [--blocks A,B] [--ids 0,1,2]
//!                                                  codes FF1 alignés contre LDPC(16128) : seuils, plancher
//!                                                  (ids 3 à 6, hauts rendements : plus le débit sur un fil)
//!   selftest                                       vecteurs figés du décodeur entier (arm64)
//! ```
//!
//! Chaque commande écrit un CSV dans `DIR` et un résumé sur la sortie standard. Les taux
//! d'erreur sont calculés en parallèle (rayon) et ne dépendent pas de la charge ; les débits sont
//! mesurés sur le fil appelant, médiane de `--passes` passes après une passe de chauffe, et
//! DÉPENDENT de la charge de la machine (à relever à part).
//!
//! Graines : réglage (`tune`) = `TUNE_SEED` ; mesures (`threshold`, `grid`, `floor`,
//! `integrity`) = graines distinctes, jamais utilisées pour régler quoi que ce soit ; débit =
//! `SPEED_SEED` (mêmes blocs que la crate d'essai du labo, `labref speed`).

use std::fmt::Write as _;
use std::path::PathBuf;
use std::time::Instant;

use rayon::prelude::*;
use vq_softfec::awgn::{biawgn_sigma_limit, esn0_db, sigma_shift_db, word_llr, zero_word_llr};
use vq_softfec::block::scramble_bit;
use vq_softfec::prng::{mix64, SplitMix};
use vq_softfec::{
    quantize_llr, BatchScratch, BlockBatchScratch, BlockCodec, BlockScratch, DecodeError,
    Ff1CodeSet, FloatMinSum, FloatScratch, IntMinSum, IntScratch, LdpcCode, BATCH, LLR_SCALE,
    STANDARD_CODES,
};

/// Seuils BI-AWGN revalidés publiés par le labo pour SON décodeur (CODES.md §4.1, σ et écart à
/// la limite en dB), dans l'ordre de `STANDARD_CODES`.
const LAB_SIGMA: [f64; 12] = [
    1.2078, 1.0542, 0.8282, 0.6681, 0.5950, 0.5231, 1.2715, 1.1099, 0.8841, 0.7067, 0.6281, 0.5507,
];
const LAB_GAP_DB: [f64; 12] = [
    2.16, 1.80, 1.45, 1.19, 1.12, 1.05, 1.72, 1.35, 0.88, 0.71, 0.65, 0.60,
];

const SPEED_SEED: u64 = 0x50F7_FEC0_5BEE_D001;
const TUNE_SEED: u64 = 0x50F7_FEC0_7E57_0001;
const EVAL_SEED: u64 = 0x50F7_FEC0_E7A1_0002;
const CHECK_SEED: u64 = 0x50F7_FEC0_C4EC_0003;
/// Graines ajoutées après la revue adverse (jamais utilisées pour régler quoi que ce soit ; la
/// première version d'`integrity` utilisait 0x50F7_FEC0_1A7E_0004).
const GRID_SEED: u64 = 0x50F7_FEC0_6A1D_0005;
const FLOOR_SEED: u64 = 0x50F7_FEC0_F100_0006;
const INTEGRITY2_SEED: u64 = 0x50F7_FEC0_1A7E_0007;
const TARGET: f64 = 0.01;

const FROZEN: &str = include_str!("../tests/vectors/int_decoder_vectors.txt");

#[derive(Clone, Copy, Debug)]
enum Dec {
    Float,
    Int { scale: f32 },
}

impl Dec {
    fn name(self) -> String {
        match self {
            Dec::Float => "flottant".into(),
            Dec::Int { scale } => format!("entier_s{scale}"),
        }
    }
}

#[derive(Default)]
struct Scr {
    f: FloatScratch,
    i: IntScratch,
    llr: Vec<f32>,
    q: Vec<i8>,
}

/// Décode le bloc `b` ramené au mot nul ; (succès, itérations, poids du mot de code faux vers
/// lequel le décodeur a convergé, 0 s'il n'y en a pas). Le décodage étant symétrique, le poids
/// d'un mot faux trouvé autour du mot nul est la distance entre deux mots de code.
fn decode_zero(
    code: &LdpcCode,
    dec: Dec,
    sigma: f64,
    seed: u64,
    b: u64,
    s: &mut Scr,
) -> (bool, u32, u32) {
    zero_word_llr(sigma, code.n(), seed, b, &mut s.llr);
    let (o, hard) = match dec {
        Dec::Float => {
            let o = FloatMinSum::default()
                .decode(code, &s.llr, &mut s.f)
                .expect("longueur");
            (o, &s.f.hard)
        }
        Dec::Int { scale } => {
            s.q.clear();
            s.q.extend(s.llr.iter().map(|&x| quantize_llr(x, scale)));
            let o = IntMinSum::default()
                .decode(code, &s.q, &mut s.i)
                .expect("longueur");
            (o, &s.i.hard)
        }
    };
    let weight: u32 = hard.iter().map(|&h| u32::from(h)).sum();
    let wrong = if o.converged { weight } else { 0 };
    (o.converged && weight == 0, o.iterations, wrong)
}

#[derive(Clone, Copy, Debug, Default)]
struct Point {
    blocks: u64,
    ok: u64,
    undetected: u64,
    iterations: u64,
}

impl Point {
    fn bler(&self) -> f64 {
        1.0 - self.ok as f64 / self.blocks.max(1) as f64
    }
}

fn run_point(code: &LdpcCode, dec: Dec, sigma: f64, blocks: u64, seed: u64) -> Point {
    let (ok, und, it) = (0..blocks)
        .into_par_iter()
        .map_init(Scr::default, |s, b| {
            let (ok, it, und) = decode_zero(code, dec, sigma, seed, b, s);
            (u64::from(ok), u64::from(und > 0), u64::from(it))
        })
        .reduce(|| (0, 0, 0), |a, b| (a.0 + b.0, a.1 + b.1, a.2 + b.2));
    Point {
        blocks,
        ok,
        undetected: und,
        iterations: it,
    }
}

/// Intervalle de Wilson à 95 % d'une proportion `x / n`.
fn wilson95(x: u64, n: u64) -> (f64, f64) {
    if n == 0 {
        return (0.0, 1.0);
    }
    let (z, nf) = (1.959_963_985, n as f64);
    let p = x as f64 / nf;
    let d = 1.0 + z * z / nf;
    let c = (p + z * z / (2.0 * nf)) / d;
    let h = z * (p * (1.0 - p) / nf + z * z / (4.0 * nf * nf)).sqrt() / d;
    ((c - h).max(0.0), (c + h).min(1.0))
}

/// Borne supérieure unilatérale à 95 % d'une proportion quand 0 événement est observé sur `n`.
fn zero_bound95(n: u64) -> f64 {
    if n == 0 {
        1.0
    } else {
        1.0 - 0.05f64.powf(1.0 / n as f64)
    }
}

struct Thr {
    sigma: f64,
    at: Point,
    check: Point,
    sigma_checked: f64,
    at_checked: Point,
}

/// Seuil à BLER ≤ 1 % : dichotomie géométrique à nombres aléatoires communs sur
/// [0,65 ; 1,0] × limite, puis revalidation à bruit indépendant (4 × plus de blocs) et recul par
/// pas de 0,5 % en σ (≈ 0,044 dB) jusqu'à la cible : même méthode que le labo (CODES.md §4).
fn threshold(code: &LdpcCode, dec: Dec, blocks: u64, seed: u64, check_seed: u64) -> Thr {
    let limit = biawgn_sigma_limit(code.rate());
    let (mut lo, mut hi) = (0.65 * limit, limit);
    let mut at = run_point(code, dec, lo, blocks, seed);
    while at.bler() > TARGET && lo > 0.05 {
        hi = lo;
        lo *= 0.8;
        at = run_point(code, dec, lo, blocks, seed);
    }
    for _ in 0..10 {
        let mid = (lo * hi).sqrt();
        let p = run_point(code, dec, mid, blocks, seed);
        if p.bler() <= TARGET {
            lo = mid;
            at = p;
        } else {
            hi = mid;
        }
    }
    let cb = 4 * blocks;
    let check = run_point(code, dec, lo, cb, check_seed);
    let (mut x, mut p) = (lo, check);
    for _ in 0..40 {
        if p.bler() <= TARGET {
            break;
        }
        x *= 0.995;
        p = run_point(code, dec, x, cb, check_seed);
    }
    Thr {
        sigma: lo,
        at,
        check,
        sigma_checked: if p.bler() <= TARGET { x } else { f64::NAN },
        at_checked: p,
    }
}

struct Args {
    cmd: String,
    out: PathBuf,
    passes: usize,
    n: Option<usize>,
    blocks: Option<(u64, u64)>,
    scale: f32,
    /// Identifiants des codes FF1 de la commande `ff1` (défaut 0, 1, 2).
    ids: Option<Vec<u8>>,
}

fn parse_args() -> Args {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let get = |k: &str| {
        a.iter()
            .position(|x| x == k)
            .and_then(|p| a.get(p + 1).cloned())
    };
    let blocks = get("--blocks").and_then(|s| {
        let (x, y) = s.split_once(',')?;
        Some((x.parse().ok()?, y.parse().ok()?))
    });
    Args {
        cmd: a.first().cloned().unwrap_or_default(),
        out: PathBuf::from(get("--out").unwrap_or_else(|| "softfec_bench_out".into())),
        passes: get("--passes").and_then(|s| s.parse().ok()).unwrap_or(5),
        n: get("--n").and_then(|s| s.parse().ok()),
        blocks,
        scale: get("--scale")
            .and_then(|s| s.parse().ok())
            .unwrap_or(LLR_SCALE),
        // Liste stricte : une valeur illisible arrête le banc (pas de CSV vide en silence).
        ids: get("--ids").map(|s| {
            s.split(',')
                .map(|x| {
                    x.trim().parse().unwrap_or_else(|_| {
                        eprintln!("--ids : identifiant illisible « {x} »");
                        std::process::exit(2)
                    })
                })
                .collect()
        }),
    }
}

fn codes(n: Option<usize>) -> Vec<(usize, LdpcCode)> {
    STANDARD_CODES
        .iter()
        .enumerate()
        .filter(|(_, c)| n.is_none_or(|x| x == c.0))
        .map(|(i, &(n, a, b))| (i, LdpcCode::standard(n, a, b).expect("code standard")))
        .collect()
}

fn write(args: &Args, name: &str, text: &str) {
    std::fs::create_dir_all(&args.out).expect("répertoire de sortie");
    let p = args.out.join(name);
    std::fs::write(&p, text).expect("écriture");
    println!("écrit : {}", p.display());
}

/// Nom du code pour un CSV : entre guillemets (il contient une virgule).
fn csv_name(code: &LdpcCode) -> String {
    format!("\"{}\"", code.name())
}

fn median(v: &mut [f64]) -> f64 {
    v.sort_by(|a, b| a.total_cmp(b));
    let n = v.len();
    if n % 2 == 1 {
        v[n / 2]
    } else {
        0.5 * (v[n / 2 - 1] + v[n / 2])
    }
}

fn cmd_speed(args: &Args) {
    let mut csv = String::from(
        "decoder,code,n,k,payload_bytes,point,sigma,esn0_db,blocks,passes,median_mbit_s,min_mbit_s,max_mbit_s,mean_iter,bler,median_kio_s_utiles\n",
    );
    for (i, code) in codes(args.n) {
        let n = code.n();
        let codec = BlockCodec::new(code.clone()).expect("codec");
        let payload = codec.payload_len();
        let blocks: u64 = if n <= 2016 { 512 } else { 64 };
        for (point, db) in [("seuil", 0.0), ("+1dB", 1.0), ("+3dB", 3.0)] {
            let sigma = sigma_shift_db(LAB_SIGMA[i], db);
            // Blocs ramenés au mot nul (mêmes blocs que `labref speed`).
            let data: Vec<Vec<f32>> = (0..blocks)
                .map(|b| {
                    let mut v = Vec::new();
                    zero_word_llr(sigma, n, SPEED_SEED, b, &mut v);
                    v
                })
                .collect();
            let qdata: Vec<Vec<i8>> = data
                .iter()
                .map(|v| v.iter().map(|&x| quantize_llr(x, args.scale)).collect())
                .collect();
            // Blocs complets : vraies charges utiles brouillées, même bruit.
            let mut rng = SplitMix::new(SPEED_SEED ^ 0xB10C);
            let bdata: Vec<(u64, Vec<i8>, Vec<u8>)> = (0..blocks)
                .map(|b| {
                    let payload: Vec<u8> = (0..payload).map(|_| rng.next_u64() as u8).collect();
                    let seed = rng.next_u64();
                    let bits = codec.encode(&payload, seed).expect("encodage");
                    let mut v = Vec::new();
                    word_llr(sigma, &bits, SPEED_SEED, b, &mut v);
                    (
                        seed,
                        v.iter().map(|&x| quantize_llr(x, args.scale)).collect(),
                        payload,
                    )
                })
                .collect();
            // Décodeurs mesurés EN ALTERNANCE (une passe de chacun à tour de rôle) : une
            // variation de charge de la machine les touche tous de la même façon.
            let names = [
                "flottant",
                "entier",
                "entier_lot8",
                "entier_lot16",
                "bloc",
                "bloc_lot16",
            ];
            let mut fs = FloatScratch::for_code(&code);
            let mut is = IntScratch::for_code(&code);
            let mut b8: BatchScratch<8> = BatchScratch::for_code(&code);
            let mut b16: BatchScratch<16> = BatchScratch::for_code(&code);
            let mut bs = BlockScratch::for_codec(&codec);
            let mut bbs = BlockBatchScratch::for_codec(&codec);
            let mut out = vec![0u8; payload];
            let mut outs = vec![0u8; payload * BATCH];
            let mut results = vec![Err(DecodeError::Erased); BATCH];
            let fdec = FloatMinSum::default();
            let idec = IntMinSum::default();
            let zero = |h: &[u8]| h.iter().all(|&x| x == 0);
            let mut pass = |d: usize| -> (u64, u64) {
                let (mut ok, mut it) = (0u64, 0u64);
                match d {
                    0 => {
                        for l in &data {
                            let o = fdec.decode(&code, l, &mut fs).expect("n");
                            ok += u64::from(o.converged && zero(&fs.hard));
                            it += u64::from(o.iterations);
                        }
                    }
                    1 => {
                        for l in &qdata {
                            let o = idec.decode(&code, l, &mut is).expect("n");
                            ok += u64::from(o.converged && zero(&is.hard));
                            it += u64::from(o.iterations);
                        }
                    }
                    2 => {
                        for ch in qdata.chunks(8) {
                            let refs: Vec<&[i8]> = ch.iter().map(Vec::as_slice).collect();
                            let o = idec.decode_batch(&code, &refs, &mut b8).expect("n");
                            for (j, o) in o.iter().enumerate().take(ch.len()) {
                                ok += u64::from(o.converged && zero(b8.hard(j)));
                                it += u64::from(o.iterations);
                            }
                        }
                    }
                    3 => {
                        for ch in qdata.chunks(16) {
                            let refs: Vec<&[i8]> = ch.iter().map(Vec::as_slice).collect();
                            let o = idec.decode_batch(&code, &refs, &mut b16).expect("n");
                            for (j, o) in o.iter().enumerate().take(ch.len()) {
                                ok += u64::from(o.converged && zero(b16.hard(j)));
                                it += u64::from(o.iterations);
                            }
                        }
                    }
                    4 => {
                        for (seed, l, p) in &bdata {
                            match codec.decode_into(l, *seed, &mut bs, &mut out) {
                                Ok(r) => {
                                    ok += u64::from(out == *p);
                                    it += u64::from(r.iterations);
                                }
                                Err(DecodeError::NotConverged { iterations })
                                | Err(DecodeError::CrcMismatch { iterations }) => {
                                    it += u64::from(iterations)
                                }
                                Err(_) => {}
                            }
                        }
                    }
                    _ => {
                        for ch in bdata.chunks(BATCH) {
                            let refs: Vec<&[i8]> = ch.iter().map(|x| x.1.as_slice()).collect();
                            let seeds: Vec<u64> = ch.iter().map(|x| x.0).collect();
                            let m = ch.len();
                            codec
                                .decode_batch_into(
                                    &refs,
                                    &seeds,
                                    &mut bbs,
                                    &mut outs[..m * payload],
                                    &mut results[..m],
                                )
                                .expect("lot");
                            for (j, r) in results[..m].iter().enumerate() {
                                match r {
                                    Ok(r) => {
                                        ok += u64::from(
                                            outs[j * payload..(j + 1) * payload] == ch[j].2[..],
                                        );
                                        it += u64::from(r.iterations);
                                    }
                                    Err(DecodeError::NotConverged { iterations })
                                    | Err(DecodeError::CrcMismatch { iterations }) => {
                                        it += u64::from(*iterations)
                                    }
                                    Err(_) => {}
                                }
                            }
                        }
                    }
                }
                (ok, it)
            };
            let nd = names.len();
            let mut it = vec![0u64; nd];
            let mut ok = vec![0u64; nd];
            for d in 0..nd {
                (ok[d], it[d]) = pass(d);
            }
            let mut rates = vec![Vec::with_capacity(args.passes); nd];
            for _ in 0..args.passes {
                for (d, r) in rates.iter_mut().enumerate() {
                    let t = Instant::now();
                    std::hint::black_box(pass(d));
                    r.push(blocks as f64 * n as f64 / t.elapsed().as_secs_f64() / 1e6);
                }
            }
            let mut line = format!("{:<18} {point:<6}", code.name());
            for d in 0..nd {
                let (mn, mx) = rates[d]
                    .iter()
                    .fold((f64::INFINITY, 0.0f64), |a, &r| (a.0.min(r), a.1.max(r)));
                let med = median(&mut rates[d]);
                let bler = 1.0 - ok[d] as f64 / blocks as f64;
                let kio = med * 1e6 / n as f64 * payload as f64 * (1.0 - bler) / 1024.0;
                let name = if d == 0 {
                    names[d].to_string()
                } else {
                    format!("{}_s{}", names[d], args.scale)
                };
                let _ = writeln!(
                    csv,
                    "{name},{},{n},{},{payload},{point},{sigma:.6},{:.3},{blocks},{},{med:.3},{mn:.3},{mx:.3},{:.2},{bler:.4},{kio:.1}",
                    csv_name(&code),
                    code.k(),
                    esn0_db(sigma),
                    args.passes,
                    it[d] as f64 / blocks as f64
                );
                let _ = write!(line, " {}={med:.2}", names[d]);
            }
            println!("{line} Mbit/s");
        }
    }
    write(args, "speed.csv", &csv);
}

fn cmd_tune(args: &Args) {
    let mut csv = String::from("code,decoder,sigma,blocks,errors,bler,mean_iter\n");
    let scales = [2.0f32, 3.0, 4.0, 6.0, 8.0];
    let mut totals = vec![0u64; scales.len() + 1];
    for (i, code) in codes(args.n) {
        let blocks = if code.n() <= 2016 { 4000 } else { 500 };
        let sigma = LAB_SIGMA[i];
        let mut line = format!("{:<18}", code.name());
        let decs: Vec<Dec> = std::iter::once(Dec::Float)
            .chain(scales.iter().map(|&s| Dec::Int { scale: s }))
            .collect();
        for (j, d) in decs.iter().enumerate() {
            let p = run_point(&code, *d, sigma, blocks, TUNE_SEED);
            let err = p.blocks - p.ok;
            totals[j] += err;
            let _ = write!(line, " {}={err}", d.name());
            let _ = writeln!(
                csv,
                "{},{},{sigma},{blocks},{err},{:.5},{:.2}",
                csv_name(&code),
                d.name(),
                p.bler(),
                p.iterations as f64 / blocks as f64
            );
        }
        println!("{line}");
    }
    println!(
        "totaux (blocs faux) : flottant {} ; entier {:?} pour les échelles {:?}",
        totals[0],
        &totals[1..],
        scales
    );
    write(args, "tune.csv", &csv);
}

fn cmd_threshold(args: &Args) {
    let mut csv = String::from(
        "code,n,k,decoder,blocks,sigma_thr,esn0_thr_db,sigma_limit,gap_db,bler_at,undetected_at,mean_iter_at,check_blocks,check_bler,check_ci_lo,check_ci_hi,check_undetected,sigma_checked,gap_checked_db,lab_sigma_checked,lab_gap_checked_db,bler_at_checked\n",
    );
    let mut summary = String::from(
        "code,sigma_float,sigma_int,loss_db_dichotomie,sigma_float_checked,sigma_int_checked,loss_db_revalide,int_vs_lab_gap_db\n",
    );
    for (i, code) in codes(args.n) {
        let (b2, b16) = args.blocks.unwrap_or((4000, 1000));
        let blocks = if code.n() <= 2016 { b2 } else { b16 };
        let limit = biawgn_sigma_limit(code.rate());
        let t0 = Instant::now();
        let mut res = Vec::new();
        for d in [Dec::Float, Dec::Int { scale: args.scale }] {
            let t = threshold(&code, d, blocks, EVAL_SEED, CHECK_SEED);
            let gap = 20.0 * (limit / t.sigma).log10();
            let gapc = 20.0 * (limit / t.sigma_checked).log10();
            let (lo, hi) = {
                let (a, b) = wilson95(t.check.ok, t.check.blocks);
                (1.0 - b, 1.0 - a)
            };
            let _ = writeln!(
                csv,
                "{},{},{},{},{blocks},{:.5},{:.3},{limit:.5},{gap:.3},{:.5},{},{:.2},{},{:.5},{lo:.5},{hi:.5},{},{:.5},{gapc:.3},{},{},{:.5}",
                csv_name(&code),
                code.n(),
                code.k(),
                d.name(),
                t.sigma,
                esn0_db(t.sigma),
                t.at.bler(),
                t.at.undetected,
                t.at.iterations as f64 / t.at.blocks.max(1) as f64,
                t.check.blocks,
                t.check.bler(),
                t.check.undetected,
                t.sigma_checked,
                LAB_SIGMA[i],
                LAB_GAP_DB[i],
                t.at_checked.bler()
            );
            println!(
                "{:<18} {:<12} σ {:.4} ({:+.2} dB de la limite)  revalidé σ {:.4} ({:.2} dB ; BLER indép. au seuil {:.4} [{lo:.4} ; {hi:.4}] sur {})  labo {:.2} dB",
                code.name(),
                d.name(),
                t.sigma,
                gap,
                t.sigma_checked,
                gapc,
                t.check.bler(),
                t.check.blocks,
                LAB_GAP_DB[i]
            );
            res.push(t);
        }
        let loss = 20.0 * (res[0].sigma / res[1].sigma).log10();
        let lossc = 20.0 * (res[0].sigma_checked / res[1].sigma_checked).log10();
        let gap_int = 20.0 * (limit / res[1].sigma_checked).log10();
        let _ = writeln!(
            summary,
            "{},{:.5},{:.5},{loss:.3},{:.5},{:.5},{lossc:.3},{:.3}",
            csv_name(&code),
            res[0].sigma,
            res[1].sigma,
            res[0].sigma_checked,
            res[1].sigma_checked,
            gap_int - LAB_GAP_DB[i]
        );
        println!(
            "{:<18} perte de l'entier : {loss:.3} dB (dichotomie, bruit commun), {lossc:.3} dB (revalidé)  [{:.0} s]",
            code.name(),
            t0.elapsed().as_secs_f64()
        );
    }
    write(args, "thresholds.csv", &csv);
    write(args, "losses.csv", &summary);
}

/// Décalages (dB d'Es/N0, positif = moins de bruit) de la grille de `grid` autour du σ publié
/// par le labo.
const GRID_DB: [f64; 9] = [-0.2, -0.15, -0.1, -0.05, 0.0, 0.05, 0.1, 0.15, 0.2];

/// Passage à BLER 1 % interpolé (log10 du BLER linéaire en dB) dans la grille ; `NaN` s'il
/// n'est pas encadré. Un point sans échec compte pour 0,5 échec (log défini).
fn crossing(fails: &[u64], blocks: u64) -> f64 {
    let p = |g: usize| (fails[g] as f64).max(0.5) / blocks as f64;
    if p(0) <= TARGET {
        return f64::NAN;
    }
    for g in 1..fails.len() {
        if p(g) <= TARGET {
            let (a, b) = (p(g - 1).log10(), p(g).log10());
            let t = (a - TARGET.log10()) / (a - b);
            return GRID_DB[g - 1] + t * (GRID_DB[g] - GRID_DB[g - 1]);
        }
    }
    f64::NAN
}

/// Percentiles 2,5 % et 97,5 % d'un échantillon (valeurs `NaN` écartées).
fn pct95(v: &mut Vec<f64>) -> (f64, f64) {
    v.retain(|x| !x.is_nan());
    if v.is_empty() {
        return (f64::NAN, f64::NAN);
    }
    v.sort_by(|a, b| a.total_cmp(b));
    let at = |q: f64| v[((q * (v.len() - 1) as f64).round() as usize).min(v.len() - 1)];
    (at(0.025), at(0.975))
}

/// Passage à BLER 1 % INTERPOLÉ des deux décodeurs sur les MÊMES blocs (nombres aléatoires
/// communs : le bruit du bloc `b` ne dépend que de `(seed, b)`) sur une grille de 9 points
/// autour du seuil du labo, avec IC à 95 % par bootstrap APPARIÉ sur les blocs (1 000
/// rééchantillonnages, même tirage de blocs pour les deux décodeurs) : écart à la limite de
/// chaque décodeur et perte de l'entier (différence appariée).
fn cmd_grid(args: &Args) {
    let mut pts = String::from(
        "code,decoder,offset_db,sigma,gap_db,blocks,failures,bler,bler_ci_lo,bler_ci_hi,wrong_codeword\n",
    );
    let mut sum = String::from(
        "code,n,k,blocks,gap_float_db,gap_float_lo,gap_float_hi,gap_int_db,gap_int_lo,gap_int_hi,loss_int_db,loss_lo,loss_hi,lab_gap_db,bootstrap,bootstrap_nan\n",
    );
    const G: usize = GRID_DB.len();
    for (i, code) in codes(args.n) {
        let t0 = Instant::now();
        let (b2, b16) = args.blocks.unwrap_or((30000, 4000));
        let blocks = if code.n() <= 2016 { b2 } else { b16 };
        let limit = biawgn_sigma_limit(code.rate());
        let sigmas: Vec<f64> = GRID_DB
            .iter()
            .map(|&d| sigma_shift_db(LAB_SIGMA[i], d))
            .collect();
        let seed = GRID_SEED ^ i as u64;
        let decs = [Dec::Float, Dec::Int { scale: args.scale }];
        // Masque par bloc : bit g = échec du flottant au point g, bit 16 + g = échec de l'entier ;
        // second masque : convergence vers un mot de code faux.
        let masks: Vec<(u32, u32)> = (0..blocks)
            .into_par_iter()
            .map_init(Scr::default, |s, b| {
                let (mut fail, mut wrong) = (0u32, 0u32);
                for (g, &sg) in sigmas.iter().enumerate() {
                    for (d, &dec) in decs.iter().enumerate() {
                        let (ok, _, w) = decode_zero(&code, dec, sg, seed, b, s);
                        fail |= u32::from(!ok) << (16 * d + g);
                        wrong |= u32::from(w > 0) << (16 * d + g);
                    }
                }
                (fail, wrong)
            })
            .collect();
        let count = |sel: &mut dyn Iterator<Item = usize>| {
            let mut c = [[0u64; G]; 2];
            for j in sel {
                let m = masks[j].0;
                for (d, cd) in c.iter_mut().enumerate() {
                    for (g, x) in cd.iter_mut().enumerate() {
                        *x += u64::from((m >> (16 * d + g)) & 1);
                    }
                }
            }
            c
        };
        let full = count(&mut (0..blocks as usize));
        let mut wrong = [[0u64; G]; 2];
        for &(_, w) in &masks {
            for (d, wd) in wrong.iter_mut().enumerate() {
                for (g, x) in wd.iter_mut().enumerate() {
                    *x += u64::from((w >> (16 * d + g)) & 1);
                }
            }
        }
        let gap0 = 20.0 * (limit / LAB_SIGMA[i]).log10();
        for (d, dec) in decs.iter().enumerate() {
            for g in 0..G {
                let (lo, hi) = wilson95(full[d][g], blocks);
                let _ = writeln!(
                    pts,
                    "{},{},{:+.2},{:.6},{:.4},{blocks},{},{:.6},{lo:.6},{hi:.6},{}",
                    csv_name(&code),
                    dec.name(),
                    GRID_DB[g],
                    sigmas[g],
                    gap0 + GRID_DB[g],
                    full[d][g],
                    full[d][g] as f64 / blocks as f64,
                    wrong[d][g]
                );
            }
        }
        let xf = crossing(&full[0], blocks);
        let xi = crossing(&full[1], blocks);
        // Bootstrap apparié.
        let boots = 1000;
        let mut rng = SplitMix::new(mix64(GRID_SEED ^ 0xB007 ^ i as u64));
        let (mut bf, mut bi, mut bl) = (Vec::new(), Vec::new(), Vec::new());
        for _ in 0..boots {
            let idx: Vec<usize> = (0..blocks)
                .map(|_| (rng.next_u64() % blocks) as usize)
                .collect();
            let c = count(&mut idx.into_iter());
            let (f, x) = (crossing(&c[0], blocks), crossing(&c[1], blocks));
            bf.push(f);
            bi.push(x);
            bl.push(x - f);
        }
        let nan = bl.iter().filter(|x| x.is_nan()).count();
        let (fl, fh) = pct95(&mut bf);
        let (il, ih) = pct95(&mut bi);
        let (ll, lh) = pct95(&mut bl);
        let _ = writeln!(
            sum,
            "{},{},{},{blocks},{:.4},{:.4},{:.4},{:.4},{:.4},{:.4},{:.4},{ll:.4},{lh:.4},{:.2},{boots},{nan}",
            csv_name(&code),
            code.n(),
            code.k(),
            gap0 + xf,
            gap0 + fl,
            gap0 + fh,
            gap0 + xi,
            gap0 + il,
            gap0 + ih,
            xi - xf,
            LAB_GAP_DB[i]
        );
        println!(
            "{:<18} {blocks} blocs : écart flottant {:.3} [{:.3} ; {:.3}] dB, entier {:.3} [{:.3} ; {:.3}] dB, perte {:+.3} [{ll:+.3} ; {lh:+.3}] dB (labo {:.2})  [{:.0} s]",
            code.name(),
            gap0 + xf,
            gap0 + fl,
            gap0 + fh,
            gap0 + xi,
            gap0 + il,
            gap0 + ih,
            xi - xf,
            LAB_GAP_DB[i],
            t0.elapsed().as_secs_f64()
        );
    }
    write(args, "grid_points.csv", &pts);
    write(args, "grid_summary.csv", &sum);
}

/// `ln C(n, k)`.
fn ln_choose(n: u64, k: u64) -> f64 {
    (1..=k).map(|j| ((n - k + j) as f64 / j as f64).ln()).sum()
}

/// p-valeur exacte bilatérale du test de McNemar (paires discordantes `b` et `c`).
fn mcnemar_p(b: u64, c: u64) -> f64 {
    let n = b + c;
    if n == 0 {
        return 1.0;
    }
    let k = b.min(c);
    let tail: f64 = (0..=k)
        .map(|j| (ln_choose(n, j) - n as f64 * std::f64::consts::LN_2).exp())
        .sum();
    (2.0 * tail).min(1.0)
}

/// Histogramme de poids « poids:nombre;… ».
fn weights_string(w: &std::collections::BTreeMap<u32, u64>) -> String {
    w.iter()
        .map(|(k, v)| format!("{k}:{v}"))
        .collect::<Vec<_>>()
        .join(";")
}

/// Plancher apparié : flottant et entier sur les MÊMES blocs (mot nul) à +0,5 et +1 dB du seuil
/// du labo ; échecs, paires discordantes et test exact de McNemar, convergences vers un mot de
/// code faux et leur poids (distance au mot émis).
fn cmd_floor(args: &Args) {
    use std::collections::BTreeMap;
    let mut csv = String::from(
        "code,point,sigma,blocks,float_fail,float_bler,float_ci_lo,float_ci_hi,int_fail,int_bler,int_ci_lo,int_ci_hi,float_only,int_only,mcnemar_p,float_wrong_codeword,int_wrong_codeword,float_wrong_weights,int_wrong_weights\n",
    );
    for (i, code) in codes(args.n) {
        let (b2, b16) = args.blocks.unwrap_or((200_000, 50_000));
        let blocks = if code.n() <= 2016 { b2 } else { b16 };
        for (point, db) in [("+0.5dB", 0.5), ("+1dB", 1.0)] {
            let t0 = Instant::now();
            let sigma = sigma_shift_db(LAB_SIGMA[i], db);
            let seed = FLOOR_SEED ^ (i as u64) ^ (((db * 10.0) as u64) << 32);
            let res: Vec<(bool, u32, bool, u32)> = (0..blocks)
                .into_par_iter()
                .map_init(Scr::default, |s, b| {
                    let (okf, _, wf) = decode_zero(&code, Dec::Float, sigma, seed, b, s);
                    let (oki, _, wi) =
                        decode_zero(&code, Dec::Int { scale: args.scale }, sigma, seed, b, s);
                    (!okf, wf, !oki, wi)
                })
                .collect();
            let ff = res.iter().filter(|r| r.0).count() as u64;
            let fi = res.iter().filter(|r| r.2).count() as u64;
            let f_only = res.iter().filter(|r| r.0 && !r.2).count() as u64;
            let i_only = res.iter().filter(|r| !r.0 && r.2).count() as u64;
            let (mut wf, mut wi) = (BTreeMap::new(), BTreeMap::new());
            for r in &res {
                if r.1 > 0 {
                    *wf.entry(r.1).or_insert(0u64) += 1;
                }
                if r.3 > 0 {
                    *wi.entry(r.3).or_insert(0u64) += 1;
                }
            }
            let (fl, fh) = wilson95(ff, blocks);
            let (il, ih) = wilson95(fi, blocks);
            let p = mcnemar_p(f_only, i_only);
            let (nwf, nwi): (u64, u64) = (wf.values().sum(), wi.values().sum());
            let _ = writeln!(
                csv,
                "{},{point},{sigma:.6},{blocks},{ff},{:.3e},{fl:.3e},{fh:.3e},{fi},{:.3e},{il:.3e},{ih:.3e},{f_only},{i_only},{p:.4},{nwf},{nwi},{},{}",
                csv_name(&code),
                ff as f64 / blocks as f64,
                fi as f64 / blocks as f64,
                weights_string(&wf),
                weights_string(&wi)
            );
            println!(
                "{:<18} {point:<7} {blocks} blocs : flottant {ff} échecs, entier {fi} ; discordants {f_only} / {i_only} (McNemar p = {p:.3}) ; mots faux {nwf} / {nwi} poids [{}] / [{}]  [{:.0} s]",
                code.name(),
                weights_string(&wf),
                weights_string(&wi),
                t0.elapsed().as_secs_f64()
            );
        }
    }
    write(args, "floor.csv", &csv);
}

/// Issue d'un bloc complet.
#[derive(Default, Clone)]
struct Tally {
    blocks: u64,
    ok: u64,
    ok_wrong: u64,
    not_converged: u64,
    crc_rejected: u64,
    erased: u64,
    other: u64,
    /// Poids (distance au mot de code émis) des mots faux à syndrome nul → nombre.
    wrong_weights: std::collections::BTreeMap<u32, u64>,
}

impl Tally {
    fn add(&mut self, o: &Tally) {
        self.blocks += o.blocks;
        self.ok += o.ok;
        self.ok_wrong += o.ok_wrong;
        self.not_converged += o.not_converged;
        self.crc_rejected += o.crc_rejected;
        self.erased += o.erased;
        self.other += o.other;
        for (&w, &c) in &o.wrong_weights {
            *self.wrong_weights.entry(w).or_insert(0) += c;
        }
    }

    /// Blocs dont le syndrome est nul sur un mot FAUX (arrêtés par le CRC ou rendus faux).
    fn wrong_codewords(&self) -> u64 {
        self.crc_rejected + self.ok_wrong
    }
}

fn block_tally(codec: &BlockCodec, sigma: f64, blocks: u64, seed: u64, scale: f32) -> Tally {
    let p = codec.payload_len();
    (0..blocks)
        .into_par_iter()
        .map_init(
            || {
                (
                    BlockScratch::for_codec(codec),
                    Vec::new(),
                    Vec::new(),
                    vec![0u8; p],
                )
            },
            |(bs, llr, q, out), b| {
                let mut rng = SplitMix::new(mix64(seed ^ mix64(b ^ 0xDA7A)));
                let payload: Vec<u8> = (0..p).map(|_| rng.next_u64() as u8).collect();
                let sseed = rng.next_u64();
                let bits = codec.encode(&payload, sseed).expect("encodage");
                word_llr(sigma, &bits, seed, b, llr);
                q.clear();
                q.extend(llr.iter().map(|&x| quantize_llr(x, scale)));
                let mut t = Tally {
                    blocks: 1,
                    ..Tally::default()
                };
                let r = codec.decode_into(q, sseed, bs, out);
                match r {
                    Ok(_) if *out == payload => t.ok = 1,
                    Ok(_) => t.ok_wrong = 1,
                    Err(DecodeError::NotConverged { .. }) => t.not_converged = 1,
                    Err(DecodeError::CrcMismatch { .. }) => t.crc_rejected = 1,
                    Err(DecodeError::Erased) => t.erased = 1,
                    Err(_) => t.other = 1,
                }
                if t.wrong_codewords() > 0 {
                    // Distance entre le mot de code décodé (débrouillé) et le mot émis.
                    let w = bs
                        .hard()
                        .iter()
                        .zip(&bits)
                        .enumerate()
                        .filter(|&(i, (&h, &x))| h != x ^ scramble_bit(sseed, i))
                        .count() as u32;
                    t.wrong_weights.insert(w, 1);
                }
                t
            },
        )
        .reduce(Tally::default, |mut a, b| {
            a.add(&b);
            a
        })
}

/// Intégrité des blocs complets (vraies charges, brouillage, CRC) : par code et par point,
/// blocs justes, non convergés, convergés vers un mot de code FAUX (syndrome nul) et arrêtés
/// par le CRC, rendus faux ; poids des mots faux ; bornes à 95 % PAR POINT du taux de blocs
/// rendus faux, et borne CONDITIONNELLE P(CRC juste | mot faux à syndrome nul) sur les mots faux
/// effectivement rencontrés. Points : seuil du labo −1 dB (2 016 bits seulement : en 16 128
/// bits presque aucun bloc n'y converge), −0,25 dB, seuil, +0,5 dB, +1 dB.
fn cmd_integrity(args: &Args) {
    let mut csv = String::from(
        "code,point,sigma,blocks,ok,ok_wrong,not_converged,crc_rejected,erased,other,bler,bler_ci_lo,bler_ci_hi,wrong_codeword_rate,wrong_ci_lo,wrong_ci_hi,ok_wrong_bound95,crc_pass_given_wrong_bound95,calc_ok_wrong_rate,wrong_weights\n",
    );
    let mut totals: [Tally; 2] = Default::default();
    for (i, code) in codes(args.n) {
        let codec = BlockCodec::new(code.clone()).expect("codec");
        let (b2, b16) = args.blocks.unwrap_or((50_000, 20_000));
        let short = code.n() <= 2016;
        let blocks = if short { b2 } else { b16 };
        let points: &[(&str, f64)] = if short {
            &[
                ("seuil_labo-1dB", -1.0),
                ("seuil_labo-0.25dB", -0.25),
                ("seuil_labo", 0.0),
                ("seuil_labo+0.5dB", 0.5),
                ("seuil_labo+1dB", 1.0),
            ]
        } else {
            &[
                ("seuil_labo-0.25dB", -0.25),
                ("seuil_labo", 0.0),
                ("seuil_labo+0.5dB", 0.5),
                ("seuil_labo+1dB", 1.0),
            ]
        };
        for (pi, &(point, db)) in points.iter().enumerate() {
            let t0 = Instant::now();
            let sigma = sigma_shift_db(LAB_SIGMA[i], db);
            let seed = INTEGRITY2_SEED ^ (i as u64) ^ ((pi as u64) << 40);
            let t = block_tally(&codec, sigma, blocks, seed, args.scale);
            totals[usize::from(!short)].add(&t);
            let (bl, bh) = {
                let (a, b) = wilson95(t.ok, t.blocks);
                (1.0 - b, 1.0 - a)
            };
            let (wl, wh) = wilson95(t.wrong_codewords(), t.blocks);
            let wrong_rate = t.wrong_codewords() as f64 / t.blocks as f64;
            let _ = writeln!(
                csv,
                "{},{point},{sigma:.5},{},{},{},{},{},{},{},{:.5},{bl:.5},{bh:.5},{wrong_rate:.3e},{wl:.3e},{wh:.3e},{:.3e},{:.3e},{:.3e},{}",
                csv_name(&code),
                t.blocks,
                t.ok,
                t.ok_wrong,
                t.not_converged,
                t.crc_rejected,
                t.erased,
                t.other,
                1.0 - t.ok as f64 / t.blocks as f64,
                zero_bound95(t.blocks),
                zero_bound95(t.wrong_codewords()),
                wrong_rate * 2f64.powi(-32),
                weights_string(&t.wrong_weights)
            );
            println!(
                "{:<18} {point:<18} {} blocs : bons {} ; FAUX RENDUS BONS {} ; non convergés {} ; mots faux arrêtés par le CRC {} (poids [{}]) ; effacés {}  [{:.0} s]",
                code.name(),
                t.blocks,
                t.ok,
                t.ok_wrong,
                t.not_converged,
                t.crc_rejected,
                weights_string(&t.wrong_weights),
                t.erased,
                t0.elapsed().as_secs_f64()
            );
        }
    }
    for (label, t) in ["TOTAL_2016", "TOTAL_16128"].iter().zip(&totals) {
        if t.blocks == 0 {
            continue;
        }
        println!(
            "{label} : {} blocs, {} mots faux à syndrome nul (CRC arrêtés {}), {} rendus faux ; P(CRC juste | mot faux) < {:.3e} (borne à 95 %, {} mots faux)",
            t.blocks,
            t.wrong_codewords(),
            t.crc_rejected,
            t.ok_wrong,
            zero_bound95(t.wrong_codewords()),
            t.wrong_codewords()
        );
        let _ = writeln!(
            csv,
            "{label},,,{},{},{},{},{},{},{},,,,,,,{:.3e},{:.3e},,{}",
            t.blocks,
            t.ok,
            t.ok_wrong,
            t.not_converged,
            t.crc_rejected,
            t.erased,
            t.other,
            zero_bound95(t.blocks),
            zero_bound95(t.wrong_codewords()),
            weights_string(&t.wrong_weights)
        );
    }
    write(args, "integrity.csv", &csv);
}

fn outcome_name(r: &Result<Vec<u8>, DecodeError>, payload: &[u8]) -> String {
    match r {
        Ok(p) if p == payload => "ok".into(),
        Ok(_) => "FAUX_RENDU_BON".into(),
        Err(DecodeError::Erased) => "effacé".into(),
        Err(DecodeError::NotConverged { iterations }) => format!("non_convergé({iterations})"),
        Err(DecodeError::CrcMismatch { iterations }) => format!("crc_faux({iterations})"),
        Err(DecodeError::InvalidLength { .. }) => "longueur".into(),
    }
}

fn cmd_degenerate(args: &Args) {
    let mut csv = String::from("code,case,outcome\n");
    for (_, code) in codes(args.n) {
        let codec = BlockCodec::new(code.clone()).expect("codec");
        let mut bs = BlockScratch::for_codec(&codec);
        let p = codec.payload_len();
        let mut rng = SplitMix::new(0xDE6E);
        let payload: Vec<u8> = (0..p).map(|_| rng.next_u64() as u8).collect();
        let seed = rng.next_u64();
        let bits = codec.encode(&payload, seed).expect("encodage");
        let n = code.n();
        let sure = |t: u8| if t == 0 { 32i8 } else { -32 };
        let cases: Vec<(&str, Vec<i8>)> = vec![
            ("tous_nuls", vec![0; n]),
            (
                "tous_satures_faux",
                bits.iter()
                    .map(|&t| if t == 0 { -127 } else { 127 })
                    .collect(),
            ),
            (
                "tous_satures_justes",
                bits.iter()
                    .map(|&t| if t == 0 { 127 } else { -127 })
                    .collect(),
            ),
            (
                "moitie_effacee_alternee",
                bits.iter()
                    .enumerate()
                    .map(|(i, &t)| if i % 2 == 0 { 0 } else { sure(t) })
                    .collect(),
            ),
            (
                "premiere_moitie_effacee",
                bits.iter()
                    .enumerate()
                    .map(|(i, &t)| if i < n / 2 { 0 } else { sure(t) })
                    .collect(),
            ),
            (
                "seconde_moitie_effacee",
                bits.iter()
                    .enumerate()
                    .map(|(i, &t)| if i >= n / 2 { 0 } else { sure(t) })
                    .collect(),
            ),
            ("tous_a_plus_127", vec![127; n]),
            ("tous_a_moins_128", vec![-128; n]),
        ];
        let mut line = format!("{:<18}", code.name());
        for (name, llr) in &cases {
            let r = codec.decode(llr, seed, &mut bs);
            let o = outcome_name(&r, &payload);
            let _ = write!(line, " {name}={o}");
            let _ = writeln!(csv, "{},{name},{o}", csv_name(&code));
        }
        let r = codec.decode(&vec![0i8; n - 1], seed, &mut bs);
        let _ = writeln!(
            csv,
            "{},longueur_fausse,{}",
            csv_name(&code),
            outcome_name(&r, &payload)
        );
        println!("{line}");
    }
    write(args, "degenerate.csv", &csv);
}

/// Code FF1 et sa référence LDPC(16128, ·) de même rendement (`None` : aucune).
type Ff1Pair = (u8, Option<(usize, u32, u32)>);

/// Graine des mesures des codes FF1 (lot L3 de l'ADR 0012), jamais utilisée pour régler quoi que
/// ce soit.
const FF1_SEED: u64 = 0x50F7_FEC0_FF10_0008;

/// Codes FF1 à charge alignée (ADR 0012 D4) contre les LDPC(16128) de même rendement
/// (SYNTHÉTIQUE, BI-AWGN) : seuil à BLER 1 % (méthode de `threshold`) du flottant et de
/// l'entier, puis plancher apparié à +0,5 et +1 dB du seuil flottant de chaque code (mêmes
/// blocs pour les deux décodeurs ; mots faux à syndrome nul comptés).
///
/// Lot « hauts rendements » : `--ids 3,4,5,6` (3 décidé depuis le 2026-12-03, 4 à 6
/// expérimentaux ; 4/5 n'a pas de référence
/// LDPC(16128), 16 128 n'étant pas divisible par 5) ; pour ces codes, débit sur UN fil
/// (`entier_lot16`, `bloc_lot16`) au seuil flottant et à +1 dB (`ff1_speed.csv`).
fn cmd_ff1(args: &Args) {
    let (b_thr, b_floor) = args.blocks.unwrap_or((2000, 10000));
    let all: [Ff1Pair; 7] = [
        (0, Some((16128, 1, 3))),
        (1, Some((16128, 1, 2))),
        (2, Some((16128, 4, 7))),
        (3, Some((16128, 2, 3))),
        (4, Some((16128, 3, 4))),
        (5, None),
        (6, Some((16128, 5, 6))),
    ];
    let ids = args.ids.clone().unwrap_or_else(|| vec![0, 1, 2]);
    if let Some(x) = ids.iter().find(|&&i| !all.iter().any(|p| p.0 == i)) {
        eprintln!("--ids : identifiant de code FF1 inconnu {x} (connus : 0 à 6)");
        std::process::exit(2);
    }
    let pairs: Vec<Ff1Pair> = all.iter().copied().filter(|p| ids.contains(&p.0)).collect();
    // Débit mesuré code par code : seulement pour les codes du lot « hauts rendements »
    // (id ≥ 3 ; 3 décidé depuis le 2026-12-03, 4 à 6 expérimentaux).
    let with_speed = ids.iter().any(|&i| i >= 3);
    let mut speed_csv = String::from(
        "code,role,point,sigma,decoder,blocks,passes,median_mbit_s,min_mbit_s,max_mbit_s,mean_iter,bler,median_kio_s_utiles\n",
    );
    let mut thr_csv = String::from(
        "code,role,n,k,rate,decoder,blocks,sigma_1pct,esn0_db,gap_to_limit_db,bler_at,iter_at,sigma_checked,bler_checked,blocks_checked\n",
    );
    let mut floor_csv = String::from(
        "code,role,decoder,offset_db_from_float_threshold,sigma,blocks,failures,bler,bler_ci_lo,bler_ci_hi,wrong_codeword,mean_iter\n",
    );
    for (id, refc) in pairs {
        let aligned = LdpcCode::ff1_in(id, Ff1CodeSet::WithExperimental).expect("code FF1");
        let reference = refc.map(|(n16, a, b)| LdpcCode::standard(n16, a, b).expect("référence"));
        let mut roles = vec![("aligne", &aligned)];
        if let Some(r) = &reference {
            roles.push(("reference_16128", r));
        }
        for (role, code) in roles {
            let t0 = Instant::now();
            let limit = biawgn_sigma_limit(code.rate());
            let seed = mix64(FF1_SEED ^ ((code.n() as u64) << 20) ^ code.k() as u64);
            let mut float_sigma = f64::NAN;
            for dec in [Dec::Float, Dec::Int { scale: args.scale }] {
                let th = threshold(code, dec, b_thr, seed, seed ^ 0xC4EC);
                if matches!(dec, Dec::Float) {
                    float_sigma = th.sigma;
                }
                let _ = writeln!(
                    thr_csv,
                    "{},{role},{},{},{:.6},{},{b_thr},{:.6},{:.4},{:.4},{:.5},{:.2},{:.6},{:.5},{}",
                    csv_name(code),
                    code.n(),
                    code.k(),
                    code.rate(),
                    dec.name(),
                    th.sigma,
                    esn0_db(th.sigma),
                    20.0 * (limit / th.sigma).log10(),
                    th.at.bler(),
                    th.at.iterations as f64 / th.at.blocks.max(1) as f64,
                    th.sigma_checked,
                    th.at_checked.bler(),
                    th.at_checked.blocks
                );
                println!(
                    "{:<18} {role:<16} {:<12} seuil σ {:.4} ({:.3} dB de la limite), revalidé {:.4}",
                    code.name(),
                    dec.name(),
                    th.sigma,
                    20.0 * (limit / th.sigma).log10(),
                    th.sigma_checked
                );
            }
            for off in [0.5, 1.0] {
                let sigma = sigma_shift_db(float_sigma, off);
                for dec in [Dec::Float, Dec::Int { scale: args.scale }] {
                    let p = run_point(code, dec, sigma, b_floor, seed ^ 0xF100);
                    let fails = p.blocks - p.ok;
                    let (lo, hi) = wilson95(fails, p.blocks);
                    let _ = writeln!(
                        floor_csv,
                        "{},{role},{},{off:+.1},{sigma:.6},{},{fails},{:.6},{lo:.6},{hi:.6},{},{:.2}",
                        csv_name(code),
                        dec.name(),
                        p.blocks,
                        p.bler(),
                        p.undetected,
                        p.iterations as f64 / p.blocks.max(1) as f64
                    );
                    println!(
                        "{:<18} {role:<16} {:<12} +{off:.1} dB : {fails} / {} échecs, {} mots faux",
                        code.name(),
                        dec.name(),
                        p.blocks,
                        p.undetected
                    );
                }
            }
            if id >= 3 {
                for (point, off) in [("seuil_flottant", 0.0), ("+1dB", 1.0)] {
                    let sigma = sigma_shift_db(float_sigma, off);
                    ff1_speed(args, code, role, point, sigma, &mut speed_csv);
                }
            }
            eprintln!("{} : {:.1} s", code.name(), t0.elapsed().as_secs_f64());
        }
    }
    write(args, "ff1_thresholds.csv", &thr_csv);
    write(args, "ff1_floor.csv", &floor_csv);
    if with_speed {
        write(args, "ff1_speed.csv", &speed_csv);
    }
}

/// Débit sur UN fil (le fil appelant) du cœur `entier_lot16` et du chemin produit `bloc_lot16`
/// (débrouillage et CRC compris), mêmes blocs que `speed` (graine `SPEED_SEED`, 64 blocs),
/// mesurés en alternance, médiane de `--passes` passes après une passe de chauffe. DÉPEND de la
/// charge de la machine.
fn ff1_speed(args: &Args, code: &LdpcCode, role: &str, point: &str, sigma: f64, csv: &mut String) {
    let n = code.n();
    let codec = BlockCodec::new(code.clone()).expect("codec");
    let payload = codec.payload_len();
    let blocks: u64 = 64;
    let qdata: Vec<Vec<i8>> = (0..blocks)
        .map(|b| {
            let mut v = Vec::new();
            zero_word_llr(sigma, n, SPEED_SEED, b, &mut v);
            v.iter().map(|&x| quantize_llr(x, args.scale)).collect()
        })
        .collect();
    let mut rng = SplitMix::new(SPEED_SEED ^ 0xB10C);
    let bdata: Vec<(u64, Vec<i8>, Vec<u8>)> = (0..blocks)
        .map(|b| {
            let pl: Vec<u8> = (0..payload).map(|_| rng.next_u64() as u8).collect();
            let seed = rng.next_u64();
            let bits = codec.encode(&pl, seed).expect("encodage");
            let mut v = Vec::new();
            word_llr(sigma, &bits, SPEED_SEED, b, &mut v);
            (
                seed,
                v.iter().map(|&x| quantize_llr(x, args.scale)).collect(),
                pl,
            )
        })
        .collect();
    let idec = IntMinSum::default();
    let mut b16: BatchScratch<16> = BatchScratch::for_code(code);
    let mut bbs = BlockBatchScratch::for_codec(&codec);
    let mut outs = vec![0u8; payload * BATCH];
    let mut results = vec![Err(DecodeError::Erased); BATCH];
    let mut pass = |d: usize| -> (u64, u64) {
        let (mut ok, mut it) = (0u64, 0u64);
        if d == 0 {
            for ch in qdata.chunks(16) {
                let refs: Vec<&[i8]> = ch.iter().map(Vec::as_slice).collect();
                let o = idec.decode_batch(code, &refs, &mut b16).expect("n");
                for (j, o) in o.iter().enumerate().take(ch.len()) {
                    ok += u64::from(o.converged && b16.hard(j).iter().all(|&x| x == 0));
                    it += u64::from(o.iterations);
                }
            }
        } else {
            for ch in bdata.chunks(BATCH) {
                let refs: Vec<&[i8]> = ch.iter().map(|x| x.1.as_slice()).collect();
                let seeds: Vec<u64> = ch.iter().map(|x| x.0).collect();
                let m = ch.len();
                codec
                    .decode_batch_into(
                        &refs,
                        &seeds,
                        &mut bbs,
                        &mut outs[..m * payload],
                        &mut results[..m],
                    )
                    .expect("lot");
                for (j, r) in results[..m].iter().enumerate() {
                    match r {
                        Ok(r) => {
                            ok += u64::from(outs[j * payload..(j + 1) * payload] == ch[j].2[..]);
                            it += u64::from(r.iterations);
                        }
                        Err(DecodeError::NotConverged { iterations })
                        | Err(DecodeError::CrcMismatch { iterations }) => {
                            it += u64::from(*iterations)
                        }
                        Err(_) => {}
                    }
                }
            }
        }
        (ok, it)
    };
    let names = ["entier_lot16", "bloc_lot16"];
    let mut ok = [0u64; 2];
    let mut it = [0u64; 2];
    for d in 0..2 {
        (ok[d], it[d]) = pass(d);
    }
    let mut rates: [Vec<f64>; 2] = [
        Vec::with_capacity(args.passes),
        Vec::with_capacity(args.passes),
    ];
    for _ in 0..args.passes {
        for (d, r) in rates.iter_mut().enumerate() {
            let t = Instant::now();
            std::hint::black_box(pass(d));
            r.push(blocks as f64 * n as f64 / t.elapsed().as_secs_f64() / 1e6);
        }
    }
    for d in 0..2 {
        let (mn, mx) = rates[d]
            .iter()
            .fold((f64::INFINITY, 0.0f64), |a, &r| (a.0.min(r), a.1.max(r)));
        let med = median(&mut rates[d]);
        let bler = 1.0 - ok[d] as f64 / blocks as f64;
        let kio = med * 1e6 / n as f64 * payload as f64 * (1.0 - bler) / 1024.0;
        let _ = writeln!(
            csv,
            "{},{role},{point},{sigma:.6},{}_s{},{blocks},{},{med:.3},{mn:.3},{mx:.3},{:.2},{bler:.4},{kio:.1}",
            csv_name(code),
            names[d],
            args.scale,
            args.passes,
            it[d] as f64 / blocks as f64
        );
        println!(
            "{:<18} {role:<16} {point:<15} {:<14} {med:8.2} Mbit/s codés (min {mn:.2}, max {mx:.2}), {:.2} itérations, BLER {bler:.3}",
            code.name(),
            names[d],
            it[d] as f64 / blocks as f64
        );
    }
}

fn main() {
    let args = parse_args();
    let t = Instant::now();
    match args.cmd.as_str() {
        "speed" => cmd_speed(&args),
        "ff1" => cmd_ff1(&args),
        "tune" => cmd_tune(&args),
        "threshold" => cmd_threshold(&args),
        "grid" => cmd_grid(&args),
        "floor" => cmd_floor(&args),
        "integrity" => cmd_integrity(&args),
        "degenerate" => cmd_degenerate(&args),
        "selftest" => match vq_softfec::selftest::check_int_vectors(FROZEN) {
            Ok(k) => println!(
                "selftest PASS : {k} cas du décodeur entier identiques aux vecteurs figés ({}, {})",
                std::env::consts::ARCH,
                std::env::consts::OS
            ),
            Err(e) => {
                println!("selftest FAIL ({}) :\n{e}", std::env::consts::ARCH);
                std::process::exit(1);
            }
        },
        _ => {
            eprintln!(
                "usage : softfec_bench speed|threshold|grid|floor|integrity|degenerate|tune|ff1|selftest [--out DIR] [--passes P] [--n N] [--blocks A,B] [--scale S]"
            );
            std::process::exit(2);
        }
    }
    println!("durée : {:.1} s", t.elapsed().as_secs_f64());
}
