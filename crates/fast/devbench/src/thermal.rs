//! Commande `thermal` (facultative) : charge soutenue de décodage LDPC (code 3, +1 dB, mots
//! synthétiques) sur N fils (5 par défaut, le nombre de fils de calcul prévus par D6 : front × 2,
//! étalonnage × 1, LDPC × 2), relevé toutes les `--interval-s` secondes du débit agrégé, des
//! températures lisibles et des fréquences, pour voir le bridage thermique. TEST, charge
//! synthétique : ce n'est pas la charge du récepteur réel (pas de caméra, pas d'écran allumé
//! par l'application).

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};

use serde_json::{json, Value};
use vq_softfec::awgn::sigma_shift_db;
use vq_softfec::prng::SplitMix;
use vq_softfec::{
    quantize_llr, BlockBatchScratch, BlockCodec, DecodeError, DecodeReport, LdpcCode, BATCH,
    LLR_SCALE,
};

use crate::ldpc::THRESHOLDS;
use crate::sys::{self, Affinity, Topology};

/// Réglages.
#[derive(Clone, Debug)]
pub struct ThermalOpts {
    /// Durée (s).
    pub seconds: f64,
    /// Fils.
    pub threads: usize,
    /// Intervalle de relevé (s).
    pub interval_s: f64,
    /// Affinité (cœurs attribués en boucle).
    pub affinity: Affinity,
}

/// Exécute la commande.
pub fn run(o: &ThermalOpts, topo: &Topology) -> Result<(Value, String), String> {
    let code = LdpcCode::ff1(3).ok_or("code 3")?;
    let codec = BlockCodec::new(code).ok_or("codec")?;
    let n = codec.coded_bits();
    let sigma = sigma_shift_db(THRESHOLDS[3].1, 1.0);
    let mut rng = SplitMix::new(0x7E57_7E57);
    let s2 = sigma * sigma;
    let words: Vec<(u64, Vec<i8>)> = (0..BATCH)
        .map(|_| {
            let payload: Vec<u8> = (0..codec.payload_len())
                .map(|_| rng.next_u64() as u8)
                .collect();
            let seed = rng.next_u64();
            let bits = codec.encode(&payload, seed).expect("encodage");
            let llr = bits
                .iter()
                .map(|&b| {
                    let x = if b & 1 == 0 { 1.0 } else { -1.0 };
                    quantize_llr(
                        ((2.0 * (x + sigma * rng.gaussian_portable())) / s2) as f32,
                        LLR_SCALE,
                    )
                })
                .collect();
            (seed, llr)
        })
        .collect();
    let stop = AtomicBool::new(false);
    let done = AtomicU64::new(0);
    let threads = o.threads.max(1);
    let mut samples = Vec::new();
    let mut text =
        String::from("t (s)   Mbit/s codés (agrégé)   T max processeur (°C)   batterie (°C)\n");
    let pins: Vec<Value> = std::thread::scope(|s| {
        let hs: Vec<_> = (0..threads)
            .map(|k| {
                let (codec, words, stop, done) = (&codec, &words, &stop, &done);
                let cpu = o.affinity.cpu_for(k);
                s.spawn(move || {
                    let pin = cpu.map(sys::pin_current_thread);
                    let mut scratch = BlockBatchScratch::for_codec(codec);
                    let p = codec.payload_len();
                    let mut out = vec![0u8; p * BATCH];
                    let mut res: Vec<Result<DecodeReport, DecodeError>> =
                        vec![Err(DecodeError::Erased); BATCH];
                    let refs: Vec<&[i8]> = words.iter().map(|w| w.1.as_slice()).collect();
                    let seeds: Vec<u64> = words.iter().map(|w| w.0).collect();
                    while !stop.load(Ordering::Relaxed) {
                        codec
                            .decode_batch_into(&refs, &seeds, &mut scratch, &mut out, &mut res)
                            .expect("longueurs");
                        done.fetch_add(BATCH as u64, Ordering::Relaxed);
                    }
                    let seen = sys::current_cpu();
                    let moved = cpu.is_some() && seen.is_some() && seen != cpu;
                    json!({"coeur": cpu, "vu_sur_un_autre_coeur_a_la_fin": moved,
                        "ok": !matches!(pin, Some(Err(_))) && !moved,
                        "epinglage": match pin {
                        None => json!("aucun"),
                        Some(Ok(())) => json!("effectif"),
                        Some(Err(e)) => json!(format!("échec : {e}")),
                    }})
                })
            })
            .collect();
        let t0 = Instant::now();
        let mut last = (0.0f64, 0u64);
        let first = sys::thermal_snapshot();
        samples.push(json!({"t_s": 0.0, "mbit_s": Value::Null,
            "t_max_processeur_c": sys::cpu_temp_max(&first), "temperatures": first,
            "frequences": sys::freq_snapshot(topo)}));
        while t0.elapsed().as_secs_f64() < o.seconds {
            let left = o.seconds - t0.elapsed().as_secs_f64();
            std::thread::sleep(Duration::from_secs_f64(o.interval_s.min(left).max(0.05)));
            let t = t0.elapsed().as_secs_f64();
            let d = done.load(Ordering::Relaxed);
            let rate = (d - last.1) as f64 * n as f64 / (t - last.0).max(1e-9) / 1e6;
            last = (t, d);
            let th = sys::thermal_snapshot();
            let tmax = sys::cpu_temp_max(&th);
            let bat = th.get("batterie_celsius").cloned().unwrap_or(Value::Null);
            text.push_str(&format!(
                "{t:6.1}   {rate:12.2}            {:>10}              {}\n",
                tmax.map_or("-".into(), |x| format!("{x:.1}")),
                bat
            ));
            samples.push(json!({"t_s": t, "mbit_s": rate, "t_max_processeur_c": tmax,
                "temperatures": th, "frequences": sys::freq_snapshot(topo)}));
        }
        stop.store(true, Ordering::Relaxed);
        hs.into_iter()
            .map(|h| h.join().unwrap_or_else(|_| json!("panique")))
            .collect()
    });
    let j = json!({
        "nature": "TEST de charge soutenue synthétique (LDPC code 3, +1 dB) ; pas la charge du récepteur réel",
        "secondes": o.seconds,
        "fils": threads,
        "intervalle_s": o.interval_s,
        "affinite": o.affinity.json(topo),
        "epinglage_resume": {
            "demande": !o.affinity.cpus.is_empty(),
            "ok": pins.iter().all(|p| p["ok"].as_bool().unwrap_or(false)),
        },
        "epinglage": pins,
        "releves": samples,
    });
    Ok((j, text))
}
