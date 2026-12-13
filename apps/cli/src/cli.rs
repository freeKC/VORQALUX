//! Analyse des arguments (clap) et affichage des rapports.
//!
//! Codes de sortie : 0 succès (PASS) ; 1 erreur ; 2 transfert incomplet (budget épuisé) ;
//! 3 fichier final différent de la source (FAIL) ; 4 réception bloquée (REFUSED : manifeste
//! refusé par le récepteur ; SUSPENDED : session suspendue) ; 5 rien reçu (`fast-decode` :
//! aucun bloc de fichier dans la capture) ; 64 arguments invalides.

use std::ffi::OsString;
use std::io::Write;
use std::path::PathBuf;

use clap::{Parser, Subcommand};
use vq_sched::LaneSet;

use crate::common::{
    parse_lanes, parse_percent, parse_probability, parse_resolution, parse_schedule, CliError,
};
use crate::sim::Preset;
use crate::{
    analyze, bench, decode, export, fastdecode, fastlogical, fastsynth, inspect, logical, sim,
    trace_analysis,
};
use vq_sched::PolicyChoice;

/// Ligne de commande VORQALUX.
#[derive(Debug, Parser)]
#[command(
    name = "vorqalux-lab",
    version,
    about = "VORQALUX : transmission optique unidirectionnelle écran -> caméra (outils P0)",
    long_about = "VORQALUX : transmission optique unidirectionnelle écran -> caméra.\n\
                  Les sous-commandes sim et logical produisent des résultats de SIMULATION, \
                  jamais des mesures matérielles. Aucune sous-commande n'accède au réseau."
)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Command,
}

/// Sous-commandes.
#[derive(Debug, Subcommand)]
pub enum Command {
    /// Taille, SHA-256, C, d, K, F, manifest_id, tag et durées théoriques d'un cycle par voie.
    Inspect {
        file: PathBuf,
        /// Fréquence nominale de l'écran (Hz, multiple de 20).
        #[arg(long, default_value_t = 60)]
        refresh: u32,
        /// Rapport JSON sur la sortie standard.
        #[arg(long)]
        json: bool,
    },
    /// PNG des présentations successives (une par présentation réelle).
    ExportFrames {
        file: PathBuf,
        /// Dossier de sortie (doit être vide de PNG, sauf --force).
        #[arg(long)]
        out: PathBuf,
        /// Nombre de présentations exportées.
        #[arg(long)]
        count: u64,
        /// Pixels par sous-cellule P0 (canvas 416×224 × S, plus une marge de fond).
        #[arg(long, default_value_t = 4)]
        scale: u32,
        /// Voies émises : b ou bhvd (toute combinaison de b, h, v, d).
        #[arg(long, default_value = "bhvd", value_parser = parse_lanes)]
        lanes: LaneSet,
        /// Fréquence de présentation (Hz) : tenues 6/3 à 60 Hz, 12/6 à 120 Hz.
        #[arg(long, default_value_t = 60)]
        refresh: u32,
        /// Supprime les PNG déjà présents dans le dossier de sortie.
        #[arg(long)]
        force: bool,
        /// Ordonnancement : p0 (défaut des commandes de laboratoire), r1s, interleaved:W,
        /// staggered:W, joint[:W] (défaut de l'application vorqalux, ADR 0010).
        #[arg(long, default_value = "p0", value_parser = parse_schedule)]
        schedule: PolicyChoice,
        #[arg(long)]
        json: bool,
    },
    /// Rejoue un dossier d'images (PNG d'export-frames, ou PGM + frames.jsonl de l'enregistreur
    /// d'images du récepteur) : Demodulator -> Receiver.
    DecodeFrames {
        dir: PathBuf,
        /// Magasin du récepteur (sessions persistées).
        #[arg(long)]
        store: PathBuf,
        /// Cadence déclarée des images (par défaut : frames.json, sinon 60) ; pour un
        /// enregistrement PGM, seulement pour les images sans horodatage capteur.
        #[arg(long)]
        fps: Option<f64>,
        /// Trace JSONL (BENCHMARK.md).
        #[arg(long)]
        trace: Option<PathBuf>,
        /// Ligne de progression toutes les N images (0 : aucune).
        #[arg(long, default_value_t = 60)]
        progress_every: u64,
        #[arg(long)]
        json: bool,
    },
    /// Diagnostic image par image d'un dossier d'images caméra (PGM + frames.jsonl de
    /// l'enregistreur du récepteur, ou PNG) : détection, marqueurs, macro-cellule, résidu,
    /// paquets valides et échecs RS par voie et par tuile, étalons, netteté ; puis résumé.
    AnalyzeFrames {
        dir: PathBuf,
        /// Cadence déclarée (PNG, ou PGM sans horodatage capteur ; défaut : frames.json, sinon 30).
        #[arg(long)]
        fps: Option<f64>,
        /// Rapport JSON complet sur la sortie standard.
        #[arg(long)]
        json: bool,
    },
    /// Boucle optique SYNTHÉTIQUE complète (résultats de simulation uniquement).
    Sim {
        file: PathBuf,
        #[arg(long)]
        store: PathBuf,
        /// Préréglage du canal : ideal, typical, harsh.
        #[arg(long, default_value = "typical", value_parser = Preset::parse)]
        preset: Preset,
        /// Paramètres complets du canal (JSON de vq-sim), à la place du préréglage.
        #[arg(long)]
        params: Option<PathBuf>,
        /// Cadence de la caméra simulée (i/s).
        #[arg(long)]
        camera_fps: Option<f64>,
        /// Résolution du capteur simulé, LARGEURxHAUTEUR.
        #[arg(long, value_parser = parse_resolution)]
        resolution: Option<(u32, u32)>,
        /// Résolution de l'écran émetteur simulé.
        #[arg(long, default_value = "1920x1080", value_parser = parse_resolution)]
        screen: (u32, u32),
        /// Fréquence de l'écran simulé (Hz, multiple de 20) ; défaut : celle du préréglage.
        #[arg(long)]
        refresh: Option<u32>,
        #[arg(long, default_value = "bhvd", value_parser = parse_lanes)]
        lanes: LaneSet,
        /// Pertes indépendantes d'images caméra (probabilité), à la place du préréglage.
        #[arg(long, value_parser = parse_probability)]
        loss: Option<f64>,
        /// Graine maîtresse du canal (bruit, horloge, écran).
        #[arg(long)]
        seed: Option<u64>,
        /// Écart-type de la PSF gaussienne (pixels capteur), à la place du préréglage.
        #[arg(long)]
        blur: Option<f64>,
        /// Durée simulée maximale (s).
        #[arg(long, default_value_t = 600.0)]
        max_seconds: f64,
        #[arg(long)]
        trace: Option<PathBuf>,
        /// Ligne de progression toutes les N secondes simulées (0 : aucune).
        #[arg(long, default_value_t = 1.0)]
        progress: f64,
        /// Démodulation séquentielle (par défaut : tuiles en parallèle).
        #[arg(long)]
        serial_demod: bool,
        /// Ordonnancement : p0 (défaut), r1s, interleaved:W, staggered:W, joint[:W].
        #[arg(long, default_value = "p0", value_parser = parse_schedule)]
        schedule: PolicyChoice,
        /// Bilan de l'émetteur simulé (objet `emission`, docs/TRACE_FUNNEL.md §6.2).
        #[arg(long)]
        tx_report: Option<PathBuf>,
        /// Journal par présentation de l'émetteur simulé (lignes `present`, JSONL).
        #[arg(long)]
        tx_log: Option<PathBuf>,
        #[arg(long)]
        json: bool,
    },
    /// Transport logique sans optique : paquets TX -> pertes -> Receiver.
    Logical {
        file: PathBuf,
        #[arg(long)]
        store: PathBuf,
        /// Taux moyen de pertes de paquets.
        #[arg(long, default_value_t = 0.0, value_parser = parse_probability)]
        loss: f64,
        /// Pertes en rafales de longueur moyenne N paquets (taux moyen = --loss, au plus
        /// N/(N+1) : chaque rafale est suivie d'au moins un paquet reçu).
        #[arg(long)]
        burst: Option<f64>,
        #[arg(long, default_value = "b", value_parser = parse_lanes)]
        lanes: LaneSet,
        /// Slots par voie émis avant l'arrivée du récepteur.
        #[arg(long, default_value_t = 0)]
        start_offset: u64,
        #[arg(long, default_value_t = 1)]
        seed: u64,
        /// Arrêt brutal (abort) dès ce pourcentage de chunks vérifiés.
        #[arg(long, value_parser = parse_percent)]
        kill_at: Option<f64>,
        /// Budget de slots par voie.
        #[arg(long)]
        max_slots: Option<u64>,
        /// Threads de décodage du récepteur (0, 1 ou 2). Avec 0 (défaut), la fin est constatée
        /// au slot exact ; avec des threads, l'émission (non cadencée) continue pendant les
        /// décodages et le nombre de slots rapporté peut dépasser le slot de fin réel.
        #[arg(long, default_value_t = 0)]
        workers: usize,
        #[arg(long)]
        trace: Option<PathBuf>,
        /// Mesure le pic de mémoire résidente en fin de run.
        #[arg(long)]
        measure_rss: bool,
        /// Un paquet sur N traverse RS(96,60) + CRC (0 : jamais).
        #[arg(long, default_value_t = 32)]
        wire_every: u64,
        /// Ligne de progression toutes les N secondes (0 : aucune).
        #[arg(long, default_value_t = 5.0)]
        progress: f64,
        /// Cadences relatives P0 : 2 paquets par voie de détail pour 1 paquet de B par tour.
        #[arg(long)]
        p0_rates: bool,
        /// Taille de fichier maximale acceptée par le récepteur, en octets (défaut : limite
        /// produit de 100 Gio). Un manifeste plus grand est refusé et le run s'arrête.
        #[arg(long)]
        max_file_size: Option<u64>,
        /// Ordonnancement : p0 (défaut), r1s, interleaved:W, staggered:W, joint[:W].
        #[arg(long, default_value = "p0", value_parser = parse_schedule)]
        schedule: PolicyChoice,
        #[arg(long)]
        json: bool,
    },
    /// Micro-mesures (préparation, RaptorQ, RS, rendu, démodulation), sortie JSON.
    Bench {
        /// Taille du fichier préparé (Mio).
        #[arg(long, default_value_t = 64)]
        prepare_mib: u64,
        #[arg(long, default_value_t = 10)]
        reps: u32,
        /// Répertoire temporaire (par défaut : celui du système).
        #[arg(long)]
        work_dir: Option<PathBuf>,
        /// Écrit aussi le JSON dans ce fichier.
        #[arg(long)]
        out: Option<PathBuf>,
    },
    /// Entonnoir de débits d'une ou plusieurs traces JSONL du récepteur (reprise après arrêt :
    /// plusieurs fichiers d'une même session, dans l'ordre), rapproché du bilan et du journal
    /// de l'émetteur ; périodes sans symbole nouveau, pertes par voie et par tuile, perte par
    /// paquet émis (lignes `packets` du récepteur et journal de l'émetteur recalé).
    AnalyzeTrace {
        /// Traces du récepteur, dans l'ordre chronologique.
        #[arg(required = true)]
        traces: Vec<PathBuf>,
        /// Bilan de l'émetteur (`emission`, ou bilan historique de vorqalux-tx).
        #[arg(long)]
        tx: Option<PathBuf>,
        /// Journal par présentation de l'émetteur (lignes `present`).
        #[arg(long)]
        txlog: Option<PathBuf>,
        /// Fenêtre d'agrégation des débits (s) ; 0 : aucune fenêtre.
        #[arg(long, default_value_t = 10.0)]
        window: f64,
        /// Instant de la première présentation de l'émetteur sur l'axe du récepteur (s) :
        /// recalage déclaré des deux horloges (prioritaire sur l'UTC).
        #[arg(long, allow_negative_numbers = true)]
        offset_s: Option<f64>,
        /// Incertitude déclarée du recalage émetteur / récepteur (s), latence d'ingestion du
        /// récepteur comprise ; bornes de la perte par paquet émis. En simulation (recalage
        /// exact), temps de pose et de lecture de la caméra simulée.
        #[arg(long)]
        offset_uncertainty_s: Option<f64>,
        /// Position de chaque trace sur l'axe commun (s), une valeur par trace dans l'ordre ;
        /// sans elle : UTC des traces, sinon traces enchaînées sans écart (écart inconnu).
        #[arg(long = "rx-offset-s", allow_negative_numbers = true)]
        rx_offset_s: Vec<f64>,
        /// Durée minimale d'une période sans symbole nouveau rapportée (s).
        #[arg(long, default_value_t = 5.0)]
        stall_min_s: f64,
        /// Seuil du taux d'échec par capture définissant une période de pertes d'une voie.
        #[arg(long, default_value_t = 0.10)]
        loss_threshold: f64,
        /// Rapport JSON complet sur la sortie standard.
        #[arg(long)]
        json: bool,
        /// Écrit les débits par fenêtre (ou par intervalle si --window 0) en CSV.
        #[arg(long)]
        csv: Option<PathBuf>,
    },
    /// Profil rapide FF1 (ADR 0012, lot L4) : SIMULATION logique du transport sans rendu
    /// optique, fichier -> FastCarousel -> pertes (indépendantes, états perdus, motif réel
    /// rejoué) -> vq-rx -> fichier ; SHA-256, états jusqu'au décodage, débit utile, queue.
    FastLogical(crate::fastlogical::FastLogicalArgs),
    /// Profil rapide FF1 (ADR 0012, lot L6) : récepteur HORS LIGNE sur un jeu vqlab-capture-1
    /// (meta.json, frames.jsonl, luma.raw) -> front, LDPC, vq-rx -> fichier reconstruit et
    /// SHA-256 ; CSV par image, par état, par code, progression, débit utile de fichier.
    /// Codes de sortie : 0 PASS, 2 INCOMPLETE, 3 FAIL, 4 REFUSED, 5 NOTHING_RECEIVED.
    FastDecode(crate::fastdecode::FastDecodeArgs),
    /// Outil de TEST (lot L6) : caméra SYNTHÉTIQUE vq-sim qui filme l'émission FF1 d'un fichier
    /// et écrit un jeu vqlab-capture-1 (SIMULATION, pas une mesure).
    #[command(hide = true)]
    FastSynth(crate::fastsynth::FastSynthArgs),
}

fn emit_json<T: serde::Serialize>(out: &mut dyn Write, v: &T) -> Result<(), CliError> {
    let s = serde_json::to_string_pretty(v)?;
    writeln!(out, "{s}").map_err(|e| CliError::Io {
        context: "sortie standard".into(),
        source: e,
    })
}

fn wr(out: &mut dyn Write, s: std::fmt::Arguments<'_>) -> Result<(), CliError> {
    out.write_fmt(s).map_err(|e| CliError::Io {
        context: "sortie standard".into(),
        source: e,
    })
}

fn status_code(status: &str) -> i32 {
    match status {
        "PASS" => 0,
        "INCOMPLETE" => 2,
        "REFUSED" | "SUSPENDED" => 4,
        "NOTHING_RECEIVED" => 5,
        _ => 3,
    }
}

/// Exécute la ligne de commande ; rend le code de sortie.
pub fn main_with<I, T>(args: I, out: &mut dyn Write, err: &mut dyn Write) -> i32
where
    I: IntoIterator<Item = T>,
    T: Into<OsString> + Clone,
{
    let cli = match Cli::try_parse_from(args) {
        Ok(c) => c,
        Err(e) => {
            let text = e.render().to_string();
            let code = if e.use_stderr() { 64 } else { 0 };
            let _ = if e.use_stderr() {
                write!(err, "{text}")
            } else {
                write!(out, "{text}")
            };
            return code;
        }
    };
    match dispatch(cli.command, out, err) {
        Ok(code) => code,
        Err(e) => {
            let _ = writeln!(err, "erreur : {e}");
            if matches!(e, CliError::Usage(_)) {
                64
            } else {
                1
            }
        }
    }
}

fn dispatch(cmd: Command, out: &mut dyn Write, err: &mut dyn Write) -> Result<i32, CliError> {
    match cmd {
        Command::Inspect {
            file,
            refresh,
            json,
        } => {
            let r = inspect::run(&file, refresh)?;
            if json {
                emit_json(out, &r)?;
            } else {
                inspect::print(&r, out).map_err(|e| CliError::Io {
                    context: "sortie standard".into(),
                    source: e,
                })?;
            }
            Ok(0)
        }
        Command::ExportFrames {
            file,
            out: dir,
            count,
            scale,
            lanes,
            refresh,
            force,
            schedule,
            json,
        } => {
            let r = export::run(&export::ExportOptions {
                file,
                out: dir,
                count,
                scale,
                lanes,
                refresh_hz: refresh,
                force,
                schedule,
            })?;
            if json {
                emit_json(out, &r)?;
            } else {
                wr(out, format_args!(
                    "{} présentations exportées dans {} ({}x{}, échelle {}, voies {}, {} Hz, {} états distincts, {} octets)\n",
                    r.frames_written,
                    r.out.display(),
                    r.meta.width,
                    r.meta.height,
                    r.meta.scale,
                    r.meta.lanes,
                    r.meta.refresh_hz,
                    r.meta.distinct_states,
                    r.bytes_written
                ))?;
                wr(
                    out,
                    format_args!(
                        "paquets placés B/H/V/D : {:?} ; manifest_id {} ; ordonnancement {}\n",
                        r.meta.packets_per_lane, r.meta.manifest_id, r.schedule
                    ),
                )?;
            }
            Ok(0)
        }
        Command::DecodeFrames {
            dir,
            store,
            fps,
            trace,
            progress_every,
            json,
        } => {
            let progress: &mut dyn Write = if json { err } else { out };
            let r = decode::run(
                &decode::DecodeOptions {
                    dir,
                    store,
                    fps,
                    trace,
                    progress_every,
                },
                progress,
            )?;
            if json {
                emit_json(out, &r)?;
            } else {
                print_decode(out, &r)?;
            }
            Ok(status_code(&r.status))
        }
        Command::AnalyzeFrames { dir, fps, json } => {
            let opts = analyze::AnalyzeOptions { dir, fps };
            if json {
                let r = analyze::run(&opts, None)?;
                emit_json(out, &r)?;
            } else {
                let r = analyze::run(&opts, Some(&mut *out))?;
                analyze::print_summary(out, &r)?;
            }
            Ok(0)
        }
        Command::Sim {
            file,
            store,
            preset,
            params,
            camera_fps,
            resolution,
            screen,
            refresh,
            lanes,
            loss,
            seed,
            blur,
            max_seconds,
            trace,
            progress,
            serial_demod,
            schedule,
            tx_report,
            tx_log,
            json,
        } => {
            let opts = sim::SimOptions {
                file,
                store,
                preset,
                params_json: params,
                camera_fps,
                resolution,
                screen,
                refresh_hz: refresh,
                lanes,
                frame_loss: loss,
                seed,
                blur,
                max_seconds,
                trace,
                progress_seconds: progress,
                parallel_demod: !serial_demod,
                schedule,
                tx_report,
                tx_log,
            };
            let progress_out: &mut dyn Write = if json { err } else { out };
            let r = sim::run(&opts, progress_out)?;
            if json {
                emit_json(out, &r)?;
            } else {
                print_sim(out, &r)?;
            }
            Ok(status_code(&r.status))
        }
        Command::Logical {
            file,
            store,
            loss,
            burst,
            lanes,
            start_offset,
            seed,
            kill_at,
            max_slots,
            workers,
            trace,
            measure_rss,
            wire_every,
            progress,
            p0_rates,
            max_file_size,
            schedule,
            json,
        } => {
            let opts = logical::LogicalOptions {
                file,
                store,
                loss,
                burst,
                lanes,
                start_offset,
                seed,
                kill_at,
                max_slots,
                workers,
                trace,
                measure_rss,
                wire_every,
                progress_seconds: progress,
                p0_rates,
                max_file_size,
                schedule,
            };
            let progress_out: &mut dyn Write = if json { err } else { out };
            let r = logical::run(&opts, progress_out)?;
            if json {
                emit_json(out, &r)?;
            } else {
                print_logical(out, &r)?;
            }
            Ok(status_code(&r.status))
        }
        Command::Bench {
            prepare_mib,
            reps,
            work_dir,
            out: file,
        } => {
            let r = bench::run(&bench::BenchOptions {
                prepare_bytes: prepare_mib.saturating_mul(1 << 20),
                reps,
                work_dir: work_dir.unwrap_or_else(std::env::temp_dir),
            })?;
            if let Some(f) = file {
                let s = serde_json::to_string_pretty(&r)?;
                std::fs::write(&f, s).map_err(|e| CliError::Io {
                    context: format!("écriture de {}", f.display()),
                    source: e,
                })?;
            }
            emit_json(out, &r)?;
            Ok(0)
        }
        Command::FastLogical(a) => {
            let r = fastlogical::run(&a.options())?;
            if a.json {
                emit_json(out, &r)?;
            } else {
                fastlogical::print(out, &r).map_err(|e| CliError::Io {
                    context: "sortie standard".into(),
                    source: e,
                })?;
            }
            Ok(status_code(&r.status))
        }
        Command::FastDecode(a) => {
            if let Some(n) = a.threads {
                // Pool global : le front et le LDPC de `vq-fast` l'utilisent. Déjà construit
                // (appel en bibliothèque) : l'option est ignorée et le rapport donne le nombre
                // de fils réellement utilisé.
                if rayon::ThreadPoolBuilder::new()
                    .num_threads(n.max(1))
                    .build_global()
                    .is_err()
                {
                    wr(
                        err,
                        format_args!("avertissement : --threads ignoré (pool déjà initialisé)\n"),
                    )?;
                }
            }
            let progress_out: &mut dyn Write = if a.json { err } else { out };
            if a.realtime {
                // Le rejeu cadencé hérite des sessions mêlées par la bibliothèque (politique de
                // saut active par défaut) ; --types, --skip-policy et --resume sont des options
                // du décodage hors ligne (révision FF1-H § 4.6), comme le relevé --blocks-csv.
                if a.types_options() != fastdecode::FastDecodeTypes::default() {
                    return Err(CliError::Usage(
                        "--types, --skip-policy, --resume et --blocks-csv : décodage hors ligne \
                         seulement (sans --realtime)"
                            .into(),
                    ));
                }
                let r = crate::fastrealtime::run_with(
                    &a.options(),
                    &a.realtime_options(),
                    &a.thread_options(),
                    progress_out,
                )?;
                if a.json {
                    emit_json(out, &r)?;
                } else {
                    crate::fastrealtime::print(out, &r).map_err(|e| CliError::Io {
                        context: "sortie standard".into(),
                        source: e,
                    })?;
                }
                return Ok(status_code(&r.status));
            }
            let r = fastdecode::run_typed(
                &a.options(),
                &a.types_options(),
                a.neighbor_eq_config(),
                progress_out,
            )?;
            if a.json {
                emit_json(out, &r)?;
            } else {
                fastdecode::print(out, &r).map_err(|e| CliError::Io {
                    context: "sortie standard".into(),
                    source: e,
                })?;
            }
            Ok(status_code(&r.status))
        }
        Command::FastSynth(a) => {
            let progress_out: &mut dyn Write = if a.json { err } else { out };
            let r = fastsynth::run(&a.options(), progress_out)?;
            if a.json {
                emit_json(out, &r)?;
            } else {
                fastsynth::print(out, &r).map_err(|e| CliError::Io {
                    context: "sortie standard".into(),
                    source: e,
                })?;
            }
            Ok(0)
        }
        Command::AnalyzeTrace {
            traces,
            tx,
            txlog,
            window,
            offset_s,
            offset_uncertainty_s,
            rx_offset_s,
            stall_min_s,
            loss_threshold,
            json,
            csv,
        } => {
            let opts = trace_analysis::AnalyzeTraceOptions {
                traces,
                tx,
                txlog,
                window_s: window,
                offset_s,
                offset_uncertainty_s,
                rx_offset_s,
                stall_min_s,
                loss_threshold,
            };
            let r = trace_analysis::run(&opts)?;
            if let Some(path) = &csv {
                trace_analysis::write_csv(path, &r)?;
            }
            if json {
                emit_json(out, &r)?;
            } else {
                trace_analysis::print_report(out, &r)?;
            }
            Ok(0)
        }
    }
}

fn print_final(
    out: &mut dyn Write,
    f: &Option<crate::rxdrive::FinalCheck>,
    sha_match: Option<bool>,
) -> Result<(), CliError> {
    match f {
        Some(f) => wr(out, format_args!(
            "fichier final : {} ({} octets)\nSHA-256 relu  : {}\nSHA-256 attendu : {}\nconcordance : {}\n",
            f.path.display(),
            f.size,
            f.sha256,
            f.manifest_sha256,
            if sha_match == Some(true) { "OUI" } else { "NON" }
        )),
        None => wr(out, format_args!("aucun fichier final : transfert incomplet\n")),
    }
}

fn print_lanes(out: &mut dyn Write, lanes: &[crate::rxdrive::LaneStats]) -> Result<(), CliError> {
    for l in lanes {
        wr(out, format_args!(
            "  voie {} : {} paquets reçus, {} fragments nouveaux, {} doublons, {} pour chunks déjà vérifiés, {} symboles nouveaux\n",
            l.lane, l.packets, l.fragments_new, l.fragments_duplicate, l.fragments_for_verified, l.symbols_new
        ))?;
    }
    Ok(())
}

fn print_decode(out: &mut dyn Write, r: &decode::DecodeReport) -> Result<(), CliError> {
    wr(
        out,
        format_args!(
            "[rejeu] {} images décodées sur {} ({} illisibles), cadence déclarée {} i/s\n",
            r.frames_decoded, r.frames_total, r.frames_unreadable, r.declared_fps
        ),
    )?;
    wr(
        out,
        format_args!(
            "[rejeu] verrouillées {}, paquets CRC valides {}, chunks vérifiés {}/{} ({} octets)\n",
            r.optical.locked,
            r.optical.crc_ok_total(),
            r.verified_chunks,
            r.chunk_count
                .map_or("? (aucun manifeste confirmé)".to_string(), |c| c
                    .to_string()),
            r.verified_bytes
        ),
    )?;
    print_lanes(out, &r.lanes)?;
    print_final(out, &r.final_file, r.sha_match)?;
    if let Some(why) = &r.blocked_reason {
        wr(out, format_args!("[rejeu] réception bloquée : {why}\n"))?;
    }
    wr(out, format_args!("statut : {}\n", r.status))
}

fn print_sim(out: &mut dyn Write, r: &sim::SimReport) -> Result<(), CliError> {
    wr(
        out,
        format_args!(
            "[simulation] préréglage {}, voies {}, écran {}x{}, caméra {}x{} à {} i/s (seed {})\n",
            r.preset,
            r.lanes,
            r.screen.0,
            r.screen.1,
            r.channel.sensor.width,
            r.channel.sensor.height,
            r.channel.clock.fps,
            r.channel.seed
        ),
    )?;
    let rate = r
        .simulated_verified_bytes_per_s
        .map_or("non mesuré (aucune durée simulée)".to_string(), |v| {
            format!("{v:.0} octets/s vérifiés par ce run")
        });
    wr(out, format_args!(
        "[simulation] fichier {} octets, C = {}, K = {} ; temps simulé {:.2} s ; débit vérifié simulé {rate}\n",
        r.file_size, r.chunk_count, r.k, r.simulated_seconds
    ))?;
    wr(out, format_args!(
        "[simulation] captures délivrées {}, perdues {}, doublons {} ; verrouillées {} ; durée murale {:.1} s\n",
        r.captures_delivered, r.captures_dropped, r.captures_duplicated, r.optical.locked, r.wall_seconds
    ))?;
    for l in &r.optical.lanes {
        wr(out, format_args!(
            "[simulation]   démod {} : {} tuiles actives, {} tentatives RS, {} paquets CRC valides, {} échecs\n",
            l.lane, l.tiles_active, l.tiles_attempted, l.crc_ok, l.rs_failures
        ))?;
    }
    print_lanes(out, &r.lanes_stats)?;
    wr(
        out,
        format_args!(
            "[simulation] symboles uniques {}, doublons {}, chunks vérifiés {}/{}\n",
            r.rx.symbols_unique, r.rx.symbols_duplicate, r.verified_chunks, r.chunk_count
        ),
    )?;
    print_final(out, &r.final_file, r.sha_match)?;
    if let Some(why) = &r.blocked_reason {
        wr(
            out,
            format_args!("[simulation] réception bloquée : {why}\n"),
        )?;
    }
    wr(out, format_args!("[simulation] statut : {}\n", r.status))
}

fn print_logical(out: &mut dyn Write, r: &logical::LogicalReport) -> Result<(), CliError> {
    wr(
        out,
        format_args!(
            "[simulation logique] fichier {} octets, C = {}, K = {}, R = {}, cycle {} slots/voie\n",
            r.file_size, r.chunk_count, r.k, r.r, r.cycle_slots
        ),
    )?;
    wr(
        out,
        format_args!(
            "[simulation logique] ordonnancement {}{}\n",
            r.schedule,
            if r.reference_p0 {
                " (carrousel P0 de référence)"
            } else {
                " (hors P0, ADR 0010)"
            }
        ),
    )?;
    wr(
        out,
        format_args!(
            "[simulation logique] voies {}, pertes {} {}, offset {}, seed {}\n",
            r.lanes,
            r.loss,
            r.burst.map_or("indépendantes".to_string(), |l| format!(
                "en rafales de {l}"
            )),
            r.start_offset,
            r.seed
        ),
    )?;
    wr(out, format_args!(
        "[simulation logique] {} slots/voie ({:.3} cycle), {} paquets émis, {} perdus ; reprise {} ({} chunks conservés)\n",
        r.slots_per_lane,
        r.slots_per_lane as f64 / r.cycle_slots.max(1) as f64,
        r.packets_sent,
        r.packets_lost,
        if r.resumed { "oui" } else { "non" },
        r.verified_at_resume
    ))?;
    print_lanes(out, &r.lanes_stats)?;
    if let Some(s) = r.p0_rate_seconds {
        wr(out, format_args!(
            "[simulation logique] durée au rythme P0 (180 slots de B/s) : {:.0} s, minimum théorique C·K à 157,5 symboles/s : {:.0} s (rapport {:.2})\n",
            s,
            r.min_seconds_ck,
            s / r.min_seconds_ck.max(1e-9)
        ))?;
    }
    wr(out, format_args!(
        "[simulation logique] récepteur : pic d'octets temporaires {}, pic de blocs suivis {}, relectures de segments {}, relectures d'index de fragments {}, évictions de suivi {}\n",
        r.rx_resources.peak_temp_disk_bytes,
        r.rx_resources.peak_tracked_blocks,
        r.rx_resources.block_loads,
        r.rx_resources.fragment_index_loads,
        r.rx_resources.tracker_evictions
    ))?;
    let rate = match r.logical_bytes_per_s {
        Some(v) => format!("{v:.0} octets vérifiés par ce run par seconde, sur cette machine"),
        None => "aucun paquet émis : débit non mesuré".to_string(),
    };
    wr(
        out,
        format_args!(
            "[simulation logique] préparation {:.2} s, transport {:.2} s ({rate})\n",
            r.prepare_seconds, r.transfer_seconds
        ),
    )?;
    if let Some(rss) = r.peak_rss_bytes {
        wr(
            out,
            format_args!(
                "[simulation logique] pic RSS {} octets ({})\n",
                rss,
                r.rss_method.as_deref().unwrap_or("?")
            ),
        )?;
    }
    print_final(out, &r.final_file, r.sha_match)?;
    if let Some(why) = &r.blocked_reason {
        wr(
            out,
            format_args!("[simulation logique] réception bloquée : {why}\n"),
        )?;
    }
    wr(
        out,
        format_args!("[simulation logique] statut : {}\n", r.status),
    )
}
