//! Sous-commandes `codes` (évaluation hors ligne de codes sur un jeu de captures) et
//! `codes-bench` (banc synthétique : seuils BI-AWGN / BSC, coût de décodage, équivalence
//! « mot nul + signes »). Méthode et limites : `research/lab/docs/CODES.md`.

use std::collections::BTreeSet;
use std::io::Write as _;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use vq_lab_core::analyze::analyze_capture_with;
use vq_lab_core::capture::CaptureSet;
use vq_lab_core::codebench::{equivalence, single_thread_speed, threshold, Channel, Threshold};
use vq_lab_core::ldpc::{
    default_alpha, default_profile, parse_profile, profile_string, LdpcCode, MinSum,
};
use vq_lab_core::llr::LlrKind;
use vq_lab_core::modulation::ModulationRegistry;
use vq_lab_core::output::write_report;
use vq_lab_core::softcode::{
    build_codes, codes_summary, held_out, merge_reports, parse_selection, run_codes, soft_sink,
    write_codes, write_held_out, CodeSpec, CodesOptions, Interleave, RsCodec, SoftStore,
};

use crate::AnalysisArgs;

/// Options de `vqlab codes`.
#[derive(clap::Args)]
pub struct CodesArgs {
    /// Répertoire du jeu de captures.
    capture: PathBuf,
    /// Répertoire des résultats (l'analyse complète est écrite dans `<out>/analyse`).
    #[arg(long)]
    out: PathBuf,
    #[command(flatten)]
    args: AnalysisArgs,
    /// Modèle des LLR utilisés pour décoder : gauss ou hist (les deux sont évalués en GMI).
    #[arg(long, default_value = "gauss")]
    llr: String,
    /// Longueurs des codes LDPC (bits ; divisibles par le dénominateur de chaque rendement, par
    /// exemple 18720 à 1/3, 16576 à 1/2, 18088 à 4/7 pour les codes alignés FF1 de l'ADR 0012).
    #[arg(long, default_value = "2016,16128")]
    lengths: String,
    /// Rendements des codes LDPC.
    #[arg(long, default_value = "1/4,1/3,1/2,2/3,3/4,5/6")]
    rates: String,
    /// k des codes RS(255, k) de référence (dur et à effacements).
    #[arg(long, default_value = "64,85,127,170,191,213,223")]
    rs_k: String,
    /// Entrelacements comparés : aucun, etat (permutation de l'état), suiteK (K états consécutifs
    /// concaténés, sans permutation), etatsK (K états concaténés et permutés). À empaquetage égal :
    /// aucun / etat, suiteK / etatsK.
    #[arg(long, default_value = "aucun,etat,suite3,etats3")]
    interleave: String,
    /// Itérations LDPC au plus.
    #[arg(long, default_value_t = 50)]
    iter: u32,
    /// Facteur du min-somme normalisé imposé à tous les codes (sinon celui de chaque code).
    #[arg(long)]
    alpha: Option<f32>,
    /// Blocs décodés au plus par (condition, classe, code, entrelacement).
    #[arg(long, default_value_t = 4000)]
    max_blocks: usize,
    /// Conditions évaluées (étiquettes séparées par des virgules ; toutes sinon).
    #[arg(long)]
    conds: Option<String>,
    /// Conditions par lot (0 = toutes en une passe). Chaque lot relit le jeu : la mémoire des
    /// décisions conservées ne porte alors que sur les conditions du lot (CODES.md §7).
    #[arg(long, default_value_t = 0)]
    batch: usize,
    /// `best.json` d'un AUTRE passage de `vqlab codes` (autre jeu) : ses codes choisis sont
    /// évalués sur ce jeu, sans biais de sélection (`heldout.csv`).
    #[arg(long)]
    select_from: Option<PathBuf>,
}

/// Options de `vqlab codes-bench`.
#[derive(clap::Args)]
pub struct BenchArgs {
    /// Répertoire des résultats.
    #[arg(long)]
    out: PathBuf,
    /// Longueurs des codes LDPC (bits).
    #[arg(long, default_value = "2016,16128")]
    lengths: String,
    /// Rendements des codes LDPC.
    #[arg(long, default_value = "1/4,1/3,1/2,2/3,3/4,5/6")]
    rates: String,
    /// k des codes RS(255, k) (décision dure) mesurés à titre de référence.
    #[arg(long, default_value = "64,85,127,170,191,213")]
    rs_k: String,
    /// Canaux : awgn, bsc.
    #[arg(long, default_value = "awgn,bsc")]
    channels: String,
    /// Taux d'erreur de bloc définissant le seuil.
    #[arg(long, default_value_t = 0.01)]
    target: f64,
    /// Bits codés par point de mesure (blocs = bits / n, au moins 200).
    #[arg(long, default_value_t = 8_000_000)]
    bits_per_point: u64,
    /// Pas de dichotomie.
    #[arg(long, default_value_t = 12)]
    steps: u32,
    /// Itérations LDPC au plus.
    #[arg(long, default_value_t = 50)]
    iter: u32,
    /// Facteur du min-somme normalisé imposé (sinon celui recommandé pour chaque rendement).
    #[arg(long)]
    alpha: Option<f32>,
    /// Profil imposé « rendement=profil » (exploration), répétable, ex. « 1/2=3:3,10:1 ».
    #[arg(long)]
    profile: Vec<String>,
    /// Blocs du test d'équivalence mot nul / vrai mot (0 = sans).
    #[arg(long, default_value_t = 400)]
    equiv_blocks: u64,
    /// Graine du bruit.
    #[arg(long, default_value_t = 1)]
    seed: u64,
}

fn parse_rates(s: &str) -> Result<Vec<(u32, u32)>, String> {
    s.split(',')
        .map(|r| {
            let (a, b) = r
                .trim()
                .split_once('/')
                .ok_or_else(|| format!("rendement « {r} » : attendu a/b"))?;
            let (a, b): (u32, u32) = (
                a.parse().map_err(|_| format!("rendement « {r} »"))?,
                b.parse().map_err(|_| format!("rendement « {r} »"))?,
            );
            if a == 0 || a >= b {
                return Err(format!("rendement « {r} » hors de ]0, 1["));
            }
            Ok((a, b))
        })
        .collect()
}

fn parse_list(s: &str, what: &str) -> Result<Vec<usize>, String> {
    s.split(',')
        .filter(|x| !x.trim().is_empty())
        .map(|x| x.trim().parse().map_err(|_| format!("{what} « {x} »")))
        .collect()
}

/// `vqlab codes`.
pub fn cmd_codes(a: CodesArgs, registry: &ModulationRegistry) -> Result<(), String> {
    let e = |x: vq_lab_core::LabError| x.to_string();
    let (c, opts) = a.args.load()?;
    let filter = match &a.conds {
        None => None,
        Some(list) => {
            let mut set = BTreeSet::new();
            for l in list.split(',').map(str::trim).filter(|l| !l.is_empty()) {
                let i = c
                    .conditions
                    .iter()
                    .position(|x| x.label == l)
                    .ok_or_else(|| format!("--conds : condition « {l} » inconnue"))?;
                set.insert(i as u16);
            }
            Some(set)
        }
    };
    let llr = LlrKind::parse(&a.llr).ok_or_else(|| format!("--llr « {} »", a.llr))?;
    let interleaves = a
        .interleave
        .split(',')
        .map(|s| Interleave::parse(s.trim()).ok_or_else(|| format!("--interleave « {s} »")))
        .collect::<Result<Vec<_>, _>>()?;
    let t = Instant::now();
    let codes = build_codes(
        &parse_list(&a.lengths, "--lengths")?,
        &parse_rates(&a.rates)?,
        &parse_list(&a.rs_k, "--rs-k")?,
    )?;
    eprintln!(
        "{} codes construits en {:.1} s",
        codes.len(),
        t.elapsed().as_secs_f64()
    );
    let selection = match &a.select_from {
        None => None,
        Some(p) => {
            let txt = std::fs::read_to_string(p)
                .map_err(|x| format!("--select-from {} : {x}", p.display()))?;
            Some(parse_selection(&txt)?)
        }
    };
    let copts = CodesOptions {
        llr,
        interleaves,
        decoder: MinSum {
            alpha: a.alpha,
            max_iter: a.iter,
        },
        max_blocks: a.max_blocks.max(1),
        ..Default::default()
    };
    // Lots de conditions : `None` = une seule passe avec le filtre demandé.
    let batches: Vec<Option<BTreeSet<u16>>> = if a.batch == 0 {
        vec![filter]
    } else {
        let all: Vec<u16> = match filter {
            Some(f) => f.into_iter().collect(),
            None => (0..c.conditions.len() as u16).collect(),
        };
        all.chunks(a.batch)
            .map(|ch| Some(ch.iter().copied().collect()))
            .collect()
    };
    let nb = batches.len();
    let mut parts = Vec::new();
    let mut report = None;
    for (bi, f) in batches.into_iter().enumerate() {
        let store = Arc::new(Mutex::new(SoftStore::new(f)));
        let mut set = CaptureSet::open(&a.capture).map_err(e)?;
        let t = Instant::now();
        let rep = analyze_capture_with(
            &mut set,
            &c,
            registry,
            opts.clone(),
            Some(soft_sink(store.clone())),
            |i, n| {
                if i % 10 == 0 || i == n {
                    eprint!("\ranalyse (lot {}/{nb}) {i}/{n}", bi + 1);
                }
            },
        )
        .map_err(e)?;
        eprintln!(" ({:.1} s)", t.elapsed().as_secs_f64());
        drop(set);
        let store = std::mem::take(&mut *store.lock().map_err(|_| "magasin verrouillé")?);
        eprintln!(
            "mémoire : décisions conservées {:.1} Mio, évaluation de la plus grosse condition \
             ≈ {:.1} Mio de plus",
            store.bytes() as f64 / 1_048_576.0,
            store.eval_bytes() as f64 / 1_048_576.0
        );
        parts.push(run_codes(&rep, &store, &codes, &copts, |label| {
            eprintln!("codes : {label}");
        }));
        drop(store);
        if report.is_none() {
            write_report(&rep, &a.out.join("analyse")).map_err(e)?;
            report = Some(rep);
        }
    }
    let report = report.ok_or("aucun lot")?;
    let r = merge_reports(parts).ok_or("aucun lot")?;
    write_codes(&r, &report, &a.out).map_err(e)?;
    print!("{}", codes_summary(&r, &report));
    if let Some(sel) = &selection {
        let h = held_out(&r, sel);
        let txt = write_held_out(&h, &report, &a.out).map_err(e)?;
        print!("{txt}");
        let mut sum = std::fs::read_to_string(a.out.join("summary_codes.txt")).unwrap_or_default();
        sum.push_str(&txt);
        std::fs::write(a.out.join("summary_codes.txt"), sum).map_err(|x| x.to_string())?;
    }
    println!(
        "\ncodes.csv, codes_states.csv, gmi.csv, best.csv, best.json{}, codes.json, summary_codes.txt et analyse/ dans {}",
        if selection.is_some() { ", heldout.csv" } else { "" },
        a.out.display()
    );
    Ok(())
}

/// Ligne du banc : seuil, profil et α, (Mbit/s, itérations, BLER) sur un fil au seuil et au
/// point facile.
type BenchRow = (Threshold, String, (f64, f64, f64), (f64, f64, f64));

fn fmt(x: f64) -> String {
    if x.is_finite() {
        format!("{x:.6e}")
    } else {
        "NaN".into()
    }
}

/// `vqlab codes-bench`.
pub fn cmd_bench(a: BenchArgs) -> Result<(), String> {
    std::fs::create_dir_all(&a.out).map_err(|x| x.to_string())?;
    let dec = MinSum {
        alpha: a.alpha,
        max_iter: a.iter,
    };
    let rates = parse_rates(&a.rates)?;
    let mut overrides = Vec::new();
    for p in &a.profile {
        let (r, prof) = p
            .split_once('=')
            .ok_or_else(|| format!("--profile « {p} » : attendu a/b=profil"))?;
        let r = parse_rates(r)?[0];
        let prof = parse_profile(prof).ok_or_else(|| format!("--profile « {p} »"))?;
        overrides.push((r, prof));
    }
    let mut codes: Vec<(CodeSpec, String)> = Vec::new();
    for n in parse_list(&a.lengths, "--lengths")? {
        for &(num, den) in &rates {
            let prof = overrides
                .iter()
                .find(|(r, _)| *r == (num, den))
                .map_or_else(|| default_profile(num, den), |(_, p)| p.clone());
            if n % den as usize != 0 {
                return Err(format!("n = {n} non divisible par {den}"));
            }
            let k = n / den as usize * num as usize;
            let mut c = LdpcCode::ira(n, k, &prof, LdpcCode::canonical_seed(n, k))
                .map_err(|x| x.to_string())?;
            c.alpha = a.alpha.unwrap_or(default_alpha(num, den));
            if c.has_four_cycles() {
                return Err(format!("{} : cycle de longueur 4", c.name()));
            }
            let label = format!("{} alpha={}", profile_string(&prof), c.alpha);
            codes.push((CodeSpec::Ldpc(Arc::new(c)), label));
        }
    }
    for k in parse_list(&a.rs_k, "--rs-k")? {
        let c = vq_wire_rs(k)?;
        codes.push((CodeSpec::RsHard(c), String::new()));
    }
    let channels: Vec<Channel> = a
        .channels
        .split(',')
        .map(|s| match s.trim() {
            "awgn" => Ok(Channel::Awgn),
            "bsc" => Ok(Channel::Bsc),
            x => Err(format!("--channels « {x} »")),
        })
        .collect::<Result<_, _>>()?;
    let mut rows: Vec<BenchRow> = Vec::new();
    let mut equivs = Vec::new();
    let t0 = Instant::now();
    for &ch in &channels {
        for (code, prof) in &codes {
            let blocks = (a.bits_per_point / code.n_bits() as u64).max(200);
            let th = threshold(code, ch, a.target, blocks, a.seed, &dec, a.steps);
            let sb = (2_000_000 / code.n_bits() as u64).max(40);
            let (thr_speed, easy_speed) = if th.threshold.is_finite() {
                let easy = match ch {
                    Channel::Awgn => th.threshold / 10f64.powf(1.0 / 20.0),
                    Channel::Bsc => th.threshold / 2.0,
                };
                (
                    single_thread_speed(code, ch, th.threshold, sb, a.seed, &dec),
                    single_thread_speed(code, ch, easy, sb, a.seed, &dec),
                )
            } else {
                (
                    (f64::NAN, f64::NAN, f64::NAN),
                    (f64::NAN, f64::NAN, f64::NAN),
                )
            };
            eprintln!(
                "[{:6.1} s] {} {:<18} seuil {:.4} (limite {:.4}, écart {:.3}{}) BLER {:.4}, à bruit indépendant {:.4} \
                 ({} blocs) ; revalidé {:.4} (écart {:.3}) ; {:.2} Mbit/s au seuil, {:.2} Mbit/s facile (un fil)",
                t0.elapsed().as_secs_f64(),
                ch.name(),
                code.name(),
                th.threshold,
                th.limit,
                th.gap,
                if ch == Channel::Awgn { " dB" } else { " ×" },
                th.at.bler(),
                th.check.bler(),
                th.check.blocks,
                th.threshold_checked,
                th.gap_checked,
                thr_speed.0,
                easy_speed.0
            );
            if ch == Channel::Awgn && a.equiv_blocks > 0 && th.threshold.is_finite() {
                if let CodeSpec::Ldpc(l) = code {
                    let q = equivalence(l, th.threshold, a.equiv_blocks, a.seed, &dec);
                    equivs.push((code.name(), q));
                }
            }
            rows.push((th, prof.clone(), thr_speed, easy_speed));
        }
    }
    let mut f = std::io::BufWriter::new(
        std::fs::File::create(a.out.join("bench.csv")).map_err(|x| x.to_string())?,
    );
    let w = |f: &mut std::io::BufWriter<std::fs::File>, s: String| {
        writeln!(f, "{s}").map_err(|x| x.to_string())
    };
    w(
        &mut f,
        "channel,code,n,k,rate,profile,alpha,max_iter,target_bler,blocks_per_point,threshold,\
         shannon_limit,gap,esn0_db,ebn0_db,capacity_at_threshold,rate_over_capacity,bler_at_threshold,\
         iter_mean_at_threshold,undetected_at_threshold,mbit_s_1thread_threshold,iter_speed_threshold,\
         mbit_s_1thread_easy,iter_speed_easy,check_blocks,bler_check,bler_check_ci_lo,\
         bler_check_ci_hi,threshold_checked,gap_checked,bler_at_checked"
            .into(),
    )?;
    for (th, label, ts, es) in &rows {
        let (prof, alpha) = label.split_once(" alpha=").unwrap_or((label.as_str(), ""));
        w(
            &mut f,
            format!(
                "{},\"{}\",{},{},{},\"{}\",{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{}",
                th.channel.name(),
                th.code,
                th.n,
                th.k,
                fmt(th.k as f64 / th.n as f64),
                prof,
                alpha,
                a.iter,
                th.target,
                th.blocks,
                fmt(th.threshold),
                fmt(th.limit),
                fmt(th.gap),
                fmt(th.esn0_db),
                fmt(th.ebn0_db),
                fmt(th.capacity_at_threshold),
                fmt(th.rate_over_capacity),
                fmt(th.at.bler()),
                fmt(th.at.iterations as f64 / th.at.blocks.max(1) as f64),
                th.at.undetected,
                fmt(ts.0),
                fmt(ts.1),
                fmt(es.0),
                fmt(es.1),
                th.check.blocks,
                fmt(if th.check.blocks > 0 {
                    th.check.bler()
                } else {
                    f64::NAN
                }),
                fmt(th.check_bler_ci95.0),
                fmt(th.check_bler_ci95.1),
                fmt(th.threshold_checked),
                fmt(th.gap_checked),
                fmt(if th.at_checked.blocks > 0 {
                    th.at_checked.bler()
                } else {
                    f64::NAN
                })
            ),
        )?;
    }
    f.flush().map_err(|x| x.to_string())?;
    let mut f = std::io::BufWriter::new(
        std::fs::File::create(a.out.join("equivalence.csv")).map_err(|x| x.to_string())?,
    );
    w(
        &mut f,
        "code,sigma,blocks,same_noise_mismatches,ok_codeword,ok_zero,bler_codeword_ci_lo,\
         bler_codeword_ci_hi,bler_zero_ci_lo,bler_zero_ci_hi"
            .into(),
    )?;
    for (name, q) in &equivs {
        w(
            &mut f,
            format!(
                "\"{name}\",{},{},{},{},{},{},{},{},{}",
                fmt(q.sigma),
                q.blocks,
                q.same_noise_mismatches,
                q.ok_codeword,
                q.ok_zero,
                fmt(q.bler_codeword_ci95.0),
                fmt(q.bler_codeword_ci95.1),
                fmt(q.bler_zero_ci95.0),
                fmt(q.bler_zero_ci95.1)
            ),
        )?;
        println!(
            "équivalence {name} σ = {:.4} : {} blocs, {} écart(s) à bruit commun ; BLER vrai mot {}/{} [{:.3} ; {:.3}], mot nul {}/{} [{:.3} ; {:.3}]",
            q.sigma,
            q.blocks,
            q.same_noise_mismatches,
            q.blocks - q.ok_codeword,
            q.blocks,
            q.bler_codeword_ci95.0,
            q.bler_codeword_ci95.1,
            q.blocks - q.ok_zero,
            q.blocks,
            q.bler_zero_ci95.0,
            q.bler_zero_ci95.1
        );
    }
    f.flush().map_err(|x| x.to_string())?;
    let json: Vec<serde_json::Value> = rows
        .iter()
        .map(|(th, prof, ts, es)| {
            serde_json::json!({
                "threshold": th, "profile": prof,
                "mbit_s_1thread_threshold": ts.0, "mbit_s_1thread_easy": es.0,
            })
        })
        .collect();
    std::fs::write(
        a.out.join("bench.json"),
        serde_json::to_string_pretty(&json).map_err(|x| x.to_string())?,
    )
    .map_err(|x| x.to_string())?;
    println!(
        "SYNTHÉTIQUE : {} seuils en {:.1} s ; bench.csv, equivalence.csv, bench.json dans {}",
        rows.len(),
        t0.elapsed().as_secs_f64(),
        a.out.display()
    );
    Ok(())
}

fn vq_wire_rs(k: usize) -> Result<RsCodec, String> {
    RsCodec::new(255, k).map_err(|e| e.to_string())
}
