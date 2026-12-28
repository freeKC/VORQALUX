//! Cœur de la bibliothèque C d'émission, en Rust sûr : poignées, horloge de l'hôte, appels du
//! moteur de l'émission tirée par l'hôte (`facade::runtime::host::engine::TxEngine`) et
//! traduction de ses résultats en structures C et en codes de la table unique.

#![forbid(unsafe_code)]

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use facade::runtime::host::engine::{PixelFormat, PrepareInfo, Stage, StartInfo, TxEngine, Vsync};
use facade::runtime::host::error::TxCoreError;
use facade::runtime::{TxPlatform, TxSoftware, TxThread};
use vq_abi::status::*;
use vq_capi::{Fail, Res};

use crate::types::*;

/// Majeur de l'ABI (un seul espace de numéros avec le JNI).
pub const ABI_MAJOR: u32 = 3;
/// Mineur (3.1 : `profile_details` du JSON d'identité ; les autres ajouts de la 3.1 sont du
/// côté de la réception ; 3.2 et 3.3 : rien ne change à l'émission ; une seule paire
/// majeure.mineure pour les deux bibliothèques).
pub const ABI_MINOR: u32 = 3;
/// `(majeur << 16) | mineur`.
pub const ABI: u32 = (ABI_MAJOR << 16) | ABI_MINOR;

/// Nature recopiée dans le journal et le bilan d'une émission par l'ABI C.
pub const NATURE: &str = "écran de l'hôte (interface C, synchronisation verticale de l'hôte)";

// ------------------------------------------------------------------------- horloge de l'hôte

/// Ancre de l'horloge : instant, valeur de l'hôte, vrai si posée par `vqtx_set_clock_anchor`.
static CLOCK_ANCHOR: OnceLock<(Instant, u64, bool)> = OnceLock::new();

/// Ancre l'horloge sur celle de l'hôte ; faux si elle l'était déjà (par l'hôte, ou en base 0 au
/// premier emploi de l'horloge : ancre trop tardive, le bilan le dit).
pub fn set_clock_anchor(host_ns: u64) -> bool {
    CLOCK_ANCHOR.set((Instant::now(), host_ns, true)).is_ok()
}

/// Horloge de l'hôte (ns) : ancre + temps monotone écoulé depuis l'ancre.
fn host_now_ns() -> u64 {
    let (at, base, _) = *CLOCK_ANCHOR.get_or_init(|| (Instant::now(), 0, false));
    base.saturating_add(at.elapsed().as_nanos() as u64)
}

/// Base des instants du journal et du bilan, dite dans le bilan (relecture MIG-10, R10).
pub fn clock_anchor_note() -> &'static str {
    match CLOCK_ANCHOR.get() {
        Some((_, _, true)) => "hôte : ancre posée par vqtx_set_clock_anchor",
        _ => {
            "base 0 au premier emploi : aucune ancre de l'hôte avant la première émission, \
              instants hors de l'horloge de l'hôte"
        }
    }
}

fn no_frequency() -> Option<u64> {
    None
}

fn no_thread_hook(_: TxThread) -> bool {
    false
}

/// Plateforme de l'ABI C : horloge ancrée sur celle de l'hôte, aucun relèvement de priorité des
/// fils (code non sûr hors de `vq-sys` ; le bilan le dit), identité de cette bibliothèque.
pub const C_PLATFORM: TxPlatform = TxPlatform {
    now_ns: host_now_ns,
    frequency_hz: no_frequency,
    clock_label: "horloge monotone de l'hôte (ns), ancrée par vqtx_set_clock_anchor",
    on_thread_start: no_thread_hook,
    software: TxSoftware {
        name: "vorqalux-capi-tx",
        version: env!("CARGO_PKG_VERSION"),
    },
};

// ------------------------------------------------------------------------- erreurs

/// Erreur du moteur en erreur de l'ABI (code numérique de son code textuel).
pub fn fail(e: TxCoreError) -> Fail {
    Fail::new(of_code(e.code()), e.to_string())
}

// ------------------------------------------------------------------------- poignées

/// Objet tenu derrière une poignée.
pub struct Tx {
    engine: TxEngine,
    poisoned: AtomicBool,
    start: Mutex<Option<(StartInfo, String)>>,
    /// Tampon interne de `stage` : le moteur y écrit l'état, puis il est copié chez l'hôte par
    /// pointeur brut (aucune référence Rust sur la mémoire de l'hôte, qui peut être non
    /// initialisée ou partagée) ; son verrou sérialise les `stage` d'une même poignée.
    scratch: Mutex<Vec<u8>>,
}

static TABLE: vq_capi::TaggedTable<Arc<Tx>> = vq_capi::TaggedTable::new(vq_capi::TX_HANDLE_TAG);

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

fn unknown() -> Fail {
    Fail::new(
        VQ_E_INVALID_HANDLE,
        "[INVALID_HANDLE] poignée d'émission inconnue ou détruite",
    )
}

/// Nouvelle émission ; rend la poignée.
pub fn create() -> Res<u64> {
    TABLE
        .insert(Arc::new(Tx {
            engine: TxEngine::with_nature(C_PLATFORM, NATURE),
            poisoned: AtomicBool::new(false),
            start: Mutex::new(None),
            scratch: Mutex::new(Vec::new()),
        }))
        .map_err(|_| {
            Fail::new(
                VQ_E_INTERNAL,
                "[INTERNAL] numérotation des poignées épuisée",
            )
        })
}

/// Objet d'une poignée vivante.
pub fn get(h: u64) -> Res<Arc<Tx>> {
    let tx = TABLE
        .find_map(h, |t| Some(Arc::clone(t)))
        .ok_or_else(unknown)?;
    if tx.poisoned.load(Ordering::Acquire) {
        return Err(Fail::new(
            VQ_E_CLOSED,
            "[CLOSED] poignée fermée après une erreur interne",
        ));
    }
    Ok(tx)
}

/// Ferme la poignée après une panique rattrapée (l'émission est arrêtée).
pub fn poison(h: u64) {
    if let Some(tx) = TABLE.find_map(h, |t| Some(Arc::clone(t))) {
        tx.engine.stop();
        tx.poisoned.store(true, Ordering::Release);
    }
}

/// Appel sur une poignée vivante sous la garde anti-panique (liaison JNI) : une panique ferme la
/// poignée (émission arrêtée) et devient `VQ_E_INTERNAL`.
pub fn with<T>(h: u64, f: impl FnOnce(&Tx) -> Res<T>) -> Res<T> {
    let tx = get(h)?;
    match vq_abi::guard(std::panic::AssertUnwindSafe(|| f(&tx))) {
        // Toute erreur interne ferme la poignée, comme une panique (relecture MIG-10, C4).
        Ok(Err(e)) if e.status == VQ_E_INTERNAL => {
            poison(h);
            Err(e)
        }
        Ok(r) => r,
        Err(text) => {
            poison(h);
            Err(Fail::new(
                VQ_E_INTERNAL,
                format!("[INTERNAL] panique rattrapée : {text}"),
            ))
        }
    }
}

/// Arrêt immédiat : même sur une poignée fermée après une erreur interne.
pub fn halt(h: u64) -> Res<()> {
    let tx = TABLE
        .find_map(h, |t| Some(Arc::clone(t)))
        .ok_or_else(unknown)?;
    tx.engine.stop();
    Ok(())
}

/// Retire la poignée et ferme l'émission (bloquant) hors du verrou de la table.
pub fn destroy(h: u64) -> Res<()> {
    let tx = TABLE.remove_if(h, |_| true).ok_or_else(unknown)?;
    tx.engine.close();
    Ok(())
}

/// Nombre de poignées vivantes (tests).
pub fn live() -> usize {
    TABLE.len()
}

// ------------------------------------------------------------------------- zone, réglages

/// JSON de la zone (contrat de `ScreenSpec` du moteur) d'après `vqtx_surface`.
pub fn screen_json(
    width: u32,
    height: u32,
    refresh_hz: f64,
    mode_hz: f64,
    label: &str,
) -> Res<String> {
    if !refresh_hz.is_finite() || !mode_hz.is_finite() || mode_hz < 0.0 {
        return Err(Fail::arg("refresh_hz et mode_hz : nombres finis attendus"));
    }
    let mut v = serde_json::json!({
        "width": width,
        "height": height,
        "refresh_hz": refresh_hz,
        "label": label,
    });
    if mode_hz > 0.0 {
        v["mode_hz"] = mode_hz.into();
    }
    Ok(v.to_string())
}

fn bytes32(hex_text: &str) -> [u8; 32] {
    let mut out = [0u8; 32];
    if hex_text.len() == 64 {
        for (i, o) in out.iter_mut().enumerate() {
            *o = u8::from_str_radix(&hex_text[2 * i..2 * i + 2], 16).unwrap_or(0);
        }
    }
    out
}

fn prepared(info: &PrepareInfo) -> VqtxPrepared {
    VqtxPrepared {
        struct_size: std::mem::size_of::<VqtxPrepared>() as u32,
        chunk_count: info.chunk_count,
        file_size: info.file_size,
        prepare_ms: info.prepare_ms,
        file_sha256: bytes32(&info.file_sha256),
        session_id: bytes32(&info.manifest_id),
    }
}

/// Prévisualisation sans poignée (JSON ; un refus est une réponse `ok: false`).
pub fn preview_json(settings: &str, screen: &str) -> Res<String> {
    let info = facade::runtime::host::engine::preview(settings, screen);
    serde_json::to_string(&info)
        .map_err(|e| Fail::new(VQ_E_INTERNAL, format!("[INTERNAL] JSON : {e}")))
}

/// Identité de la bibliothèque (JSON). `profile_details` (ABI 3.1, ajouté à côté de `profiles`,
/// inchangé) : pour chaque profil émis, son identifiant, sa révision et l'octet de version de son
/// bandeau, pris dans le code du profil (`vq-ff1`, par la façade).
pub fn engine_info_json() -> String {
    serde_json::json!({
        "library": "vorqalux_tx",
        "package": env!("CARGO_PKG_NAME"),
        "version": env!("CARGO_PKG_VERSION"),
        "abi_major": ABI_MAJOR,
        "abi_minor": ABI_MINOR,
        "experimental": true,
        "direction": "tx",
        "profiles": [facade::ff1::PROFILE_ID],
        "profile_details": [{
            "id": facade::ff1::PROFILE_ID,
            "revision": facade::ff1::PROFILE_REVISION,
            "banner_version": facade::ff1::VERSION,
        }],
        "accelerations": [],
        "txlog_format": facade::runtime::fast_log::FF1_TXLOG_FORMAT,
        "clock": C_PLATFORM.clock_label,
    })
    .to_string()
}

fn pixel_format(code: u32) -> Res<PixelFormat> {
    match code {
        VQ_PIXEL_Y8 => Ok(PixelFormat::Luma8),
        VQ_PIXEL_RGBA8 => Ok(PixelFormat::Rgba8888),
        c => Err(Fail::arg(format!(
            "pixel_format {c} : VQ_PIXEL_Y8 ou VQ_PIXEL_RGBA8 attendu"
        ))),
    }
}

impl Tx {
    /// Prépare un fichier (bloquant).
    pub fn prepare_file(&self, path: &str) -> Res<VqtxPrepared> {
        if path.is_empty() {
            return Err(Fail::arg("path vide"));
        }
        let info = self.engine.prepare_file(Path::new(path)).map_err(fail)?;
        Ok(prepared(&info))
    }

    /// Prépare des octets (copiés).
    pub fn prepare_bytes(&self, name: &str, data: &[u8]) -> Res<VqtxPrepared> {
        if name.is_empty() {
            return Err(Fail::arg("name vide"));
        }
        let info = self
            .engine
            .prepare_bytes(name, data.to_vec())
            .map_err(fail)?;
        Ok(prepared(&info))
    }

    /// Progression de la préparation.
    pub fn progress(&self) -> (u64, u64) {
        self.engine.progress()
    }

    /// Vrai après l'arrêt immédiat (plus aucun état écrit ni montré).
    pub fn halted(&self) -> bool {
        self.engine.control().stopped()
    }

    /// Annule la préparation.
    pub fn cancel(&self) {
        self.engine.cancel();
    }

    /// Démarre l'émission.
    pub fn start(&self, settings: &str, screen: &str, txlog: Option<&str>) -> Res<VqtxStartInfo> {
        let s = self
            .engine
            .start(settings, screen, txlog.map(PathBuf::from))
            .map_err(fail)?;
        let json = serde_json::to_string(&s)
            .map_err(|e| Fail::new(VQ_E_INTERNAL, format!("[INTERNAL] JSON : {e}")))?;
        let out = VqtxStartInfo {
            struct_size: std::mem::size_of::<VqtxStartInfo>() as u32,
            frame_width: s.frame_width,
            frame_height: s.frame_height,
            origin_x: s.origin_x,
            origin_y: s.origin_y,
            hold: s.hold,
            module: u32::from(s.module),
            reserved: 0,
            refresh_hz: s.refresh_hz,
            state_ms_effective: s.state_ms_effective,
        };
        *lock(&self.start) = Some((s, json));
        Ok(out)
    }

    /// Réponse complète du démarrage.
    pub fn start_json(&self) -> Res<String> {
        lock(&self.start)
            .as_ref()
            .map(|(_, j)| j.clone())
            .ok_or_else(|| Fail::new(VQ_E_INVALID_STATE, "[INVALID_STATE] émission non démarrée"))
    }

    /// Écrit l'état suivant dans `dst` ; rend l'issue `VQTX_STAGE_*`.
    ///
    /// L'état est écrit dans un tampon interne ; seulement s'il est retenu (`VQTX_STAGE_STAGED`),
    /// `deliver` reçoit ses octets pour les copier chez l'hôte (`len` : taille du tampon de
    /// l'hôte). Toute autre issue laisse le tampon de l'hôte intact. Deux `stage` d'une même
    /// poignée sont sérialisés.
    pub fn stage(
        &self,
        len: usize,
        format: u32,
        timeout_ms: u32,
        deliver: impl FnOnce(&[u8]),
    ) -> Res<u32> {
        let fmt = pixel_format(format)?;
        let need = lock(&self.start)
            .as_ref()
            .map(|(s, _)| s.frame_width as usize * s.frame_height as usize * fmt.bytes_per_pixel());
        if let Some(need) = need.filter(|&n| len < n) {
            return Err(Fail::new(
                VQ_E_BUFFER_TOO_SMALL,
                format!("[BUFFER_TOO_SMALL] tampon de {len} octets, {need} attendus"),
            ));
        }
        let mut scratch = lock(&self.scratch);
        let need = need.unwrap_or(0);
        if scratch.len() != need {
            scratch.resize(need, 0);
        }
        let timeout = (timeout_ms > 0).then(|| Duration::from_millis(u64::from(timeout_ms)));
        Ok(
            match self
                .engine
                .stage(&mut scratch, fmt, timeout)
                .map_err(fail)?
            {
                Stage::Staged(_) => {
                    deliver(&scratch);
                    VQTX_STAGE_STAGED
                }
                Stage::NotReady => VQTX_STAGE_NOT_READY,
                Stage::Busy => VQTX_STAGE_BUSY,
                Stage::Ended => VQTX_STAGE_ENDED,
                Stage::Stopped => VQTX_STAGE_STOPPED,
            },
        )
    }

    /// L'image réservée devient montrable.
    pub fn commit(&self) -> Res<u32> {
        self.engine.commit().map(u32::from).map_err(fail)
    }

    /// Un rafraîchissement ; rend la décision `VQTX_VSYNC_*`.
    pub fn on_vsync(&self, t_ns: u64) -> Res<u32> {
        Ok(match self.engine.on_vsync(t_ns).map_err(fail)? {
            Vsync::Show => VQTX_VSYNC_SHOW,
            Vsync::Keep => VQTX_VSYNC_KEEP,
            Vsync::Underflow => VQTX_VSYNC_UNDERFLOW,
            Vsync::NotStarted => VQTX_VSYNC_NOT_STARTED,
            Vsync::Finished => VQTX_VSYNC_FINISHED,
            Vsync::Stopped => VQTX_VSYNC_STOPPED,
        })
    }

    /// Bilan (bloquant, idempotent), avec la base de l'horloge (`clock_anchor`).
    pub fn finish_json(&self, stopped_by: &str) -> Res<String> {
        let r = self.engine.finish(stopped_by).map_err(fail)?;
        let json =
            |e: serde_json::Error| Fail::new(VQ_E_INTERNAL, format!("[INTERNAL] JSON : {e}"));
        let mut v = serde_json::to_value(&r).map_err(json)?;
        if let Some(o) = v.as_object_mut() {
            o.insert("clock_anchor".into(), clock_anchor_note().into());
        }
        serde_json::to_string(&v).map_err(json)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn surface_json_follows_the_engine_contract() {
        let j = screen_json(1280, 800, 120.0, 0.0, "écran").unwrap();
        let v: serde_json::Value = serde_json::from_str(&j).unwrap();
        assert_eq!(v["width"], 1280);
        assert!(v.get("mode_hz").is_none());
        let j = screen_json(10, 10, 60.0, 59.94, "").unwrap();
        assert!(j.contains("59.94"));
        assert!(screen_json(10, 10, f64::NAN, 0.0, "").is_err());
        assert!(screen_json(10, 10, 60.0, -1.0, "").is_err());
    }

    #[test]
    fn engine_errors_map_to_the_table() {
        assert_eq!(fail(TxCoreError::Cancelled).status, VQ_E_CANCELLED);
        assert_eq!(
            fail(TxCoreError::Emission("x".into())).status,
            VQ_E_EMISSION
        );
        assert_eq!(
            fail(TxCoreError::InvalidState("x".into())).status,
            VQ_E_INVALID_STATE
        );
        assert_eq!(fail(TxCoreError::Io("x".into())).status, VQ_E_IO);
        assert_eq!(fail(TxCoreError::InvalidHandle).status, VQ_E_INVALID_HANDLE);
        assert_eq!(
            fail(TxCoreError::Internal("x".into())).status,
            VQ_E_INTERNAL
        );
        assert_eq!(
            fail(TxCoreError::InvalidArgument("x".into())).status,
            VQ_E_INVALID_ARGUMENT
        );
    }

    #[test]
    fn the_c_platform_names_this_library() {
        assert_eq!(C_PLATFORM.software.name, "vorqalux-capi-tx");
        let a = host_now_ns();
        assert!(host_now_ns() >= a);
    }
}
