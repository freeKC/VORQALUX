//! `vq_fast_bench` : banc de mesure du récepteur FF1 sur l'appareil (ADR 0012 D6, lots L6 et
//! L8a). Un exécutable en ligne de commande, sans interface, pour Windows (essais sur PC) et
//! aarch64-linux-android (`adb shell`, depuis /data/local/tmp). Aucun accès réseau ; aucun
//! identifiant d'appareil lu ni écrit.
//!
//! ```text
//! vq_fast_bench <commande> [--out DOSSIER] [--label NOM] [options]
//!
//!   info                      cœurs et classes de cœurs, fréquences, gouverneur, cœurs permis
//!                             (cpuset), températures lisibles, mémoire, taille de page, version
//!                             et empreinte de configuration
//!   stages --capture DIR [--frames a..b] [--affinity SPEC] [--repeat R] [--copies K]
//!          [--markers les-deux|complet|suivi] [--register-every N] [--detect-iso]
//!          [--budget-s S] [--no-preload] [--experimental-codes]
//!          [--neighbor-eq non|oui|les-deux|oui:SPEC[,…]] [--skip-policy non|oui|les-deux]
//!                             coût par étage de la chaîne FF1 sur UN fil (épinglé sauf Windows),
//!                             détection complète ET suivi des marqueurs avec recalage amorti
//!                             (N = 2 par défaut, celui du temps réel) côte à côte ; p50 / p95 / max par image et par
//!                             état ; empreintes du décodage et des blocs ; avec
//!                             --skip-policy (ACC-02) : politique de saut d'une session
//!                             mêlée (`_saut`), coût par seconde de flux et rapport par type
//!   realtime --capture DIR [--frames a..b] [--speed X] [--seconds S] [--front-threads 2]
//!          [--ldpc-threads 2] [--input-queue 3] [--calib-queue 4] [--ldpc-queue 4]
//!          [--register-every 4] [--no-tracking] [--no-degrade] [--capped-iterations 20]
//!          [--affinity-front SPEC] [--affinity-calib SPEC] [--affinity-ldpc SPEC]
//!          [--affinity-submit SPEC] [--experimental-codes] [--neighbor-eq]
//!          [--single-pass] [--no-skip-policy]
//!                             pipeline temps réel (Ff1Realtime) sur le jeu rejoué en boucle au
//!                             rythme du capteur : images jetées, états perdus, retards par étage ;
//!                             --single-pass (ACC-02) : une seule passe, sans boucle ni nouvelle
//!                             époque (la politique de saut garde son état), compteurs par type
//!   ldpc [--codes 0,1,2,3] [--affinity SPEC] [--threads 1,2] [--blocks 64] [--passes 3]
//!        [--max-iter 50] [--budget-s S]
//!                             débit du décodeur entier par lots de 16, mots synthétiques
//!   ingest [--size-mib 30] [--code 3] [--affinity SPEC] [--work DIR] [--seed N]
//!                             débit d'ingestion de vq-rx (Ff1Ingest) sur états logiques
//!   thermal --seconds S [--threads 5] [--interval-s 10] [--affinity SPEC]
//!                             charge soutenue, relevé de température et de débit
//!   excerpt --capture DIR --frames a..b --out DIR2
//!                             extrait valide d'un jeu vqlab-capture-1 (à pousser sur l'appareil)
//!   compare --stages A.json [--other B.json] [--etats etats.csv] [--config complet]
//!                             mêmes états et blocs que fast-decode / qu'un autre appareil ?
//! ```
//!
//! SPEC d'affinité : `aucune` (défaut), `c0`…`cN` (classes de cœurs, de la plus lente à la plus
//! rapide, voir `info`), `petit`, `grand`, ou une liste `4,5` / `cpu:4,5`. Sous Windows, aucun
//! épinglage (dit dans chaque sortie).
//!
//! Sorties : texte sur la sortie standard ET dans `DOSSIER/<commande>[_<label>].txt`, JSON dans
//! `DOSSIER/<commande>[_<label>].json`. Codes de retour : 0 succès ; 1 erreur d'exécution
//! (fichier illisible, jeu abîmé, échec de vq-rx…) ; 2 usage ; 4 désaccord (`compare`) ou calcul
//! non reproductible (`stages` : empreintes différentes entre répétitions ou copies) ; 5
//! épinglage demandé mais NON EFFECTIF (refusé par le noyau, ou fil vu sur un autre cœur) : les
//! chiffres ne sont pas attribuables à la classe de cœurs demandée (sorties écrites quand même).
//! Une classe dont aucun cœur n'est en ligne et permis au processus est refusée (code 2).

// Grands objets `json!` (commande realtime) : la limite de récursion par défaut ne suffit pas.
#![recursion_limit = "256"]

mod capture;
mod compare;
mod ingest;
mod ldpc;
mod realtime;
mod stages;
mod sys;
mod thermal;
mod util;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use serde_json::{json, Value};
use vq_fast::ff1::Ff1ReceiverConfig;

use util::{sha256_hex, Args, Range};

/// Empreinte des sources compilées (posée par research/tools/ff1_bench_phone.sh au moment du build).
const SOURCES: Option<&str> = option_env!("VQ_BENCH_SOURCES");

/// Empreinte de la configuration du récepteur et des décodeurs (identique sur PC et téléphone
/// si le même code est compilé).
fn config_fingerprint() -> (String, String) {
    let text = format!(
        "{:?}|{:?}|{:?}|{}|{:?}",
        Ff1ReceiverConfig::default(),
        vq_softfec::FF1_CODES,
        vq_softfec::IntMinSum::default(),
        vq_softfec::LLR_SCALE,
        ldpc::THRESHOLDS
    );
    (sha256_hex(text.as_bytes())[..16].to_string(), text)
}

fn header(cmd: &str) -> Value {
    let (fp, _) = config_fingerprint();
    json!({
        "outil": "vq_fast_bench",
        "commande": cmd,
        "version": env!("CARGO_PKG_VERSION"),
        "sources": SOURCES.unwrap_or("non renseignée (construit hors de research/tools/ff1_bench_phone.sh)"),
        "cible": format!("{}-{}", std::env::consts::ARCH, std::env::consts::OS),
        "profil": if cfg!(debug_assertions) { "debug" } else { "release" },
        "empreinte_configuration": fp,
        "horodatage_unix_s": std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0),
    })
}

fn usage() -> ExitCode {
    eprintln!(
        "usage : vq_fast_bench info|stages|realtime|ldpc|ingest|thermal|excerpt|compare [--out DOSSIER] [--label NOM] [options]\n\
         (aide détaillée : en-tête de crates/fast/devbench/src/main.rs, research/reports/FF1_L8a_banc_appareil.md)"
    );
    ExitCode::from(2)
}

fn write_out(out: &Path, name: &str, j: Value, text: &str, cmd: &str) -> Result<(), String> {
    fs::create_dir_all(out).map_err(|e| format!("création de {} : {e}", out.display()))?;
    let mut h = header(cmd);
    if let (Some(h), Value::Object(b)) = (h.as_object_mut(), j) {
        h.extend(b);
    }
    let p = out.join(format!("{name}.json"));
    fs::write(
        &p,
        serde_json::to_string_pretty(&h).map_err(|e| e.to_string())?,
    )
    .map_err(|e| format!("écriture de {} : {e}", p.display()))?;
    let pt = out.join(format!("{name}.txt"));
    fs::write(&pt, text).map_err(|e| format!("écriture de {} : {e}", pt.display()))?;
    Ok(())
}

fn affinity_of(a: &Args, key: &str, topo: &sys::Topology) -> Result<sys::Affinity, String> {
    let spec = a.get(key).unwrap_or_else(|| "aucune".into());
    let aff = sys::resolve_affinity(&spec, topo)?;
    if !aff.cpus.is_empty() && !topo.can_pin {
        eprintln!(
            "avertissement : {key} {spec} ignorée (épinglage non disponible sur cette plateforme)"
        );
        return Ok(sys::Affinity {
            spec: format!("{spec} (ignorée : pas d'épinglage sur cette plateforme)"),
            class: aff.class,
            cpus: Vec::new(),
            excluded: aff.excluded,
        });
    }
    Ok(aff)
}

fn affinity(a: &Args, topo: &sys::Topology) -> Result<sys::Affinity, String> {
    affinity_of(a, "--affinity", topo)
}

/// Épinglage demandé et effectif ? (`epinglage_resume.ok`, absent : vrai.)
fn pin_ok(j: &Value) -> bool {
    j["epinglage_resume"]["ok"].as_bool().unwrap_or(true)
}

fn list<T: std::str::FromStr>(s: &str, k: &str) -> Result<Vec<T>, String> {
    s.split(',')
        .map(|x| {
            x.trim()
                .parse()
                .map_err(|_| format!("{k} : « {x} » illisible"))
        })
        .collect()
}

enum Fail {
    Usage(String),
    Run(String),
    Disagree,
    /// Épinglage demandé mais non effectif.
    Pin,
}

impl From<String> for Fail {
    fn from(s: String) -> Fail {
        Fail::Run(s)
    }
}

fn main() -> ExitCode {
    let mut argv: Vec<String> = std::env::args().skip(1).collect();
    if argv.is_empty() || argv[0] == "-h" || argv[0] == "--help" {
        return usage();
    }
    let cmd = argv.remove(0);
    let a = Args::new(argv);
    match dispatch(&cmd, &a) {
        Ok(()) => ExitCode::SUCCESS,
        Err(Fail::Usage(m)) => {
            eprintln!("usage : {m}");
            usage()
        }
        Err(Fail::Run(m)) => {
            eprintln!("ÉCHEC : {m}");
            ExitCode::from(1)
        }
        Err(Fail::Disagree) => ExitCode::from(4),
        Err(Fail::Pin) => {
            eprintln!("ÉCHEC : épinglage demandé mais non effectif (voir epinglage_resume) : chiffres non attribuables à la classe demandée");
            ExitCode::from(5)
        }
    }
}

fn dispatch(cmd: &str, a: &Args) -> Result<(), Fail> {
    let common = ["--out", "--label"];
    let known = |extra: &[&str]| -> Result<(), Fail> {
        let mut k: Vec<&str> = common.to_vec();
        k.extend_from_slice(extra);
        let u = a.unknown(&k);
        if u.is_empty() {
            Ok(())
        } else {
            Err(Fail::Usage(format!("{cmd} : options inconnues {u:?}")))
        }
    };
    let out = PathBuf::from(a.get("--out").unwrap_or_else(|| "vqbench_out".into()));
    let name = |base: &str| -> String {
        match a.get("--label") {
            Some(l) => format!("{base}_{l}"),
            None => base.to_string(),
        }
    };
    let topo = sys::topology();
    match cmd {
        "info" => {
            known(&[])?;
            let (fp, cfg) = config_fingerprint();
            let j = json!({
                "nature": "description de la machine (sans identifiant d'appareil)",
                "topologie": sys::topology_json(&topo),
                "ordonnancement": sys::process_scheduling(),
                "frequences": sys::freq_snapshot(&topo),
                "temperatures": sys::thermal_snapshot(),
                "memoire": sys::memory_snapshot(),
                "taille_de_page": sys::page_size(),
                "soc": sys::soc_properties(),
                "configuration_texte": cfg,
                "configuration_empreinte": fp,
            });
            let mut text = format!(
                "vq_fast_bench {} ({}-{}), sources {}, configuration {}\n{} fils logiques ; épinglage {}\n",
                env!("CARGO_PKG_VERSION"),
                std::env::consts::ARCH,
                std::env::consts::OS,
                SOURCES.unwrap_or("-"),
                fp,
                topo.logical,
                if topo.can_pin { "possible" } else { "non disponible (Windows)" }
            );
            for c in &topo.classes {
                text.push_str(&format!(
                    "  classe {} : cœurs {:?}, {} kHz max, capacité {}, CPU part {}\n",
                    c.name,
                    c.cpus,
                    c.max_khz.map_or("-".into(), |v| v.to_string()),
                    c.capacity.map_or("-".into(), |v| v.to_string()),
                    c.part.as_deref().unwrap_or("-")
                ));
            }
            text.push_str(&format!(
                "cœurs permis au processus : {:?}\ntempérature max processeur : {:?} °C\n",
                sys::allowed_cpus(),
                sys::cpu_temp_max(&sys::thermal_snapshot())
            ));
            print!("{text}");
            write_out(&out, &name("info"), j, &text, cmd)?;
            Ok(())
        }
        "stages" => {
            known(&[
                "--capture",
                "--frames",
                "--affinity",
                "--repeat",
                "--copies",
                "--markers",
                "--register-every",
                "--detect-iso",
                "--budget-s",
                "--no-preload",
                "--experimental-codes",
                "--neighbor-eq",
                "--skip-policy",
            ])?;
            let capture = PathBuf::from(
                a.get("--capture")
                    .ok_or_else(|| Fail::Usage("stages : --capture DIR exigé".into()))?,
            );
            stages::check_capture(&capture).map_err(Fail::Usage)?;
            let frames = a
                .get("--frames")
                .map(|s| Range::parse(&s))
                .transpose()
                .map_err(Fail::Usage)?;
            let register_every = a
                .get("--register-every")
                .map(|s| s.parse::<u32>())
                .transpose()
                .map_err(|_| Fail::Usage("--register-every illisible".into()))?;
            let settings = stages::RxSetting::parse(
                &a.get("--markers").unwrap_or_else(|| "les-deux".into()),
                register_every,
            )
            .and_then(|v| {
                stages::RxSetting::with_neighbor_eq(
                    v,
                    &a.get("--neighbor-eq").unwrap_or_else(|| "non".into()),
                )
            })
            .and_then(|v| {
                stages::RxSetting::with_skip_policy(
                    v,
                    &a.get("--skip-policy").unwrap_or_else(|| "non".into()),
                )
            })
            .map_err(Fail::Usage)?;
            let o = stages::StagesOpts {
                capture,
                frames,
                affinity: affinity(a, &topo).map_err(Fail::Usage)?,
                repeat: a.num("--repeat", 3usize).map_err(Fail::Usage)?.max(1),
                copies: a.num("--copies", 1usize).map_err(Fail::Usage)?.max(1),
                settings,
                detect_iso: a.flag("--detect-iso"),
                budget_s: a.num("--budget-s", 600.0f64).map_err(Fail::Usage)?,
                experimental: a.flag("--experimental-codes"),
                preload: !a.flag("--no-preload"),
                type_report: a.get("--skip-policy").is_some(),
            };
            let (j, text) = stages::run(&o, &topo)?;
            print!("{text}");
            let stable = j["identiques_entre_repetitions_et_copies"]
                .as_bool()
                .unwrap_or(false);
            let pinned = pin_ok(&j);
            write_out(&out, &name("stages"), j, &text, cmd)?;
            if !pinned {
                Err(Fail::Pin)
            } else if stable {
                Ok(())
            } else {
                eprintln!("ÉCHEC : empreintes différentes entre répétitions ou copies (ou aucun état décodé)");
                Err(Fail::Disagree)
            }
        }
        "realtime" => {
            known(&[
                "--capture",
                "--frames",
                "--speed",
                "--seconds",
                "--front-threads",
                "--ldpc-threads",
                "--input-queue",
                "--calib-queue",
                "--ldpc-queue",
                "--register-every",
                "--no-tracking",
                "--no-degrade",
                "--capped-iterations",
                "--affinity-front",
                "--affinity-calib",
                "--affinity-ldpc",
                "--affinity-submit",
                "--experimental-codes",
                "--neighbor-eq",
                "--single-pass",
                "--no-skip-policy",
            ])?;
            let capture = PathBuf::from(
                a.get("--capture")
                    .ok_or_else(|| Fail::Usage("realtime : --capture DIR exigé".into()))?,
            );
            stages::check_capture(&capture).map_err(Fail::Usage)?;
            let d = vq_fast::ff1::RealtimeConfig::default();
            let threads = |k: &str, def: usize| -> Result<usize, Fail> {
                let v = a.num(k, def).map_err(Fail::Usage)?;
                if (1..=vq_fast::ff1::realtime::MAX_THREADS).contains(&v) {
                    Ok(v)
                } else {
                    Err(Fail::Usage(format!(
                        "{k} : 1 à {}",
                        vq_fast::ff1::realtime::MAX_THREADS
                    )))
                }
            };
            let aff = |k: &str| affinity_of(a, k, &topo).map_err(Fail::Usage);
            // Une passe (ACC-02) : sans --seconds, tout l'extrait ; avec, au plus S secondes.
            let single_pass = a.flag("--single-pass");
            let seconds = if single_pass && a.get("--seconds").is_none() {
                f64::INFINITY
            } else {
                a.num("--seconds", 20.0f64).map_err(Fail::Usage)?.max(1.0)
            };
            let o = realtime::RtOpts {
                capture,
                frames: a
                    .get("--frames")
                    .map(|s| Range::parse(&s))
                    .transpose()
                    .map_err(Fail::Usage)?,
                speed: a.num("--speed", 1.0f64).map_err(Fail::Usage)?,
                seconds,
                front_threads: threads("--front-threads", d.front_threads)?,
                ldpc_threads: threads("--ldpc-threads", d.ldpc_threads)?,
                input_queue: a.num("--input-queue", d.input_queue).map_err(Fail::Usage)?,
                calib_queue: a.num("--calib-queue", d.calib_queue).map_err(Fail::Usage)?,
                ldpc_queue: a.num("--ldpc-queue", d.ldpc_queue).map_err(Fail::Usage)?,
                tracking: !a.flag("--no-tracking"),
                register_every: a
                    .num("--register-every", d.receiver.front.register_every)
                    .map_err(Fail::Usage)?,
                degrade: !a.flag("--no-degrade"),
                capped_iterations: a
                    .num("--capped-iterations", d.ldpc_capped_iterations)
                    .map_err(Fail::Usage)?,
                affinity: [
                    aff("--affinity-front")?,
                    aff("--affinity-calib")?,
                    aff("--affinity-ldpc")?,
                    aff("--affinity-submit")?,
                ],
                experimental: a.flag("--experimental-codes"),
                neighbor_eq: a.flag("--neighbor-eq"),
                single_pass,
                skip_policy: !a.flag("--no-skip-policy"),
            };
            let (j, text) = realtime::run(&o, &topo)?;
            print!("{text}");
            let pinned = pin_ok(&j);
            write_out(&out, &name("realtime"), j, &text, cmd)?;
            if pinned {
                Ok(())
            } else {
                Err(Fail::Pin)
            }
        }
        "ldpc" => {
            known(&[
                "--codes",
                "--affinity",
                "--threads",
                "--blocks",
                "--passes",
                "--max-iter",
                "--budget-s",
            ])?;
            let o = ldpc::LdpcOpts {
                codes: list(
                    &a.get("--codes").unwrap_or_else(|| "0,1,2,3".into()),
                    "--codes",
                )
                .map_err(Fail::Usage)?,
                affinity: affinity(a, &topo).map_err(Fail::Usage)?,
                threads: list(
                    &a.get("--threads").unwrap_or_else(|| "1,2".into()),
                    "--threads",
                )
                .map_err(Fail::Usage)?,
                blocks: a.num("--blocks", 64usize).map_err(Fail::Usage)?.max(1),
                passes: a.num("--passes", 3usize).map_err(Fail::Usage)?.max(1),
                max_iters: list(
                    &a.get("--max-iter").unwrap_or_else(|| "50".into()),
                    "--max-iter",
                )
                .map_err(Fail::Usage)?,
                budget_s: a.num("--budget-s", 600.0f64).map_err(Fail::Usage)?,
            };
            let (j, text) = ldpc::run(&o, &topo)?;
            print!("{text}");
            let pinned = pin_ok(&j);
            write_out(&out, &name("ldpc"), j, &text, cmd)?;
            if pinned {
                Ok(())
            } else {
                Err(Fail::Pin)
            }
        }
        "ingest" => {
            known(&["--size-mib", "--code", "--affinity", "--work", "--seed"])?;
            let o = ingest::IngestOpts {
                size_mib: a
                    .num("--size-mib", 30u64)
                    .map_err(Fail::Usage)?
                    .clamp(1, 1024),
                code: a.num("--code", 3u8).map_err(Fail::Usage)?,
                affinity: affinity(a, &topo).map_err(Fail::Usage)?,
                work: PathBuf::from(
                    a.get("--work")
                        .unwrap_or_else(|| out.join("ingest_tmp").display().to_string()),
                ),
                seed: a.num("--seed", 1u64).map_err(Fail::Usage)?,
            };
            if o.code > 3 {
                return Err(Fail::Usage("ingest : codes décidés 0 à 3 seulement".into()));
            }
            let (j, text) = ingest::run(&o, &topo)?;
            print!("{text}");
            let ok = j["sha256_identique"].as_bool().unwrap_or(false);
            let pinned = pin_ok(&j);
            write_out(&out, &name("ingest"), j, &text, cmd)?;
            if !ok {
                Err(Fail::Run(
                    "ingestion incomplète ou SHA-256 différent".into(),
                ))
            } else if !pinned {
                Err(Fail::Pin)
            } else {
                Ok(())
            }
        }
        "thermal" => {
            known(&["--seconds", "--threads", "--interval-s", "--affinity"])?;
            let o = thermal::ThermalOpts {
                seconds: a
                    .get("--seconds")
                    .ok_or_else(|| Fail::Usage("thermal : --seconds S exigé".into()))?
                    .parse()
                    .map_err(|_| Fail::Usage("--seconds illisible".into()))?,
                threads: a.num("--threads", 5usize).map_err(Fail::Usage)?,
                interval_s: a.num("--interval-s", 10.0f64).map_err(Fail::Usage)?,
                affinity: affinity(a, &topo).map_err(Fail::Usage)?,
            };
            let (j, text) = thermal::run(&o, &topo)?;
            print!("{text}");
            let pinned = pin_ok(&j);
            write_out(&out, &name("thermal"), j, &text, cmd)?;
            if pinned {
                Ok(())
            } else {
                Err(Fail::Pin)
            }
        }
        "excerpt" => {
            known(&["--capture", "--frames"])?;
            let src = PathBuf::from(
                a.get("--capture")
                    .ok_or_else(|| Fail::Usage("excerpt : --capture DIR exigé".into()))?,
            );
            let range = Range::parse(
                &a.get("--frames")
                    .ok_or_else(|| Fail::Usage("excerpt : --frames a..b exigé".into()))?,
            )
            .map_err(Fail::Usage)?;
            if range.end.is_none() {
                return Err(Fail::Usage("excerpt : plage bornée a..b exigée".into()));
            }
            let dst = a
                .get("--out")
                .ok_or_else(|| Fail::Usage("excerpt : --out DIR2 exigé".into()))?;
            let r = capture::write_excerpt(&src, range, Path::new(&dst))?;
            println!(
                "extrait : {} images (index {} à {}), luma.raw {} octets, frames.jsonl source {}",
                r.frames, r.first_index, r.last_index, r.luma_bytes, r.source_frames_sha256
            );
            let _ = r.out;
            Ok(())
        }
        "compare" => {
            known(&["--stages", "--other", "--etats", "--config"])?;
            let s = a
                .get("--stages")
                .ok_or_else(|| Fail::Usage("compare : --stages A.json exigé".into()))?;
            let other = a.get("--other").map(PathBuf::from);
            let etats = a.get("--etats").map(PathBuf::from);
            if other.is_none() && etats.is_none() {
                return Err(Fail::Usage("compare : --other ou --etats exigé".into()));
            }
            let config = a.get("--config");
            let (j, text, ok) = compare::run(
                Path::new(&s),
                other.as_deref(),
                etats.as_deref(),
                config.as_deref(),
            )?;
            print!("{text}");
            write_out(&out, &name("compare"), j, &text, cmd)?;
            if ok {
                Ok(())
            } else {
                Err(Fail::Disagree)
            }
        }
        _ => Err(Fail::Usage(format!("commande « {cmd} » inconnue"))),
    }
}
