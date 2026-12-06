//! `bench` : micro-mesures locales (préparation, RaptorQ, Reed-Solomon, rendu, démodulation)
//! avec sortie JSON. Les durées sont mesurées sur la machine qui exécute la commande ; elles
//! dépendent du profil de compilation (`build_profile`), à lancer en `--release`.

use std::fs::File;
use std::hint::black_box;
use std::io::{BufWriter, Write};
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::time::{Duration, Instant};

use serde::Serialize;
use vq_fountain::{BlockDecoder, BlockEncoder, EncodingPlan, SYMBOL_SIZE};
use vq_phy::demod::{DemodConfig, Demodulator};
use vq_phy::frame::{FrameMeta, SourceKind};
use vq_phy::profile::{TILE_COUNT, WORD_BYTES};
use vq_phy::{FrameState, Lane, Modulator};
use vq_sim::{Channel, ChannelParams, StaticScreen};
use vq_wire::PacketV1;

use crate::common::{CliError, IoCtx, SplitMix64};
use crate::screen::ScreenRenderer;

/// Une mesure.
#[derive(Debug, Clone, Serialize)]
pub struct Measure {
    pub name: String,
    pub iterations: u64,
    pub total_seconds: f64,
    pub median_us: f64,
    pub min_us: f64,
    pub max_us: f64,
    /// Débit dérivé, si pertinent (unité dans `throughput_unit`).
    pub throughput: Option<f64>,
    pub throughput_unit: Option<String>,
    pub note: Option<String>,
}

/// Rapport de bench.
#[derive(Debug, Clone, Serialize)]
pub struct BenchReport {
    pub source: String,
    pub build_profile: String,
    pub threads_available: usize,
    pub measures: Vec<Measure>,
}

/// Paramètres.
#[derive(Debug, Clone)]
pub struct BenchOptions {
    /// Taille du fichier de préparation (octets).
    pub prepare_bytes: u64,
    /// Répétitions des mesures unitaires.
    pub reps: u32,
    /// Répertoire temporaire.
    pub work_dir: PathBuf,
}

fn measure(name: &str, samples: &[Duration]) -> Measure {
    let mut v: Vec<f64> = samples.iter().map(|d| d.as_secs_f64() * 1e6).collect();
    v.sort_by(f64::total_cmp);
    let total: f64 = samples.iter().map(Duration::as_secs_f64).sum();
    Measure {
        name: name.into(),
        iterations: samples.len() as u64,
        total_seconds: total,
        median_us: v.get(v.len() / 2).copied().unwrap_or(0.0),
        min_us: v.first().copied().unwrap_or(0.0),
        max_us: v.last().copied().unwrap_or(0.0),
        throughput: None,
        throughput_unit: None,
        note: None,
    }
}

fn with_rate(mut m: Measure, per_op: f64, unit: &str) -> Measure {
    if m.median_us > 0.0 {
        m.throughput = Some(per_op / (m.median_us * 1e-6));
        m.throughput_unit = Some(unit.into());
    }
    m
}

fn time<T>(f: impl FnOnce() -> T) -> (Duration, T) {
    let t = Instant::now();
    let r = f();
    (t.elapsed(), r)
}

/// État où chaque tuile et chaque voie porte un vrai paquet V1.
fn packet_state(rng: &mut SplitMix64) -> Result<FrameState, CliError> {
    let mut state = FrameState::default();
    let mut tag = [0u8; 8];
    rng.fill(&mut tag);
    for tile in 0..TILE_COUNT {
        for lane in Lane::ALL {
            let mut payload = [0u8; 32];
            rng.fill(&mut payload);
            let p = PacketV1::data(
                tag,
                (rng.next_u64() % 1000) as u32,
                (rng.next_u64() % 4096) as u32,
                (rng.next_u64() % 8) as u8,
                payload,
            )
            .map_err(|e| CliError::Other(e.to_string()))?;
            let w: [u8; WORD_BYTES] = p.to_wire();
            state.set(tile, lane, Some(w));
        }
    }
    Ok(state)
}

pub fn run(opts: &BenchOptions) -> Result<BenchReport, CliError> {
    let reps = opts.reps.max(1);
    let mut measures = Vec::new();
    let mut rng = SplitMix64(0xBE7C_4000);

    // 1. Préparation (SHA-256 + Merkle en flux) d'un fichier pseudo-aléatoire.
    std::fs::create_dir_all(&opts.work_dir).ctx("création du répertoire de bench")?;
    let path = opts
        .work_dir
        .join(format!("bench-{}.bin", std::process::id()));
    {
        let mut w = BufWriter::new(File::create(&path).ctx("fichier de bench")?);
        let mut buf = vec![0u8; 1 << 20];
        let mut left = opts.prepare_bytes;
        while left > 0 {
            let n = left.min(buf.len() as u64) as usize;
            rng.fill(&mut buf[..n]);
            w.write_all(&buf[..n]).ctx("écriture du fichier de bench")?;
            left -= n as u64;
        }
        w.flush().ctx("écriture du fichier de bench")?;
    }
    let cancel = AtomicBool::new(false);
    let (d, prepared) = time(|| vq_content::prepare(&path, &mut |_, _| {}, &cancel));
    let _ = std::fs::remove_file(&path);
    let prepared = prepared.map_err(|e| CliError::Other(format!("préparation : {e}")))?;
    let mut m = with_rate(
        measure("prepare_sha256_merkle", &[d]),
        opts.prepare_bytes as f64 / 1_048_576.0,
        "Mio/s",
    );
    m.note = Some(format!(
        "fichier de {} octets (C = {}), cache disque probablement chaud",
        opts.prepare_bytes, prepared.chunk_count
    ));
    measures.push(m);

    // 2. RaptorQ : plan, encodeur, symboles de réparation, décodage avec 10 % de réparations.
    let record_len = 262_144 + 32 * 12;
    let mut record = vec![0u8; record_len];
    rng.fill(&mut record);
    let k = record_len.div_ceil(SYMBOL_SIZE) as u32;
    let (d, plan) = time(|| EncodingPlan::generate(k));
    let plan = plan.map_err(|e| CliError::Other(e.to_string()))?;
    let mut m = measure("raptorq_plan_generate", &[d]);
    m.note = Some(format!(
        "K = {k} (F = {record_len}), calculé une fois par K puis mis en cache"
    ));
    measures.push(m);
    let mut enc_samples = Vec::new();
    let mut encoder = None;
    for _ in 0..reps {
        let (d, e) = time(|| BlockEncoder::with_plan(&record, &plan));
        enc_samples.push(d);
        encoder = Some(e.map_err(|e| CliError::Other(e.to_string()))?);
    }
    let encoder = encoder.ok_or_else(|| CliError::Other("aucun encodeur".into()))?;
    measures.push(with_rate(
        measure("raptorq_block_encoder_with_cached_plan", &enc_samples),
        record_len as f64 / 1_048_576.0,
        "Mio/s",
    ));
    let mut sym = [0u8; SYMBOL_SIZE];
    let n_repair = 2048u32;
    let (d, r) = time(|| -> Result<(), CliError> {
        for esi in k..k + n_repair {
            encoder
                .symbol_into(esi, &mut sym)
                .map_err(|e| CliError::Other(e.to_string()))?;
            black_box(&sym);
        }
        Ok(())
    });
    r?;
    let mut m = measure("raptorq_repair_symbols_2048", &[d]);
    m.throughput = Some(f64::from(n_repair) / d.as_secs_f64().max(1e-12));
    m.throughput_unit = Some("symboles/s".into());
    measures.push(m);
    let mut dec_samples = Vec::new();
    for rep in 0..reps {
        let mut dec =
            BlockDecoder::new(record_len as u64).map_err(|e| CliError::Other(e.to_string()))?;
        // 10 % des sources perdues, remplacées par des réparations (+2 de marge).
        let mut extra = 0u32;
        for esi in 0..k {
            if (u64::from(esi) + u64::from(rep)) % 10 == 0 {
                extra += 1;
                continue;
            }
            dec.push(esi, &encoder.symbol(esi));
        }
        for j in 0..extra + 2 {
            dec.push(k + j, &encoder.symbol(k + j));
        }
        let (d, out) = time(|| dec.try_decode());
        if out.as_deref() != Some(&record[..]) {
            return Err(CliError::Other("décodage RaptorQ du bench en échec".into()));
        }
        dec_samples.push(d);
    }
    let mut m = with_rate(
        measure("raptorq_decode_10pct_repair", &dec_samples),
        record_len as f64 / 1_048_576.0,
        "Mio/s",
    );
    m.note = Some("K symboles reçus dont 10 % de réparations, +2 symboles de marge".into());
    measures.push(m);

    // 3. Reed-Solomon RS(96,60) : encodage et décodage de 18 erreurs (capacité maximale).
    let rs = vq_wire::rs::v1();
    let mut msg = [0u8; 60];
    rng.fill(&mut msg);
    let n_rs = 2000u32;
    let (d, _) = time(|| {
        for _ in 0..n_rs {
            black_box(rs.encode(black_box(&msg)));
        }
    });
    let mut m = measure("rs_96_60_encode_x2000", &[d]);
    m.throughput = Some(f64::from(n_rs) / d.as_secs_f64().max(1e-12));
    m.throughput_unit = Some("mots/s".into());
    measures.push(m);
    let clean = rs.encode(&msg);
    let mut corrupted = Vec::with_capacity(n_rs as usize);
    for i in 0..n_rs {
        let mut w = clean.clone();
        for e in 0..18usize {
            let pos = (e * 5 + i as usize) % 96;
            w[pos] ^= 0x5A;
        }
        corrupted.push(w);
    }
    let (d, ok) = time(|| {
        let mut ok = 0usize;
        for w in corrupted.iter_mut() {
            if rs.decode(w, &[]).is_ok() {
                ok += 1;
            }
        }
        ok
    });
    let mut m = measure("rs_96_60_decode_18_errors_x2000", &[d]);
    m.throughput = Some(f64::from(n_rs) / d.as_secs_f64().max(1e-12));
    m.throughput_unit = Some("mots/s".into());
    m.note = Some(format!("{ok}/{n_rs} mots corrigés"));
    measures.push(m);

    // 4. Rendu : canvas complet (72 mots) puis écran 1920×1080 en gris sRGB.
    let state = packet_state(&mut rng)?;
    let mut modulator = Modulator::new();
    let mut render_samples = Vec::new();
    for _ in 0..reps {
        let (d, _) = time(|| {
            black_box(modulator.render_full(&state));
        });
        render_samples.push(d);
    }
    measures.push(measure("modulator_render_full_416x224", &render_samples));
    let layout = Modulator::layout(1920, 1080)?;
    let mut gray = vec![0u8; layout.gray_len().unwrap_or(0)];
    let mut blit_samples = Vec::new();
    for _ in 0..reps {
        let (d, r) = time(|| modulator.write_gray(&layout, &mut gray));
        r?;
        blit_samples.push(d);
    }
    measures.push(measure("screen_write_gray_1920x1080", &blit_samples));

    // 5. Démodulation d'une capture 1920×1080 : canal idéal, puis « téléphone typique ».
    let mut renderer = ScreenRenderer::fit(1920, 1080)?;
    let screen = renderer.linear(&state)?;
    let static_screen = StaticScreen(screen);
    for (label, params) in [
        ("ideal", ChannelParams::ideal()),
        ("typical", ChannelParams::typical_phone()),
    ] {
        let ch = Channel::new(params.clone(), 1920, 1080)?;
        let mut cap_samples = Vec::new();
        let mut frame = None;
        for i in 0..reps {
            let (d, f) = time(|| ch.capture_once(&static_screen, 0.25, u64::from(i)));
            cap_samples.push(d);
            frame = Some(f?);
        }
        let frame = frame.ok_or_else(|| CliError::Other("aucune capture".into()))?;
        let mut m = measure(&format!("sim_capture_{label}_1920x1080"), &cap_samples);
        m.note =
            Some("canal synthétique vq-sim (cache de présentation vide à chaque capture)".into());
        measures.push(m);
        let mut meta = FrameMeta::packed8(0, frame.width, frame.height, SourceKind::Synthetic);
        meta.row_stride = frame.stride;
        for parallel in [false, true] {
            let mut demod = Demodulator::new(DemodConfig {
                parallel,
                ..DemodConfig::default()
            });
            let mut samples = Vec::new();
            let mut packets = 0usize;
            for _ in 0..reps {
                let (d, r) = time(|| demod.decode_capture(&frame.data, &meta));
                packets = r.observations.len();
                samples.push(d);
            }
            let mut m = measure(
                &format!(
                    "demod_{label}_1920x1080_{}",
                    if parallel { "parallel" } else { "serial" }
                ),
                &samples,
            );
            m.note = Some(format!(
                "{packets}/72 paquets valides à la dernière répétition"
            ));
            measures.push(m);
        }
    }

    Ok(BenchReport {
        source: "micro-mesures locales sur cette machine (pas un débit optique)".into(),
        build_profile: if cfg!(debug_assertions) {
            "debug (assertions actives : non représentatif)".into()
        } else {
            "release".into()
        },
        threads_available: std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(1),
        measures,
    })
}
