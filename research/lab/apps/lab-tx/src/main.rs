//! lab-tx : émetteur plein écran de VORQALUX Optical Lab (Windows, DX12).
//!
//! Affiche une campagne `vqlab-campaign-1` sur un écran choisi, à sa résolution physique exacte,
//! pixel pour pixel, à la cadence imposée par la campagne (tenue en rafraîchissements), et
//! journalise chaque présentation (QPC, statistiques DXGI). Aucun réseau, aucun canal de
//! retour : le journal est un banc de mesure, jamais une entrée de l'analyse.
//!
//! ```text
//! lab-tx displays [--json]
//! lab-tx play CAMPAGNE --display N [--from COND] [--to COND] [--tours N] [--seconds T]
//!                      [--log tx_log.jsonl] [--report bilan.json] [--windowed LxH]
//! lab-tx selftest CAMPAGNE --display N [--conditions a,b] [--save DIR] [--report r.json]
//! lab-tx verify CAMPAGNE [--screen LxH]… [--conditions …] [--states N] [--adapter all|N]
//! lab-tx bench CAMPAGNE [--screen LxH] [--conditions …] [--states N] [--jobs 1,2,3]
//! ```

mod app;
mod displays;
mod dxgi;
mod gpu;
mod offscreen;
mod play;
mod producer;
mod selftest;
mod stats;
mod txlog;
mod win32;

use std::io::Write;
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;

use clap::{Parser, Subcommand};
use vq_lab_core::render::FrameRenderer;
use vq_lab_core::Campaign;
use winit::event_loop::EventLoop;

use crate::app::{App, Mode, Outcome, PlayRequest, UserEvent};
use crate::play::Summary;
use crate::selftest::SelftestOptions;
use crate::stats::fr;

#[derive(Parser, Debug)]
#[command(
    name = "lab-tx",
    version,
    about = "VORQALUX Optical Lab : émetteur plein écran des campagnes de mesure (aucun réseau, aucun retour)"
)]
struct Cli {
    /// Fils de rendu CPU (0 = cœurs logiques − 2).
    #[arg(long, global = true, default_value_t = 0)]
    threads: usize,
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(clap::Args, Debug)]
struct EmitArgs {
    /// Fichier de campagne `vqlab-campaign-1`.
    campaign: PathBuf,
    /// Index de l'écran (voir `displays`) ; défaut : écran principal.
    #[arg(long)]
    display: Option<usize>,
    /// États rendus simultanément par le thread de préparation (4 : meilleur débit mesuré au
    /// banc en 3200 × 2000, voir research/lab/docs/EMETTEUR.md).
    #[arg(long, default_value_t = 4)]
    jobs: usize,
    /// Tranches de l'anneau de textures (états préparés d'avance ≤ tranches − 1 ; au moins
    /// jobs + 2).
    #[arg(long, default_value_t = 10)]
    slots: usize,
    /// Amorce (s) : le premier état est tenu avant le début de la séquence ; présentations
    /// journalisées mais exclues des statistiques de régime.
    #[arg(long, default_value_t = 0.5)]
    lead_in: f64,
    /// Cadence imposée (Hz) au lieu de celle de l'écran (diagnostic).
    #[arg(long)]
    refresh: Option<f64>,
    /// Journal horodaté JSONL (une ligne par présentation).
    #[arg(long)]
    log: Option<PathBuf>,
    /// Bilan JSON.
    #[arg(long)]
    report: Option<PathBuf>,
}

#[derive(Subcommand, Debug)]
enum Cmd {
    /// Liste les écrans : index, résolution physique, fréquence exacte, HDR, géométrie lab-frame.
    Displays {
        #[arg(long)]
        json: bool,
    },
    /// Émet une campagne en plein écran (Échap pour arrêter).
    Play {
        #[command(flatten)]
        e: EmitArgs,
        /// Première condition (étiquette ou indice).
        #[arg(long)]
        from: Option<String>,
        /// Dernière condition (incluse).
        #[arg(long)]
        to: Option<String>,
        /// Arrêt après N tours de la liste de lecture (défaut : boucle jusqu'à Échap).
        #[arg(long)]
        tours: Option<u64>,
        /// Arrêt après T secondes.
        #[arg(long)]
        seconds: Option<f64>,
        /// Essai dans une fenêtre normale « LxH » (non prioritaire, sans prise de focus) au
        /// lieu du plein écran ; la campagne est alors rendue à cette taille.
        #[arg(long)]
        windowed: Option<String>,
    },
    /// Auto-test plein écran : fige des états, capture l'écran réel (GDI) et le compare pixel
    /// par pixel au rendu logiciel du cœur (tolérance 0).
    Selftest {
        #[command(flatten)]
        e: EmitArgs,
        /// Conditions à capturer, séparées par des virgules (défaut : toutes).
        #[arg(long, value_delimiter = ',')]
        conditions: Vec<String>,
        /// Émission avant la première capture (s).
        #[arg(long, default_value_t = 1.0)]
        warmup: f64,
        /// Répertoire des captures PNG.
        #[arg(long)]
        save: Option<PathBuf>,
        /// Essai dans une fenêtre normale « LxH » : capture de sa zone cliente (qui doit rester
        /// visible, non recouverte) au lieu de l'écran entier.
        #[arg(long)]
        windowed: Option<String>,
    },
    /// Vérification hors écran (sans fenêtre) : chaîne GPU complète relue et comparée octet
    /// pour octet au rendu logiciel du cœur.
    Verify {
        campaign: PathBuf,
        /// Taille de cible « LxH » (répétable ; défaut : 3200x2000 et 1920x1080).
        #[arg(long)]
        screen: Vec<String>,
        /// Cadence (Hz) pour l'ordonnancement.
        #[arg(long, default_value_t = 120.0)]
        refresh: f64,
        /// Conditions (défaut : toutes).
        #[arg(long, value_delimiter = ',')]
        conditions: Vec<String>,
        /// États vérifiés par condition.
        #[arg(long, default_value_t = 2)]
        states: u32,
        /// Adaptateur : `all` ou index (voir la sortie).
        #[arg(long, default_value = "all")]
        adapter: String,
        #[arg(long)]
        report: Option<PathBuf>,
    },
    /// Banc hors écran : temps de rendu par état et cadence d'états soutenue.
    Bench {
        campaign: PathBuf,
        #[arg(long, default_value = "3200x2000")]
        screen: String,
        #[arg(long, default_value_t = 120.0)]
        refresh: f64,
        #[arg(long, value_delimiter = ',')]
        conditions: Vec<String>,
        /// États par mesure.
        #[arg(long, default_value_t = 120)]
        states: u64,
        /// Valeurs de `jobs` à mesurer.
        #[arg(long, value_delimiter = ',', default_value = "1,2,3")]
        jobs: Vec<usize>,
        #[arg(long, default_value_t = 6)]
        slots: usize,
        /// Adaptateur (index ; défaut 0).
        #[arg(long, default_value_t = 0)]
        adapter: usize,
        /// Cadencement simulé des chargements : une horloge à cette fréquence (Hz) tient lieu
        /// des présentations, comme en émission (`UploadPacer`). 0 = chargements au plus vite.
        #[arg(long, default_value_t = 0.0)]
        pace_hz: f64,
        #[arg(long)]
        report: Option<PathBuf>,
    },
}

/// Journal minimal : recopie sur la sortie d'erreur les messages des bibliothèques graphiques.
/// Niveau « erreur » par défaut ; `VQ_LOG=warn|info|debug` l'abaisse.
struct StderrLog;

impl log::Log for StderrLog {
    fn enabled(&self, m: &log::Metadata<'_>) -> bool {
        m.level() <= log::max_level()
    }
    fn log(&self, r: &log::Record<'_>) {
        if self.enabled(r.metadata()) {
            eprintln!("[{}] {} : {}", r.level(), r.target(), r.args());
        }
    }
    fn flush(&self) {}
}

static LOGGER: StderrLog = StderrLog;

fn init_log() {
    let level = match std::env::var("VQ_LOG").as_deref() {
        Ok("warn") => log::LevelFilter::Warn,
        Ok("info") => log::LevelFilter::Info,
        Ok("debug") => log::LevelFilter::Debug,
        _ => log::LevelFilter::Error,
    };
    if log::set_logger(&LOGGER).is_ok() {
        log::set_max_level(level);
    }
}

fn main() -> ExitCode {
    init_log();
    let cli = match Cli::try_parse() {
        Ok(c) => c,
        Err(e) => {
            let _ = e.print();
            return if e.use_stderr() {
                ExitCode::from(2)
            } else {
                ExitCode::SUCCESS
            };
        }
    };
    let threads = if cli.threads == 0 {
        std::thread::available_parallelism()
            .map(|n| n.get().saturating_sub(2).max(1))
            .unwrap_or(4)
    } else {
        cli.threads
    };
    let _ = rayon::ThreadPoolBuilder::new()
        .num_threads(threads)
        .thread_name(|i| format!("vq-lab-tx-render-{i}"))
        .build_global();
    match run(cli.cmd, threads) {
        Ok(code) => code,
        Err(e) => {
            eprintln!("erreur : {e}");
            ExitCode::from(1)
        }
    }
}

fn parse_screen(s: &str) -> Result<(u32, u32), String> {
    let (w, h) = s
        .split_once(['x', 'X', '×'])
        .ok_or_else(|| format!("taille « {s} » : format LxH attendu"))?;
    let w = w.trim().parse().map_err(|_| format!("largeur « {w} »"))?;
    let h = h.trim().parse().map_err(|_| format!("hauteur « {h} »"))?;
    Ok((w, h))
}

fn load_campaign(path: &std::path::Path) -> Result<Campaign, String> {
    Campaign::load(path).map_err(|e| format!("{} : {e}", path.display()))
}

fn event_loop() -> Result<EventLoop<UserEvent>, String> {
    EventLoop::<UserEvent>::with_user_event()
        .build()
        .map_err(|e| format!("boucle d'événements : {e}"))
}

fn run_app(mode: Mode) -> Result<Outcome, String> {
    let el = event_loop()?;
    let mut app = App::new(mode, el.create_proxy());
    el.run_app(&mut app).map_err(|e| e.to_string())?;
    Ok(std::mem::take(&mut app.outcome))
}

fn write_json(path: &std::path::Path, v: &serde_json::Value) -> Result<(), String> {
    std::fs::write(
        path,
        serde_json::to_vec_pretty(v).map_err(|e| e.to_string())?,
    )
    .map_err(|e| format!("{} : {e}", path.display()))
}

fn fmt_hz(v: Option<f64>) -> String {
    v.map(|h| format!("{h:.5} Hz").replace('.', ","))
        .unwrap_or_else(|| "inconnue".into())
}

fn request(e: &EmitArgs, threads: usize) -> Result<PlayRequest, String> {
    Ok(PlayRequest {
        campaign: load_campaign(&e.campaign)?,
        campaign_path: e.campaign.display().to_string(),
        display: e.display,
        windowed: None,
        from: None,
        to: None,
        tours: None,
        seconds: None,
        lead_in_s: e.lead_in,
        refresh_override: e.refresh,
        jobs: e.jobs.max(1),
        slots: e.slots.max(e.jobs.max(1) + 2),
        log_path: e.log.clone(),
        render_threads: threads,
        selftest: None,
    })
}

#[allow(clippy::too_many_lines)]
fn run(cmd: Cmd, threads: usize) -> Result<ExitCode, String> {
    match cmd {
        Cmd::Displays { json } => {
            let out = run_app(Mode::Displays)?;
            let mut so = std::io::stdout().lock();
            if json {
                let s = serde_json::to_string_pretty(&out.displays).map_err(|e| e.to_string())?;
                let _ = writeln!(so, "{s}");
            } else {
                let vrr = win32::vrr_user_setting();
                for d in &out.displays {
                    let _ = writeln!(so, "{}", d.label());
                    let _ = writeln!(
                        so,
                        "    position ({}, {}), fréquence winit {}, cible {}, signal {}, HDR actif {}, {} bits/canal, GPU de sortie {}",
                        d.x,
                        d.y,
                        fmt_hz(d.refresh_hz_winit),
                        fmt_hz(d.refresh_hz_exact),
                        fmt_hz(d.signal_vsync_hz),
                        match d.hdr_enabled {
                            Some(true) => "oui",
                            Some(false) => "non",
                            None => "non vérifié",
                        },
                        d.bits_per_channel.map_or("?".into(), |b| b.to_string()),
                        d.adapter_pci
                            .map_or("?".into(), |(v, p)| format!("{v:04X}:{p:04X}"))
                    );
                    let _ = writeln!(
                        so,
                        "    {} ; cadence d'ordonnancement (en-têtes) {} Hz",
                        d.lab_geometry(),
                        d.refresh_hz()
                            .map_or("?".into(), |h| fr(app::header_refresh(h), 2))
                    );
                    for w in d.warnings(vrr) {
                        let _ = writeln!(so, "    ! {w}");
                    }
                }
            }
            Ok(ExitCode::SUCCESS)
        }
        Cmd::Play {
            e,
            from,
            to,
            tours,
            seconds,
            windowed,
        } => {
            let mut req = request(&e, threads)?;
            req.from = from;
            req.to = to;
            req.tours = tours;
            req.seconds = seconds;
            req.windowed = windowed.as_deref().map(parse_screen).transpose()?;
            eprintln!(
                "lab-tx : campagne « {} » ({} conditions), {} fils de rendu, {} état(s) en parallèle, {} tranches",
                req.campaign.name,
                req.campaign.conditions.len(),
                threads,
                req.jobs,
                req.slots
            );
            let out = run_app(Mode::Play(Box::new(req)))?;
            if let Some(h) = &out.analyze_hint {
                eprintln!("  analyse : {h}");
            }
            if let Some(s) = &out.summary {
                print_summary(s);
            }
            if let Some(path) = &e.report {
                write_json(
                    path,
                    &serde_json::json!({
                        "summary": out.summary,
                        "keep_awake_ok": out.keep_awake_ok,
                        "analyze_hint": out.analyze_hint,
                    }),
                )?;
            }
            match out.error {
                Some(err) => Err(err),
                None => Ok(ExitCode::SUCCESS),
            }
        }
        Cmd::Selftest {
            e,
            conditions,
            warmup,
            save,
            windowed,
        } => {
            if let Some(dir) = &save {
                std::fs::create_dir_all(dir).map_err(|err| format!("{}: {err}", dir.display()))?;
            }
            let mut req = request(&e, threads)?;
            req.selftest = Some(SelftestOptions {
                conditions,
                warmup_s: warmup,
                save_dir: save,
                capture_origin: None,
            });
            req.windowed = windowed.as_deref().map(parse_screen).transpose()?;
            // Garde-fou : l'émission s'arrête d'elle-même si le pilote ne l'arrête pas.
            req.seconds = Some(warmup + 30.0 + 3.0 * req.campaign.conditions.len() as f64);
            let out = run_app(Mode::Play(Box::new(req)))?;
            let mut so = std::io::stdout().lock();
            let pass = match &out.selftest {
                Some(r) => {
                    let _ = selftest::print_report(r, &mut so);
                    r.pass
                }
                None => {
                    let _ = writeln!(
                        so,
                        "auto-test non exécuté : {}",
                        out.error.clone().unwrap_or_default()
                    );
                    false
                }
            };
            drop(so);
            if let Some(s) = &out.summary {
                print_summary(s);
            }
            if let Some(path) = &e.report {
                write_json(
                    path,
                    &serde_json::json!({ "selftest": out.selftest, "summary": out.summary }),
                )?;
            }
            Ok(if pass {
                ExitCode::SUCCESS
            } else {
                ExitCode::from(1)
            })
        }
        Cmd::Verify {
            campaign,
            screen,
            refresh,
            conditions,
            states,
            adapter,
            report,
        } => {
            let c = load_campaign(&campaign)?;
            let screens: Vec<(u32, u32)> = if screen.is_empty() {
                vec![(3200, 2000), (1920, 1080)]
            } else {
                screen
                    .iter()
                    .map(|s| parse_screen(s))
                    .collect::<Result<_, _>>()?
            };
            let ads = offscreen::adapters();
            if ads.is_empty() {
                return Err("aucun adaptateur DX12".into());
            }
            let chosen: Vec<&(String, wgpu::Adapter)> = if adapter == "all" {
                ads.iter().collect()
            } else {
                let i: usize = adapter
                    .parse()
                    .map_err(|_| format!("adaptateur « {adapter} »"))?;
                vec![ads.get(i).ok_or_else(|| format!("adaptateur {i} absent"))?]
            };
            let mut runs = Vec::new();
            let mut total = 0u64;
            let mut failed = false;
            for (w, h) in screens {
                let r = Arc::new(
                    FrameRenderer::new(&c, &app::registry(), w, h, refresh)
                        .map_err(|e| format!("{w}×{h} : {e}"))?,
                );
                let conds = cond_list(&c, &conditions)?;
                for (name, a) in &chosen {
                    let t = std::time::Instant::now();
                    for run in offscreen::verify(a, name, &r, &conds, states) {
                        let pixels: u64 = run.conditions.iter().map(|v| v.pixels).sum();
                        let n_states: u32 = run.conditions.iter().map(|v| v.states).sum();
                        println!(
                            "{w}×{h} {} {} : {} conditions, {} états, {} pixels comparés, {} écarts{}",
                            run.adapter,
                            run.format,
                            run.conditions.len(),
                            n_states,
                            pixels,
                            run.mismatches,
                            run.error
                                .as_ref()
                                .map_or(String::new(), |e| format!(", ERREUR {e}"))
                        );
                        for v in run.conditions.iter().filter(|v| v.mismatches > 0) {
                            println!(
                                "    condition {} « {} » : {} écarts, premier {:?}",
                                v.cond, v.label, v.mismatches, v.first_mismatch
                            );
                        }
                        total += run.mismatches;
                        failed |= run.error.is_some();
                        runs.push(run);
                    }
                    eprintln!("    ({:.1} s)", t.elapsed().as_secs_f64());
                }
            }
            println!(
                "RÉSULTAT : {}",
                if total == 0 && !failed {
                    "identique octet pour octet (tolérance 0)"
                } else {
                    "ÉCHEC"
                }
            );
            if let Some(path) = report {
                write_json(&path, &serde_json::json!({ "runs": runs }))?;
            }
            Ok(if total == 0 && !failed {
                ExitCode::SUCCESS
            } else {
                ExitCode::from(1)
            })
        }
        Cmd::Bench {
            campaign,
            screen,
            refresh,
            conditions,
            states,
            jobs,
            slots,
            adapter,
            pace_hz,
            report,
        } => {
            let c = load_campaign(&campaign)?;
            let (w, h) = parse_screen(&screen)?;
            let r = Arc::new(
                FrameRenderer::new(&c, &app::registry(), w, h, refresh)
                    .map_err(|e| format!("{w}×{h} : {e}"))?,
            );
            let ads = offscreen::adapters();
            let (name, a) = ads
                .get(adapter)
                .ok_or_else(|| format!("adaptateur {adapter} absent"))?;
            let (device, queue, _errors) = gpu::open_device(a, "vq-lab-tx-bench")?;
            let pace = (pace_hz > 0.0).then_some(pace_hz);
            println!(
                "banc hors écran {w}×{h}, adaptateur {name}, {threads} fils de rendu, {slots} tranches, {states} états par mesure, chargements {}",
                pace.map_or("au plus vite".to_string(), |f| format!(
                    "cadencés par une horloge simulée à {f} Hz (≤ 1 par période, 2 en tenue 1)"
                ))
            );
            println!(
                "condition | type | cellule | jobs | rendu CPU p50 / p95 / max (ms) | write_texture p50 (ms) | états/s soutenus | copie GPU 1 état / lot p50 (ms)"
            );
            let mut out = Vec::new();
            for cond in cond_list(&c, &conditions)? {
                for &j in &jobs {
                    let b = offscreen::bench_condition(
                        &device,
                        &queue,
                        &r,
                        cond,
                        states,
                        j.max(1),
                        slots.max(j + 2),
                        pace,
                    )?;
                    println!(
                        "{} | {} | {} px | {} | {} / {} / {} | {} | {} | {} / {}",
                        b.label,
                        b.kind,
                        b.cell_px,
                        b.jobs,
                        fr(b.render_ms.p50_ms, 1),
                        fr(b.render_ms.p95_ms, 1),
                        fr(b.render_ms.max_ms, 1),
                        fr(b.upload_ms.p50_ms, 2),
                        fr(b.sustained_states_per_s, 1),
                        fr(b.gpu_copy_ms.p50_ms, 2),
                        fr(b.gpu_copy_batch_ms.p50_ms, 2)
                    );
                    out.push(b);
                }
            }
            if let Some(path) = report {
                write_json(
                    &path,
                    &serde_json::json!({
                        "screen": [w, h], "adapter": name, "threads": threads,
                        "slots": slots, "states": states, "pace_hz": pace,
                        "conditions": out,
                    }),
                )?;
            }
            Ok(ExitCode::SUCCESS)
        }
    }
}

fn cond_list(c: &Campaign, conditions: &[String]) -> Result<Vec<u16>, String> {
    if conditions.is_empty() {
        return Ok((0..c.conditions.len() as u16).collect());
    }
    conditions
        .iter()
        .map(|s| producer::resolve_condition(c, s))
        .collect()
}

fn print_summary(s: &Summary) {
    let mut so = std::io::stdout().lock();
    let _ = writeln!(
        so,
        "Bilan d'émission (côté émetteur, aucune information de réception) :"
    );
    let _ = writeln!(so, "  écran : {}", s.display);
    let _ = writeln!(
        so,
        "  campagne {} (étiquette {}), image {}×{}{}, cadence d'ordonnancement {} Hz",
        s.campaign,
        s.campaign_tag,
        s.screen.0,
        s.screen.1,
        if s.windowed {
            " (fenêtre d'essai)"
        } else {
            ""
        },
        fr(s.refresh_hz_used, 2)
    );
    if let Some(g) = &s.gpu {
        let _ = writeln!(
            so,
            "  rendu : {} ({}, {}, {}), surface {:?} {} {}, Fifo, latence {}, HDR {}, statistiques DXGI {}",
            g.adapter,
            g.backend,
            g.device_type,
            if g.adapter_drives_output {
                "GPU qui pilote la sortie"
            } else {
                "GPU de repli"
            },
            g.surface_size,
            g.surface_format,
            g.color_space,
            g.frame_latency,
            match g.hdr_active {
                Some(true) => "ACTIF",
                Some(false) => "inactif",
                None => "non vérifié",
            },
            if g.swap_chain_stats {
                "disponibles"
            } else {
                "indisponibles"
            }
        );
    }
    let _ = writeln!(
        so,
        "  durée {} s, présentations {}, états affichés {}, tours terminés {}, arrêt : {}",
        fr(s.elapsed_s, 2),
        s.presents,
        s.states_shown,
        s.tours_completed,
        s.stopped_by
    );
    let _ = writeln!(
        so,
        "  cadence mesurée {} Hz (nominale {} Hz) ; intervalles p50 {} / p99 {} / p99,9 {} / max {} ms",
        fr(s.measured_hz_mean, 3),
        fr(s.nominal_hz, 3),
        fr(s.intervals.p50_ms, 2),
        fr(s.intervals.p99_ms, 2),
        fr(s.intervals.p999_ms, 2),
        fr(s.intervals.max_ms, 2)
    );
    let _ = writeln!(
        so,
        "  présentations en retard {} (≈ {} rafraîchissements manqués), états prolongés {}, présentations faute d'état prêt {}, figées {}, états sautés {}, échecs d'acquisition {}",
        s.late_presents,
        s.missed_refreshes_est,
        s.states_prolonged,
        s.underflow_presents,
        s.frozen_presents,
        s.skipped_states,
        s.acquire_failures
    );
    let _ = writeln!(
        so,
        "  amorce : {} présentations du premier état (dont {} en retard), hors statistiques",
        s.lead_in_presents, s.lead_in_late_presents
    );
    let _ = writeln!(
        so,
        "  préparation : rendu CPU p50 {} / max {} ms, write_texture p50 {} ms, avance minimale au changement d'état {:?}",
        fr(s.render_ms.p50_ms, 1),
        fr(s.render_ms.max_ms, 1),
        fr(s.upload_ms.p50_ms, 2),
        s.min_ready_at_switch
    );
    let d = &s.dxgi;
    let _ = writeln!(
        so,
        "  DXGI : {} lectures valides, {} échecs (dernier {:?}), présentations {:?}, rafraîchissements {:?}, manqués selon DXGI {:?} en {} épisode(s) (fait foi contre l'estimation par intervalles)",
        d.valid_reads,
        d.failed_reads,
        d.last_error,
        d.presents_elapsed,
        d.refreshes_elapsed,
        d.missed_refreshes_dxgi,
        d.glitches
    );
    for c in &s.conditions {
        let _ = writeln!(
            so,
            "    {:>3} {:<20} tenue {:>3} : {} états, {} prolongés, {} faute d'état prêt, ≈ {} manqués, rendu p50 {} ms",
            c.cond,
            c.label,
            c.hold,
            c.states_shown,
            c.states_prolonged,
            c.underflow_presents,
            c.missed_refreshes_est,
            fr(c.render_ms.p50_ms, 1)
        );
    }
    if let Some(cpu) = s.cpu_s {
        let _ = writeln!(
            so,
            "  temps CPU du processus pendant l'émission : {} s ({} % d'un cœur)",
            fr(cpu, 2),
            fr(100.0 * cpu / s.elapsed_s.max(1e-9), 1)
        );
    }
    if let Some(n) = s.log_lines {
        let _ = writeln!(so, "  journal : {n} lignes");
    }
    for w in &s.warnings {
        let _ = writeln!(so, "  ! {w}");
    }
    if let Some(e) = &s.error {
        let _ = writeln!(so, "  erreur : {e}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn screen_sizes() {
        assert_eq!(parse_screen("3200x2000"), Ok((3200, 2000)));
        assert_eq!(parse_screen("1920×1080"), Ok((1920, 1080)));
        assert!(parse_screen("1920").is_err());
        assert!(parse_screen("ax2").is_err());
    }
}
