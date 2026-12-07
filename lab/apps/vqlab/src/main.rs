//! `vqlab` : outil en ligne de commande de VORQALUX Optical Lab.
//!
//! Sous-commandes : `vectors`, `validate`, `txlog` (bilan d'un journal `lab-tx`), `render`,
//! `bench-render`, `simulate`, `analyze`, `downscale` (jeu réduit) et `multires` (rejeu à
//! plusieurs résolutions de réception).
//! Aucune ne communique avec un émetteur ni avec le réseau ; `analyze` rejoue un jeu de captures
//! enregistré, avec n'importe quel démodulateur enregistré et n'importe quels paramètres.

use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Instant;

mod codes;

use clap::{Parser, Subcommand};
use vq_lab_core::analyze::{analyze_capture, AlignMode, AnalyzeOptions};
use vq_lab_core::campaign::Campaign;
use vq_lab_core::capture::CaptureSet;
use vq_lab_core::equalize::EqMode;
use vq_lab_core::modulation::ModulationRegistry;
use vq_lab_core::multires::{
    median_scale, sweep, tone_from_report, write_downscaled, write_multires, Downscale, Tone,
};
use vq_lab_core::output::{summary, write_png, write_report};
use vq_lab_core::prng::{stream_key, LabStream, STREAM_DATA};
use vq_lab_core::render::{CondKind, FrameRenderer, PixelFormat, RenderScratch};
use vq_lab_core::simulate::{channel_preset, simulate, SimOptions};

#[derive(Parser)]
#[command(
    name = "vqlab",
    version,
    about = "VORQALUX Optical Lab : mesure de la capacité du canal écran → caméra"
)]
struct Cli {
    /// Fils de calcul (0 = tous les cœurs).
    #[arg(long, global = true, default_value_t = 0)]
    threads: usize,
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Affiche les vecteurs de test du générateur.
    Vectors,
    /// Valide une campagne et affiche son ordonnancement et ses débits affichés.
    Validate {
        /// Fichier de campagne.
        campaign: PathBuf,
        /// Écran « LxH » (sinon champ display).
        #[arg(long)]
        screen: Option<String>,
        /// Cadence de l'écran (Hz).
        #[arg(long)]
        refresh: Option<f64>,
    },
    /// Lit un journal `lab-tx` (`--log`) et affiche, par condition, ce que `analyze --txlog` en
    /// retient : états, prolongés, rapport durée réelle / nominale (état coupé par l'arrêt exclu).
    Txlog {
        /// Journal `vqlab-txlog-1`.
        log: PathBuf,
        /// Campagne (étiquettes des conditions dans la sortie).
        #[arg(long)]
        campaign: Option<PathBuf>,
    },
    /// Exporte des images de test en PNG.
    Render {
        /// Fichier de campagne.
        campaign: PathBuf,
        /// Répertoire de sortie.
        #[arg(long)]
        out: PathBuf,
        /// Écran « LxH ».
        #[arg(long)]
        screen: Option<String>,
        /// Cadence (Hz).
        #[arg(long)]
        refresh: Option<f64>,
        /// Condition (sinon : premier état de chaque condition).
        #[arg(long)]
        cond: Option<u16>,
        /// État.
        #[arg(long, default_value_t = 0)]
        state: u32,
        /// Nombre d'états consécutifs.
        #[arg(long, default_value_t = 1)]
        count: u32,
        /// Luma seule (PNG gris) au lieu de RVB.
        #[arg(long)]
        gray: bool,
    },
    /// Mesure la vitesse de rendu (états par seconde).
    BenchRender {
        /// Fichier de campagne.
        campaign: PathBuf,
        /// Écran « LxH ».
        #[arg(long, default_value = "3200x2000")]
        screen: String,
        /// Cadence (Hz).
        #[arg(long, default_value_t = 120.0)]
        refresh: f64,
        /// États rendus par condition.
        #[arg(long, default_value_t = 60)]
        states: u32,
        /// Format : gray, rgba, bgra.
        #[arg(long, default_value = "bgra")]
        format: String,
    },
    /// Produit un jeu de captures SYNTHÉTIQUE (simulation vq-sim).
    Simulate {
        /// Fichier de campagne.
        campaign: PathBuf,
        /// Répertoire du jeu de captures produit.
        #[arg(long)]
        out: PathBuf,
        /// Écran simulé « LxH ».
        #[arg(long, default_value = "1280x800")]
        screen: String,
        /// Cadence de l'écran simulé (Hz).
        #[arg(long, default_value_t = 60.0)]
        refresh: f64,
        /// Canal : ideal, typical, harsh, handheld, ou fichier JSON de ChannelParams.
        #[arg(long, default_value = "typical")]
        channel: String,
        /// Taille du capteur « LxH » (remplace celle du canal).
        #[arg(long)]
        sensor: Option<String>,
        /// Cadence caméra (images/s).
        #[arg(long)]
        fps: Option<f64>,
        /// Pose (ms).
        #[arg(long)]
        exposure_ms: Option<f64>,
        /// Lecture de l'obturateur déroulant (ms).
        #[arg(long)]
        readout_ms: Option<f64>,
        /// Images à produire.
        #[arg(long, default_value_t = 60)]
        frames: usize,
        /// Graine du canal.
        #[arg(long)]
        seed: Option<u64>,
        /// Rafraîchissement de l'émetteur au temps 0.
        #[arg(long, default_value_t = 0)]
        start_refresh: u64,
    },
    /// Rejoue un jeu de captures contre une campagne.
    Analyze {
        /// Répertoire du jeu de captures.
        capture: PathBuf,
        /// Répertoire des résultats.
        #[arg(long)]
        out: PathBuf,
        #[command(flatten)]
        args: AnalysisArgs,
    },
    /// Écrit un jeu de captures RÉDUIT (capteur moins défini simulé à partir d'un jeu existant).
    Downscale {
        /// Jeu de captures d'origine.
        capture: PathBuf,
        /// Répertoire du jeu réduit.
        #[arg(long)]
        out: PathBuf,
        /// Facteur de réduction linéaire (≥ 1, non entier admis).
        #[arg(long)]
        factor: f64,
        /// Flou gaussien ajouté, en pixels de sortie (défaut ajusté en SIMULATION, MODULATIONS.md §5).
        #[arg(long, default_value_t = 0.8)]
        sigma: f64,
        /// Bruit gaussien ajouté (codes).
        #[arg(long, default_value_t = 1.0)]
        noise: f64,
        /// Graine du bruit.
        #[arg(long, default_value_t = 1)]
        seed: u64,
        /// Domaine d'intégration : srgb (lumière linéaire, courbe sRGB supposée), ramp (courbe
        /// estimée sur les rampes, exige --campaign), codes (historique, biaisé).
        #[arg(long, default_value = "srgb")]
        tone: String,
        /// Campagne (pour --tone ramp).
        #[arg(long)]
        campaign: Option<PathBuf>,
        /// Écran émetteur « LxH » (pour --tone ramp, sinon champ display).
        #[arg(long)]
        screen: Option<String>,
    },
    /// Évalue hors ligne des codes à décision souple sur les bits connus d'un jeu (CODES.md).
    Codes(codes::CodesArgs),
    /// Banc SYNTHÉTIQUE des codes : seuils BI-AWGN / BSC, coût de décodage, équivalences.
    CodesBench(codes::BenchArgs),
    /// Rejoue un même jeu à plusieurs résolutions de réception (multires.csv).
    Multires {
        /// Jeu de captures.
        capture: PathBuf,
        /// Répertoire des résultats.
        #[arg(long)]
        out: PathBuf,
        /// Facteurs de réduction, séparés par des virgules (1 = jeu d'origine).
        #[arg(long, default_value = "1,1.5,2,3,4")]
        factors: String,
        /// Flou gaussien ajouté aux images réduites, en pixels de sortie (défaut ajusté en
        /// SIMULATION, MODULATIONS.md §5).
        #[arg(long, default_value_t = 0.8)]
        sigma: f64,
        /// Bruit gaussien ajouté aux images réduites (codes).
        #[arg(long, default_value_t = 1.0)]
        noise: f64,
        /// Domaine d'intégration : srgb (lumière linéaire, courbe sRGB supposée), ramp (courbe
        /// estimée sur les rampes de la capture), codes (historique, biaisé).
        #[arg(long, default_value = "srgb")]
        tone: String,
        #[command(flatten)]
        args: AnalysisArgs,
    },
}

/// Options d'analyse communes à `analyze` et `multires`.
#[derive(clap::Args)]
struct AnalysisArgs {
    /// Fichier de campagne.
    #[arg(long)]
    campaign: PathBuf,
    /// Écran émetteur « LxH » (sinon champ display).
    #[arg(long)]
    screen: Option<String>,
    /// Cadence de l'écran (sinon display ou en-têtes).
    #[arg(long)]
    refresh: Option<f64>,
    /// Recalage fin : none, pilots (aveugle), truth (vérité terrain, borne haute).
    #[arg(long, default_value = "pilots")]
    align: String,
    /// Égalisation : local, global, ramp.
    #[arg(long, default_value = "local")]
    eq: String,
    /// Pureté minimale d'une rangée.
    #[arg(long, default_value_t = 0.95)]
    purity: f32,
    /// Fenêtre d'échantillonnage (fraction de cellule ; 0 = point central seul).
    #[arg(long, default_value_t = 0.0)]
    window: f64,
    /// Démodulateur imposé « étiquette=nom » (ou « *=nom »), répétable.
    #[arg(long)]
    decoder: Vec<String>,
    /// Première image.
    #[arg(long, default_value_t = 0)]
    first: usize,
    /// Nombre maximal d'images.
    #[arg(long)]
    frames: Option<usize>,
    /// Journal JSONL de lab-tx (`--log`) : corrige la base de temps des états prolongés par
    /// l'émetteur (banc de mesure, jamais une entrée du protocole).
    #[arg(long)]
    txlog: Option<PathBuf>,
    /// Écarte les images dont la pose ou l'ISO effectifs s'écartent de la consigne de meta.json.
    #[arg(long)]
    exclude_off_target: bool,
}

impl AnalysisArgs {
    fn load(&self) -> Result<(Campaign, AnalyzeOptions), String> {
        let c = Campaign::load(&self.campaign).map_err(|x| x.to_string())?;
        let mut decoders = Vec::new();
        for d in &self.decoder {
            let (k, v) = d
                .split_once('=')
                .ok_or_else(|| format!("--decoder « {d} » : attendu étiquette=nom"))?;
            decoders.push((k.to_string(), v.to_string()));
        }
        let opts = AnalyzeOptions {
            screen: self.screen.as_deref().map(parse_wh).transpose()?,
            refresh_hz: self.refresh,
            align: AlignMode::parse(&self.align)
                .ok_or_else(|| format!("--align « {} »", self.align))?,
            eq: EqMode::parse(&self.eq).ok_or_else(|| format!("--eq « {} »", self.eq))?,
            purity: self.purity,
            window: self.window,
            decoders,
            first_frame: self.first,
            max_frames: self.frames,
            tx_log: self
                .txlog
                .as_deref()
                .map(vq_lab_core::analyze::read_txlog)
                .transpose()
                .map_err(|e| format!("--txlog : {e}"))?,
            exclude_off_target: self.exclude_off_target,
            ..Default::default()
        };
        Ok((c, opts))
    }
}

fn parse_wh(s: &str) -> Result<(u32, u32), String> {
    let (a, b) = s
        .split_once(['x', 'X', '×'])
        .ok_or_else(|| format!("dimension « {s} » : attendu LxH"))?;
    Ok((
        a.trim().parse().map_err(|_| format!("largeur « {a} »"))?,
        b.trim().parse().map_err(|_| format!("hauteur « {b} »"))?,
    ))
}

fn screen_of(
    c: &Campaign,
    screen: Option<&str>,
    refresh: Option<f64>,
) -> Result<(u32, u32, f64), String> {
    let (w, h) = match screen {
        Some(s) => parse_wh(s)?,
        None => c
            .display
            .as_ref()
            .map(|d| (d.width, d.height))
            .ok_or("écran inconnu : --screen LxH ou champ display")?,
    };
    let r = refresh
        .or(c.display.as_ref().map(|d| d.refresh_hz))
        .ok_or("cadence inconnue : --refresh ou champ display")?;
    Ok((w, h, r))
}

fn run(cli: Cli) -> Result<(), String> {
    let registry = ModulationRegistry::default();
    let e = |x: vq_lab_core::LabError| x.to_string();
    match cli.cmd {
        Cmd::Vectors => {
            println!("SplitMix64 graine 0 (référence publiée) :");
            for i in 0..3 {
                println!("  word(0, {i}) = 0x{:016X}", vq_lab_core::prng::word(0, i));
            }
            let s = LabStream::new(1, 0, 0, STREAM_DATA);
            println!(
                "key(seed=1, cond=0, state=0, stream=1) = 0x{:016X}",
                s.key()
            );
            for i in 0..3 {
                println!("  word({i}) = 0x{:016X}", s.word(i));
            }
            let sym: Vec<u16> = (0..8).map(|j| s.symbol(j, 2)).collect();
            println!("  symboles 2 bits 0..8 = {sym:?}");
            println!(
                "key(seed=0x5641_4C41_4230_0001, cond=7, state=123456, stream=2) = 0x{:016X}",
                stream_key(0x5641_4C41_4230_0001, 7, 123_456, 2)
            );
        }
        Cmd::Txlog { log, campaign } => {
            let t = vq_lab_core::analyze::read_txlog(&log).map_err(e)?;
            let c = campaign
                .map(|p| Campaign::load(&p))
                .transpose()
                .map_err(e)?;
            println!(
                "journal {} : {} états retenus, {} exclu(s) (coupé par l'arrêt de l'émission)",
                log.display(),
                t.states,
                t.truncated_excluded
            );
            println!("cond\tétiquette\tétats\tprolongés\tΣ tenues\tΣ rafraîchissements\trapport");
            for (k, s) in &t.per_cond {
                let label = c
                    .as_ref()
                    .and_then(|c| c.conditions.get(usize::from(*k)))
                    .map_or("", |x| x.label.as_str());
                println!(
                    "{k}\t{label}\t{}\t{}\t{}\t{}\t{:.4}",
                    s.states,
                    s.prolonged,
                    s.hold_refreshes,
                    s.refreshes_est,
                    s.ratio()
                );
            }
        }
        Cmd::Validate {
            campaign,
            screen,
            refresh,
        } => {
            let c = Campaign::load(&campaign).map_err(e)?;
            registry.check_campaign(&c).map_err(e)?;
            println!(
                "campagne « {} » : graine {}, étiquette 0x{:08X}, {} conditions",
                c.name,
                c.seed,
                c.tag(),
                c.conditions.len()
            );
            if let Ok((w, h, hz)) = screen_of(&c, screen.as_deref(), refresh) {
                let r = FrameRenderer::new(&c, &registry, w, h, hz).map_err(e)?;
                println!(
                    "écran {w}×{h} à {hz} Hz, module {} px, zone de données {:?}",
                    r.layout.module, r.layout.data
                );
                println!(
                    "{:>3} {:<24} {:<14} {:>3} {:>3} {:>4} {:>11} {:>9} {:>8} {:>7} {:>12} {:>10}",
                    "#",
                    "étiquette",
                    "modulation",
                    "c",
                    "L",
                    "tenue",
                    "grille",
                    "pilotes",
                    "états",
                    "état/s",
                    "brut Kio/s",
                    "début (s)"
                );
                for (i, cond) in c.conditions.iter().enumerate() {
                    let p = &r.plans[i];
                    let bits = match &p.kind {
                        CondKind::Data { layout, .. } => {
                            layout.count as f64 * f64::from(layout.bits)
                        }
                        CondKind::Calib(_) => 0.0,
                    };
                    let sps = cond.states_per_s(hz);
                    println!(
                        "{:>3} {:<24} {:<14} {:>3} {:>3} {:>4} {:>11} {:>9} {:>8} {:>7.2} {:>12.1} {:>10.3}",
                        i,
                        cond.label,
                        cond.modulation,
                        cond.cell_px,
                        p.levels.len(),
                        cond.hold,
                        format!("{}×{}", p.grid.cols, p.grid.rows),
                        p.grid.pilot_count(),
                        r.schedule.states[i],
                        sps,
                        bits * sps / 8.0 / 1024.0,
                        r.schedule.refresh_offsets[i] as f64 / hz
                    );
                }
                println!(
                    "total : {} états, {:.1} s par tour",
                    r.schedule.total,
                    r.schedule.total_refreshes as f64 / hz
                );
            } else {
                println!("(écran ou cadence non fournis : ordonnancement non calculé)");
            }
        }
        Cmd::Render {
            campaign,
            out,
            screen,
            refresh,
            cond,
            state,
            count,
            gray,
        } => {
            let c = Campaign::load(&campaign).map_err(e)?;
            let (w, h, hz) = screen_of(&c, screen.as_deref(), refresh.or(Some(60.0)))?;
            let r = FrameRenderer::new(&c, &registry, w, h, hz).map_err(e)?;
            std::fs::create_dir_all(&out).map_err(|x| x.to_string())?;
            let list: Vec<(u16, u32)> = match cond {
                Some(ci) => (0..count).map(|k| (ci, state + k)).collect(),
                None => (0..c.conditions.len() as u16)
                    .map(|ci| (ci, state))
                    .collect(),
            };
            for (ci, st) in list {
                let path = out.join(format!("c{ci:02}_s{st:05}.png"));
                if gray {
                    let img = r.render_gray(ci, st).map_err(e)?;
                    write_png(&path, w, h, 1, &img).map_err(e)?;
                } else {
                    let mut img = vec![0u8; r.frame_len(PixelFormat::Rgba8)];
                    r.render(ci, st, PixelFormat::Rgba8, &mut img).map_err(e)?;
                    let rgb: Vec<u8> = img
                        .chunks_exact(4)
                        .flat_map(|p| [p[0], p[1], p[2]])
                        .collect();
                    write_png(&path, w, h, 3, &rgb).map_err(e)?;
                }
                println!("{}", path.display());
            }
        }
        Cmd::BenchRender {
            campaign,
            screen,
            refresh,
            states,
            format,
        } => {
            let c = Campaign::load(&campaign).map_err(e)?;
            let (w, h) = parse_wh(&screen)?;
            let fmt = match format.as_str() {
                "gray" => PixelFormat::Gray8,
                "rgba" => PixelFormat::Rgba8,
                "bgra" => PixelFormat::Bgra8,
                _ => return Err(format!("format « {format} »")),
            };
            let r = FrameRenderer::new(&c, &registry, w, h, refresh).map_err(e)?;
            let mut buf = vec![0u8; r.frame_len(fmt)];
            println!(
                "rendu {w}×{h} {format}, {} fils, {states} états par condition",
                rayon::current_num_threads()
            );
            for (ci, cond) in c.conditions.iter().enumerate() {
                r.render(ci as u16, 0, fmt, &mut buf).map_err(e)?;
                let mut times = Vec::new();
                let (mut tp, mut tc) = (0.0, 0.0);
                let mut scratch = RenderScratch::default();
                r.cell_plane_into(ci as u16, 0, &mut scratch);
                for s in 0..states {
                    let t = Instant::now();
                    r.cell_plane_into(ci as u16, s + 1, &mut scratch);
                    let t1 = Instant::now();
                    r.compose_plane(ci as u16, s + 1, &scratch.plane, fmt, &mut buf)
                        .map_err(e)?;
                    let t2 = Instant::now();
                    tp += (t1 - t).as_secs_f64() * 1e3;
                    tc += (t2 - t1).as_secs_f64() * 1e3;
                    times.push((t2 - t).as_secs_f64() * 1e3);
                }
                let (tp, tc) = (tp / f64::from(states), tc / f64::from(states));
                times.sort_by(|a, b| a.total_cmp(b));
                let med = times[times.len() / 2];
                let p95 = times[(times.len() * 95 / 100).min(times.len() - 1)];
                println!(
                    "  [{ci}] {:<24} c={:>2} L={:>2} {:?} : médiane {med:7.2} ms (plan {tp:6.2} + composition {tc:6.2}), p95 {p95:7.2} ms, max {:7.2} ms → {:6.1} états/s",
                    cond.label,
                    cond.cell_px,
                    cond.levels.unwrap_or(2),
                    cond.channels,
                    times[times.len() - 1],
                    1e3 / med
                );
            }
        }
        Cmd::Simulate {
            campaign,
            out,
            screen,
            refresh,
            channel,
            sensor,
            fps,
            exposure_ms,
            readout_ms,
            frames,
            seed,
            start_refresh,
        } => {
            let c = Campaign::load(&campaign).map_err(e)?;
            let mut params = match channel_preset(&channel) {
                Some(p) => p,
                None => {
                    let text = std::fs::read_to_string(&channel)
                        .map_err(|x| format!("{channel} : {x}"))?;
                    vq_lab_core::simulate::ChannelParams::from_json(&text)
                        .map_err(|x| x.to_string())?
                }
            };
            if let Some(s) = sensor {
                let (w, h) = parse_wh(&s)?;
                params.sensor.width = w;
                params.sensor.height = h;
            }
            if let Some(f) = fps {
                params.clock.fps = f;
            }
            if let Some(x) = exposure_ms {
                params.sensor.exposure_s = x / 1e3;
            }
            if let Some(x) = readout_ms {
                params.sensor.readout_s = x / 1e3;
            }
            if let Some(s) = seed {
                params.seed = s;
            }
            let opts = SimOptions {
                screen: parse_wh(&screen)?,
                refresh_hz: refresh,
                channel: params,
                frames,
                start_refresh,
            };
            let s = simulate(&c, &registry, &opts, &out, |i, n| {
                if i % 10 == 0 || i == n {
                    eprint!("\rsimulation {i}/{n}");
                }
            })
            .map_err(e)?;
            eprintln!();
            println!(
                "SIMULATION : {} images {}×{} écrites dans {} en {:.1} s",
                s.frames,
                s.sensor.0,
                s.sensor.1,
                out.display(),
                s.wall_s
            );
        }
        Cmd::Analyze { capture, out, args } => {
            let (c, opts) = args.load()?;
            let mut set = CaptureSet::open(&capture).map_err(e)?;
            let t = Instant::now();
            let report = analyze_capture(&mut set, &c, &registry, opts, |i, n| {
                if i % 10 == 0 || i == n {
                    eprint!("\ranalyse {i}/{n}");
                }
            })
            .map_err(e)?;
            eprintln!();
            write_report(&report, &out).map_err(e)?;
            print!("{}", summary(&report));
            println!(
                "\n{} images en {:.1} s ; résultats dans {}",
                report.frames_analyzed,
                t.elapsed().as_secs_f64(),
                out.display()
            );
        }
        Cmd::Downscale {
            capture,
            out,
            factor,
            sigma,
            noise,
            seed,
            tone,
            campaign,
            screen,
        } => {
            let mut set = CaptureSet::open(&capture).map_err(e)?;
            let tone = if tone == "ramp" {
                let c = Campaign::load(campaign.as_deref().ok_or("--tone ramp exige --campaign")?)
                    .map_err(e)?;
                let opts = AnalyzeOptions {
                    screen: screen.as_deref().map(parse_wh).transpose()?,
                    ..Default::default()
                };
                let rep = analyze_capture(&mut set, &c, &registry, opts, |_, _| {}).map_err(e)?;
                tone_from_report(&rep).ok_or("--tone ramp : rampes insuffisantes dans ce jeu")?
            } else {
                Tone::parse(&tone).ok_or_else(|| format!("--tone « {tone} »"))?
            };
            let spec = Downscale {
                factor,
                sigma_px: sigma,
                noise_std: noise,
                seed,
                tone,
            };
            let t = Instant::now();
            let meta = write_downscaled(&mut set, &out, &spec, |i, n| {
                if i % 10 == 0 || i == n {
                    eprint!("\rréduction {i}/{n}");
                }
            })
            .map_err(e)?;
            eprintln!();
            println!(
                "rejeu réduit ÷{factor} (flou {sigma} px, bruit {noise}) : {} images {}×{} → {} en {:.1} s",
                meta.frame_count,
                meta.width,
                meta.height,
                out.display(),
                t.elapsed().as_secs_f64()
            );
        }
        Cmd::Codes(a) => codes::cmd_codes(a, &registry)?,
        Cmd::CodesBench(a) => codes::cmd_bench(a)?,
        Cmd::Multires {
            capture,
            out,
            factors,
            sigma,
            noise,
            tone,
            args,
        } => {
            let (c, opts) = args.load()?;
            let tone = if tone == "ramp" {
                let mut set = CaptureSet::open(&capture).map_err(e)?;
                let rep =
                    analyze_capture(&mut set, &c, &registry, opts.clone(), |_, _| {}).map_err(e)?;
                tone_from_report(&rep).ok_or("--tone ramp : rampes insuffisantes dans ce jeu")?
            } else {
                Tone::parse(&tone).ok_or_else(|| format!("--tone « {tone} »"))?
            };
            let mut specs = Vec::new();
            for f in factors.split(',') {
                let factor: f64 = f
                    .trim()
                    .parse()
                    .map_err(|_| format!("--factors : « {f} »"))?;
                specs.push(if factor == 1.0 {
                    Downscale::new(1.0, 0.0)
                } else {
                    Downscale {
                        factor,
                        sigma_px: sigma,
                        noise_std: noise,
                        seed: 1,
                        tone: tone.clone(),
                    }
                });
            }
            let mut set = CaptureSet::open(&capture).map_err(e)?;
            let t = Instant::now();
            let points = sweep(&mut set, &c, &registry, &opts, &specs, |i, n| {
                if i % 10 == 0 || i == n {
                    eprint!("\ranalyse multirésolution {i}/{n}");
                }
            })
            .map_err(e)?;
            eprintln!();
            write_multires(&points, &out).map_err(e)?;
            for p in &points {
                let r = &p.report;
                println!(
                    "÷{} ({}×{}, {:.3} px capteur / px écran) : {} images identifiées sur {}",
                    p.spec.factor,
                    p.sensor.0,
                    p.sensor.1,
                    median_scale(r),
                    r.frames_identified,
                    r.frames_analyzed
                );
                for cnd in r
                    .conditions
                    .iter()
                    .filter(|x| x.calibration.is_none() && x.observations > 0)
                {
                    let stages: Vec<String> = cnd
                        .stages
                        .iter()
                        .map(|s| format!("{} {:.3}", s.name, s.mi_bits))
                        .collect();
                    println!(
                        "    {:<26} SER {:.3e} ; I {:.3} bit/symbole ; information {:8.1} Kio/s{}",
                        cnd.label,
                        cnd.ser,
                        cnd.mi_bits,
                        cnd.throughput.information_bit_s / 8192.0,
                        if stages.is_empty() {
                            String::new()
                        } else {
                            format!(" ; I par étage : {}", stages.join(", "))
                        }
                    );
                }
            }
            println!(
                "{} réductions en {:.1} s ; multires.csv et rapports dans {}",
                points.len(),
                t.elapsed().as_secs_f64(),
                out.display()
            );
        }
    }
    Ok(())
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    if cli.threads > 0 {
        let _ = rayon::ThreadPoolBuilder::new()
            .num_threads(cli.threads)
            .build_global();
    }
    match run(cli) {
        Ok(()) => ExitCode::SUCCESS,
        Err(m) => {
            eprintln!("erreur : {m}");
            ExitCode::FAILURE
        }
    }
}
