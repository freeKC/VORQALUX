//! vorqalux : application Windows VORQALUX (Envoyer / Recevoir ; binaire nommé vorqalux-tx
//! jusqu'au renommage IND-I2-13 du 2026-12-13).
//!
//! Sans argument : interface graphique. Sous-commandes :
//!
//! ```text
//! vorqalux [gui [FICHIER]]
//! vorqalux FICHIER          (forme courte de `gui FICHIER` : Explorateur, « Envoyer vers »)
//! vorqalux displays [--json]
//! vorqalux send FICHIER [--display N] [--lanes b|bhvd] [--scale S] [--slow] [--seconds T]
//!                       [--schedule joint[:W]|p0] [--no-overlay] [--report FICHIER.json]
//!                       [--txlog FICHIER.jsonl] [--txlog-max-mb N]
//! vorqalux selftest FICHIER [--display N] [--lanes b|bhvd] [--scale S] [--slow]
//!                       [--schedule …] [--warmup T] [--captures N] [--save DIR]
//!                       [--report FICHIER.json] [--txlog FICHIER.jsonl] [--txlog-max-mb N]
//! ```
//!
//! `--report` écrit le bilan JSON, dont l'objet `emission` (ce qui a été réellement présenté,
//! docs/TRACE_FUNNEL.md §6.2) ; `--txlog` écrit un journal JSONL par présentation (thread
//! séparé, file bornée, lignes perdues comptées, taille bornée par `--txlog-max-mb`, défaut
//! 1 024 Mo). Un bilan ou un journal qui désignerait le fichier à diffuser (ou l'un l'autre) est
//! refusé avant toute écriture. Sous-commande cachée `simulate` : même instrumentation sans
//! fenêtre ni GPU, horloge de présentation simulée (mesures hors écran).
//!
//! Ordonnancement par défaut : fenêtre conjointe de 64 blocs (`joint:64`, ADR 0010) ; le
//! carrousel P0 strict du DOSSIER §7.1 reste disponible par `--schedule p0`.
//!
//! Profil rapide FF1 (ADR 0012, lot L5) : `send FICHIER --profile fast [--code 0..3]
//! [--experimental-codes] [--hold auto|8|6] [--epsilon E] [--rho R] [--window W] [--module M]
//! [--cell c] [--states N] [--duration T] [--single-pass] [--initial-counter N] [--render-threads N]
//! [--display N] [--txlog F.jsonl] [--report F.json]` diffuse en plein écran à la résolution
//! native ; `--offscreen DOSSIER [--screen LxH] [--hz F] [--store hashes|raw] [--paced]
//! [--verify]` fait tourner le même producteur et le même rendu sans fenêtre ni GPU. Sans
//! `--profile fast`, `send` est inchangé (P0) et ces options sont refusées. Session à types
//! mêlés (ADR 0012, révision FF1-H, lot A5) : `--program "c2:3x10,c2:0x6"` à la place de
//! `--code` et `--cell` (refusé avec eux et avec `--single-pass`). Sans aucune de ces options, émission
//! par défaut des téléphones et du Web (`fast_args.rs`).
//!
//! Le binaire est lié au sous-système Windows (pas de console pour l'interface graphique) ;
//! en mode ligne de commande il se raccorde à la console de son parent (ou garde les tubes
//! hérités, par exemple sous Git Bash).
#![cfg_attr(windows, windows_subsystem = "windows")]

mod aim;
mod app;
mod brand;
mod broadcast;
mod consent;
mod control;
mod displays;
mod fast_args;
mod fast_form;
mod fast_gpu;
mod fast_resizable;
mod fast_window;
mod folders;
#[cfg(test)]
#[path = "../../../crates/testsupport/garde_systeme.rs"]
mod garde_systeme;
mod gpu;
mod gui;
mod icon;
mod icon_pixels;
mod layout;
#[cfg(target_os = "linux")]
mod linux_desktop;
#[cfg(target_os = "macos")]
mod macos;
mod overlay;
mod plain;
mod progress;
mod received;
mod recv;
mod selftest;
mod system;
#[cfg(any(not(windows), test))]
mod system_absent;
#[cfg(windows)]
mod win32;
mod window_surface;

use std::ffi::OsString;
use std::io::Write;
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::atomic::AtomicBool;
use std::time::Instant;

use clap::{CommandFactory, Parser, Subcommand, ValueEnum};
// Runtime d'émission, descendu dans la façade vorqalux-tx à MIG-8c : les modules gardent leurs
// noms courts (`crate::cadence`, `crate::txlog`…) dans toute l'application.
use vorqalux_tx::p0::LaneSet;
use vorqalux_tx::runtime::{
    cadence, emission, fast_log, fast_offscreen, fast_present, fast_prod, fast_settings, offscreen,
    prepare, txlog,
};
use vorqalux_tx::{PolicyChoice, TxConfig, TxSession};
use winit::event_loop::EventLoop;

use crate::app::{App, CliBroadcast, Mode, UserEvent};
use crate::cadence::{fr, human_duration, human_size, CadenceMode};
use crate::emission::Emission;
use crate::fast_args::{FastArgs, Profile};
use crate::prepare::{same_file, FileInfo};
use crate::selftest::SelftestOptions;
use crate::txlog::{TxLogSummary, TxLogTarget, DEFAULT_MAX_MB};

#[derive(Parser, Debug)]
#[command(
    name = "vorqalux",
    version,
    about = "Émetteur VORQALUX : diffusion optique plein écran P0 (aucun réseau, aucun retour)"
)]
struct Cli {
    #[command(subcommand)]
    command: Option<Cmd>,
}

#[derive(Clone, Copy, Debug, ValueEnum)]
enum Lanes {
    /// Voie fondamentale B seule.
    B,
    /// B, H, V et D.
    Bhvd,
}

impl Lanes {
    fn set(self) -> LaneSet {
        match self {
            Lanes::B => LaneSet::B_ONLY,
            Lanes::Bhvd => LaneSet::ALL,
        }
    }
}

#[derive(clap::Args, Debug)]
struct BroadcastArgs {
    /// Fichier à diffuser.
    file: PathBuf,
    /// Index de l'écran (voir `displays`) ; défaut : écran principal.
    #[arg(long)]
    display: Option<usize>,
    /// Voies actives.
    #[arg(long, value_enum, default_value = "bhvd")]
    lanes: Lanes,
    /// Pixels physiques par sous-cellule (défaut : maximum qui tient avec la marge).
    #[arg(long)]
    scale: Option<u32>,
    /// Cadence lente (B 5 états/s, détails 10 états/s) pour les premiers essais.
    #[arg(long)]
    slow: bool,
    /// Ordonnancement : joint[:W] (fenêtre conjointe des quatre voies, défaut, ADR 0010),
    /// p0 (carrousel P0 strict, DOSSIER §7.1), ou expérimental r1s, interleaved:W,
    /// staggered:W.
    #[arg(long, default_value = "joint:64", value_parser = PolicyChoice::parse)]
    schedule: PolicyChoice,
}

impl BroadcastArgs {
    fn cadence_mode(&self) -> CadenceMode {
        if self.slow {
            CadenceMode::Slow
        } else {
            CadenceMode::Normal
        }
    }
}

// Analysée une seule fois au démarrage : la taille de `Send` (options du profil rapide, dont
// `--program` depuis le lot A5) est sans coût.
#[allow(clippy::large_enum_variant)]
#[derive(Subcommand, Debug)]
enum Cmd {
    /// Interface graphique (défaut), avec un fichier facultatif à préparer.
    Gui { file: Option<PathBuf> },
    /// Outil de séance : ouvre l'écran Recevoir des outils experts avec ces réglages et
    /// démarre la réception sans clic (la caméra s'ouvre aussitôt).
    #[command(hide = true)]
    Receive {
        /// Taille de capture exigée, par exemple 1920x1080 (30 i/s).
        #[arg(long)]
        size: Option<String>,
        /// Pose manuelle en log2 secondes (-7 = 7,8 ms).
        #[arg(long, allow_negative_numbers = true)]
        exposure: Option<i32>,
        /// Gain manuel (unités du pilote).
        #[arg(long)]
        gain: Option<i32>,
        /// Demander l'accord avant de recevoir (défaut : premier fichier accepté).
        #[arg(long)]
        ask: bool,
    },
    /// Liste les écrans : index, résolution physique, fréquence, échelle.
    Displays {
        /// Sortie JSON.
        #[arg(long)]
        json: bool,
    },
    /// Diffuse un fichier en plein écran (Échap pour arrêter).
    Send {
        #[command(flatten)]
        b: BroadcastArgs,
        /// Arrêt automatique après T secondes de diffusion.
        #[arg(long)]
        seconds: Option<f64>,
        /// Pas de bandeau d'informations dans la marge.
        #[arg(long)]
        no_overlay: bool,
        /// Écrit le bilan JSON (cadence mesurée, retards, CPU, objet `emission`) dans ce fichier.
        #[arg(long)]
        report: Option<PathBuf>,
        /// Journal JSONL par présentation (horodatage QPC, états affichés par voie).
        #[arg(long, value_name = "FICHIER.jsonl")]
        txlog: Option<PathBuf>,
        /// Taille maximale du journal (Mo = 10⁶ octets) ; au-delà, les lignes `present` sont
        /// comptées (`journal_truncated`) au lieu d'être écrites.
        #[arg(long, value_name = "N", default_value_t = DEFAULT_MAX_MB,
              value_parser = clap::value_parser!(u64).range(1..))]
        txlog_max_mb: u64,
        /// Profil d'émission : p0 (défaut, universel) ou fast (profil rapide FF1, ADR 0012 :
        /// trame binaire dense à la résolution native de l'écran, téléphone sur support).
        #[arg(long, value_enum, default_value = "p0")]
        profile: Profile,
        #[command(flatten)]
        fast: FastArgs,
    },
    /// Auto-test : diffuse, capture l'écran réel, compare pixel par pixel et démodule.
    Selftest {
        #[command(flatten)]
        b: BroadcastArgs,
        /// Diffusion avant la première capture (s).
        #[arg(long, default_value_t = 1.5)]
        warmup: f64,
        /// Nombre de captures (états distincts).
        #[arg(long, default_value_t = 3)]
        captures: u32,
        /// Répertoire où enregistrer les captures PNG.
        #[arg(long)]
        save: Option<PathBuf>,
        /// Écrit le bilan JSON dans ce fichier.
        #[arg(long)]
        report: Option<PathBuf>,
        /// Journal JSONL par présentation (horodatage QPC, états affichés par voie).
        #[arg(long, value_name = "FICHIER.jsonl")]
        txlog: Option<PathBuf>,
        /// Taille maximale du journal (Mo = 10⁶ octets) ; au-delà, les lignes `present` sont
        /// comptées (`journal_truncated`) au lieu d'être écrites.
        #[arg(long, value_name = "N", default_value_t = DEFAULT_MAX_MB,
              value_parser = clap::value_parser!(u64).range(1..))]
        txlog_max_mb: u64,
    },
    /// Simulation SANS ÉCRAN de la diffusion (aucune fenêtre, aucun GPU) : même diffuseur,
    /// même instrumentation, horloge de présentation simulée. Outil de mesure.
    #[command(hide = true)]
    Simulate {
        /// Fichier à diffuser.
        file: PathBuf,
        /// Voies actives.
        #[arg(long, value_enum, default_value = "bhvd")]
        lanes: Lanes,
        /// Cadence lente.
        #[arg(long)]
        slow: bool,
        /// Ordonnancement (comme `send`).
        #[arg(long, default_value = "joint:64", value_parser = PolicyChoice::parse)]
        schedule: PolicyChoice,
        /// Fréquence d'écran simulée (Hz).
        #[arg(long, default_value_t = 120.0)]
        hz: f64,
        /// Durée simulée (s).
        #[arg(long, default_value_t = 10.0)]
        seconds: f64,
        /// Injecte une prolongation (file de pré-calcul vide) toutes les N présentations.
        #[arg(long, value_name = "N")]
        underflow_every: Option<u64>,
        /// Injecte un rafraîchissement manqué toutes les N présentations.
        #[arg(long, value_name = "N")]
        missed_every: Option<u64>,
        /// Cadence en temps réel (attend l'instant simulé de chaque présentation).
        #[arg(long)]
        paced: bool,
        /// Bilan JSON.
        #[arg(long)]
        report: Option<PathBuf>,
        /// Journal JSONL par présentation.
        #[arg(long, value_name = "FICHIER.jsonl")]
        txlog: Option<PathBuf>,
        /// Taille maximale du journal (Mo = 10⁶ octets).
        #[arg(long, value_name = "N", default_value_t = DEFAULT_MAX_MB,
              value_parser = clap::value_parser!(u64).range(1..))]
        txlog_max_mb: u64,
    },
}

/// Journal minimal : recopie sur la sortie d'erreur les messages des bibliothèques graphiques
/// (wgpu décrit ses échecs DXGI/D3D12 par `log::error!` avant de rendre une erreur générique).
/// Niveau « erreur » par défaut ; `VQ_LOG=warn|info|debug` l'abaisse pour un diagnostic.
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

/// Forme courte `vorqalux FICHIER [AUTRES…]`, celle de l'Explorateur (« Envoyer vers », fichier
/// glissé sur l'exécutable, « Ouvrir avec ») : réécrite en `vorqalux gui FICHIER`, c'est-à-dire
/// l'écran Envoyer ouvert sur ce fichier. Rien n'est émis sans le parcours habituel :
/// avertissement de scintillement (validé une fois par poste) puis compte à rebours de 3 s,
/// annulable, fenêtre au premier plan (gui.rs). Quand l'Explorateur passe plusieurs fichiers,
/// seul le premier est pris. Ne s'applique que si le premier argument n'est ni une option ni le
/// nom d'une sous-commande et désigne un fichier existant (`is_file`) : toute autre ligne de
/// commande est rendue telle quelle à clap.
fn implicit_gui_args(
    args: Vec<OsString>,
    is_file: impl Fn(&std::path::Path) -> bool,
) -> Vec<OsString> {
    let Some(first) = args.get(1) else {
        return args;
    };
    let option = first.as_encoded_bytes().starts_with(b"-");
    let named = first == "help" || Cli::command().find_subcommand(first).is_some();
    if option || named || !is_file(std::path::Path::new(first)) {
        return args;
    }
    vec![args[0].clone(), OsString::from("gui"), first.clone()]
}

fn main() -> ExitCode {
    let args = system::launch_args(std::env::args_os().collect());
    let args = implicit_gui_args(args, std::path::Path::is_file);
    // Console : uniquement si une sous-commande est donnée (le mode graphique n'en a pas).
    let gui_only = args.len() == 1 || args.get(1).is_some_and(|a| a == "gui");
    if !gui_only {
        system::attach_parent_console();
    }
    init_log();
    let cli = match Cli::try_parse_from(&args) {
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
    match run(cli) {
        Ok(code) => code,
        Err(e) => {
            eprintln!("erreur : {e}");
            ExitCode::from(1)
        }
    }
}

fn prepare_cli(path: &std::path::Path, b: &BroadcastArgs) -> Result<TxSession, String> {
    let (schedule, lanes, mode) = (b.schedule, b.lanes.set(), b.cadence_mode());
    let t = Instant::now();
    let mut last = Instant::now();
    eprintln!("préparation de {} …", path.display());
    let s = TxSession::open(
        path,
        &TxConfig {
            policy: schedule,
            ..TxConfig::default()
        },
        &mut |done, total| {
            if last.elapsed().as_secs_f64() >= 1.0 {
                last = Instant::now();
                eprintln!("  {} / {}", human_size(done), human_size(total));
            }
        },
        &AtomicBool::new(false),
    )
    .map_err(|e| e.to_string())?;
    let info = FileInfo::from_session(path, &s, t.elapsed().as_secs_f64());
    eprintln!(
        "  nom {:?}, {}, SHA-256 {}, C={} K={} R={}, manifest_id {}…, préparé en {}",
        info.name,
        human_size(info.size),
        info.sha256_hex,
        info.chunk_count,
        info.k,
        info.r,
        info.manifest_id_short(),
        human_duration(info.prepare_seconds)
    );
    eprintln!("  {}", minimum_line(schedule, &info.geometry, lanes, mode));
    Ok(s)
}

/// Ligne « ordonnancement et minimum théorique » de `send` / `selftest`. L'écran n'est pas
/// encore connu : le débit est celui des cadences CIBLES des voies demandées (22,5 symboles/s
/// pour B seule, 157,5 pour les 4 voies, moitié en cadence lente).
fn minimum_line(
    schedule: PolicyChoice,
    geom: &vorqalux_tx::Geometry,
    lanes: LaneSet,
    mode: CadenceMode,
) -> String {
    format!(
        "ordonnancement {} ({}) ; minimum théorique sans perte, voies {}, cadence {} à {} symboles/s : {}",
        schedule.name(),
        if schedule.is_reference_p0() {
            "carrousel P0 strict, DOSSIER §7.1"
        } else {
            "hors P0, ADR 0010"
        },
        lanes.iter().map(|l| format!("{l:?}")).collect::<String>(),
        mode.label(),
        fr(mode.nominal_symbols_per_s(lanes), 2),
        human_duration(mode.nominal_min_seconds(geom, lanes))
    )
}

fn event_loop() -> Result<EventLoop<UserEvent>, String> {
    system::windowing_ready().map_err(|e| format!("boucle d'événements : {e}"))?;
    let el = EventLoop::<UserEvent>::with_user_event()
        .build()
        .map_err(|e| system::windowing_error(e.to_string()))
        .map_err(|e| format!("boucle d'événements : {e}"))?;
    let proxy = el.create_proxy();
    let asked = system::on_stop_request(move || {
        let _ = proxy.send_event(UserEvent::StopRequested);
    });
    if let Err(e) = asked {
        eprintln!("  ! arrêt propre à la demande du système indisponible : {e}");
    }
    Ok(el)
}

/// Avant une émission en ligne de commande : l'écran peut s'éteindre si ce système ne sait pas le
/// garder allumé (l'interface le dit aussi, écran Envoyer). Rien n'est lancé pour le savoir : sous Linux,
/// l'outil absent est dit ici ; un refus du bureau, au début de l'émission.
fn warn_if_screen_may_sleep() {
    if system::screen_may_sleep() {
        eprintln!("  ! {}", plain::SCREEN_MAY_SLEEP);
    }
}

fn run(cli: Cli) -> Result<ExitCode, String> {
    match cli.command {
        None | Some(Cmd::Gui { file: None }) => run_gui(None),
        Some(Cmd::Gui { file }) => run_gui(file),
        Some(Cmd::Receive {
            size,
            exposure,
            gain,
            ask,
        }) => {
            let size = size
                .as_deref()
                .map(vq_webcam_rx::mode::parse_size)
                .transpose()?;
            let _ = recv::PRESET.set(recv::RecvPreset {
                size,
                exposure,
                gain,
                ask,
            });
            run_gui(None)
        }
        Some(Cmd::Displays { json }) => {
            let el = event_loop()?;
            let mut app = App::new(Mode::Displays, el.create_proxy());
            el.run_app(&mut app).map_err(|e| e.to_string())?;
            let out = &app.outcome;
            let mut so = std::io::stdout().lock();
            if json {
                let s = serde_json::to_string_pretty(&out.displays).map_err(|e| e.to_string())?;
                let _ = writeln!(so, "{s}");
            } else {
                let vrr = system::vrr_user_setting();
                for d in &out.displays {
                    let _ = writeln!(so, "{}", d.label());
                    let _ = writeln!(
                        so,
                        "    position ({}, {}), fréquence winit {}, cible {}, signal {}, HDR actif {}, échelle P0 maximale {} (canvas {}×{} px)",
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
                        d.max_scale,
                        416 * d.max_scale,
                        224 * d.max_scale
                    );
                    for w in d.warnings(vrr) {
                        let _ = writeln!(so, "    ! {w}");
                    }
                }
            }
            Ok(ExitCode::SUCCESS)
        }
        Some(Cmd::Send {
            b,
            seconds,
            no_overlay,
            report,
            txlog,
            txlog_max_mb,
            profile,
            fast,
        }) => {
            if profile == Profile::Fast {
                return run_fast_send(
                    &b,
                    seconds,
                    report,
                    txlog.map(|p| TxLogTarget::new(p, txlog_max_mb)),
                    &fast,
                );
            }
            let used = fast.used();
            if !used.is_empty() {
                eprintln!(
                    "erreur : {} : option(s) du profil rapide, refusée(s) sans --profile fast",
                    used.join(", ")
                );
                return Ok(ExitCode::from(2));
            }
            check_outputs(&b.file, report.as_deref(), txlog.as_deref())?;
            check_writable(txlog.as_deref())?;
            let txlog = txlog.map(|p| TxLogTarget::new(p, txlog_max_mb));
            let session = prepare_cli(&b.file, &b)?;
            let (outcome, _) = run_broadcast(session, &b, seconds, !no_overlay, None, txlog)?;
            let stats = outcome.stats.clone();
            if let Some(s) = &stats {
                print_stats(s);
            }
            if let Some(path) = report {
                let v = serde_json::json!({
                    "software": software_info(),
                    "stats": stats,
                    "emission": stats.as_ref().and_then(|s| s.emission.as_ref()),
                    "keep_awake_ok": outcome.keep_awake_ok,
                    "params": outcome.params.as_ref().map(|p| serde_json::json!({
                        "display": p.display,
                        "refresh_hz": p.cadence.refresh_hz,
                        "hold_b": p.cadence.hold_b,
                        "hold_detail": p.cadence.hold_detail,
                        "lanes": format!("{:?}", p.lanes),
                        "scale": p.scale,
                        "schedule": b.schedule.name(),
                    })),
                });
                std::fs::write(
                    &path,
                    serde_json::to_vec_pretty(&v).map_err(|e| e.to_string())?,
                )
                .map_err(|e| format!("{}: {e}", path.display()))?;
            }
            match outcome.error {
                Some(e) => Err(e),
                None => Ok(ExitCode::SUCCESS),
            }
        }
        Some(Cmd::Simulate {
            file,
            lanes,
            slow,
            schedule,
            hz,
            seconds,
            underflow_every,
            missed_every,
            paced,
            report,
            txlog,
            txlog_max_mb,
        }) => run_simulate(
            &file,
            lanes,
            slow,
            schedule,
            hz,
            seconds,
            (underflow_every, missed_every, paced),
            report,
            (txlog, txlog_max_mb),
        ),
        Some(Cmd::Selftest {
            b,
            warmup,
            captures,
            save,
            report,
            txlog,
            txlog_max_mb,
        }) => {
            check_outputs(&b.file, report.as_deref(), txlog.as_deref())?;
            check_writable(txlog.as_deref())?;
            let txlog = txlog.map(|p| TxLogTarget::new(p, txlog_max_mb));
            if let Some(dir) = &save {
                std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
            }
            let session = prepare_cli(&b.file, &b)?;
            let opts = SelftestOptions {
                warmup_s: warmup,
                captures: captures.max(1),
                between_s: 0.7,
                save_dir: save,
            };
            // Garde-fou : la diffusion s'arrête d'elle-même si le pilote ne l'arrête pas.
            let limit = warmup + f64::from(captures) * 2.0 + 20.0;
            let (outcome, _) = run_broadcast(session, &b, Some(limit), true, Some(opts), txlog)?;
            let mut so = std::io::stdout().lock();
            let pass = match &outcome.selftest {
                Some(r) => {
                    let _ = selftest::print_report(r, &mut so);
                    r.pass
                }
                None => {
                    let _ = writeln!(
                        so,
                        "auto-test non exécuté : {}",
                        outcome.error.clone().unwrap_or_default()
                    );
                    false
                }
            };
            if let Some(s) = &outcome.stats {
                drop(so);
                print_stats(s);
            }
            if let Some(path) = report {
                let emission = outcome.stats.as_ref().and_then(|s| s.emission.as_ref());
                let v = serde_json::json!({
                    "software": software_info(),
                    "selftest": outcome.selftest,
                    "stats": outcome.stats,
                    "emission": emission,
                });
                std::fs::write(
                    &path,
                    serde_json::to_vec_pretty(&v).map_err(|e| e.to_string())?,
                )
                .map_err(|e| format!("{}: {e}", path.display()))?;
            }
            Ok(if pass {
                ExitCode::SUCCESS
            } else {
                ExitCode::from(1)
            })
        }
    }
}

/// Refuse, avant toute écriture, un bilan ou un journal qui écraserait le fichier à diffuser,
/// ou un bilan et un journal confondus.
fn check_outputs(
    input: &std::path::Path,
    report: Option<&std::path::Path>,
    txlog: Option<&std::path::Path>,
) -> Result<(), String> {
    let named = [("--report", report), ("--txlog", txlog)];
    for (opt, path) in named {
        if let Some(p) = path {
            if same_file(p, input) {
                return Err(format!(
                    "{opt} {} désigne le même fichier que le fichier à diffuser {} : refusé \
                     (il serait écrasé)",
                    p.display(),
                    input.display()
                ));
            }
        }
    }
    if let (Some(r), Some(t)) = (report, txlog) {
        if same_file(r, t) {
            return Err(format!(
                "--report et --txlog désignent le même fichier {} : refusé",
                r.display()
            ));
        }
    }
    Ok(())
}

/// Refuse avant toute préparation (et avant le plein écran) un journal impossible à créer.
fn check_writable(path: Option<&std::path::Path>) -> Result<(), String> {
    match path {
        Some(p) => std::fs::File::create(p)
            .map(drop)
            .map_err(|e| format!("journal {} : {e}", p.display())),
        None => Ok(()),
    }
}

#[allow(clippy::too_many_arguments)] // options de simulation indépendantes, toutes nommées
fn run_simulate(
    file: &std::path::Path,
    lanes: Lanes,
    slow: bool,
    schedule: PolicyChoice,
    hz: f64,
    seconds: f64,
    (underflow_every, missed_every, paced): (Option<u64>, Option<u64>, bool),
    report: Option<PathBuf>,
    (txlog, txlog_max_mb): (Option<PathBuf>, u64),
) -> Result<ExitCode, String> {
    check_outputs(file, report.as_deref(), txlog.as_deref())?;
    check_writable(txlog.as_deref())?;
    let txlog = txlog.map(|p| TxLogTarget::new(p, txlog_max_mb));
    let mode = if slow {
        CadenceMode::Slow
    } else {
        CadenceMode::Normal
    };
    let session = TxSession::open(
        file,
        &TxConfig {
            policy: schedule,
            ..TxConfig::default()
        },
        &mut |_, _| {},
        &AtomicBool::new(false),
    )
    .map_err(|e| e.to_string())?;
    let out = offscreen::run(
        session,
        &offscreen::SimOptions {
            hz,
            seconds,
            lanes: lanes.set(),
            mode,
            underflow_every,
            missed_every,
            txlog,
            paced,
            platform: system::TX_PLATFORM,
        },
    )?;
    let mut so = std::io::stdout().lock();
    let _ = writeln!(
        so,
        "Bilan d'émission - {} ({} Hz simulés, {} s simulées{}, tenues {}/{}, calcul {} s, build {}) :",
        out.nature,
        fr(out.hz, 3),
        fr(out.seconds_simulated, 1),
        if out.paced { ", cadencée en temps réel" } else { "" },
        out.hold_b,
        out.hold_detail,
        fr(out.wall_s, 2),
        out.build
    );
    let _ = print_emission(&out.emission, out.txlog.as_ref(), &mut so);
    let c = &out.instrumentation_cost;
    let _ = writeln!(
        so,
        "  coût de l'instrumentation par présentation (on_present + dépôt journal) : moyenne {} ns, p50 {} ns, p99 {} ns, p99,9 {} ns, max {} ns ({} présentations)",
        fr(c.mean_ns, 0),
        c.p50_ns,
        c.p99_ns,
        c.p999_ns,
        c.max_ns,
        c.samples
    );
    drop(so);
    if let Some(path) = report {
        std::fs::write(
            &path,
            serde_json::to_vec_pretty(&out).map_err(|e| e.to_string())?,
        )
        .map_err(|e| format!("{}: {e}", path.display()))?;
    }
    Ok(ExitCode::SUCCESS)
}

/// `send --profile fast` (ADR 0012, lot L5) : contrôle des options (code 2 si refusées), puis
/// chemin hors écran (`--offscreen`) ou diffusion plein écran à la résolution native.
fn run_fast_send(
    b: &BroadcastArgs,
    seconds: Option<f64>,
    report: Option<PathBuf>,
    txlog: Option<TxLogTarget>,
    fast: &FastArgs,
) -> Result<ExitCode, String> {
    let usage = |msg: String| {
        eprintln!("erreur : {msg}");
        Ok(ExitCode::from(2))
    };
    let request = match fast_args::resolve(fast, seconds) {
        Ok(r) => r,
        Err(e) => return usage(e),
    };
    // Options de P0 sans effet en profil rapide : refusées plutôt qu'ignorées en silence.
    let mut p0 = Vec::new();
    if b.scale.is_some() {
        p0.push("--scale");
    }
    if b.slow {
        p0.push("--slow");
    }
    if !matches!(b.lanes, Lanes::Bhvd) {
        p0.push("--lanes");
    }
    if b.schedule != PolicyChoice::default() {
        p0.push("--schedule");
    }
    if request.offscreen().is_some() && b.display.is_some() {
        p0.push("--display (aucun écran hors écran)");
    }
    if !p0.is_empty() {
        return usage(format!(
            "{} : sans effet en profil rapide, refusé(s)",
            p0.join(", ")
        ));
    }
    // Hors écran, l'écran simulé est connu : format (ou programme, type par type) contrôlé
    // avant la préparation du fichier (à l'écran, le même contrôle a lieu avant la création de
    // la fenêtre).
    let mut warnings = request.warnings();
    let mut offscreen = None;
    if let Some(o) = request.offscreen() {
        let (width, height) = (u32::from(o.width), u32::from(o.height));
        let on = match request.on_screen(width, height, o.hz) {
            Ok(on) => on,
            Err(e) => return usage(e),
        };
        let mut settings = on.settings;
        match fast_settings::framing_for(on.frame.0, on.frame.1, &settings) {
            Err(e) => return usage(e),
            Ok(fast_settings::Framing::Mixed {
                program,
                capacities,
                ..
            }) => {
                for l in fast_settings::program_lines(
                    &program,
                    &capacities,
                    settings.epsilon,
                    o.hz / f64::from(settings.hold),
                ) {
                    eprintln!("  {l}");
                }
            }
            Ok(fast_settings::Framing::Single(_)) => {}
        }
        warnings = on.fallbacks;
        warnings.extend(settings.warnings());
        if on.frame != (width, height) {
            eprintln!(
                "  écran simulé {width}×{height} : trame {}×{} en ({}, {}), images sans la marge noire",
                on.frame.0, on.frame.1, on.origin.0, on.origin.1
            );
            if let Some(o) = settings.offscreen.as_mut() {
                // Trame au plus grande que l'écran simulé : tient dans 16 bits comme lui.
                (o.width, o.height) = (on.frame.0 as u16, on.frame.1 as u16);
            }
        }
        offscreen = Some(settings);
    }
    check_outputs(
        &b.file,
        report.as_deref(),
        txlog.as_ref().map(|t| t.path.as_path()),
    )?;
    check_writable(txlog.as_ref().map(|t| t.path.as_path()))?;
    for w in warnings {
        eprintln!("  ! {w}");
    }
    if let Some(settings) = offscreen {
        eprintln!(
            "profil rapide FF1, chemin hors écran ({}) : préparation de {} …",
            fast_offscreen::NATURE,
            b.file.display()
        );
        let out = fast_offscreen::run(&b.file, &settings, txlog.as_ref(), system::TX_PLATFORM)?;
        let mut so = std::io::stdout().lock();
        let _ = print_fast_offscreen(&out, &mut so);
        drop(so);
        if let Some(path) = report {
            let v = serde_json::json!({
                "software": software_info(),
                "profile": "fast",
                "offscreen": out,
            });
            std::fs::write(
                &path,
                serde_json::to_vec_pretty(&v).map_err(|e| e.to_string())?,
            )
            .map_err(|e| format!("{}: {e}", path.display()))?;
        }
        let ok = out.verify.as_ref().is_none_or(|v| {
            v.bytes_differing == 0
                && v.states_differing == 0
                && v.sha256_mismatches == 0
                && v.one_shot_differing == 0
        });
        return Ok(if ok {
            ExitCode::SUCCESS
        } else {
            ExitCode::from(1)
        });
    }
    let session = prepare_fast(&b.file)?;
    warn_if_screen_may_sleep();
    let result = std::sync::Arc::new(std::sync::Mutex::new(None));
    let el = event_loop()?;
    let mode = Mode::Fast(Box::new(app::FastCli {
        session: Some(session),
        request,
        display: b.display,
        txlog,
        result: result.clone(),
    }));
    let mut app = App::new(mode, el.create_proxy());
    el.run_app(&mut app).map_err(|e| e.to_string())?;
    let outcome = std::mem::take(&mut app.outcome);
    let res = result.lock().ok().and_then(|mut r| r.take());
    if let Some(o) = &res {
        let mut so = std::io::stdout().lock();
        let _ = print_fast_window(o, &mut so);
    }
    if let Some(path) = report {
        let v = serde_json::json!({
            "software": software_info(),
            "profile": "fast",
            "keep_awake_ok": outcome.keep_awake_ok,
            "window": res,
        });
        std::fs::write(
            &path,
            serde_json::to_vec_pretty(&v).map_err(|e| e.to_string())?,
        )
        .map_err(|e| format!("{}: {e}", path.display()))?;
    }
    match outcome.error.or_else(|| res.and_then(|r| r.error)) {
        Some(e) => Err(e),
        None => Ok(ExitCode::SUCCESS),
    }
}

/// Préparation du fichier (SHA-256, Merkle, manifeste) avec progression, profil rapide.
fn prepare_fast(path: &std::path::Path) -> Result<TxSession, String> {
    let t = Instant::now();
    let mut last = Instant::now();
    eprintln!("préparation de {} …", path.display());
    let s = TxSession::open(
        path,
        &TxConfig {
            policy: PolicyChoice::P0Carousel,
            ..TxConfig::default()
        },
        &mut |done, total| {
            if last.elapsed().as_secs_f64() >= 1.0 {
                last = Instant::now();
                eprintln!("  {} / {}", human_size(done), human_size(total));
            }
        },
        &AtomicBool::new(false),
    )
    .map_err(|e| e.to_string())?;
    let info = FileInfo::from_session(path, &s, t.elapsed().as_secs_f64());
    eprintln!(
        "  nom {:?}, {}, SHA-256 {}, C={} K={}, manifest_id {}…, préparé en {}",
        info.name,
        human_size(info.size),
        info.sha256_hex,
        info.chunk_count,
        info.k,
        info.manifest_id_short(),
        human_duration(info.prepare_seconds)
    );
    Ok(s)
}

/// Lignes communes du bilan du profil rapide (fichier, format, carrousel, états, durées).
fn print_fast_common(
    info: &fast_prod::EmissionInfo,
    p: &fast_present::PresentSummary,
    so: &mut dyn Write,
) -> std::io::Result<()> {
    let f = &info.format;
    let c = &info.capacity;
    writeln!(
        so,
        "  fichier {:?}, {}, SHA-256 {}, C={} K={}, étiquette {}",
        info.file_name,
        human_size(info.file_size),
        info.file_sha256,
        info.chunk_count,
        info.k,
        info.tag
    )?;
    writeln!(
        so,
        "  trame {}×{}, M = {}, c = {}, code {}{} (m = {}), {} blocs par état, {} symboles de données par état",
        f.width,
        f.height,
        f.module,
        f.cell_px,
        f.code,
        if f.experimental_code { " EXPÉRIMENTAL" } else { "" },
        c.symbols_per_block,
        c.blocks,
        c.data_symbols
    )?;
    if let Some(p) = &info.program {
        // Session mêlée : la ligne précédente décrit le premier type déclaré.
        let types: Vec<String> = p
            .types
            .iter()
            .enumerate()
            .map(|(i, t)| {
                format!(
                    "{i} = c{}:{} ×{} (m = {}, {} blocs, {} symboles)",
                    t.cell, t.code, t.count, t.m, t.blocks, t.data_symbols
                )
            })
            .collect();
        writeln!(
            so,
            "  programme {} (période {}, drapeaux {:#04x}) : {}",
            p.text,
            p.p,
            p.flags,
            types.join(" ; ")
        )?;
    }
    writeln!(
        so,
        "  carrousel : ε {} %, ρ {} %, W = {} ({} fenêtre(s)), quota {} symboles par chunk et par passage ({} blocs), {} ; compteur initial {}, rendu sur {} fil(s)",
        fr(info.epsilon * 100.0, 1),
        fr(info.rho * 100.0, 1),
        info.window,
        info.windows,
        info.quota_symbols_per_chunk_pass,
        info.blocks_per_chunk_pass,
        if info.single_pass {
            "un seul tour (--single-pass)"
        } else {
            "carrousel continu (défaut)"
        },
        info.initial_counter,
        info.render_threads
    )?;
    writeln!(
        so,
        "  états : {} présentés ({} complets, {} prolongés, {} prolongés incertains, {} coupés par l'arrêt), {} présentations ({} faute d'état prêt), {} rafraîchissements manqués estimés",
        p.states_presented,
        p.states_complete,
        p.states_prolonged,
        p.states_prolonged_uncertain,
        p.states_truncated,
        p.presents,
        p.underflow_presents,
        p.missed_refreshes_est
    )?;
    let q = |x: &fast_present::Quantiles| {
        format!(
            "p50 {} p90 {} p99 {} max {} (n = {})",
            fr(x.p50, 1),
            fr(x.p90, 1),
            fr(x.p99, 1),
            fr(x.max, 1),
            x.n
        )
    };
    writeln!(
        so,
        "  préparation d'un état, ms (machine chargée) : {} ; dont symboles et charges {} ; rendu {}",
        q(&p.prep_ms),
        q(&p.symbols_ms),
        q(&p.render_ms)
    )?;
    if let Some(u) = &p.upload_ms {
        writeln!(so, "  écriture dans la texture, ms : {}", q(u))?;
    }
    Ok(())
}

fn print_fast_log(
    t: Option<&fast_log::Ff1TxLogSummary>,
    so: &mut dyn Write,
) -> std::io::Result<()> {
    if let Some(j) = t {
        writeln!(
            so,
            "  journal {} ({}) : {} lignes, {} o, {} perdues, {} non écrites faute de place{}",
            j.path,
            j.format,
            j.lines_written,
            j.bytes_written,
            j.dropped_lines,
            j.truncated_lines,
            j.error
                .as_ref()
                .map_or(String::new(), |e| format!(", erreur : {e}"))
        )?;
    }
    Ok(())
}

/// Bilan texte du chemin hors écran.
fn print_fast_offscreen(
    o: &fast_offscreen::OffscreenOutcome,
    so: &mut dyn Write,
) -> std::io::Result<()> {
    writeln!(
        so,
        "Profil rapide FF1 - {} ({} Hz simulés, tenue {}, {} états/s nominaux{}, calcul {} s) :",
        o.nature,
        fr(o.hz, 3),
        o.hold,
        fr(o.nominal_states_per_s, 3),
        if o.paced {
            ", cadencé en temps réel"
        } else {
            ", non cadencé : aucune prolongation possible"
        },
        fr(o.wall_s, 2)
    )?;
    print_fast_common(&o.emission, &o.presents, so)?;
    writeln!(
        so,
        "  fin : {} ; {} états indexés dans {} ; images brutes {} ({} o) ; empreinte du flux {}",
        o.end_reason.map_or("durée atteinte", |r| r.label()),
        o.states_indexed,
        o.files.index,
        o.files.raw.as_deref().unwrap_or("non écrites"),
        o.raw_bytes,
        o.stream_sha256
    )?;
    print_fast_log(o.txlog.as_ref(), so)?;
    if let Some(v) = &o.verify {
        writeln!(
            so,
            "  vérification contre le rendu de référence ({}) : {} états, {} octets comparés, {} octets d'écart sur {} états, {} empreintes différentes sur {}, {} / {} états différents du rendu unique ; {} s",
            v.reference,
            v.states,
            v.bytes_compared,
            v.bytes_differing,
            v.states_differing,
            v.sha256_mismatches,
            v.sha256_compared,
            v.one_shot_differing,
            v.one_shot_states,
            fr(v.wall_s, 1)
        )?;
    }
    Ok(())
}

/// Bilan texte de la diffusion plein écran.
fn print_fast_window(
    o: &fast_window::FastWindowOutcome,
    so: &mut dyn Write,
) -> std::io::Result<()> {
    writeln!(
        so,
        "Profil rapide FF1 - {} {} ({} Hz, tenue {}, {} états/s nominaux) ; arrêt : {} :",
        o.nature,
        o.display,
        fr(o.refresh_hz, 3),
        o.hold,
        fr(o.nominal_states_per_s, 3),
        o.stopped_by
    )?;
    print_fast_common(&o.emission, &o.presents, so)?;
    let p = &o.presents;
    writeln!(
        so,
        "  cadence : {} états/s mesurés sur {} s ; part d'états prolongés {} (critère ADR ≤ 2 %) ; échecs d'acquisition {}",
        p.states_per_s.map_or("indéfinie".into(), |r| fr(r, 3)),
        fr(p.span_s, 2),
        p.prolonged_ratio
            .map_or("indéfinie".into(), |r| format!("{} %", fr(100.0 * r, 2))),
        o.acquire_failures
    )?;
    if let Some(g) = &o.gpu {
        writeln!(
            so,
            "  rendu : {} ({}), surface {:?} {} {}, HDR {}",
            g.adapter,
            if g.adapter_drives_output {
                "GPU qui pilote la sortie"
            } else {
                "GPU de repli"
            },
            g.surface_size,
            g.surface_format,
            g.color_space,
            match g.hdr_active {
                Some(true) => "ACTIF",
                Some(false) => "inactif",
                None => "non vérifié",
            }
        )?;
    }
    writeln!(
        so,
        "  priorités : présentation {}, pré-calcul {} ; temps CPU {}",
        if o.present_thread_priority_raised {
            "la plus haute"
        } else {
            "inchangée"
        },
        if o.precalc_priority_raised {
            "au-dessus de la normale"
        } else {
            "inchangée"
        },
        o.cpu_s
            .map_or("inconnu".into(), |c| format!("{} s", fr(c, 2)))
    )?;
    for w in &o.warnings {
        writeln!(so, "  ! {w}")?;
    }
    print_fast_log(o.txlog.as_ref(), so)?;
    if let Some(e) = &o.error {
        writeln!(so, "  erreur : {e}")?;
    }
    Ok(())
}

/// Provenance du binaire, écrite dans les bilans `--report` de `send` et `selftest` : nom du
/// binaire (`vorqalux` depuis IND-I2-13, `vorqalux-tx` avant ; pas celui du paquet
/// `vorqalux-desktop`), version du paquet et commit du dépôt (`VORQALUX_GIT_COMMIT` à la
/// compilation, `null` sinon).
fn software_info() -> serde_json::Value {
    serde_json::json!({
        "name": env!("CARGO_BIN_NAME"),
        "version": env!("CARGO_PKG_VERSION"),
        "git_commit": option_env!("VORQALUX_GIT_COMMIT"),
    })
}

/// Bilan texte de l'objet `emission` (grandeurs côté émetteur uniquement).
fn print_emission(
    e: &Emission,
    txlog: Option<&TxLogSummary>,
    so: &mut dyn Write,
) -> std::io::Result<()> {
    let rate = |v: Option<f64>| v.map_or("indéfini".into(), |r| format!("{} o/s", fr(r, 1)));
    writeln!(
        so,
        "  émission ({}, {}, source {}) : {} présentations sur {} s (pause {} s), {} logiques, {} prolongées faute d'image prête, {} rafraîchissements manqués estimés ({} présentations en retard)",
        e.run_id,
        e.nature,
        e.source,
        e.presentations,
        fr(e.duration_s, 3),
        fr(e.paused_s, 3),
        e.logical_presentations,
        e.pipeline_underflows,
        e.missed_refreshes,
        e.late_presentations
    )?;
    writeln!(
        so,
        "  débit brut affiché mesuré {} (mots de code de {} o) ; charge utile émise {} ; données {} ; sources émises {} (réémissions comprises) ; sources distinctes {} ({} symboles)",
        rate(e.brut_affiche_octet_s),
        e.geometry.codeword_bytes,
        rate(e.charge_utile_emise_octet_s),
        rate(e.donnees_emises_octet_s),
        rate(e.source_emise_octet_s),
        rate(e.source_distincte_emise_octet_s),
        e.symbols_source_distinct
    )?;
    for l in e.lanes.iter().filter(|l| l.active) {
        writeln!(
            so,
            "  voie {} : {} états affichés ({} prolongations du diffuseur, {} faute d'image prête), {} paquets (manifeste {}, données {}, bourrage {}), fragments sources {} / réparations {}, symboles sources {} / réparations {}",
            l.lane,
            l.states_displayed,
            l.states_prolonged,
            l.states_prolonged_underflow,
            l.packets,
            l.packets_manifest,
            l.packets_data,
            l.packets_idle,
            l.fragments_source,
            l.fragments_repair,
            l.symbols_source,
            l.symbols_repair
        )?;
    }
    let t = &e.totals;
    writeln!(
        so,
        "  total : {} paquets, {} o de mots de code, {} o de paquets, {} o de charge utile",
        t.packets, t.codeword_bytes, t.packet_bytes, t.payload_bytes
    )?;
    if let Some(j) = txlog {
        writeln!(
            so,
            "  journal {} : {} lignes, {} o, {} lignes perdues (file de {}), {} lignes non écrites faute de place (borne {} o){}",
            j.path.as_deref().unwrap_or("-"),
            j.lines_written,
            j.bytes_written,
            j.journal_dropped,
            j.capacity,
            j.journal_truncated,
            j.max_bytes,
            j.error
                .as_ref()
                .map_or(String::new(), |e| format!(", erreur : {e}"))
        )?;
    }
    Ok(())
}

fn fmt_hz(v: Option<f64>) -> String {
    v.map(|h| format!("{h:.3} Hz"))
        .unwrap_or_else(|| "inconnue".into())
}

fn run_gui(file: Option<PathBuf>) -> Result<ExitCode, String> {
    let el = event_loop()?;
    let mut app = App::new(Mode::Gui(file), el.create_proxy());
    el.run_app(&mut app).map_err(|e| e.to_string())?;
    match app.outcome.error {
        Some(e) => Err(e),
        None => Ok(ExitCode::SUCCESS),
    }
}

fn run_broadcast(
    session: TxSession,
    b: &BroadcastArgs,
    seconds: Option<f64>,
    overlay: bool,
    selftest: Option<SelftestOptions>,
    txlog: Option<TxLogTarget>,
) -> Result<(app::Outcome, ()), String> {
    warn_if_screen_may_sleep();
    let el = event_loop()?;
    let mode = Mode::Broadcast(Box::new(CliBroadcast {
        session: Some(session),
        display: b.display,
        lanes: b.lanes.set(),
        mode: b.cadence_mode(),
        scale: b.scale,
        seconds,
        overlay,
        selftest,
        txlog,
    }));
    let mut app = App::new(mode, el.create_proxy());
    el.run_app(&mut app).map_err(|e| e.to_string())?;
    Ok((std::mem::take(&mut app.outcome), ()))
}

fn print_stats(s: &broadcast::LiveStats) {
    let mut so = std::io::stdout().lock();
    let _ = writeln!(
        so,
        "Bilan d'émission (côté émetteur, aucune information de réception) :"
    );
    let _ = writeln!(so, "  écran : {}", s.display);
    let _ = writeln!(so, "  ordonnancement : {}", s.schedule);
    if let Some(g) = &s.gpu {
        let _ = writeln!(
            so,
            "  rendu : {} ({}, {}, {}), surface {:?} {} {}, Fifo, latence {}, HDR {}",
            g.adapter,
            g.backend,
            g.device_type,
            if g.adapter_drives_output {
                "GPU qui pilote la sortie"
            } else {
                "GPU de repli, peut-être autre que celui de la sortie"
            },
            g.surface_size,
            g.surface_format,
            g.color_space,
            g.frame_latency,
            match g.hdr_active {
                Some(true) => "ACTIF",
                Some(false) => "inactif",
                None => "non vérifié",
            }
        );
    }
    let _ = writeln!(
        so,
        "  échelle {} px/sous-cellule, canvas {:?}, bandeau {:?}",
        s.scale, s.canvas_rect, s.info_band
    );
    let _ = writeln!(
        so,
        "  durée {:.2} s (pause {:.2} s), présentations {}, logiques {}, non préparées {}, en pause {}",
        s.elapsed_s, s.paused_s, s.presents, s.logical_frames, s.pipeline_underflows, s.paused_presents
    );
    let _ = writeln!(
        so,
        "  cadence mesurée moyenne {:.3} Hz (dernière seconde {:.3} Hz), nominale {:.3} Hz",
        s.measured_hz_mean, s.measured_hz_recent, s.nominal_hz
    );
    let _ = writeln!(
        so,
        "  présentations en retard {} (≈ {} rafraîchissements manqués), échecs d'acquisition {}",
        s.late_presents, s.missed_refreshes_est, s.acquire_failures
    );
    let _ = writeln!(
        so,
        "  intervalles : n={} min {:.3} p50 {:.3} p99 {:.3} p99,9 {:.3} max {:.3} ms",
        s.intervals.count,
        s.intervals.min_ms,
        s.intervals.p50_ms,
        s.intervals.p99_ms,
        s.intervals.p999_ms,
        s.intervals.max_ms
    );
    for l in s.lanes.iter().filter(|l| l.active) {
        let _ = writeln!(
            so,
            "  voie {} : {:.2} états/s (tenue {}), cycle {}, bloc {:?}, {} paquets, {} slots, prolongations {}",
            l.lane, l.states_per_s, l.hold, l.cycles, l.current_block, l.packets, l.slots, l.prolonged
        );
    }
    let _ = writeln!(
        so,
        "  débit émis théorique : {:.1} o/s payload, {:.1} o/s données, {:.1} o/s sources",
        s.payload_bytes_per_s, s.data_bytes_per_s, s.source_bytes_per_s
    );
    if let Some(cpu) = s.cpu_s {
        let _ = writeln!(
            so,
            "  temps CPU du processus pendant la diffusion : {:.3} s ({:.1} % d'un cœur)",
            cpu,
            100.0 * cpu / s.elapsed_s.max(1e-9)
        );
    }
    if let Some(e) = &s.emission {
        let _ = print_emission(e, s.txlog.as_ref(), &mut so);
    }
    if let Some(w) = s.cadence_warning() {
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
    fn report_provenance_names_the_package_version() {
        let v = software_info();
        assert_eq!(v["name"], "vorqalux");
        assert_eq!(v["version"], env!("CARGO_PKG_VERSION"));
        match option_env!("VORQALUX_GIT_COMMIT") {
            Some(c) => assert_eq!(v["git_commit"], c),
            None => assert!(v["git_commit"].is_null()),
        }
    }

    fn os(v: &[&str]) -> Vec<OsString> {
        v.iter().map(OsString::from).collect()
    }

    /// Forme courte de l'Explorateur (« Envoyer vers ») : `vorqalux FICHIER` ouvre l'écran
    /// Envoyer sur ce fichier (`gui FICHIER`, donc avertissement et compte à rebours avant toute
    /// émission) ; le premier fichier seulement ; options, sous-commandes et chemins qui ne
    /// désignent pas un fichier sont rendus intacts à clap.
    #[test]
    fn explorer_file_argument_opens_the_send_screen() {
        let yes = |_: &std::path::Path| true;
        let no = |_: &std::path::Path| false;
        let doc = r"C:\Users\x\Documents\rapport final.pdf";
        let a = implicit_gui_args(os(&["vorqalux", doc]), yes);
        assert_eq!(a, os(&["vorqalux", "gui", doc]));
        match Cli::try_parse_from(&a).unwrap().command {
            Some(Cmd::Gui { file }) => assert_eq!(file, Some(PathBuf::from(doc))),
            other => panic!("{other:?}"),
        }
        // Plusieurs fichiers choisis : le premier seulement.
        let a = implicit_gui_args(os(&["vorqalux", doc, r"C:\b.bin", r"C:\c.bin"]), yes);
        assert_eq!(a, os(&["vorqalux", "gui", doc]));
        // Inchangés : rien, options, sous-commandes (même si un fichier porte ce nom), « help »,
        // chemin qui n'est pas un fichier (clap le refuse ensuite).
        for v in [
            &["vorqalux"][..],
            &["vorqalux", "--version"],
            &["vorqalux", "-h"],
            &["vorqalux", "send", "f.bin", "--slow"],
            &["vorqalux", "gui", doc],
            &["vorqalux", "displays"],
            &["vorqalux", "simulate", "f.bin"],
            &["vorqalux", "help"],
        ] {
            assert_eq!(implicit_gui_args(os(v), yes), os(v), "{v:?}");
        }
        let absent = os(&["vorqalux", r"C:\absent.bin"]);
        assert_eq!(implicit_gui_args(absent.clone(), no), absent);
        assert!(Cli::try_parse_from(&absent).is_err());
    }

    /// Garde textuelle du branchement de l'arrêt propre, dont dépend la remise en état de la webcam sous
    /// Linux : il demande un serveur d'affichage pour être joué. Signal, événement, puis arrêt de
    /// l'émission et sortie de la boucle, dont la suite est éprouvée par
    /// `recv::tests::closing_the_application_ends_a_reception_and_writes_its_report` ; la sortie forcée
    /// l'est par `linux_desktop::tests::a_stop_request_reaches_the_application_or_ends_it`.
    #[test]
    fn a_stop_request_is_wired_to_the_event_loop() {
        // Code sans commentaires ni blancs : la mise en forme ne compte pas.
        let code = |text: &str| -> String {
            let code = text.split("mod tests {").next().unwrap();
            crate::garde_systeme::sans_commentaires(code)
                .split_whitespace()
                .collect()
        };
        let main = code(include_str!("main.rs"));
        assert_eq!(main.matches("on_stop_request(").count(), 1);
        // Une seule fabrique de la boucle, qui la branche avant de la rendre.
        assert_eq!(main.matches("with_user_event()").count(), 1);
        let start = main.find("fnevent_loop()").unwrap();
        let body = &main[start..start + main[start..].find("Ok(el)}").unwrap()];
        assert!(body.contains("letproxy=el.create_proxy();"));
        assert!(body.contains(
            "=system::on_stop_request(move||{let_=proxy.send_event(UserEvent::StopRequested);});"
        ));
        let app = code(include_str!("app.rs"));
        let branch = "UserEvent::StopRequested=>{self.request_stop();event_loop.exit();}";
        assert_eq!(app.matches(branch).count(), 1);
        let linux = code(include_str!("linux_desktop.rs"));
        assert!(linux.contains("constSTOP_LIMIT:Duration=Duration::from_secs(15);"));
        assert!(linux.contains("->Result<(),String>{watch_stop(stop,STOP_LIMIT)}"));
    }

    /// Garde textuelle : sous Linux, aucun programme du système n'est lancé au démarrage. La demande au
    /// bureau n'a que deux points de départ, l'écran Envoyer
    /// (`gui::tests::the_desktop_is_asked_only_once_the_send_screen_is_open`) et le début d'une émission ;
    /// ce qui précède la première fenêtre ne lance rien. Les appels qui lancent un programme sont comptés
    /// dans tous les fichiers : un de plus, où que ce soit, est à justifier ici.
    #[test]
    fn nothing_is_launched_when_the_application_starts() {
        let code = |text: &str| -> String {
            let code = text.split("mod tests {").next().unwrap();
            crate::garde_systeme::sans_commentaires(code)
                .split_whitespace()
                .collect()
        };
        let linux = code(include_str!("linux_desktop.rs"));
        // Corps d'une fonction, jusqu'à la suivante du module.
        let body = |name: &str| {
            let rest = &linux[linux.find(name).unwrap() + name.len()..];
            let ends = ["}fn", "}pubfn", "}impl", "}const"];
            &rest[..ends.iter().filter_map(|e| rest.find(e)).min().unwrap()]
        };
        // Définition, début d'une émission, écran Envoyer.
        assert_eq!(linux.matches("hold_screen").count(), 3);
        assert!(body("pubfnnew()->KeepAwake").contains("SCREEN.ask_now(hold_screen)"));
        assert!(body("pubfnask_screen_ahead(").contains("SCREEN.ask_ahead(hold_screen,wake)"));
        for quiet in [
            "pubfnscreen_may_sleep(",
            "fnmay_sleep(",
            "pubfnwindowing_ready(",
            "fndisplay_ready(",
        ] {
            for start in ["hold", "launch(", "output(", "run(", "spawn(", "ask_"] {
                assert!(!body(quiet).contains(start), "{quiet} : {start}");
            }
        }
        for (name, text) in [
            ("main.rs", include_str!("main.rs")),
            ("app.rs", include_str!("app.rs")),
            ("displays.rs", include_str!("displays.rs")),
            ("control.rs", include_str!("control.rs")),
        ] {
            assert!(!code(text).contains("ask_screen"), "{name}");
        }
        // Débuts d'émission, et choix de fichier ou de dossier resté sans réponse ; le reste est la
        // frontière elle-même.
        let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        for entry in std::fs::read_dir(src).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().is_none_or(|e| e != "rs") {
                continue;
            }
            let name = path.file_name().unwrap().to_str().unwrap();
            let text = code(&std::fs::read_to_string(&path).unwrap());
            let (holds, choices) = match name {
                "app.rs" => (3, 1),
                "recv.rs" | "linux_desktop.rs" => (0, 1),
                // Type seulement contrôlé, sans appel.
                "system.rs" => (1, 2),
                _ => (0, 0),
            };
            assert_eq!(text.matches("KeepAwake::new").count(), holds, "{name}");
            let found = text.matches("file_dialog_missing").count();
            assert_eq!(found, choices, "{name}");
        }
        let gui = code(include_str!("gui.rs"));
        assert_eq!(gui.matches("ask_screen_ahead").count(), 1);
        assert_eq!(gui.matches("(self.ask_screen)(").count(), 1);
    }

    /// Entrée de menu de Linux (fichier de données, installé par les paquets) : clés exigées par la
    /// norme, commande que ce programme accepte, avec un fichier comme sans, et nom de fenêtre que winit
    /// donne (celui de l'exécutable).
    #[test]
    fn linux_desktop_entry_starts_this_program() {
        let text = include_str!("../linux/com.vorqalux.app.desktop");
        let mut lines = text.lines().filter(|l| !l.starts_with('#'));
        assert_eq!(lines.next(), Some("[Desktop Entry]"));
        let keys: Vec<(&str, &str)> = lines.map(|l| l.split_once('=').expect(l)).collect();
        let get = |k: &str| {
            let found: Vec<_> = keys.iter().filter(|(n, _)| *n == k).collect();
            assert_eq!(found.len(), 1, "{k}");
            found[0].1
        };
        assert_eq!((get("Type"), get("Name")), ("Application", "VORQALUX"));
        assert_eq!(get("Terminal"), "false");
        assert_eq!(get("StartupWMClass"), env!("CARGO_BIN_NAME"));
        // Aucune catégorie de logiciel réseau.
        assert_eq!(get("Categories"), "Utility;");
        // Aucun type déclaré : VORQALUX deviendrait l'application par défaut des fichiers inconnus.
        assert!(!keys.iter().any(|(k, _)| *k == "MimeType"));
        let exec: Vec<&str> = get("Exec").split(' ').collect();
        assert_eq!(exec, [env!("CARGO_BIN_NAME"), "gui", "%f"]);
        // Sans fichier, le bureau retire `%f` ; avec, il le remplace par un chemin en un argument.
        for (args, expected) in [
            (os(&["vorqalux", "gui"]), None),
            (
                os(&["vorqalux", "gui", "/a/mon fichier"]),
                Some("/a/mon fichier"),
            ),
        ] {
            match Cli::try_parse_from(&args).unwrap().command {
                Some(Cmd::Gui { file }) => assert_eq!(file, expected.map(PathBuf::from)),
                other => panic!("{other:?}"),
            }
        }
    }

    /// `--txlog` et `--report` sont analysés pour `send` et `selftest` ; `simulate` prend ses
    /// valeurs par défaut (120 Hz, 10 s).
    #[test]
    fn txlog_arguments_are_parsed() {
        let c = Cli::try_parse_from([
            "vorqalux", "send", "f.bin", "--txlog", "j.jsonl", "--report", "r.json",
        ])
        .unwrap();
        match c.command {
            Some(Cmd::Send { txlog, report, .. }) => {
                assert_eq!(txlog, Some(PathBuf::from("j.jsonl")));
                assert_eq!(report, Some(PathBuf::from("r.json")));
            }
            other => panic!("{other:?}"),
        }
        let c =
            Cli::try_parse_from(["vorqalux", "selftest", "f.bin", "--txlog", "j.jsonl"]).unwrap();
        assert!(matches!(
            c.command,
            Some(Cmd::Selftest { txlog: Some(_), .. })
        ));
        let c = Cli::try_parse_from(["vorqalux", "send", "f.bin"]).unwrap();
        assert!(matches!(c.command, Some(Cmd::Send { txlog: None, .. })));
        assert!(Cli::try_parse_from(["vorqalux", "send", "f.bin", "--txlog"]).is_err());
        let c = Cli::try_parse_from(["vorqalux", "simulate", "f.bin"]).unwrap();
        match c.command {
            Some(Cmd::Simulate {
                hz,
                seconds,
                underflow_every,
                txlog_max_mb,
                ..
            }) => {
                assert_eq!((hz, seconds, underflow_every), (120.0, 10.0, None));
                assert_eq!(txlog_max_mb, DEFAULT_MAX_MB);
            }
            other => panic!("{other:?}"),
        }
        // `--txlog-max-mb` : entier ≥ 1, sur les trois commandes.
        for cmd in ["send", "selftest", "simulate"] {
            let c = Cli::try_parse_from(["vorqalux", cmd, "f.bin", "--txlog-max-mb", "5"]).unwrap();
            let got = match c.command {
                Some(Cmd::Send { txlog_max_mb, .. })
                | Some(Cmd::Selftest { txlog_max_mb, .. })
                | Some(Cmd::Simulate { txlog_max_mb, .. }) => txlog_max_mb,
                other => panic!("{other:?}"),
            };
            assert_eq!(got, 5, "{cmd}");
            for bad in ["0", "-1", "x"] {
                assert!(
                    Cli::try_parse_from(["vorqalux", cmd, "f.bin", "--txlog-max-mb", bad]).is_err(),
                    "{cmd} {bad}"
                );
            }
        }
        assert_eq!(
            TxLogTarget::new(PathBuf::from("j"), 1024).max_bytes,
            1_024_000_000
        );
    }

    /// `send` sans `--profile` : profil P0, aucune option du profil rapide (comportement
    /// d'avant le lot L5) ; `--profile fast` et ses options sont analysés ; valeurs refusées par
    /// l'analyseur (profil inconnu, tenue ou code non numériques).
    #[test]
    fn profile_and_fast_options_are_parsed() {
        let c = Cli::try_parse_from(["vorqalux", "send", "f.bin"]).unwrap();
        match c.command {
            Some(Cmd::Send {
                profile,
                fast,
                seconds,
                ..
            }) => {
                assert_eq!(profile, Profile::P0);
                assert_eq!(fast, FastArgs::default());
                assert!(fast.used().is_empty());
                assert_eq!(seconds, None);
            }
            other => panic!("{other:?}"),
        }
        let c = Cli::try_parse_from([
            "vorqalux",
            "send",
            "f.bin",
            "--profile",
            "fast",
            "--code",
            "3",
            "--hold",
            "6",
            "--epsilon",
            "0.06",
            "--module",
            "20",
            "--cell",
            "2",
            "--states",
            "465",
            "--loop",
            "--txlog",
            "j.jsonl",
            "--display",
            "1",
        ])
        .unwrap();
        match c.command {
            Some(Cmd::Send {
                profile,
                fast,
                txlog,
                b,
                ..
            }) => {
                assert_eq!(profile, Profile::Fast);
                assert_eq!(fast.code, Some(3));
                assert_eq!(fast.hold, Some(fast_args::Hold::Refreshes(6)));
                assert_eq!(fast.epsilon, Some(0.06));
                assert_eq!((fast.module, fast.cell), (Some(20), Some(2)));
                assert_eq!(fast.states, Some(465));
                assert!(fast.looped && !fast.experimental_codes);
                assert_eq!(txlog, Some(PathBuf::from("j.jsonl")));
                assert_eq!(b.display, Some(1));
                let s = fast_args::resolve(&fast, None).unwrap().at(60.0).unwrap();
                assert!(s.experimental_hold() && s.looped);
            }
            other => panic!("{other:?}"),
        }
        for bad in [
            vec!["send", "f.bin", "--profile", "p1"],
            vec!["send", "f.bin", "--profile", "fast", "--hold", "huit"],
            vec!["send", "f.bin", "--profile", "fast", "--code", "-1"],
            vec!["send", "f.bin", "--profile", "fast", "--store", "png"],
        ] {
            let mut args = vec!["vorqalux"];
            args.extend(bad.iter().copied());
            assert!(Cli::try_parse_from(&args).is_err(), "{bad:?}");
        }
        // Valeur par défaut de --schedule = ordonnancement par défaut (aucun refus à tort en
        // profil rapide).
        let c = Cli::try_parse_from(["vorqalux", "send", "f.bin", "--profile", "fast"]).unwrap();
        match c.command {
            Some(Cmd::Send { b, .. }) => {
                assert_eq!(b.schedule, PolicyChoice::default());
                assert!(matches!(b.lanes, Lanes::Bhvd) && b.scale.is_none() && !b.slow);
            }
            other => panic!("{other:?}"),
        }
    }

    /// Mêmes fichiers reconnus malgré une écriture différente ; fichiers distincts acceptés.
    #[test]
    fn same_file_detection() {
        let dir = std::env::temp_dir().join(format!("vq-tx-same-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join("in.bin");
        std::fs::write(&f, b"x").unwrap();
        assert!(same_file(&f, &dir.join(".").join("in.bin")));
        if cfg!(windows) {
            assert!(same_file(&f, &dir.join("IN.BIN")));
        }
        assert!(!same_file(&f, &dir.join("autre.bin")));
        // Deux sorties inexistantes : comparaison des chemins absolus.
        assert!(same_file(
            &dir.join("r.json"),
            &dir.join(".").join("r.json")
        ));
        assert!(check_outputs(&f, Some(&dir.join("r.json")), Some(&dir.join("j.jsonl"))).is_ok());
        let e = check_outputs(&f, None, Some(&f)).unwrap_err();
        assert!(e.contains("--txlog") && e.contains("même fichier"), "{e}");
        let e = check_outputs(&f, Some(&f), None).unwrap_err();
        assert!(e.contains("--report"), "{e}");
        let r = dir.join("r.json");
        assert!(check_outputs(&f, Some(&r), Some(&r)).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Le minimum affiché suit les voies et la cadence demandées (avant : toujours 4 voies à
    /// 157,5 symboles/s, faux d'un facteur 7 avec `--lanes b`).
    #[test]
    fn minimum_line_follows_lanes_and_cadence() {
        let g = vorqalux_tx::Geometry::new(16, 1025).unwrap();
        let joint = PolicyChoice::default();
        let all = minimum_line(joint, &g, LaneSet::ALL, CadenceMode::Normal);
        assert!(all.contains("voies BHVD"), "{all}");
        assert!(all.contains("157,50 symboles/s : 1 min 44 s"), "{all}");
        let b = minimum_line(joint, &g, LaneSet::B_ONLY, CadenceMode::Normal);
        // 16 × 1025 / 22,5 = 728,9 s.
        assert!(
            b.contains("voies B,") && b.contains("22,50 symboles/s : 12 min 09 s"),
            "{b}"
        );
        let slow = minimum_line(
            PolicyChoice::P0Carousel,
            &g,
            LaneSet::ALL,
            CadenceMode::Slow,
        );
        // 16 × 1025 / 78,75 = 208,3 s.
        assert!(slow.contains("78,75 symboles/s : 3 min 28 s"), "{slow}");
        assert!(slow.contains("carrousel P0 strict"), "{slow}");
    }
}
