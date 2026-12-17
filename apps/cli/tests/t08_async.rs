//! T08 (DOSSIER §12) : réception asynchrone ; 20 offsets de départ × pertes de paquets
//! indépendantes 10 % et 30 % et pertes en rafales, transport LOGIQUE (`logical`).
//!
//! La campagne complète (rapport `research/reports/T08_logical.md`) est lourde ; elle est ignorée
//! par défaut et se lance par :
//! `cargo test -p vorqalux-lab --release --test t08_async -- --ignored --nocapture`
//!
//! Le test non ignoré est une version réduite (3 offsets, 10 %) qui vérifie la mécanique.
//! Tous les nombres sont des résultats de simulation logique.

mod common;

use std::fmt::Write as _;
use std::path::Path;
use std::time::Instant;

use common::{quantile, random_file, repo_root, temp_dir};
use vorqalux_cli::common::parse_lanes;
use vorqalux_cli::inspect::cycle_slots;
use vorqalux_cli::logical::{run, LogicalOptions, LogicalReport};

/// Une condition de pertes.
#[derive(Clone, Copy)]
struct Condition {
    label: &'static str,
    loss: f64,
    burst: Option<f64>,
}

const CONDITIONS: [Condition; 3] = [
    Condition {
        label: "indépendantes 10 %",
        loss: 0.10,
        burst: None,
    },
    Condition {
        label: "indépendantes 30 %",
        loss: 0.30,
        burst: None,
    },
    Condition {
        label: "rafales 20 % (moy. 160 paquets)",
        loss: 0.20,
        burst: Some(160.0),
    },
];

struct Run {
    complete: bool,
    sha_ok: bool,
    slots: u64,
    fragments_evicted: u64,
}

#[allow(clippy::too_many_arguments)]
fn one(
    file: &Path,
    work: &Path,
    lanes: &str,
    c: Condition,
    offset: u64,
    seed: u64,
    budget: u64,
    expected_sha: &str,
) -> (Run, LogicalReport) {
    let store = work.join(format!("store-{seed}-{offset}-{lanes}"));
    let _ = std::fs::remove_dir_all(&store);
    let mut o = LogicalOptions::new(file.to_path_buf(), store.clone());
    o.loss = c.loss;
    o.burst = c.burst;
    o.lanes = parse_lanes(lanes).unwrap();
    o.start_offset = offset;
    o.seed = seed;
    o.max_slots = Some(budget);
    // Décodage synchrone : la fin est constatée au slot où le dernier bloc devient décodable,
    // indépendamment de la latence de calcul (avec des threads, la boucle de paquets, non
    // cadencée, continuerait pendant le décodage et gonflerait le nombre de slots).
    o.workers = 0;
    // Cadences P0 relatives : les détails émettent deux fois plus vite que B.
    o.p0_rates = lanes != "b";
    let mut sink = Vec::new();
    let r = run(&o, &mut sink).expect("transport logique");
    let _ = std::fs::remove_dir_all(&store);
    let sha_ok = r
        .final_file
        .as_ref()
        .is_some_and(|f| f.sha256 == expected_sha);
    if r.complete {
        assert!(sha_ok, "fichier final incorrect");
    }
    (
        Run {
            complete: r.complete,
            sha_ok,
            slots: r.slots_per_lane,
            fragments_evicted: r.rx.fragments_evicted,
        },
        r,
    )
}

/// Offsets répartis sur un cycle, décalés pour tomber au milieu d'un symbole.
fn offsets(n: u64, cycle: u64) -> Vec<u64> {
    (0..n).map(|i| i * cycle / n + 7 * i + 3).collect()
}

#[test]
fn t08_reduced_three_offsets_10_percent() {
    let dir = temp_dir("t08-reduced");
    let file = dir.join("t08.bin");
    // Un seul chunk : chaque run décode un bloc RaptorQ (lent en profil de test).
    let sha = random_file(&file, 100_000, 0x7008);
    let cycle = cycle_slots(1, 1024, 256);
    for (i, off) in offsets(3, cycle).into_iter().enumerate() {
        let (run, r) = one(
            &file,
            &dir,
            "b",
            CONDITIONS[0],
            off,
            100 + i as u64,
            20 * cycle,
            &sha,
        );
        println!(
            "[simulation logique] offset {off} : {} slots/voie ({:.2} cycle), statut {}",
            run.slots,
            run.slots as f64 / cycle as f64,
            r.status
        );
        assert!(run.complete && run.sha_ok);
        assert!(
            run.slots < 20 * cycle,
            "fin constatée dans la boucle, pas au budget"
        );
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
#[ignore = "campagne complète : cargo test -p vorqalux-lab --release --test t08_async -- --ignored --nocapture"]
fn t08_full_campaign_writes_report() {
    let t = Instant::now();
    let dir = temp_dir("t08-full");
    let file = dir.join("t08.bin");
    // 8 chunks (2 Mio − 1000 octets) : C = 8, d = 3, K = 1025, R = 257.
    let len = 8 * 262_144 - 1000;
    let sha = random_file(&file, len, 0x7008_0008);
    let (c, k, r) = (8u32, 1025u32, 257u32);
    let cycle = cycle_slots(c, k, r);
    let budget = 40 * cycle;
    let offs = offsets(20, cycle);
    let mut md = String::new();
    let _ = writeln!(md, "# T08 - réception asynchrone, transport logique\n");
    let _ = writeln!(
        md,
        "**Résultats de SIMULATION LOGIQUE** (`vorqalux-lab logical`) : paquets V1 du carrousel P0 → \
         modèle de pertes de paquets → récepteur persistant `vq-rx` complet (assemblage, magasin \
         sur disque, RaptorQ, Merkle, SHA-256 final). Aucun canal optique, aucun matériel.\n"
    );
    let _ = writeln!(md, "Commande exacte :\n\n```\ncargo test -p vorqalux-lab --release --test t08_async -- --ignored --nocapture\n```\n");
    let _ = writeln!(
        md,
        "Équivalent CLI d'un run : `vorqalux-lab logical t08.bin --store DIR --loss 0.3 --lanes b \
         --start-offset N --seed S --max-slots {budget} --workers 0 --json` \
         (rafales : `--loss 0.2 --burst 160` ; B+H+V+D : `--lanes bhvd --p0-rates`).\n"
    );
    let _ = writeln!(md, "## Paramètres\n");
    let _ = writeln!(
        md,
        "- fichier pseudo-aléatoire de {len} octets (SplitMix64, graine 0x70080008) : C = {c}, \
         K = {k}, R = {r}\n- cycle complet d'une voie : {cycle} slots (C·(K+R)·8 fragments + 1 slot manifeste sur 16)\n\
         - 20 offsets de départ répartis sur un cycle (`i·cycle/20 + 7i + 3` slots émis avant l'arrivée du récepteur)\n\
         - budget : {budget} slots par voie (40 cycles) ; au-delà, le run est compté en échec (censuré)\n\
         - graines de pertes appariées : la même graine pour B seule et B+H+V+D\n\
         - un paquet sur 32 traverse le mot de code complet RS(96,60) + CRC\n\
         - cadences relatives P0 (option `--p0-rates` pour B+H+V+D) : à chaque tour, B émet 1 paquet \
         et H, V, D en émettent 2 chacune (tenues 6/3 à 60 Hz) ; un tour est donc un slot de B, soit \
         1/180 s au rythme nominal P0 60 Hz (18 tuiles × 10 états/s) : conversion indicative, sans \
         perte de capture ni latence de décodage\n"
    );
    let _ = writeln!(md, "## Résultats\n");
    let _ = writeln!(
        md,
        "| Voies | Pertes | Réussite (budget 40 cycles) | Médiane (slots de B) | p95 (slots de B) | Médiane (cycles) | p95 (cycles) | Médiane ≈ s | p95 ≈ s | Fragments évincés (médiane) |"
    );
    let _ = writeln!(md, "|---|---|---|---:|---:|---:|---:|---:|---:|---:|");
    let mut detail = String::new();
    for lanes in ["b", "bhvd"] {
        for cond in CONDITIONS {
            let mut slots = Vec::new();
            let mut ok = 0;
            let mut per_run = Vec::new();
            let mut evicted = Vec::new();
            for (i, &off) in offs.iter().enumerate() {
                let seed = 8000 + i as u64;
                let (run, _) = one(&file, &dir, lanes, cond, off, seed, budget, &sha);
                evicted.push(run.fragments_evicted as f64);
                if run.complete && run.sha_ok {
                    ok += 1;
                    slots.push(run.slots as f64);
                } else {
                    // Échec : censuré à +infini pour les quantiles.
                    slots.push(f64::INFINITY);
                }
                per_run.push(if run.complete {
                    run.slots.to_string()
                } else {
                    format!(">{budget}")
                });
            }
            slots.sort_by(f64::total_cmp);
            evicted.sort_by(f64::total_cmp);
            let med_evicted = quantile(&evicted, 0.5);
            let med = quantile(&slots, 0.5);
            let p95 = quantile(&slots, 0.95);
            let fmt = |v: f64| {
                if v.is_finite() {
                    format!("{v:.0}")
                } else {
                    format!("> {budget} (censuré)")
                }
            };
            let cyc = |v: f64| {
                if v.is_finite() {
                    format!("{:.2}", v / cycle as f64)
                } else {
                    "> 40".into()
                }
            };
            let secs = |v: f64| {
                if v.is_finite() {
                    format!("{:.0}", v / 180.0)
                } else {
                    "-".into()
                }
            };
            let label = if lanes == "b" { "B" } else { "B+H+V+D" };
            let _ = writeln!(
                md,
                "| {label} | {} | {ok}/20 | {} | {} | {} | {} | {} | {} | {med_evicted:.0} |",
                cond.label,
                fmt(med),
                fmt(p95),
                cyc(med),
                cyc(p95),
                secs(med),
                secs(p95)
            );
            let _ = writeln!(detail, "- {label}, {} : {}", cond.label, per_run.join(", "));
            println!(
                "[simulation logique] {label} {} : {ok}/20, médiane {} slots, p95 {} slots",
                cond.label,
                fmt(med),
                fmt(p95)
            );
        }
    }
    let _ = writeln!(
        md,
        "\nQuantiles : rang le plus proche sur les 20 runs, échecs comptés à +∞ (p95 non \
         conditionnel aux succès). Petit échantillon (n = 20) : à lire comme une indication.\n"
    );
    let _ = writeln!(md, "## Slots par voie de chaque run (offset croissant)\n");
    md.push_str(&detail);
    let _ = writeln!(
        md,
        "\n## Lecture et limites\n\n\
         - Une voie P0 fragmente chaque symbole de 256 octets en 8 paquets : un symbole n'est utile que si ses \
         8 fragments arrivent. Avec des pertes indépendantes p, la probabilité de recevoir un symbole complet \
         en une visite vaut (1−p)^8 : 43 % à 10 %, 5,8 % à 30 %. Les rafales concentrent les pertes sur peu de \
         symboles, d'où un coût moindre à taux moyen comparable.\n\
         - Les fragments d'un symbole incomplet ne sont gardés que dans un LRU d'assemblage borné \
         (4096 symboles par défaut dans `vq-rx`) ; avec C = {c}, un cycle compte {} symboles par voie, donc les \
         fragments partiels sont évincés avant la revisite du bloc (colonne « fragments évincés » : compteur \
         `fragments_evicted` du récepteur). Les sources (ESI < K) sont réémises à chaque \
         visite et les réparations changent d'époque : c'est ce qui permet la fin du transfert.\n\
         - B+H+V+D : les 4 voies partent à des offsets floor(lane·C/4) et émettent des réparations distinctes ; \
         le gain observé est en slots de B (donc en temps), avec 7 paquets émis par tour au lieu \
         d'un ; ce n'est pas un débit optique mesuré.\n\
         - Durée murale de la campagne sur la machine de développement : {:.0} s.\n",
        c * (k + r),
        t.elapsed().as_secs_f64()
    );
    let path = repo_root()
        .join("research")
        .join("reports")
        .join("T08_logical.md");
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, md).expect("écriture du rapport");
    println!("rapport écrit : {}", path.display());
    let _ = std::fs::remove_dir_all(&dir);
}
