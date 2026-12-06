//! Commande `ingest` : débit d'ingestion de `vq-rx` (`Ff1Ingest`) sur des états LOGIQUES, sans
//! optique ni décodage LDPC (« jamais mesurée sur l'appareil », ADR 0012, budget temps réel).
//!
//! Fichier pseudo-aléatoire (30 Mio par défaut) → `TxSession` (préparation SHA-256 + Merkle) →
//! `Ff1StateProducer` (carrousel FF1, un tour, ε = 10 %, fenêtre unique si ≤ 128 chunks, code 3 =
//! réglage T par défaut, écran 3200 × 2000, M = 20) : TOUS les états sont produits d'abord, en
//! mémoire (temps du producteur publié à part) ; puis, état par état, chaque charge de bloc est
//! remise à `Ff1Ingest::ingest_block` avec le bandeau de son état, le manifeste est confirmé dès
//! qu'il est présenté (accord simulé), `run_until_idle` ; arrêt quand tous les chunks sont
//! vérifiés ; `finalize` (SHA-256 du fichier relu par `vq-rx`) mesuré à part ; SHA-256 comparé
//! à celui du fichier source.
//!
//! UN SEUL FIL, sur PC comme sur le téléphone : avec `ff1_limits`, `vq-rx` garde
//! `worker_threads = 0` (`Limits::default()`) et ne crée aucun fil de décodage ; tout (RaptorQ,
//! Merkle, écriture) tourne de façon synchrone sur le fil appelant, épinglé si demandé (Android,
//! Linux). Si le produit (vq-ffi) utilise un jour des fils de décodage, il faudra les mesurer à
//! part. Épinglage refusé ou fil vu sur un autre cœur à la fin : `epinglage_resume.ok = false`
//! (code de retour 5). Les fichiers de travail (source, magasin du récepteur) sont supprimés à
//! la fin.

use std::fs;
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};
use std::time::Instant;

use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use vq_fast::ff1::{Ff1CodeSet, Ff1Format, Ff1Header};
use vq_rx::ff1::{ff1_limits, Ff1Ingest};
use vq_rx::Receiver;
use vq_sched::{FastConfig, Ff1StateProducer, TxSession};
use vq_softfec::prng::SplitMix;

use crate::sys::{self, Affinity, Topology};
use crate::util::{hex, ms_since, Summary};

/// Réglages.
#[derive(Clone, Debug)]
pub struct IngestOpts {
    /// Taille du fichier (Mio).
    pub size_mib: u64,
    /// Code FF1.
    pub code: u8,
    /// Affinité (premier cœur seulement).
    pub affinity: Affinity,
    /// Dossier de travail (supprimé à la fin).
    pub work: PathBuf,
    /// Graine du fichier.
    pub seed: u64,
}

fn generate(path: &Path, bytes: u64, seed: u64) -> Result<[u8; 32], String> {
    let f = fs::File::create(path).map_err(|e| format!("création de {} : {e}", path.display()))?;
    let mut w = BufWriter::new(f);
    let mut rng = SplitMix::new(seed ^ 0x1A6E_5700_F11E);
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 1 << 20];
    let mut left = bytes;
    while left > 0 {
        let n = left.min(buf.len() as u64) as usize;
        for c in buf[..n].chunks_mut(8) {
            let v = rng.next_u64().to_le_bytes();
            c.copy_from_slice(&v[..c.len()]);
        }
        h.update(&buf[..n]);
        w.write_all(&buf[..n])
            .map_err(|e| format!("écriture du fichier : {e}"))?;
        left -= n as u64;
    }
    w.flush()
        .map_err(|e| format!("écriture du fichier : {e}"))?;
    let mut out = [0u8; 32];
    out.copy_from_slice(h.finalize().as_slice());
    Ok(out)
}

/// Exécute la commande (sur un fil dédié, épinglé si demandé).
pub fn run(o: &IngestOpts, topo: &Topology) -> Result<(Value, String), String> {
    let cpu = o.affinity.cpu_for(0);
    let r = std::thread::scope(|s| {
        s.spawn(|| {
            let pin = cpu.map(sys::pin_current_thread);
            let r = run_pinned(o, topo);
            let seen = sys::current_cpu();
            let moved = cpu.is_some() && seen.is_some() && seen != cpu;
            r.map(|(mut j, t)| {
                let failed = matches!(pin, Some(Err(_)));
                j["epinglage"] = match pin {
                    None => json!("aucun"),
                    Some(Ok(())) => json!(format!("effectif, cœur {}", cpu.unwrap_or(0))),
                    Some(Err(e)) => json!(format!("échec : {e}")),
                };
                j["epinglage_resume"] = json!({
                    "demande": cpu.is_some(),
                    "echecs": u32::from(failed),
                    "vu_sur_un_autre_coeur_a_la_fin": moved,
                    "ok": !failed && !moved,
                });
                (j, t)
            })
        })
        .join()
        .unwrap_or_else(|_| Err("fil d'ingestion en panique".into()))
    });
    // Nettoyage même en cas d'échec (dossier propre au banc).
    let _ = fs::remove_dir_all(&o.work);
    r
}

fn run_pinned(o: &IngestOpts, topo: &Topology) -> Result<(Value, String), String> {
    let _ = fs::remove_dir_all(&o.work);
    fs::create_dir_all(&o.work).map_err(|e| format!("création de {} : {e}", o.work.display()))?;
    let input = o.work.join("source.bin");
    let size = o.size_mib << 20;
    let t = Instant::now();
    let sha_in = generate(&input, size, o.seed)?;
    let gen_ms = ms_since(t);

    let t = Instant::now();
    let session =
        TxSession::open_default(&input).map_err(|e| format!("préparation du fichier : {e}"))?;
    let prepare_ms = ms_since(t);
    let format = Ff1Format {
        width: 3200,
        height: 2000,
        module: 20,
        cell_px: 2,
        code: o.code,
    };
    let chunks = session.manifest().chunk_count;
    let window = if chunks <= 128 { 128 } else { 64 };
    let mut config = FastConfig::with_epsilon(0.10);
    config.window = window;
    config.max_tours = Some(1);
    let t = Instant::now();
    let mut producer = Ff1StateProducer::new(session, format, Ff1CodeSet::Decided, config, 0x5EED)
        .map_err(|e| format!("producteur d'états : {e}"))?;
    let tag = producer.tag();
    let cap = *producer.capacity();
    let mut states: Vec<(u32, Vec<Vec<u8>>)> = Vec::new();
    // Un tour complet ; borne de sûreté (aucune boucle sans fin).
    let max_states = 4 * (u64::from(chunks) * 4096 / cap.blocks.max(1) as u64 + 64);
    while !producer.carousel().finished() && (states.len() as u64) < max_states {
        let st = producer
            .next_state()
            .map_err(|e| format!("producteur d'états : {e}"))?;
        states.push((st.counter, st.payloads.to_vec()));
    }
    let produce_ms = ms_since(t);
    drop(producer);

    let root = o.work.join("rx");
    let rx = Receiver::open(&root, ff1_limits(window)).map_err(|e| format!("vq-rx : {e}"))?;
    let mut ing = Ff1Ingest::new(rx, Ff1CodeSet::Decided);
    let mut per_state = Vec::with_capacity(states.len());
    let mut used = 0usize;
    let mut complete = false;
    let t_all = Instant::now();
    let mut peak_mem = 0u64;
    for (i, (counter, payloads)) in states.iter().enumerate() {
        let header = Ff1Header {
            format,
            flags: 0,
            counter: *counter,
            tag,
        };
        let t = Instant::now();
        ing.receiver_mut()
            .set_time((i as f64 * 1000.0 / 15.0) as u64);
        for p in payloads {
            ing.ingest_block(&header, p);
        }
        let r = ing.receiver_mut();
        if let Some(pm) = r.pending_manifest() {
            if pm.tag == tag {
                r.confirm(pm.manifest_id)
                    .map_err(|e| format!("accord : {e}"))?;
            }
        }
        r.run_until_idle().map_err(|e| format!("vq-rx : {e}"))?;
        per_state.push(ms_since(t));
        peak_mem = peak_mem.max(r.memory_report().estimated_bytes);
        used = i + 1;
        if r.chunk_counts().verified >= chunks {
            complete = true;
            break;
        }
    }
    let ingest_ms = ms_since(t_all);
    let stats = *ing.stats();
    let (mut finalize_ms, mut sha_out) = (f64::NAN, None);
    if complete {
        let t = Instant::now();
        let f = ing
            .receiver_mut()
            .finalize()
            .map_err(|e| format!("finalisation : {e}"))?;
        finalize_ms = ms_since(t);
        sha_out = Some(f.sha256);
    }
    let sha_ok = sha_out.is_some_and(|s| s == sha_in);
    drop(ing);
    let _ = fs::remove_dir_all(&o.work);

    let sym_s = stats.symbols as f64 / (ingest_ms / 1000.0).max(1e-9);
    let states_s = used as f64 / (ingest_ms / 1000.0).max(1e-9);
    let ps = Summary::of(&per_state);
    let need15 = cap.data_symbols as f64 * 15.0;
    let need20 = cap.data_symbols as f64 * 20.0;
    let text = format!(
        "Ingestion vq-rx (code {}, {} Mio, {} chunks, {} états produits, {} ingérés) : {:.0} symboles/s, {:.1} états/s sur un fil ; par état {} ms ; finalisation {:.1} ms ; SHA-256 {}\n  besoin au rythme réel (CALCUL) : {:.0} symboles/s à 15 états/s, {:.0} à 20 ; préparation {:.0} ms, production des états {:.0} ms\n",
        o.code,
        o.size_mib,
        chunks,
        states.len(),
        used,
        sym_s,
        states_s,
        ps.line(),
        finalize_ms,
        if sha_ok { "identique" } else { "DIFFÉRENT ou incomplet" },
        need15,
        need20,
        prepare_ms,
        produce_ms
    );
    let j = json!({
        "nature": "TEST d'ingestion sur états LOGIQUES (sans optique ni LDPC), accord simulé",
        "code": o.code,
        "taille_mio": o.size_mib,
        "chunks": chunks,
        "fenetre": window,
        "blocs_par_etat": cap.blocks,
        "symboles_de_donnees_par_etat": cap.data_symbols,
        "etats_produits": states.len(),
        "etats_ingeres": used,
        "complet": complete,
        "sha256_identique": sha_ok,
        "sha256_source": hex(&sha_in),
        "generation_ms": gen_ms,
        "preparation_ms": prepare_ms,
        "production_etats_ms": produce_ms,
        "ingestion_ms": ingest_ms,
        "finalisation_ms": if finalize_ms.is_finite() { json!(finalize_ms) } else { Value::Null },
        "symboles_remis": stats.symbols,
        "symboles_par_s": sym_s,
        "etats_par_s": states_s,
        "par_etat_ms": ps.json(),
        "besoin_symboles_par_s_15_etats": need15,
        "besoin_symboles_par_s_20_etats": need20,
        "memoire_vq_rx_estimee_pic_octets": peak_mem,
        "affinite": o.affinity.json(topo),
        "compteurs": serde_json::to_value(stats).unwrap_or(Value::Null),
        "memoire_processus": sys::memory_snapshot(),
    });
    Ok((j, text))
}
