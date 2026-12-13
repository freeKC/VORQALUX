//! Cœur d'émission en Rust pur, sans JNI ni `unsafe`, testable sur PC : préparation d'un fichier
//! (ou d'octets en mémoire), démarrage d'une émission FF1 par le runtime de la façade
//! `vorqalux-tx`, présentation pilotée par la synchronisation verticale de l'hôte, arrêt
//! immédiat, bilan.
//!
//! Chaîne réemployée telle quelle (aucun format ni algorithme propre) : session
//! (`TxSession`), trame et producteur d'états (`runtime::fast_offscreen::source_for`, la même
//! fonction que le chemin hors écran de l'émetteur de bureau), fil de pré-calcul et de rendu
//! (`runtime::fast_prod::FastPipeline`), comptes de présentation (`runtime::fast_present::
//! Presenter`, mêmes règles que la boucle plein écran `apps/desktop/src/fast_window.rs` : tenue,
//! état prolongé faute d'état prêt, aucun état sauté), journal `vorqalux-ff1-txlog-1`
//! (`runtime::fast_log::Ff1TxLog`, ligne `start` par `fast_offscreen::start_line`).
//!
//! Zone et trame : l'hôte décrit la ZONE d'émission dont il dispose ([`ScreenSpec`], pixels
//! physiques, par exemple le contenu de l'application sous son habillage) ; la trame émise, son
//! origine dans la zone, le module et au besoin le programme sont décidés par la règle PARTAGÉE de
//! la façade (`vorqalux_tx::runtime::surface::fit_surface`, la même que pour la fenêtre de
//! l'application Windows) dans [`fit_zone`] : aucune règle de taille propre à Android. La même
//! fonction sert à la prévisualisation sans émission ([`preview`]).
//!
//! Modèle « tiré » par l'hôte, une étape par rafraîchissement, comme la boucle de bureau :
//! 1. [`Emission::stage`] retire sans attendre l'état suivant du pré-calcul et l'écrit dans le
//!    tampon fourni par l'hôte (luminance, ou RGBA à R = V = B pour un `Bitmap`) : c'est l'image
//!    « en attente », que l'hôte prépare pendant la tenue de l'état affiché (fil de travail,
//!    verrou non tenu pendant la copie) ; RÉSERVÉE, elle ne devient montrable qu'à
//!    [`Emission::commit`], que l'hôte appelle quand il l'a copiée dans son image d'affichage ;
//! 2. [`Emission::on_vsync`], appelé à chaque rafraîchissement avec l'instant de la
//!    synchronisation verticale, dit s'il faut afficher l'image en attente
//!    ([`Vsync::Show`]), garder l'état affiché ([`Vsync::Keep`], ou [`Vsync::Underflow`] s'il
//!    est prolongé faute d'état prêt) ou s'arrêter.
//!
//! Arrêt immédiat : [`Control::stop`] (atomique, appelable de tout fil, sans verrou) ; après lui,
//! plus aucun état n'est écrit dans un tampon de l'hôte ni montré ([`Stage::Stopped`],
//! [`Vsync::Stopped`]) ; [`Emission::finish`] arrête le fil de pré-calcul (attente de sa fin) et
//! rend le bilan. L'émetteur reste aveugle : aucune information de réception, aucun réseau.

#![forbid(unsafe_code)]

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant, SystemTime};

use serde::{Deserialize, Serialize};
use vorqalux_tx::content::{ContentError, MemorySource};
use vorqalux_tx::ff1::Ff1Type;
use vorqalux_tx::runtime::emission::utc_rfc3339;
use vorqalux_tx::runtime::fast_log::{Ff1TxLog, Ff1TxLogSummary, FF1_TXLOG_FORMAT};
use vorqalux_tx::runtime::fast_offscreen::{source_for, start_line};
use vorqalux_tx::runtime::fast_present::{PresentSummary, Presenter, StateMeta};
use vorqalux_tx::runtime::fast_prod::{
    EmissionInfo, EndReason, Event, FastPipeline, Next, PreparedState,
};
use vorqalux_tx::runtime::fast_settings::{program_lines, FastSettings, Framing};
use vorqalux_tx::runtime::prepare::hex;
use vorqalux_tx::runtime::surface::{fit_surface, FitLevel, SurfaceFit};
use vorqalux_tx::runtime::{TxPlatform, TxSoftware, TxThread};
use vorqalux_tx::{PolicyChoice, TxConfig, TxError, TxSession};

use crate::error::TxCoreError;
use crate::settings::{resolve, EmitSettings};

/// Nature recopiée dans le journal et le bilan.
pub const NATURE: &str = "écran Android (synchronisation verticale de l'hôte)";

/// Tranche d'attente d'un état (amorçage) : l'arrêt est relu entre deux tranches.
const WAIT_SLICE: Duration = Duration::from_millis(20);

/// Pas de sondage du pré-calcul par [`TxEngine::stage`], hors verrou.
const POLL: Duration = Duration::from_millis(2);

// ------------------------------------------------------------------------- horloge de l'hôte

/// Ancre de l'horloge : instant Rust et valeur de l'horloge de l'hôte au même moment.
static CLOCK_ANCHOR: OnceLock<(Instant, u64)> = OnceLock::new();

/// Ancre l'horloge du runtime sur celle de l'hôte (`System.nanoTime()` sous Android, base
/// `CLOCK_MONOTONIC`, celle des instants de `Choreographer`) : rend faux si elle l'était déjà.
/// Sans ancre, l'horloge part de 0 à la première lecture (tests).
pub fn set_clock_anchor(host_ns: u64) -> bool {
    CLOCK_ANCHOR.set((Instant::now(), host_ns)).is_ok()
}

/// Horloge de l'hôte (ns) : ancre + temps monotone écoulé depuis l'ancre.
pub fn host_now_ns() -> u64 {
    let (at, base) = *CLOCK_ANCHOR.get_or_init(|| (Instant::now(), 0));
    base.saturating_add(at.elapsed().as_nanos() as u64)
}

fn no_frequency() -> Option<u64> {
    None
}

fn no_thread_hook(_: TxThread) -> bool {
    false
}

/// Plateforme de l'émission Android : horloge ancrée sur celle de l'hôte, aucun relèvement de
/// priorité des fils de calcul (l'appel système serait du code non sûr hors de `vq-sys` ; le
/// bilan le dit par `precalc_priority_raised` faux), identité de cette bibliothèque.
pub const ANDROID_PLATFORM: TxPlatform = TxPlatform {
    now_ns: host_now_ns,
    frequency_hz: no_frequency,
    clock_label: "horloge monotone de l'hôte (ns ; Android : System.nanoTime, CLOCK_MONOTONIC)",
    on_thread_start: no_thread_hook,
    software: TxSoftware {
        name: "vorqalux-android-tx",
        version: env!("CARGO_PKG_VERSION"),
    },
};

// ------------------------------------------------------------------------- pixels

/// Disposition du tampon de l'hôte.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PixelFormat {
    /// Un octet par pixel : la luminance de l'état (codes sRGB, R = V = B à l'écran).
    Luma8,
    /// Quatre octets par pixel dans l'ordre R, V, B, A (`Bitmap.Config.ARGB_8888` d'Android,
    /// rangé RGBA en mémoire) : `(l, l, l, 255)`.
    Rgba8888,
}

impl PixelFormat {
    /// Code de la liaison : 1 = luminance, 4 = RGBA.
    pub fn from_code(code: i32) -> Option<PixelFormat> {
        match code {
            1 => Some(PixelFormat::Luma8),
            4 => Some(PixelFormat::Rgba8888),
            _ => None,
        }
    }

    /// Octets par pixel.
    pub fn bytes_per_pixel(self) -> usize {
        match self {
            PixelFormat::Luma8 => 1,
            PixelFormat::Rgba8888 => 4,
        }
    }
}

/// Écrit l'image de luminance `luma` dans `dst` au format `fmt` (`dst` au moins aussi grand).
pub fn write_pixels(luma: &[u8], dst: &mut [u8], fmt: PixelFormat) -> Result<(), TxCoreError> {
    let need = luma.len() * fmt.bytes_per_pixel();
    if dst.len() < need {
        return Err(TxCoreError::InvalidArgument(format!(
            "tampon de {} octets, {need} attendus",
            dst.len()
        )));
    }
    match fmt {
        PixelFormat::Luma8 => dst[..need].copy_from_slice(luma),
        PixelFormat::Rgba8888 => {
            for (d, &l) in dst[..need].chunks_exact_mut(4).zip(luma) {
                d.copy_from_slice(&[l, l, l, 255]);
            }
        }
    }
    Ok(())
}

// ------------------------------------------------------------------------- contrôle

/// Commandes et progression partagées entre fils, sans verrou : annulation de la préparation,
/// arrêt de l'émission, progression de la préparation.
#[derive(Debug, Default)]
pub struct Control {
    cancel: AtomicBool,
    stop: AtomicBool,
    done: AtomicU64,
    total: AtomicU64,
}

impl Control {
    /// Nouveau contrôle partagé.
    pub fn new() -> Arc<Control> {
        Arc::new(Control::default())
    }

    /// Annule la préparation en cours (sans effet sur une émission démarrée).
    pub fn cancel(&self) {
        self.cancel.store(true, Ordering::SeqCst);
    }

    /// Arrête l'émission TOUT DE SUITE (et annule une préparation) : après cet appel, plus aucun
    /// état n'est écrit ni montré. Définitif pour cette émission.
    pub fn stop(&self) {
        self.stop.store(true, Ordering::SeqCst);
        self.cancel.store(true, Ordering::SeqCst);
    }

    /// Vrai après [`Self::stop`].
    pub fn stopped(&self) -> bool {
        self.stop.load(Ordering::SeqCst)
    }

    /// Progression de la préparation : octets lus, total.
    pub fn progress(&self) -> (u64, u64) {
        (
            self.done.load(Ordering::Relaxed),
            self.total.load(Ordering::Relaxed),
        )
    }
}

// ------------------------------------------------------------------------- préparation

/// Fichier préparé (bilan de la préparation).
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct PrepareInfo {
    /// Nom annoncé par le manifeste (nom de base du fichier).
    pub file_name: String,
    pub file_size: u64,
    pub file_sha256: String,
    pub manifest_id: String,
    pub chunk_count: u32,
    pub prepare_ms: u64,
}

/// Session d'émission prête à démarrer.
pub struct Prepared {
    session: TxSession,
    info: PrepareInfo,
}

/// Configuration de session : celle du chemin hors écran de l'émetteur de bureau
/// (`fast_offscreen::open_session` ; l'ordonnancement P0 n'est pas employé par le profil
/// rapide).
fn session_config() -> TxConfig {
    TxConfig {
        policy: PolicyChoice::P0Carousel,
        ..TxConfig::default()
    }
}

fn map_tx_error(context: &str, e: TxError) -> TxCoreError {
    match e {
        TxError::Cancelled | TxError::Content(ContentError::Cancelled) => TxCoreError::Cancelled,
        TxError::Io(e) => TxCoreError::Io(format!("{context} : {e}")),
        TxError::NotAFile => TxCoreError::InvalidArgument(format!(
            "{context} : le chemin ne désigne pas un fichier ordinaire"
        )),
        e => TxCoreError::Emission(format!("{context} : {e}")),
    }
}

impl Prepared {
    fn of(session: TxSession, t0: Instant) -> Prepared {
        let m = session.manifest();
        let info = PrepareInfo {
            file_name: m.name.clone(),
            file_size: m.file_size,
            file_sha256: hex(&m.file_sha256),
            manifest_id: hex(session.manifest_id()),
            chunk_count: m.chunk_count,
            prepare_ms: t0.elapsed().as_millis() as u64,
        };
        Prepared { session, info }
    }

    /// Prépare le fichier `path` (SHA-256, Merkle) ; progression et annulation par `control`.
    /// Le fichier ne doit plus changer pendant l'émission (sinon elle s'arrête en erreur) :
    /// l'application Android émet une copie dans son stockage privé.
    pub fn from_file(path: &Path, control: &Control) -> Result<Prepared, TxCoreError> {
        let t0 = Instant::now();
        let session = TxSession::open(
            path,
            &session_config(),
            &mut |done, total| {
                control.done.store(done, Ordering::Relaxed);
                control.total.store(total, Ordering::Relaxed);
            },
            &control.cancel,
        )
        .map_err(|e| map_tx_error(&path.display().to_string(), e))?;
        Ok(Prepared::of(session, t0))
    }

    /// Prépare des octets en mémoire (`MemorySource`), annoncés sous le nom `name`.
    pub fn from_bytes(
        name: &str,
        data: Vec<u8>,
        control: &Control,
    ) -> Result<Prepared, TxCoreError> {
        let t0 = Instant::now();
        let session = TxSession::from_source(
            name,
            Box::new(MemorySource::new(data)),
            &session_config(),
            &mut |done, total| {
                control.done.store(done, Ordering::Relaxed);
                control.total.store(total, Ordering::Relaxed);
            },
            &control.cancel,
        )
        .map_err(|e| map_tx_error(name, e))?;
        Ok(Prepared::of(session, t0))
    }

    /// Bilan de la préparation.
    pub fn info(&self) -> &PrepareInfo {
        &self.info
    }

    /// Contrôle les réglages sur la zone sans rien consommer (la session reste utilisable) :
    /// réglages refusés ou zone sous la taille minimale de la règle partagée.
    pub fn check(&self, settings: &EmitSettings, screen: &ScreenSpec) -> Result<(), TxCoreError> {
        fit_zone(settings, screen).map(|_| ())
    }

    /// Démarre l'émission dans la zone `screen` (taille en pixels physiques de la zone
    /// d'émission, cadence MESURÉE) : trame décidée par la règle partagée ([`fit_zone`]),
    /// producteur, géométries (coûteuses : avant l'affichage), fil de pré-calcul, journal
    /// facultatif (`txlog` : chemin et taille maximale en octets). L'hôte dessine la trame
    /// ([`StartInfo::frame_width`] × [`StartInfo::frame_height`]) au coin
    /// ([`StartInfo::origin_x`], [`StartInfo::origin_y`]) de la zone, le reste sombre.
    pub fn start(
        self,
        settings: &EmitSettings,
        screen: ScreenSpec,
        txlog: Option<(PathBuf, u64)>,
        control: Arc<Control>,
        platform: TxPlatform,
    ) -> Result<Emission, TxCoreError> {
        screen.check()?;
        if control.stopped() {
            return Err(TxCoreError::Cancelled);
        }
        let ZoneFit {
            fit,
            info: fit_info,
        } = fit_zone(settings, &screen)?;
        let fs = fit.settings.clone();
        let hz = screen.refresh_hz;
        let hold = fs.hold;
        let (fw, fh) = (u32::from(fit.frame.0), u32::from(fit.frame.1));
        let (src, framing, _config) =
            source_for(self.session, fw, fh, &fs, platform).map_err(TxCoreError::Emission)?;
        let info = src.info.clone();
        let states_per_s = hz / f64::from(hold);
        // Replis de la règle d'abord (trame, module, types), puis les avertissements des réglages.
        let mut warnings = fit.warnings.clone();
        warnings.extend(fs.warnings());
        let effective_ms = 1000.0 * f64::from(hold) / hz;
        if (effective_ms - settings.state_ms).abs() > 0.02 * settings.state_ms {
            warnings.push(format!(
                "durée d'état demandée {} ms, tenue {hold} rafraîchissements à {} Hz mesurés : \
                 {} ms effectives",
                fr(settings.state_ms, 1),
                fr(hz, 2),
                fr(effective_ms, 1)
            ));
        }
        if let Some(mode) = screen.mode_hz {
            if (mode - hz).abs() > 0.02 * mode {
                warnings.push(format!(
                    "cadence mesurée {} Hz différente du mode d'affichage relu ({} Hz) : la tenue \
                     suit la cadence mesurée",
                    fr(hz, 2),
                    fr(mode, 2)
                ));
            }
        }
        let program = match &framing {
            Framing::Single(_) => Vec::new(),
            Framing::Mixed {
                program,
                capacities,
                ..
            } => program_lines(program, capacities, fs.epsilon, states_per_s),
        };
        if let Some(ce) = &info.criterion_e {
            warnings.extend(ce.warnings.iter().cloned());
        }
        let label = if screen.label.is_empty() {
            format!(
                "zone {}×{}, trame {fw}×{fh} à {} Hz",
                screen.width,
                screen.height,
                fr(hz, 2)
            )
        } else {
            screen.label.clone()
        };
        let log = match &txlog {
            Some((path, max_bytes)) => Some(
                Ff1TxLog::create(
                    path,
                    *max_bytes,
                    &start_line(
                        NATURE,
                        &info,
                        hold,
                        hz,
                        label.clone(),
                        (platform.now_ns)(),
                        Some(utc_rfc3339(SystemTime::now())),
                        &warnings,
                        platform,
                    ),
                )
                .map_err(|e| TxCoreError::Io(format!("journal {} : {e}", path.display())))?,
            ),
            None => None,
        };
        let pipeline = FastPipeline::spawn(src, fs.max_states)
            .map_err(|e| TxCoreError::Emission(format!("fil de pré-calcul : {e}")))?;
        let start = StartInfo {
            zone_width: screen.width,
            zone_height: screen.height,
            frame_width: fw,
            frame_height: fh,
            origin_x: fit.origin.0,
            origin_y: fit.origin.1,
            module: fs.module,
            hold,
            refresh_hz: hz,
            mode_hz: screen.mode_hz,
            state_ms_requested: settings.state_ms,
            state_ms_effective: effective_ms,
            nominal_states_per_s: states_per_s,
            display: label,
            program_lines: program,
            warnings,
            txlog: txlog.map(|(p, _)| p.display().to_string()),
            emission: info,
            fit: fit_info,
        };
        Ok(Emission {
            control,
            pipeline: Some(pipeline),
            presenter: Presenter::new(hold, hz, true),
            reserved: None,
            back: None,
            ended: None,
            log,
            frame_len: fw as usize * fh as usize,
            start,
            vsyncs: 0,
            staged: 0,
            shown: 0,
            t_first: None,
            report: None,
        })
    }
}

/// Nombre à virgule décimale.
fn fr(v: f64, d: usize) -> String {
    format!("{v:.d$}").replace('.', ",")
}

/// Zone d'émission décrite par l'hôte (JSON).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ScreenSpec {
    /// Largeur de la ZONE disponible pour la trame (pixels physiques ; habillage, barres du
    /// système, encoche, coins arrondis et marges déjà déduits par l'hôte). La trame émise est
    /// décidée dans cette zone par la règle partagée ([`fit_zone`]).
    pub width: u32,
    /// Hauteur de la zone.
    pub height: u32,
    /// Cadence MESURÉE des rafraîchissements (Hz) ; pour une prévisualisation, la fréquence du
    /// mode d'affichage.
    pub refresh_hz: f64,
    /// Fréquence du mode d'affichage relu (Hz), pour mémoire.
    #[serde(default)]
    pub mode_hz: Option<f64>,
    /// Libellé de l'écran (journal, bilan).
    #[serde(default)]
    pub label: String,
}

impl ScreenSpec {
    fn check(&self) -> Result<(), TxCoreError> {
        if self.width == 0 || self.height == 0 || self.width > 8192 || self.height > 8192 {
            return Err(TxCoreError::InvalidArgument(format!(
                "zone {}×{} hors de 1..=8192",
                self.width, self.height
            )));
        }
        Ok(())
    }
}

/// Réponse du démarrage (JSON).
#[derive(Debug, Clone, Serialize)]
pub struct StartInfo {
    /// Zone donnée par l'hôte (pixels physiques).
    pub zone_width: u32,
    pub zone_height: u32,
    /// Trame EFFECTIVE (pixels physiques ; 1 pixel de trame = 1 pixel de l'écran).
    pub frame_width: u32,
    pub frame_height: u32,
    /// Coin haut gauche de la trame dans la zone.
    pub origin_x: u32,
    pub origin_y: u32,
    /// Module émis.
    pub module: u8,
    /// Tenue en rafraîchissements.
    pub hold: u32,
    pub refresh_hz: f64,
    pub mode_hz: Option<f64>,
    pub state_ms_requested: f64,
    pub state_ms_effective: f64,
    pub nominal_states_per_s: f64,
    pub display: String,
    /// Lignes du programme (session mêlée) : types, B, m, S, NET D5 (CALCUL).
    pub program_lines: Vec<String>,
    pub warnings: Vec<String>,
    pub txlog: Option<String>,
    pub emission: EmissionInfo,
    /// Trame décidée par la règle partagée : programme émis, blocs par type, états par seconde,
    /// débits CALCULÉS, replis.
    pub fit: FitInfo,
}

// ------------------------------------------------------------------------- zone et trame

/// Un type de la trame émise (JSON) : blocs et symboles par état, cadence et débits CALCULÉS.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct FitType {
    /// Type `cC:K` (cellule en pixels, code).
    pub kind: String,
    /// États du type par période (1 pour une session à un type).
    pub count: u32,
    /// Blocs par état.
    pub blocks: usize,
    /// Symboles par bloc.
    pub symbols_per_block: usize,
    /// Symboles de données par état.
    pub data_symbols: usize,
    /// États par seconde de ce type.
    pub states_per_s: f64,
    /// Débit brut du type (Kio/s, symboles de 256 octets).
    pub raw_kio_s: f64,
    /// Débit NET D5 du type (Kio/s).
    pub net_kio_s: f64,
}

/// Trame décidée pour une zone par la règle partagée de la façade (JSON de la prévisualisation,
/// du démarrage et du bilan). Valeurs CALCULÉES (aucune mesure) : les états par seconde viennent
/// de la fréquence donnée et de la tenue, les débits des capacités du format.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct FitInfo {
    /// Zone donnée par l'hôte.
    pub zone_width: u32,
    pub zone_height: u32,
    /// Trame émise (pixels physiques).
    pub frame_width: u16,
    pub frame_height: u16,
    /// Coin haut gauche de la trame dans la zone (trame centrée, reste sombre).
    pub origin_x: u32,
    pub origin_y: u32,
    /// Module émis et module demandé.
    pub module: u8,
    pub module_requested: u8,
    /// Palier de la règle : `requested` (types demandés au complet, module éventuellement
    /// réduit), `reduced` (programme privé de ses types sans bloc), `fallback` (type unique de
    /// repli).
    pub level: &'static str,
    /// Vrai si les réglages demandés sont émis tels quels.
    pub as_requested: bool,
    /// Programme émis (`c2:3x4,…`) ou type unique (`c2:1`).
    pub program: String,
    /// Programme ou type demandé.
    pub requested_program: String,
    /// Session à un type.
    pub single_type: bool,
    /// Période du programme (1 pour une session à un type).
    pub period: u32,
    pub types: Vec<FitType>,
    /// Fréquence employée (Hz) et tenue (rafraîchissements par état).
    pub refresh_hz: f64,
    pub hold: u32,
    pub state_ms_effective: f64,
    /// États par seconde (`refresh_hz / hold`).
    pub states_per_s: f64,
    /// Débit brut calculé (Kio/s) et débit NET D5 calculé (Kio/s).
    pub raw_kio_s: f64,
    pub net_kio_s: f64,
    /// Replis de la règle, en phrases (vide : réglages demandés gardés).
    pub fallbacks: Vec<String>,
    /// Résumé d'une ligne de la règle.
    pub summary: String,
}

impl FitInfo {
    fn of(fit: &SurfaceFit, requested: &FastSettings) -> FitInfo {
        let s = &fit.settings;
        FitInfo {
            zone_width: fit.surface.0,
            zone_height: fit.surface.1,
            frame_width: fit.frame.0,
            frame_height: fit.frame.1,
            origin_x: fit.origin.0,
            origin_y: fit.origin.1,
            module: fit.module,
            module_requested: requested.module,
            level: match fit.level {
                FitLevel::Requested => "requested",
                FitLevel::Reduced => "reduced",
                FitLevel::Fallback => "fallback",
            },
            as_requested: fit.as_requested(),
            program: fit.program_text(),
            requested_program: match &requested.program {
                Some(p) => p.to_string(),
                None => Ff1Type {
                    cell_px: requested.cell,
                    code: requested.code,
                }
                .to_string(),
            },
            single_type: s.program.is_none(),
            period: fit.period,
            types: fit
                .types
                .iter()
                .map(|t| FitType {
                    kind: t.kind.to_string(),
                    count: t.count,
                    blocks: t.blocks,
                    symbols_per_block: t.symbols_per_block,
                    data_symbols: t.data_symbols,
                    states_per_s: t.states_per_s,
                    raw_kio_s: t.raw_kio_s,
                    net_kio_s: t.net_kio_s,
                })
                .collect(),
            refresh_hz: fit.hz,
            hold: s.hold,
            state_ms_effective: 1000.0 * f64::from(s.hold) / fit.hz,
            states_per_s: fit.states_per_s,
            raw_kio_s: fit.raw_kio_s,
            net_kio_s: fit.net_kio_s,
            fallbacks: fit.warnings.clone(),
            summary: fit.summary(),
        }
    }
}

/// Trame d'une zone : résultat de la règle partagée et sa forme JSON.
#[derive(Debug, Clone)]
pub struct ZoneFit {
    /// Résultat de `fit_surface` (réglages émis compris).
    pub fit: SurfaceFit,
    /// Forme JSON.
    pub info: FitInfo,
}

/// Trame à émettre dans la zone `screen` pour les réglages `settings` : réglages résolus à la
/// fréquence de `screen` ([`resolve`]), puis règle partagée de la façade
/// (`vorqalux_tx::runtime::surface::fit_surface`) ; refus motivé de la règle (zone trop petite)
/// ou des réglages en [`TxCoreError::InvalidArgument`]. Pure : ni fichier, ni fil, ni horloge.
pub fn fit_zone(settings: &EmitSettings, screen: &ScreenSpec) -> Result<ZoneFit, TxCoreError> {
    screen.check()?;
    let requested = resolve(settings, screen.refresh_hz)?;
    let fit = fit_surface(screen.width, screen.height, screen.refresh_hz, &requested)
        .map_err(TxCoreError::InvalidArgument)?;
    let info = FitInfo::of(&fit, &requested);
    Ok(ZoneFit { fit, info })
}

/// Réponse de la prévisualisation (JSON) : trame qui serait émise, ou refus motivé.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct PreviewInfo {
    /// Vrai si une trame peut être émise dans la zone.
    pub ok: bool,
    /// Refus motivé (réglages, zone trop petite, JSON), sans code entre crochets.
    pub error: Option<String>,
    pub fit: Option<FitInfo>,
}

/// Prévisualisation SANS émission ni préparation : réglages (JSON de [`EmitSettings`], vide :
/// défauts) et zone (JSON de [`ScreenSpec`]) ; rend la trame que [`TxEngine::start`] émettrait
/// dans cette zone à cette fréquence, ou le refus motivé. Jamais d'erreur : un refus est une
/// réponse.
pub fn preview(settings_json: &str, screen_json: &str) -> PreviewInfo {
    let r = parse_settings(settings_json).and_then(|settings| {
        let screen = parse_screen(screen_json)?;
        fit_zone(&settings, &screen)
    });
    match r {
        Ok(z) => PreviewInfo {
            ok: true,
            error: None,
            fit: Some(z.info),
        },
        Err(e) => PreviewInfo {
            ok: false,
            error: Some(e.detail().to_string()),
            fit: None,
        },
    }
}

fn parse_settings(settings_json: &str) -> Result<EmitSettings, TxCoreError> {
    if settings_json.trim().is_empty() {
        Ok(EmitSettings::default())
    } else {
        serde_json::from_str(settings_json)
            .map_err(|e| TxCoreError::InvalidArgument(format!("réglages JSON : {e}")))
    }
}

fn parse_screen(screen_json: &str) -> Result<ScreenSpec, TxCoreError> {
    serde_json::from_str(screen_json)
        .map_err(|e| TxCoreError::InvalidArgument(format!("zone JSON : {e}")))
}

// ------------------------------------------------------------------------- émission

/// Résultat de [`Emission::fetch`].
#[derive(Debug)]
pub enum Fetch {
    /// État retiré (réservé), à écrire chez l'hôte puis à passer à [`Emission::stage_done`].
    State(PreparedState),
    /// Aucun état prêt.
    NotReady,
    /// Un état est déjà réservé ou montrable.
    Busy,
    /// Production finie.
    Ended,
    /// Émission arrêtée.
    Stopped,
}

impl Fetch {
    fn into_stage(self) -> Stage {
        match self {
            Fetch::State(_) => unreachable!("un état retiré est écrit, pas converti"),
            Fetch::NotReady => Stage::NotReady,
            Fetch::Busy => Stage::Busy,
            Fetch::Ended => Stage::Ended,
            Fetch::Stopped => Stage::Stopped,
        }
    }
}

/// Résultat de [`Emission::stage`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stage {
    /// Un état a été écrit dans le tampon ; RÉSERVÉ, il ne sera montré qu'après
    /// [`Emission::commit`], au rafraîchissement où [`Emission::on_vsync`] rendra
    /// [`Vsync::Show`].
    Staged(StagedState),
    /// Aucun état prêt pour l'instant (rien n'est écrit).
    NotReady,
    /// Un état attend déjà d'être montré (rien n'est écrit).
    Busy,
    /// Production finie (tour unique ou nombre d'états atteint).
    Ended,
    /// Émission arrêtée : rien n'est écrit.
    Stopped,
}

/// Identité d'un état écrit dans le tampon de l'hôte.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StagedState {
    pub seq: u64,
    pub counter: u32,
    /// Rang du type (session mêlée seulement).
    pub type_index: Option<usize>,
}

/// Résultat de [`Emission::on_vsync`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Vsync {
    /// Afficher l'image en attente à ce rafraîchissement.
    Show,
    /// Garder l'image affichée (tenue en cours).
    Keep,
    /// Garder l'image affichée au-delà de sa tenue faute d'état prêt (état prolongé).
    Underflow,
    /// Aucun état n'a encore été écrit : rien à afficher, rien n'est compté.
    NotStarted,
    /// Production finie et dernier état tenu : arrêter.
    Finished,
    /// Émission arrêtée : n'afficher plus aucun état.
    Stopped,
}

/// Bilan de l'émission (JSON).
#[derive(Debug, Clone, Serialize)]
pub struct EmissionReport {
    pub nature: &'static str,
    pub txlog_format: &'static str,
    pub display: String,
    /// Zone donnée par l'hôte, trame effective et son origine dans la zone (pixels physiques).
    pub zone: (u32, u32),
    pub frame: (u32, u32),
    pub origin: (u32, u32),
    pub refresh_hz: f64,
    pub mode_hz: Option<f64>,
    pub hold: u32,
    pub state_ms_requested: f64,
    pub state_ms_effective: f64,
    pub nominal_states_per_s: f64,
    pub emission: EmissionInfo,
    /// Fin de la production (`None` : arrêt demandé).
    pub end_reason: Option<EndReason>,
    /// Cause de l'arrêt, donnée par l'hôte (appui, retour, arrière-plan, extinction…).
    pub stopped_by: String,
    pub presents: PresentSummary,
    /// Rafraîchissements comptés (présentations).
    pub vsyncs: u64,
    /// États écrits dans un tampon de l'hôte.
    pub states_staged: u64,
    /// États montrés.
    pub states_shown: u64,
    pub precalc_priority_raised: bool,
    pub warnings: Vec<String>,
    pub txlog: Option<Ff1TxLogSummary>,
    pub error: Option<String>,
    /// Trame décidée par la règle partagée (voir [`FitInfo`]).
    pub fit: FitInfo,
}

/// Émission en cours.
pub struct Emission {
    control: Arc<Control>,
    pipeline: Option<FastPipeline>,
    presenter: Presenter,
    /// État retiré et écrit (ou en cours d'écriture) chez l'hôte, pas encore montrable.
    reserved: Option<StateMeta>,
    /// État montrable au prochain changement.
    back: Option<StateMeta>,
    ended: Option<EndReason>,
    log: Option<Ff1TxLog>,
    frame_len: usize,
    start: StartInfo,
    vsyncs: u64,
    staged: u64,
    shown: u64,
    t_first: Option<u64>,
    report: Option<EmissionReport>,
}

impl Emission {
    /// Réponse du démarrage.
    pub fn start_info(&self) -> &StartInfo {
        &self.start
    }

    /// Octets du tampon de l'hôte pour le format `fmt`.
    pub fn buffer_len(&self, fmt: PixelFormat) -> usize {
        self.frame_len * fmt.bytes_per_pixel()
    }

    fn halted(&self) -> bool {
        self.control.stopped() || self.report.is_some()
    }

    /// Retire l'état suivant du pré-calcul, sans rien écrire : premier temps de
    /// [`Self::stage`], sous le verrou du moteur. `timeout` : attente bornée d'une tranche ;
    /// `None` : sans attente.
    pub fn fetch(&mut self, timeout: Option<Duration>) -> Result<Fetch, TxCoreError> {
        if self.halted() {
            return Ok(Fetch::Stopped);
        }
        if self.reserved.is_some() || self.back.is_some() {
            return Ok(Fetch::Busy);
        }
        if self.ended.is_some() {
            return Ok(Fetch::Ended);
        }
        let pipeline = self
            .pipeline
            .as_ref()
            .ok_or_else(|| TxCoreError::InvalidState("pré-calcul arrêté".into()))?;
        let ev = match timeout {
            None => pipeline.try_next(),
            Some(d) => pipeline.next_timeout(d),
        };
        match ev {
            Next::Ready(Event::State(st)) => {
                if self.control.stopped() {
                    // Arrêt demandé pendant l'attente : l'état n'est pas écrit.
                    pipeline.recycle(st.luma);
                    return Ok(Fetch::Stopped);
                }
                if st.luma.len() != self.frame_len {
                    return Err(TxCoreError::Internal(format!(
                        "état {} : {} octets au lieu de {}",
                        st.seq,
                        st.luma.len(),
                        self.frame_len
                    )));
                }
                // Réservé dès le retrait : un second appel concurrent rend `Busy`.
                self.reserved = Some(StateMeta::of(&st));
                Ok(Fetch::State(st))
            }
            Next::Ready(Event::End(r)) => {
                self.ended = Some(r);
                Ok(Fetch::Ended)
            }
            Next::Ready(Event::Failed(e)) => {
                Err(TxCoreError::Emission(format!("émission arrêtée : {e}")))
            }
            Next::Pending => Ok(Fetch::NotReady),
            Next::Closed => Err(TxCoreError::Emission("fil de pré-calcul arrêté".into())),
        }
    }

    /// Second temps de [`Self::stage`] : l'état retiré par [`Self::fetch`] a été écrit dans le
    /// tampon de l'hôte en `upload_ms` ; son image retourne au pré-calcul. Il reste RÉSERVÉ
    /// (jamais montré) jusqu'à [`Self::commit`].
    pub fn stage_done(&mut self, st: PreparedState, upload_ms: f64) -> Stage {
        let staged = StagedState {
            seq: st.seq,
            counter: st.counter,
            type_index: st.kind.map(|k| k.index),
        };
        if let Some(p) = self.pipeline.as_ref() {
            p.recycle(st.luma);
        }
        if self.halted() {
            self.reserved = None;
            return Stage::Stopped;
        }
        match self.reserved.as_mut() {
            // Copie dans le tampon de l'hôte (pas l'écriture dans la texture de l'écran).
            Some(m) if m.seq == staged.seq => m.upload_ms = Some(upload_ms),
            _ => return Stage::Stopped,
        }
        self.staged += 1;
        Stage::Staged(staged)
    }

    /// L'hôte a fini de préparer l'image réservée (copie dans sa propre image d'affichage) :
    /// elle peut être montrée au prochain rafraîchissement où la tenue est atteinte. Rend faux
    /// si rien n'était réservé ou si l'émission est arrêtée.
    pub fn commit(&mut self) -> bool {
        if self.halted() {
            self.reserved = None;
            return false;
        }
        match self.reserved.take() {
            Some(m) => {
                self.back = Some(m);
                true
            }
            None => false,
        }
    }

    /// Retire l'état suivant et l'écrit dans `dst` (sans le rendre montrable : voir
    /// [`Self::commit`]). `timeout` : attente bornée (amorçage), arrêt relu toutes les 20 ms ;
    /// `None` : sans attente. Forme en un appel de [`Self::fetch`] et [`Self::stage_done`] ;
    /// [`TxEngine::stage`] fait de même sans garder son verrou pendant l'attente ni la copie.
    pub fn stage(
        &mut self,
        dst: &mut [u8],
        fmt: PixelFormat,
        timeout: Option<Duration>,
    ) -> Result<Stage, TxCoreError> {
        let need = self.buffer_len(fmt);
        if dst.len() < need {
            return Err(TxCoreError::InvalidArgument(format!(
                "tampon de {} octets, {need} attendus",
                dst.len()
            )));
        }
        let deadline = timeout.map(|d| Instant::now() + d);
        loop {
            let slice =
                deadline.map(|d| d.saturating_duration_since(Instant::now()).min(WAIT_SLICE));
            match self.fetch(slice)? {
                Fetch::State(st) => {
                    let t = Instant::now();
                    write_pixels(&st.luma, &mut dst[..need], fmt)?;
                    return Ok(self.stage_done(st, t.elapsed().as_secs_f64() * 1e3));
                }
                Fetch::NotReady
                    if deadline.is_some_and(|d| Instant::now() < d) && !self.control.stopped() => {}
                other => return Ok(other.into_stage()),
            }
        }
    }

    /// Un rafraîchissement de l'écran, synchronisation verticale à `frame_ns` (horloge de
    /// l'hôte) : décision d'affichage et comptes (voir le module).
    pub fn on_vsync(&mut self, frame_ns: u64) -> Result<Vsync, TxCoreError> {
        if self.halted() {
            return Ok(Vsync::Stopped);
        }
        let mut underflow = false;
        let mut show = false;
        if self.presenter.needs_next() {
            match self.back.take() {
                Some(meta) => {
                    if let (Some(rec), Some(l)) =
                        (self.presenter.switch_to(meta), self.log.as_mut())
                    {
                        l.line(&rec, false);
                    }
                    show = true;
                    self.shown += 1;
                }
                None if self.ended.is_some() => return Ok(Vsync::Finished),
                None if self.presenter.current_seq().is_none() => return Ok(Vsync::NotStarted),
                None => underflow = true,
            }
        }
        self.presenter.on_present(frame_ns, underflow);
        self.vsyncs += 1;
        if self.t_first.is_none() {
            self.t_first = Some(frame_ns);
            let unix_ms = SystemTime::now()
                .duration_since(SystemTime::UNIX_EPOCH)
                .map_or(0, |d| d.as_millis() as u64);
            if let Some(l) = self.log.as_mut() {
                l.line(
                    &serde_json::json!({
                        "type": "first_present",
                        "present": 0,
                        "t_acquired_ns": frame_ns,
                        "unix_ms": unix_ms,
                        "seq": self.presenter.current_seq(),
                    }),
                    true,
                );
            }
        }
        Ok(if show {
            Vsync::Show
        } else if underflow {
            Vsync::Underflow
        } else {
            Vsync::Keep
        })
    }

    /// Arrête l'émission (si ce n'est fait), attend la fin du fil de pré-calcul, ferme le
    /// journal et rend le bilan ; idempotent (le second appel rend le même bilan).
    pub fn finish(&mut self, stopped_by: &str, error: Option<String>) -> EmissionReport {
        if let Some(r) = &self.report {
            return r.clone();
        }
        self.control.stop();
        if let (Some(rec), Some(l)) = (self.presenter.finish(), self.log.as_mut()) {
            l.line(&rec, false);
        }
        let priority = self
            .pipeline
            .as_ref()
            .is_some_and(FastPipeline::priority_raised);
        // Fermeture de la file et attente de la fin du fil (Drop de FastPipeline).
        drop(self.pipeline.take());
        self.reserved = None;
        self.back = None;
        let presents = self.presenter.summary();
        let s = &self.start;
        let mut report = EmissionReport {
            nature: NATURE,
            txlog_format: FF1_TXLOG_FORMAT,
            display: s.display.clone(),
            zone: (s.zone_width, s.zone_height),
            frame: (s.frame_width, s.frame_height),
            origin: (s.origin_x, s.origin_y),
            refresh_hz: s.refresh_hz,
            mode_hz: s.mode_hz,
            hold: s.hold,
            state_ms_requested: s.state_ms_requested,
            state_ms_effective: s.state_ms_effective,
            nominal_states_per_s: s.nominal_states_per_s,
            emission: s.emission.clone(),
            end_reason: self.ended,
            stopped_by: stopped_by.to_string(),
            presents,
            vsyncs: self.vsyncs,
            states_staged: self.staged,
            states_shown: self.shown,
            precalc_priority_raised: priority,
            warnings: s.warnings.clone(),
            txlog: None,
            error,
            fit: s.fit.clone(),
        };
        if let Some(l) = self.log.take() {
            report.txlog = Some(l.finish(&serde_json::json!({
                "type": "end",
                "nature": NATURE,
                "end_reason": report.end_reason,
                "stopped_by": report.stopped_by,
                "presents": report.presents,
                "vsyncs": report.vsyncs,
                "states_staged": report.states_staged,
                "states_shown": report.states_shown,
                "error": report.error,
            })));
        }
        self.report = Some(report.clone());
        report
    }
}

impl Drop for Emission {
    fn drop(&mut self) {
        if self.report.is_none() {
            self.finish("libération de l'émission", None);
        }
    }
}

// ------------------------------------------------------------------------- moteur

enum Phase {
    Idle,
    Prepared(Box<Prepared>),
    Running(Box<Emission>),
    Finished(Box<EmissionReport>),
}

/// Machine d'états d'une émission, partageable entre fils (`&self` partout) : c'est l'objet que
/// la liaison JNI tient derrière une poignée. Commandes sans verrou ([`Self::stop`],
/// [`Self::cancel`], [`Self::progress`]) ; les autres appels prennent un verrou interne, tenu
/// pendant la préparation et le démarrage (appels longs, hors du fil d'interface).
pub struct TxEngine {
    control: Arc<Control>,
    phase: Mutex<Phase>,
    platform: TxPlatform,
}

impl TxEngine {
    /// Moteur vide sur la plateforme `platform`.
    pub fn new(platform: TxPlatform) -> TxEngine {
        TxEngine {
            control: Control::new(),
            phase: Mutex::new(Phase::Idle),
            platform,
        }
    }

    fn lock(&self) -> MutexGuard<'_, Phase> {
        self.phase.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Contrôle partagé (arrêt et annulation sans verrou).
    pub fn control(&self) -> &Arc<Control> {
        &self.control
    }

    fn prepare(
        &self,
        f: impl FnOnce(&Control) -> Result<Prepared, TxCoreError>,
    ) -> Result<PrepareInfo, TxCoreError> {
        let mut phase = self.lock();
        if !matches!(*phase, Phase::Idle) {
            return Err(TxCoreError::InvalidState(
                "préparation déjà faite pour cette poignée".into(),
            ));
        }
        let p = f(&self.control)?;
        let info = p.info().clone();
        *phase = Phase::Prepared(Box::new(p));
        Ok(info)
    }

    /// Prépare le fichier `path` (appel long ; progression par [`Self::progress`], annulation
    /// par [`Self::cancel`]).
    pub fn prepare_file(&self, path: &Path) -> Result<PrepareInfo, TxCoreError> {
        self.prepare(|c| Prepared::from_file(path, c))
    }

    /// Prépare des octets en mémoire.
    pub fn prepare_bytes(&self, name: &str, data: Vec<u8>) -> Result<PrepareInfo, TxCoreError> {
        self.prepare(|c| Prepared::from_bytes(name, data, c))
    }

    /// Progression de la préparation (octets lus, total).
    pub fn progress(&self) -> (u64, u64) {
        self.control.progress()
    }

    /// Annule la préparation en cours.
    pub fn cancel(&self) {
        self.control.cancel();
    }

    /// Arrêt immédiat (voir [`Control::stop`]).
    pub fn stop(&self) {
        self.control.stop();
    }

    /// Démarre l'émission (JSON des réglages et de la zone ; journal facultatif). Des réglages
    /// ou une zone refusés par le contrôle préalable (JSON, [`Prepared::check`], règle partagée)
    /// laissent la session préparée
    /// (nouvel essai possible) ; toute autre erreur du démarrage (journal, fil, trame) la consomme :
    /// il faut préparer de nouveau.
    pub fn start(
        &self,
        settings_json: &str,
        screen_json: &str,
        txlog: Option<PathBuf>,
    ) -> Result<StartInfo, TxCoreError> {
        let settings = parse_settings(settings_json)?;
        let screen = parse_screen(screen_json)?;
        let mut phase = self.lock();
        let Phase::Prepared(p) = &*phase else {
            return Err(TxCoreError::InvalidState(
                "émission non préparée ou déjà démarrée".into(),
            ));
        };
        p.check(&settings, &screen)?;
        let Phase::Prepared(p) = std::mem::replace(&mut *phase, Phase::Idle) else {
            unreachable!("phase relue sous le même verrou");
        };
        let log = txlog.map(|path| (path, settings.txlog_max_mb.saturating_mul(1_000_000)));
        let e = p.start(&settings, screen, log, self.control.clone(), self.platform)?;
        let info = e.start_info().clone();
        *phase = Phase::Running(Box::new(e));
        Ok(info)
    }

    /// Voir [`Emission::stage`] ; après la fin : [`Stage::Stopped`]. Le verrou du moteur n'est
    /// tenu que pour un retrait SANS attente et pour l'enregistrement, jamais pendant l'attente
    /// (sondage toutes les 2 ms hors verrou, arrêt relu à chaque tour) ni pendant l'écriture dans
    /// `dst` : la boucle de présentation ([`Self::on_vsync`]) n'attend jamais ni une copie ni le
    /// pré-calcul.
    pub fn stage(
        &self,
        dst: &mut [u8],
        fmt: PixelFormat,
        timeout: Option<Duration>,
    ) -> Result<Stage, TxCoreError> {
        let deadline = timeout.map(|d| Instant::now() + d);
        let mut first = true;
        loop {
            if !first {
                // Hors verrou.
                std::thread::sleep(POLL);
            }
            first = false;
            if self.control.stopped() {
                return Ok(Stage::Stopped);
            }
            let (st, need) = match &mut *self.lock() {
                Phase::Running(e) => {
                    let need = e.buffer_len(fmt);
                    if dst.len() < need {
                        return Err(TxCoreError::InvalidArgument(format!(
                            "tampon de {} octets, {need} attendus",
                            dst.len()
                        )));
                    }
                    match e.fetch(None)? {
                        Fetch::State(st) => (st, need),
                        Fetch::NotReady if deadline.is_some_and(|d| Instant::now() < d) => continue,
                        other => return Ok(other.into_stage()),
                    }
                }
                Phase::Finished(_) => return Ok(Stage::Stopped),
                _ => return Err(TxCoreError::InvalidState("émission non démarrée".into())),
            };
            // Hors verrou : l'état est réservé, aucun autre appel ne peut le montrer.
            let t = Instant::now();
            let written = write_pixels(&st.luma, &mut dst[..need], fmt);
            let ms = t.elapsed().as_secs_f64() * 1e3;
            return match &mut *self.lock() {
                Phase::Running(e) => {
                    let stage = e.stage_done(st, ms);
                    written.map(|()| stage)
                }
                _ => Ok(Stage::Stopped),
            };
        }
    }

    /// Voir [`Emission::commit`] ; faux après l'arrêt.
    pub fn commit(&self) -> Result<bool, TxCoreError> {
        if self.control.stopped() {
            return Ok(false);
        }
        match &mut *self.lock() {
            Phase::Running(e) => Ok(e.commit()),
            Phase::Finished(_) => Ok(false),
            _ => Err(TxCoreError::InvalidState("émission non démarrée".into())),
        }
    }

    /// Voir [`Emission::on_vsync`] ; après la fin : [`Vsync::Stopped`].
    pub fn on_vsync(&self, frame_ns: u64) -> Result<Vsync, TxCoreError> {
        if self.control.stopped() {
            return Ok(Vsync::Stopped);
        }
        match &mut *self.lock() {
            Phase::Running(e) => e.on_vsync(frame_ns),
            Phase::Finished(_) => Ok(Vsync::Stopped),
            _ => Err(TxCoreError::InvalidState("émission non démarrée".into())),
        }
    }

    /// Arrête et rend le bilan (idempotent) ; erreur si l'émission n'a pas démarré.
    pub fn finish(&self, stopped_by: &str) -> Result<EmissionReport, TxCoreError> {
        self.control.stop();
        let mut phase = self.lock();
        match &mut *phase {
            Phase::Running(e) => {
                let r = e.finish(stopped_by, None);
                *phase = Phase::Finished(Box::new(r.clone()));
                Ok(r)
            }
            Phase::Finished(r) => Ok((**r).clone()),
            _ => Err(TxCoreError::InvalidState("émission non démarrée".into())),
        }
    }

    /// Fermeture (destruction de la poignée) : arrêt, fin du pré-calcul, journal fermé.
    pub fn close(&self) {
        self.control.stop();
        let mut phase = self.lock();
        if let Phase::Running(e) = &mut *phase {
            let r = e.finish("fermeture de la poignée", None);
            *phase = Phase::Finished(Box::new(r));
        } else if matches!(*phase, Phase::Prepared(_)) {
            *phase = Phase::Idle;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pixels_are_written_as_luma_or_rgba() {
        let luma = [0u8, 7, 128, 255];
        let mut l = [9u8; 5];
        write_pixels(&luma, &mut l, PixelFormat::Luma8).unwrap();
        assert_eq!(l, [0, 7, 128, 255, 9]);
        let mut rgba = [1u8; 16];
        write_pixels(&luma, &mut rgba, PixelFormat::Rgba8888).unwrap();
        assert_eq!(
            rgba,
            [0, 0, 0, 255, 7, 7, 7, 255, 128, 128, 128, 255, 255, 255, 255, 255]
        );
        let mut short = [0u8; 15];
        assert!(write_pixels(&luma, &mut short, PixelFormat::Rgba8888).is_err());
        assert_eq!(PixelFormat::from_code(1), Some(PixelFormat::Luma8));
        assert_eq!(PixelFormat::from_code(4), Some(PixelFormat::Rgba8888));
        assert_eq!(PixelFormat::from_code(3), None);
    }

    #[test]
    fn host_clock_is_monotonic() {
        let a = host_now_ns();
        let b = host_now_ns();
        assert!(b >= a);
    }

    #[test]
    fn engine_refuses_calls_out_of_order() {
        let e = TxEngine::new(TxPlatform::PORTABLE);
        let mut buf = [0u8; 4];
        assert!(matches!(
            e.stage(&mut buf, PixelFormat::Luma8, None),
            Err(TxCoreError::InvalidState(_))
        ));
        assert!(matches!(e.on_vsync(0), Err(TxCoreError::InvalidState(_))));
        assert!(matches!(
            e.start("", r#"{"width":1280,"height":800,"refresh_hz":60}"#, None),
            Err(TxCoreError::InvalidState(_))
        ));
        assert!(matches!(e.finish("x"), Err(TxCoreError::InvalidState(_))));
        // Arrêt avant tout : plus rien n'est écrit ni montré.
        e.stop();
        assert_eq!(
            e.stage(&mut buf, PixelFormat::Luma8, None),
            Ok(Stage::Stopped)
        );
        assert_eq!(e.on_vsync(0), Ok(Vsync::Stopped));
    }

    #[test]
    fn cancelled_preparation_is_reported_as_cancelled() {
        let e = TxEngine::new(TxPlatform::PORTABLE);
        e.cancel();
        let r = e.prepare_bytes("annule.bin", vec![7u8; 600_000]);
        assert_eq!(r, Err(TxCoreError::Cancelled));
    }
}
