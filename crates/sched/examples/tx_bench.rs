//! Mesures réelles de la session d'émission (à lancer en release) :
//!
//! ```text
//! cargo run --release -p vq-sched --example tx_bench -- [répertoire] [taille_Mio]
//! ```
//!
//! - temps de `TxSession::open` sur un fichier pseudo-aléatoire (100 Mio par défaut ; le
//!   fichier vient d'être écrit, il est donc probablement dans le cache disque de l'OS) ;
//! - débit de `next_packet` à chaud (dans un bloc), sur une longue durée (changements de
//!   bloc compris), et latence maximale d'un appel, en distinguant les appels qui changent
//!   de bloc (relecture 256 Kio + Merkle + construction de l'encodeur RaptorQ) ;
//! - coût d'une présentation `Broadcaster::step` (4 voies, 60 Hz) ;
//! - pré-calcul `FramePipeline` consommé au rythme simulé de 120 Hz : présentations sans
//!   image prête et latence du retrait non bloquant.
//!
//! - encodeurs reconstruits par la diffusion selon les tenues B / détails (étape 7) : la
//!   fenêtre conjointe suppose des cadences exactement 1:2:2:2.
//!
//! La mesure « à chaud dans un bloc » (étape 3) exige un ordre bloc par bloc : elle est faite
//! en carrousel P0. Les étapes 4 à 6 sont répétées pour le carrousel P0 et pour
//! l'ordonnancement par défaut de l'émetteur (fenêtre conjointe, ADR 0010), dont le cache
//! d'encodeurs est plus grand et dont chaque appel peut changer de bloc. L'étape 4 appelle les
//! voies dans le rapport des cadences P0 (B, H, V, D, H, V, D) ; avant l'ADR 0010 elle les
//! appelait à tour de rôle (1:1:1:1), ce qui désynchronise les voies de la fenêtre conjointe.

use std::io::Write;
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::time::{Duration, Instant};

use vq_sched::{
    BroadcastConfig, Broadcaster, FramePipeline, Lane, LaneSet, PipelineEvent, PolicyChoice,
    TxConfig, TxSession,
};

fn percentile(sorted: &[Duration], p: f64) -> Duration {
    if sorted.is_empty() {
        return Duration::ZERO;
    }
    let i = ((sorted.len() - 1) as f64 * p).round() as usize;
    sorted[i]
}

fn us(d: Duration) -> f64 {
    d.as_secs_f64() * 1e6
}

fn main() {
    let mut args = std::env::args().skip(1);
    let dir = args
        .next()
        .map(PathBuf::from)
        .unwrap_or_else(|| std::env::temp_dir().join("vq-sched-bench"));
    let mib: u64 = args.next().and_then(|s| s.parse().ok()).unwrap_or(100);
    std::fs::create_dir_all(&dir).expect("répertoire de mesure");
    let path = dir.join(format!("bench_{mib}MiB.bin"));

    // Fichier pseudo-aléatoire (incompressible) écrit par tampons de 1 Mio.
    {
        let mut f = std::io::BufWriter::new(std::fs::File::create(&path).expect("création"));
        let mut state = 0x1234_5678_9abc_def0u64;
        let mut buf = vec![0u8; 1 << 20];
        for _ in 0..mib {
            for chunk in buf.chunks_mut(8) {
                state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
                let mut z = state;
                z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
                z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
                chunk.copy_from_slice(&(z ^ (z >> 31)).to_le_bytes());
            }
            f.write_all(&buf).expect("écriture");
        }
        f.flush().expect("flush");
    }
    println!("fichier : {} ({mib} Mio)", path.display());

    // 1. Ouverture (préparation SHA-256 + Merkle + plan RaptorQ). La première ouverture du
    //    processus calcule aussi le plan RaptorQ (cache de processus) ; la seconde non.
    let cancel = AtomicBool::new(false);
    let t = Instant::now();
    let mut session =
        TxSession::open(&path, &TxConfig::default(), &mut |_, _| {}, &cancel).expect("open");
    let open1 = t.elapsed();
    let t = Instant::now();
    let session2 =
        TxSession::open(&path, &TxConfig::default(), &mut |_, _| {}, &cancel).expect("open");
    let open2 = t.elapsed();
    drop(session2);
    let g = *session.geometry();
    println!(
        "open : {:.3} s (1re, plan RaptorQ compris) ; {:.3} s (2e, plan en cache) ; C={} K={} R={}",
        open1.as_secs_f64(),
        open2.as_secs_f64(),
        g.chunk_count(),
        g.k(),
        g.repair_count()
    );

    // 2. Changement de bloc à froid : cache vidé, premier paquet de données.
    let mut cold = Vec::new();
    for i in 0..20 {
        session.drop_encoders();
        let lane = Lane::ALL[i % 4];
        // Le slot 0 de la voie est un slot manifeste : on mesure le premier appel de données.
        loop {
            let before = session.stats().records_read;
            let t = Instant::now();
            let p = session.next_packet(lane).expect("paquet");
            let dt = t.elapsed();
            if session.stats().records_read > before {
                cold.push(dt);
                break;
            }
            let _ = p;
        }
    }
    cold.sort();
    println!(
        "changement de bloc à froid (relecture + Merkle + encodeur) sur {} essais : médiane {:.0} µs, max {:.0} µs",
        cold.len(),
        us(percentile(&cold, 0.5)),
        us(*cold.last().unwrap())
    );

    // 3. Débit à chaud dans un bloc (voie B, encodeur déjà construit) : sources puis réparations.
    //    Le carrousel P0 émet une visite entière d'un bloc avant le suivant ; la fenêtre
    //    conjointe (défaut) change de bloc à chaque symbole.
    let p0 = TxConfig {
        policy: PolicyChoice::P0Carousel,
        ..TxConfig::default()
    };
    let mut s = TxSession::open(&path, &p0, &mut |_, _| {}, &cancel).expect("open");
    s.next_packet(Lane::B).unwrap();
    s.next_packet(Lane::B).unwrap(); // construit l'encodeur du bloc 0
    let visit_slots = (u64::from(g.symbols_per_visit()) * 8 * 16 / 15) - 16;
    let source_slots = u64::from(g.k()) * 8 * 16 / 15 - 16;
    let t = Instant::now();
    for _ in 0..source_slots {
        s.next_packet(Lane::B).unwrap();
    }
    let src = t.elapsed();
    let repair_slots = visit_slots - source_slots;
    let t = Instant::now();
    for _ in 0..repair_slots {
        s.next_packet(Lane::B).unwrap();
    }
    let rep = t.elapsed();
    assert_eq!(
        s.stats().records_read,
        1,
        "mesure à chaud sans changement de bloc"
    );
    println!(
        "à chaud, sources : {:.2} M paquets/s ({source_slots} appels) ; réparations : {:.2} M paquets/s ({repair_slots} appels)",
        source_slots as f64 / src.as_secs_f64() / 1e6,
        repair_slots as f64 / rep.as_secs_f64() / 1e6
    );

    for policy in [PolicyChoice::P0Carousel, PolicyChoice::default()] {
        let config = TxConfig {
            policy,
            ..TxConfig::default()
        };
        steady_state(&path, &config, &cancel);
    }
    hold_ratio(&path, &cancel);
    let _ = std::fs::remove_file(&path);
}

/// 7. Encodeurs construits pendant 10 min de diffusion simulée (présentations logiques, sans
///    écran) selon les tenues : tenues au rapport 2 (12/6, 16/8, 10/5, 6/3) contre tenues
///    arrondies séparément par `Cadence::for_refresh` à 165, 90 et 50 Hz (17/8, 9/5, 5/3).
fn hold_ratio(path: &std::path::Path, cancel: &AtomicBool) {
    println!("--- tenues B / détails et encodeurs construits (10 min simulées) ---");
    for (hz, hold_b, hold_detail) in [
        (120.0, 12u32, 6u32),
        (165.0, 17, 8),
        (165.0, 16, 8),
        (90.0, 9, 5),
        (90.0, 10, 5),
        (50.0, 5, 3),
        (50.0, 6, 3),
    ] {
        for policy in [PolicyChoice::P0Carousel, PolicyChoice::default()] {
            let config = TxConfig {
                policy,
                ..TxConfig::default()
            };
            let s = TxSession::open(path, &config, &mut |_, _| {}, cancel).expect("open");
            let mut b = Broadcaster::new(
                s,
                BroadcastConfig {
                    hold_b,
                    hold_detail,
                    lanes: LaneSet::ALL,
                    nominal_hz: hz,
                },
            )
            .unwrap();
            let presents = (hz * 600.0) as u64;
            let t = Instant::now();
            for _ in 0..presents {
                b.step().unwrap();
            }
            let built = b.session().stats().records_read;
            println!(
                "  {hz} Hz, tenues {hold_b}/{hold_detail}, {} : {built} encodeurs construits ({:.2}/s simulée), calcul {:.1} s",
                policy.name(),
                built as f64 / 600.0,
                t.elapsed().as_secs_f64()
            );
        }
    }
}

/// Étapes 4 à 6 pour une configuration d'émission donnée.
fn steady_state(path: &std::path::Path, config: &TxConfig, cancel: &AtomicBool) {
    // 4. Régime long 4 voies : latence de chaque appel, séparée selon changement de bloc.
    let mut s = TxSession::open(path, config, &mut |_, _| {}, cancel).expect("open");
    println!(
        "--- ordonnancement {} (cache d'encodeurs : {}) ---",
        config.policy.name(),
        s.encoder_cache_capacity()
    );
    let calls = 2_000_000usize;
    let mut normal_max = Duration::ZERO;
    let mut normal = Vec::with_capacity(calls);
    let mut switch = Vec::new();
    let t0 = Instant::now();
    const CADENCE: [Lane; 7] = [
        Lane::B,
        Lane::H,
        Lane::V,
        Lane::D,
        Lane::H,
        Lane::V,
        Lane::D,
    ];
    for i in 0..calls {
        let lane = CADENCE[i % 7];
        let before = s.stats().records_read;
        let t = Instant::now();
        s.next_packet(lane).unwrap();
        let dt = t.elapsed();
        if s.stats().records_read > before {
            switch.push(dt);
        } else {
            normal_max = normal_max.max(dt);
            normal.push(dt);
        }
    }
    let total = t0.elapsed();
    normal.sort();
    switch.sort();
    println!(
        "régime 4 voies : {calls} appels en {:.3} s = {:.2} M paquets/s (mesure de latence incluse)",
        total.as_secs_f64(),
        calls as f64 / total.as_secs_f64() / 1e6
    );
    println!(
        "  appels sans changement de bloc : p50 {:.2} µs, p99 {:.2} µs, p99.99 {:.1} µs, max {:.0} µs",
        us(percentile(&normal, 0.5)),
        us(percentile(&normal, 0.99)),
        us(percentile(&normal, 0.9999)),
        us(normal_max)
    );
    println!(
        "  appels avec changement de bloc ({}) : p50 {:.0} µs, max {:.0} µs",
        switch.len(),
        us(percentile(&switch, 0.5)),
        us(switch.last().copied().unwrap_or_default())
    );

    // 5. Coût d'une présentation synchrone (4 voies, tenues 6/3).
    let session = TxSession::open(path, config, &mut |_, _| {}, cancel).expect("open");
    let mut b = Broadcaster::new(session, BroadcastConfig::p0_60hz(LaneSet::ALL)).unwrap();
    let mut steps = Vec::new();
    for _ in 0..60_000 {
        let t = Instant::now();
        b.step().unwrap();
        steps.push(t.elapsed());
    }
    steps.sort();
    println!(
        "Broadcaster::step (4 voies, 60 Hz logique, {} présentations) : p50 {:.1} µs, p99 {:.0} µs, max {:.0} µs",
        steps.len(),
        us(percentile(&steps, 0.5)),
        us(percentile(&steps, 0.99)),
        us(*steps.last().unwrap())
    );

    // 6. Pré-calcul consommé à 120 Hz simulés (tenues 12/6) pendant 10 s.
    let session = TxSession::open(path, config, &mut |_, _| {}, cancel).expect("open");
    let b = Broadcaster::new(session, BroadcastConfig::p0_120hz(LaneSet::ALL)).unwrap();
    let mut pipe = FramePipeline::spawn(b, 8).unwrap();
    // Amorçage : remplir la file avant le premier affichage.
    while pipe.ready() < 8 {
        std::thread::sleep(Duration::from_millis(1));
    }
    let period = Duration::from_nanos(8_333_333);
    let mut pending = 0u64;
    let mut frames = 0u64;
    let mut take = Vec::new();
    let start = Instant::now();
    let mut next = start;
    while start.elapsed() < Duration::from_secs(10) {
        next += period;
        let t = Instant::now();
        match pipe.try_next() {
            PipelineEvent::Frame(_) => frames += 1,
            PipelineEvent::Pending => pending += 1,
            other => panic!("{other:?}"),
        }
        take.push(t.elapsed());
        if let Some(wait) = next.checked_duration_since(Instant::now()) {
            std::thread::sleep(wait);
        }
    }
    take.sort();
    println!(
        "pipeline 120 Hz simulés, 10 s : {frames} images, {pending} présentations sans image prête ; retrait p50 {:.1} µs, max {:.0} µs",
        us(percentile(&take, 0.5)),
        us(*take.last().unwrap())
    );
    drop(pipe);
}
