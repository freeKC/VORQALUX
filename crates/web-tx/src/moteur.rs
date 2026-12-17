//! Moteur d'émission Web en Rust pur, sans fil, sans horloge, sans fichier : testable en natif,
//! appelé par les exports du module (`exports.rs`).
//!
//! Chaîne réemployée telle quelle, celle du cœur Android (`crates/ffi-tx/src/engine.rs`,
//! `Prepared::from_bytes` puis `Prepared::start`) : session d'émission depuis la mémoire
//! (`TxSession::from_source` sur `MemorySource`, configuration `P0Carousel` du chemin hors
//! écran), trame décidée par la règle partagée (`fit_surface`), trame contrôlée
//! (`framing_for`), réglages du carrousel (`fast_config`), producteur d'états et rendu
//! (`fast_prod::producer_and_renderer`, la fonction que `FastSource::new` appelle), état suivant
//! comme `FastSource::next_into` (`next_state` puis `render_typed`). Seuls changent ce qui tient
//! aux fils et à l'horloge : rendu sur le fil appelant (`set_parallel(false)`, images identiques),
//! aucune durée mesurée, compteur initial donné par l'hôte (tiré au hasard par le composant).
//!
//! Changement de taille en cours d'émission (IND-I2-11) : comme la fenêtre redimensionnable de
//! l'émetteur Windows (`apps/desktop/src/fast_resizable.rs`), une NOUVELLE session est ouverte
//! sur les MÊMES octets (même manifeste, même étiquette) et un nouveau producteur part du
//! compteur qui suit le dernier état produit ([`Engine::restart`]).

use std::sync::atomic::AtomicBool;
use std::sync::Arc;

use serde_json::{json, Value};
use vorqalux_tx::content::MemorySource;
use vorqalux_tx::ff1::{Ff1Renderer, Ff1StateProducer};
use vorqalux_tx::runtime::fast_prod::producer_and_renderer;
use vorqalux_tx::runtime::fast_settings::{fast_config, framing_for};
use vorqalux_tx::runtime::surface::{fit_surface, FitLevel, SurfaceFit};
use vorqalux_tx::{PolicyChoice, TxConfig, TxSession};

use crate::reglages::{requested_for, Speed, STATE_MS};

/// Taille maximale d'un fichier émis (octets) : 32 Mio. Au-delà, refus avant toute lecture. Raison
/// (`web/sender/README.md` § 2) : la mémoire du module (fichier entier en mémoire, plus les
/// images : 151 Mio MESURÉS sous Node à cette taille, trame 1904 × 1064) et la durée d'un tour,
/// de 3 min 20 à 4 min 45 à cette taille aux débits NET CALCULÉS des trames 1904 × 1064 et
/// 1264 × 704 (jamais mesurés depuis un navigateur).
pub const MAX_FILE_BYTES: u64 = 32 * 1024 * 1024;

/// Plus grand côté de surface accepté (pixels physiques), comme la zone du cœur Android.
pub const MAX_SIDE: u32 = 8192;

/// Disposition des pixels écrits pour l'hôte (codes de `vq_ffi_tx::PixelFormat`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PixelFormat {
    /// Un octet par pixel : la luminance de l'état.
    Luma8,
    /// R, V, B, A par pixel (`ImageData` d'un canvas) : `(l, l, l, 255)`.
    Rgba8888,
}

impl PixelFormat {
    /// Code de l'interface : 1 = luminance, 4 = RGBA.
    pub fn from_code(code: u32) -> Option<PixelFormat> {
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

/// Écrit l'image de luminance `luma` dans `out` (remplacé) au format `fmt` : même écriture que
/// `vq_ffi_tx::engine::write_pixels` (RGBA : `(l, l, l, 255)`).
pub fn write_pixels(luma: &[u8], out: &mut Vec<u8>, fmt: PixelFormat) {
    out.clear();
    match fmt {
        PixelFormat::Luma8 => out.extend_from_slice(luma),
        PixelFormat::Rgba8888 => {
            out.reserve(luma.len() * 4);
            for &l in luma {
                out.extend_from_slice(&[l, l, l, 255]);
            }
        }
    }
}

/// Configuration de session du cœur Android (`session_config` de `crates/ffi-tx/src/engine.rs`,
/// celle du chemin hors écran de l'émetteur de bureau).
fn session_config() -> TxConfig {
    TxConfig {
        policy: PolicyChoice::P0Carousel,
        ..TxConfig::default()
    }
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

/// Contrôle d'une surface (pixels physiques) et de sa fréquence.
fn check_surface(width: u32, height: u32, hz: f64) -> Result<(), String> {
    if width == 0 || height == 0 || width > MAX_SIDE || height > MAX_SIDE {
        return Err(format!(
            "zone {width}×{height} hors de 1..={MAX_SIDE} pixels physiques"
        ));
    }
    if !(hz.is_finite() && hz > 1.0 && hz <= 1000.0) {
        return Err(format!("fréquence d'écran {hz} Hz hors de ]1, 1000]"));
    }
    Ok(())
}

/// Trame que la règle partagée décide pour la zone `width × height` (pixels physiques) à `hz`,
/// réglages par défaut ; refus motivé (zone trop petite) en erreur. Pure.
pub fn fit_zone(width: u32, height: u32, hz: f64, speed: Speed) -> Result<SurfaceFit, String> {
    check_surface(width, height, hz)?;
    fit_surface(width, height, hz, &requested_for(speed, hz, None)?)
}

/// Forme JSON d'une trame décidée (valeurs CALCULÉES : états par seconde d'après `hz` et la
/// tenue, débits d'après les capacités du format).
pub fn fit_json(fit: &SurfaceFit, speed: Speed) -> Value {
    let s = &fit.settings;
    json!({
        "zone_width": fit.surface.0,
        "zone_height": fit.surface.1,
        "frame_width": fit.frame.0,
        "frame_height": fit.frame.1,
        "origin_x": fit.origin.0,
        "origin_y": fit.origin.1,
        "module": fit.module,
        "module_requested": crate::reglages::REQUESTED_MODULE,
        "level": match fit.level {
            FitLevel::Requested => "requested",
            FitLevel::Reduced => "reduced",
            FitLevel::Fallback => "fallback",
        },
        "as_requested": fit.as_requested(),
        "program": fit.program_text(),
        "requested_program": speed.program(),
        "speed": speed.name(),
        "single_type": s.program.is_none(),
        "period": fit.period,
        "types": fit.types.iter().map(|t| json!({
            "kind": t.kind.to_string(),
            "count": t.count,
            "blocks": t.blocks,
            "symbols_per_block": t.symbols_per_block,
            "data_symbols": t.data_symbols,
            "states_per_s": t.states_per_s,
            "raw_kio_s": t.raw_kio_s,
            "net_kio_s": t.net_kio_s,
        })).collect::<Vec<_>>(),
        "refresh_hz": fit.hz,
        "hold": s.hold,
        "state_ms_requested": STATE_MS,
        "state_ms_effective": 1000.0 * f64::from(s.hold) / fit.hz,
        "states_per_s": fit.states_per_s,
        "raw_kio_s": fit.raw_kio_s,
        "net_kio_s": fit.net_kio_s,
        "fallbacks": fit.warnings,
        "summary": fit.summary(),
    })
}

/// Fichier préparé (bilan de la préparation).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrepareInfo {
    /// Nom annoncé par le manifeste.
    pub file_name: String,
    pub file_size: u64,
    pub file_sha256: String,
    pub manifest_id: String,
    /// Étiquette de la session (8 octets, bandeau FF1).
    pub tag: String,
    pub chunk_count: u32,
}

impl PrepareInfo {
    fn of(session: &TxSession) -> PrepareInfo {
        let m = session.manifest();
        PrepareInfo {
            file_name: m.name.clone(),
            file_size: m.file_size,
            file_sha256: hex(&m.file_sha256),
            manifest_id: hex(session.manifest_id()),
            tag: hex(&m.tag()),
            chunk_count: m.chunk_count,
        }
    }

    /// Forme JSON.
    pub fn json(&self) -> Value {
        json!({
            "file_name": self.file_name,
            "file_size": self.file_size,
            "file_sha256": self.file_sha256,
            "manifest_id": self.manifest_id,
            "tag": self.tag,
            "chunk_count": self.chunk_count,
        })
    }
}

/// Identité d'un état écrit pour l'hôte.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StateMeta {
    /// Rang de l'état dans l'émission courante (0 au démarrage ou au changement de taille).
    pub seq: u64,
    /// Compteur du bandeau.
    pub counter: u32,
    /// Rang du type dans le programme (session mêlée seulement).
    pub type_index: Option<usize>,
}

/// Émission en cours dans une trame donnée.
struct Emit {
    producer: Ff1StateProducer,
    renderer: Ff1Renderer,
    seq: u64,
}

/// Moteur d'un fichier : octets gardés (pour rouvrir une session au changement de taille),
/// session prête, émission en cours.
pub struct Engine {
    data: Arc<[u8]>,
    name: String,
    info: PrepareInfo,
    /// Session préparée pas encore employée par un producteur.
    spare: Option<TxSession>,
    emit: Option<Emit>,
    /// Compteur qui suit le dernier état produit.
    next_counter: Option<u32>,
    /// Vitesse des prochains démarrages ([`Engine::set_speed`]).
    speed: Speed,
}

impl Engine {
    /// Prépare les octets `data` annoncés sous le nom `name` (SHA-256, Merkle, manifeste V1) ;
    /// `progress(lus, total)` est appelé pendant la lecture. Refus au-delà de
    /// [`MAX_FILE_BYTES`] ou pour un fichier vide.
    pub fn prepare(
        name: &str,
        data: Arc<[u8]>,
        progress: &mut dyn FnMut(u64, u64),
    ) -> Result<Engine, String> {
        let size = data.len() as u64;
        if size == 0 {
            return Err("fichier vide : rien à émettre".into());
        }
        if size > MAX_FILE_BYTES {
            return Err(format!(
                "fichier de {size} octets, au-delà de la taille maximale ({MAX_FILE_BYTES} octets)"
            ));
        }
        let session = Self::open(name, &data, progress)?;
        Ok(Engine {
            info: PrepareInfo::of(&session),
            data,
            name: name.to_owned(),
            spare: Some(session),
            emit: None,
            next_counter: None,
            speed: Speed::Standard,
        })
    }

    fn open(
        name: &str,
        data: &Arc<[u8]>,
        progress: &mut dyn FnMut(u64, u64),
    ) -> Result<TxSession, String> {
        TxSession::from_source(
            name,
            Box::new(MemorySource::new(Arc::clone(data))),
            &session_config(),
            progress,
            &AtomicBool::new(false),
        )
        .map_err(|e| format!("préparation de « {name} » : {e}"))
    }

    /// Vitesse des prochains démarrages (sans effet sur une émission en cours).
    pub fn set_speed(&mut self, speed: Speed) {
        self.speed = speed;
    }

    /// Bilan de la préparation.
    pub fn info(&self) -> &PrepareInfo {
        &self.info
    }

    /// Démarre (ou redémarre) l'émission dans la zone `width × height` (pixels physiques, marge
    /// déjà retirée), cadence mesurée `hz`, premier état de compteur `counter`. Rend la trame
    /// décidée (JSON de [`fit_json`], plus le fichier et le compteur initial).
    pub fn start(
        &mut self,
        width: u32,
        height: u32,
        hz: f64,
        counter: u32,
    ) -> Result<Value, String> {
        check_surface(width, height, hz)?;
        // Ancienne émission abandonnée avant tout : plus aucun état de l'ancienne trame.
        self.emit = None;
        let fit = fit_surface(
            width,
            height,
            hz,
            &requested_for(self.speed, hz, Some(counter))?,
        )?;
        let session = match self.spare.take() {
            Some(s) => s,
            None => Self::open(&self.name, &self.data, &mut |_, _| {})?,
        };
        let s = fit.settings.clone();
        let (fw, fh) = (u32::from(fit.frame.0), u32::from(fit.frame.1));
        let framing = framing_for(fw, fh, &s)?;
        let config = fast_config(&s, session.manifest().chunk_count);
        let (producer, mut renderer) =
            producer_and_renderer(session, &framing, s.codes, config, counter)?;
        renderer.set_parallel(false);
        self.emit = Some(Emit {
            producer,
            renderer,
            seq: 0,
        });
        self.next_counter = Some(counter);
        let mut v = fit_json(&fit, self.speed);
        v["file"] = self.info.json();
        v["initial_counter"] = json!(counter);
        v["window"] = json!(config.window);
        v["experimental"] = json!(true);
        v["format"] = json!("FF1 (types mêlés, EXPÉRIMENTAL)");
        // Durée minimale CALCULÉE d'un tour du fichier au débit NET de la trame (le carrousel
        // tourne jusqu'à l'arrêt ; un récepteur arrivé en cours de route a besoin de plus).
        if fit.net_kio_s > 0.0 {
            v["min_seconds"] = json!(self.info.file_size as f64 / (fit.net_kio_s * 1024.0));
        }
        Ok(v)
    }

    /// Même émission dans une nouvelle zone (changement de taille, reprise après un arrêt) :
    /// nouvelle session sur les mêmes octets, compteur continué.
    pub fn restart(&mut self, width: u32, height: u32, hz: f64) -> Result<Value, String> {
        let counter = self
            .next_counter
            .ok_or("aucune émission à poursuivre : démarrer d'abord")?;
        self.start(width, height, hz, counter)
    }

    /// Compteur du prochain état (celui qui suit le dernier produit).
    pub fn next_counter(&self) -> Option<u32> {
        self.next_counter
    }

    /// Produit l'état suivant et l'écrit dans `out` au format `fmt` ; `None` si la production
    /// est finie (jamais en carrousel continu) ; erreur sans émission démarrée.
    pub fn next_into(
        &mut self,
        out: &mut Vec<u8>,
        fmt: PixelFormat,
    ) -> Result<Option<StateMeta>, String> {
        let e = self
            .emit
            .as_mut()
            .ok_or("émission non démarrée ou arrêtée")?;
        if e.producer.carousel().finished() {
            return Ok(None);
        }
        let seq = e.seq;
        let mixed = e.producer.program().is_some();
        let st = e
            .producer
            .next_state()
            .map_err(|err| format!("état {seq} : {err}"))?;
        let counter = st.counter;
        let index = st.kind;
        let refs = st.payload_refs();
        let img = e
            .renderer
            .render_typed(index, counter, &refs)
            .map_err(|err| format!("rendu de l'état {seq} : {err}"))?;
        write_pixels(img, out, fmt);
        e.seq += 1;
        self.next_counter = Some(counter.wrapping_add(1));
        Ok(Some(StateMeta {
            seq,
            counter,
            type_index: mixed.then_some(index),
        }))
    }

    /// Arrête l'émission (aucun état produit ensuite) ; les octets restent pour une reprise.
    pub fn halt(&mut self) {
        self.emit = None;
    }

    /// Vrai si une émission est en cours.
    pub fn running(&self) -> bool {
        self.emit.is_some()
    }
}
