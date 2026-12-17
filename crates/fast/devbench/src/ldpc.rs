//! Commande `ldpc` : débit du décodeur entier `BlockCodec` par lots de 16 (chemin du produit :
//! débrouillage et CRC compris) sur des mots SYNTHÉTIQUES (BI-AWGN) au voisinage du seuil et à
//! +1 dB, par code décidé (0 à 3), sur 1 et 2 fils épinglés (ou plus, `--threads`), avec un ou
//! plusieurs plafonds d'itérations (`--max-iter`, paramètre de la dégradation graduée de D6).
//!
//! Bruit PORTABLE (`SplitMix::gaussian_portable`, opérations IEEE de base seulement) : les LLR
//! d'entrée sont identiques bit à bit sur PC et sur téléphone, donc aussi les itérations et les
//! issues du décodeur entier ; `empreinte` le vérifie (même valeur attendue partout). La gaussienne
//! d'Irwin-Hall (queues tronquées à ± 6 σ) n'est pas celle des seuils publiés (Box-Muller) : le
//! BLER relevé ici n'est PAS une mesure de seuil, seulement le contexte du débit.
//!
//! σ des points (SIMULATION publiée, seuil flottant à 1 % de BLER, `softfec_bench ff1`) :
//! `research/reports/data/ff1_L3/softfec_ff1_thresholds.csv` (codes 0 à 2) et
//! `research/reports/data/ff1_hauts_rendements/softfec_hr_thresholds.csv` (code 3).

use std::sync::Barrier;
use std::time::Instant;

use serde_json::{json, Value};
use vq_fast::ff1::{Ff1CodeSet, Ff1Format};
use vq_softfec::awgn::sigma_shift_db;
use vq_softfec::prng::SplitMix;
use vq_softfec::{
    quantize_llr, BlockBatchScratch, BlockCodec, DecodeError, DecodeReport, IntMinSum, LdpcCode,
    BATCH, LLR_SCALE,
};

use crate::sys::{self, Affinity, Topology};
use crate::util::{Fingerprint, Summary};

/// Seuil flottant (σ à 1 % de BLER) des codes décidés.
pub const THRESHOLDS: [(u8, f64); 4] = [(0, 1.116281), (1, 0.884705), (2, 0.797890), (3, 0.710075)];

/// Réglages.
#[derive(Clone, Debug)]
pub struct LdpcOpts {
    /// Codes.
    pub codes: Vec<u8>,
    /// Affinité.
    pub affinity: Affinity,
    /// Nombres de fils.
    pub threads: Vec<usize>,
    /// Blocs par passe (multiple de 16 conseillé).
    pub blocks: usize,
    /// Passes mesurées (après une passe de chauffe).
    pub passes: usize,
    /// Plafonds d'itérations.
    pub max_iters: Vec<u32>,
    /// Budget (s) : plus de nouveau point au-delà.
    pub budget_s: f64,
}

/// Issue d'un fil : durées des passes (s), blocs justes, itérations, issues par bloc, échec
/// d'épinglage, passes finies sur un autre cœur que celui visé.
type ThreadOutcome = (Vec<f64>, u64, u64, Vec<u32>, Option<String>, u64);

struct Word {
    seed: u64,
    llr: Vec<i8>,
    payload: Vec<u8>,
}

fn words(codec: &BlockCodec, sigma: f64, blocks: usize, salt: u64) -> Vec<Word> {
    let n = codec.coded_bits();
    let p = codec.payload_len();
    let mut rng = SplitMix::new(0x0B5E_7C40_0000_0000 ^ salt);
    let s2 = sigma * sigma;
    (0..blocks)
        .map(|_| {
            let payload: Vec<u8> = (0..p).map(|_| rng.next_u64() as u8).collect();
            let seed = rng.next_u64();
            let bits = codec.encode(&payload, seed).expect("encodage");
            debug_assert_eq!(bits.len(), n);
            let llr = bits
                .iter()
                .map(|&b| {
                    let x = if b & 1 == 0 { 1.0 } else { -1.0 };
                    let y = x + sigma * rng.gaussian_portable();
                    quantize_llr((2.0 * y / s2) as f32, LLR_SCALE)
                })
                .collect();
            Word { seed, llr, payload }
        })
        .collect()
}

/// Une passe sur tous les mots : (blocs justes, itérations, issues par bloc).
fn pass(codec: &BlockCodec, w: &[Word], scratch: &mut BlockBatchScratch) -> (u64, u64, Vec<u32>) {
    let p = codec.payload_len();
    let mut out = vec![0u8; p * BATCH];
    let mut res: Vec<Result<DecodeReport, DecodeError>> = vec![Err(DecodeError::Erased); BATCH];
    let (mut ok, mut it) = (0u64, 0u64);
    let mut per = Vec::with_capacity(w.len());
    for ch in w.chunks(BATCH) {
        let refs: Vec<&[i8]> = ch.iter().map(|x| x.llr.as_slice()).collect();
        let seeds: Vec<u64> = ch.iter().map(|x| x.seed).collect();
        let m = ch.len();
        codec
            .decode_batch_into(&refs, &seeds, scratch, &mut out[..m * p], &mut res[..m])
            .expect("longueurs");
        for (j, r) in res[..m].iter().enumerate() {
            let (good, i) = match r {
                Ok(r) => (out[j * p..(j + 1) * p] == ch[j].payload[..], r.iterations),
                Err(DecodeError::NotConverged { iterations })
                | Err(DecodeError::CrcMismatch { iterations }) => (false, *iterations),
                Err(_) => (false, 0),
            };
            ok += u64::from(good);
            it += u64::from(i);
            per.push((i << 1) | u32::from(good));
        }
    }
    (ok, it, per)
}

/// Exécute la commande.
pub fn run(o: &LdpcOpts, topo: &Topology) -> Result<(Value, String), String> {
    let t0 = Instant::now();
    let mut rows = Vec::new();
    let mut text = String::from(
        "code  point     σ        fils  plafond  Mbit/s codés (agrégé, médiane)  par fil  états/s équiv.  itér. moy.  BLER     empreinte\n",
    );
    let mut truncated = false;
    let (mut pin_failures, mut migrations) = (0u64, 0u64);
    let therm_before = sys::thermal_snapshot();
    'outer: for &id in &o.codes {
        let Some(&(_, sigma_thr)) = THRESHOLDS.iter().find(|(c, _)| *c == id) else {
            return Err(format!(
                "code {id} : seuls les codes décidés 0 à 3 sont mesurés"
            ));
        };
        let code = LdpcCode::ff1(id).ok_or_else(|| format!("code FF1 {id} inconnu"))?;
        let n = code.n();
        let blocks_per_state = Ff1Format {
            width: 3200,
            height: 2000,
            module: 20,
            cell_px: 2,
            code: id,
        }
        .capacity_in(Ff1CodeSet::Decided)
        .map_err(|e| format!("format : {e}"))?
        .blocks;
        let base = BlockCodec::new(code.clone()).ok_or("codec")?;
        for (pi, (point, db)) in [("seuil", 0.0), ("+1dB", 1.0)].iter().enumerate() {
            let sigma = sigma_shift_db(sigma_thr, *db);
            let w = words(&base, sigma, o.blocks, (u64::from(id) << 8) | pi as u64);
            for &mi in &o.max_iters {
                let codec = BlockCodec::with_decoder(
                    code.clone(),
                    IntMinSum {
                        max_iter: mi,
                        ..IntMinSum::default()
                    },
                )
                .ok_or("codec")?;
                for &t in &o.threads {
                    if !rows.is_empty() && t0.elapsed().as_secs_f64() > o.budget_s {
                        truncated = true;
                        break 'outer;
                    }
                    let t = t.max(1);
                    // Plus de fils que de cœurs dans l'affinité : deux fils partageraient un
                    // cœur, le débit « à t fils » serait faux (classe d'un seul cœur, X4).
                    if !o.affinity.cpus.is_empty() && t > o.affinity.cpus.len() {
                        text.push_str(&format!(
                            "{id:>4}  {point:<8} {sigma:.4}  {t:>4}  {mi:>7}  NOT RUN : {t} fils pour {} cœur(s) dans l'affinité\n",
                            o.affinity.cpus.len()
                        ));
                        rows.push(json!({
                            "code": id, "point": point, "fils": t, "plafond_iterations": mi,
                            "blocs_par_passe_et_par_fil": w.len(),
                            "non_lance": format!("{t} fils pour {} cœur(s) dans l'affinité {:?}", o.affinity.cpus.len(), o.affinity.cpus),
                        }));
                        continue;
                    }
                    let barrier = Barrier::new(t);
                    let per_thread: Vec<Result<ThreadOutcome, String>> = std::thread::scope(|s| {
                        let hs: Vec<_> = (0..t)
                            .map(|k| {
                                let (codec, w, barrier) = (&codec, &w, &barrier);
                                let cpu = o.affinity.cpu_for(k);
                                s.spawn(move || {
                                    let pin = cpu.map(sys::pin_current_thread);
                                    let pin_err = match pin {
                                        Some(Err(e)) => Some(e),
                                        _ => None,
                                    };
                                    let mut scratch = BlockBatchScratch::for_codec(codec);
                                    let (ok, it, per) = pass(codec, w, &mut scratch);
                                    barrier.wait();
                                    let mut times = Vec::with_capacity(o.passes);
                                    let mut moved = 0u64;
                                    for _ in 0..o.passes.max(1) {
                                        let ts = Instant::now();
                                        std::hint::black_box(pass(codec, w, &mut scratch));
                                        times.push(ts.elapsed().as_secs_f64());
                                        let seen = sys::current_cpu();
                                        moved += u64::from(
                                            cpu.is_some() && seen.is_some() && seen != cpu,
                                        );
                                    }
                                    Ok((times, ok, it, per, pin_err, moved))
                                })
                            })
                            .collect();
                        hs.into_iter()
                            .map(|h| h.join().unwrap_or_else(|_| Err("panique".into())))
                            .collect()
                    });
                    let per_thread: Vec<_> = per_thread.into_iter().collect::<Result<_, _>>()?;
                    let bits = (w.len() * n) as f64;
                    let mut agg = Vec::new();
                    for pass_i in 0..o.passes.max(1) {
                        agg.push(
                            per_thread
                                .iter()
                                .map(|x| bits / x.0[pass_i] / 1e6)
                                .sum::<f64>(),
                        );
                    }
                    let agg_s = Summary::of(&agg);
                    let one: Vec<f64> = per_thread[0].0.iter().map(|s| bits / s / 1e6).collect();
                    let one_s = Summary::of(&one);
                    let (ok, it, per) = (&per_thread[0].1, &per_thread[0].2, &per_thread[0].3);
                    let mut fp = Fingerprint::default();
                    for v in per {
                        fp.add_u64(u64::from(*v));
                    }
                    let fp = fp.finish();
                    let bler = 1.0 - *ok as f64 / w.len() as f64;
                    let mean_it = *it as f64 / w.len() as f64;
                    let sps = agg_s.p50 * 1e6 / (blocks_per_state as f64 * n as f64);
                    let pin_errors: Vec<String> =
                        per_thread.iter().filter_map(|x| x.4.clone()).collect();
                    let moved: u64 = per_thread.iter().map(|x| x.5).sum();
                    pin_failures += pin_errors.len() as u64;
                    migrations += moved;
                    text.push_str(&format!(
                        "{id:>4}  {point:<8} {sigma:.4}  {t:>4}  {mi:>7}  {:>10.2} (min {:.2}, max {:.2})        {:>7.2}  {:>14.2}  {:>10.2}  {:.4}   {}\n",
                        agg_s.p50, agg_s.min, agg_s.max, one_s.p50, sps, mean_it, bler, &fp[..16]
                    ));
                    rows.push(json!({
                        "code": id,
                        "n": n,
                        "k": code.k(),
                        "blocs_par_etat_3200x2000_m20": blocks_per_state,
                        "point": point,
                        "sigma": sigma,
                        "fils": t,
                        "coeurs": (0..t).map(|k| o.affinity.cpu_for(k)).collect::<Vec<_>>(),
                        "epinglage_echecs": pin_errors,
                        "passes_finies_sur_un_autre_coeur": moved,
                        "plafond_iterations": mi,
                        "blocs_par_passe_et_par_fil": w.len(),
                        "passes": o.passes.max(1),
                        "mbit_s_codes_agrege": agg_s.json(),
                        "mbit_s_codes_premier_fil": one_s.json(),
                        "etats_par_s_equivalents_mediane": (sps * 1000.0).round() / 1000.0,
                        "iterations_moyennes": mean_it,
                        "bler_synthetique": bler,
                        "empreinte": fp,
                    }));
                }
            }
        }
    }
    let j = json!({
        "nature": "TEST de débit sur mots SYNTHÉTIQUES (BI-AWGN, bruit portable) ; aucune donnée réelle ; le nombre d'itérations des données réelles diffère (L1 : 5,5 à 6,0 à 1/3)",
        "points": "σ du seuil flottant à 1 % (SIMULATION publiée) et +1 dB",
        "affinite": o.affinity.json(topo),
        "tronque_par_budget": truncated,
        "epinglage_resume": {
            "demande": !o.affinity.cpus.is_empty(),
            "echecs": pin_failures,
            "passes_finies_sur_un_autre_coeur": migrations,
            "ok": pin_failures == 0 && migrations == 0,
        },
        "budget_s": o.budget_s,
        "duree_s": t0.elapsed().as_secs_f64(),
        "mesures": rows,
        "temperatures_avant": therm_before,
        "temperatures_apres": sys::thermal_snapshot(),
        "frequences_apres": sys::freq_snapshot(topo),
    });
    if truncated {
        text.push_str("ATTENTION : budget de temps atteint, points suivants NOT RUN\n");
    }
    Ok((j, text))
}
