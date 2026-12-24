//! Capture par Media Foundation (Windows) : énumération des caméras et de leurs types de média
//! natifs, Source Reader synchrone, horodatage du pilote, trous du flux, commandes de la caméra ;
//! plus deux services du système (Ctrl+C de la console, compteur QPC).
//!
//! **Seul module du paquet où le code non sûr est admis** (règle DEP-7 de
//! `docs/product/SDK_ARCHITECTURE.md` § 5, appliquée au module système de l'application) : appels
//! COM et Win32 du paquet `windows`, tous `unsafe` par construction, et lecture du tampon d'image
//! verrouillé. Chaque bloc porte sa justification (« SÛRETÉ »).
//!
//! Choix (étude `research/reports/RX_DESKTOP_webcam_etude.md` § 3) :
//! * Media Foundation démarré avec `MFSTARTUP_NOSOCKET` (aucune initialisation réseau).
//! * Le type natif choisi (module `mode`) est d'abord posé tel quel sur le Source Reader, ce qui
//!   le sélectionne sur la caméra. NV12 et YUY2 sont lus sans aucune conversion. Pour MJPG, la
//!   sortie demandée au Source Reader est YUY2, puis NV12 : le Source Reader insère alors le
//!   décodeur MJPEG du système, ou bien retient un autre type natif de la source (vu sur la
//!   webcam intégrée : NV12 de même taille) ; le type natif est relu après chaque essai et
//!   l'essai qui garde le MJPG est préféré. Aucun traitement vidéo (`ENABLE_VIDEO_PROCESSING`,
//!   conversion RVB logicielle) n'est activé. Le type natif réellement courant est publié.
//! * Horodatage : `MFSampleExtension_DeviceTimestamp` (horloge QPC, unités de 100 ns), sinon
//!   temps d'échantillon, origine décidée à la première image (`--timestamps`).
//! * Trous : drapeau `MF_SOURCE_READERF_STREAMTICK` et attribut de discontinuité de
//!   l'échantillon, comptés séparément.
//! * Commandes : `IAMCameraControl` (pose en log2 secondes, mise au point) et `IAMVideoProcAmp`
//!   (gain) obtenues de la source ; chaque commande est demandée puis relue ; la valeur relue est
//!   publiée, jamais la valeur demandée à sa place. Chaque commande modifiée est remise dans son
//!   état d'avant (mode et valeur) à la fin de la réception, ou à la destruction de la source
//!   (module `controls`).
//! * Confidentialité : seul le nom convivial est publié, jamais le lien symbolique de l'appareil.

#![allow(unsafe_code)]

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::time::Instant;

use windows::core::{Interface, BOOL, GUID, PWSTR};
use windows::Win32::Media::DirectShow::{
    CameraControl_Exposure, CameraControl_Flags_Auto, CameraControl_Flags_Manual,
    CameraControl_Focus, IAMCameraControl, IAMVideoProcAmp, VideoProcAmp_Flags_Auto,
    VideoProcAmp_Flags_Manual, VideoProcAmp_Gain,
};
use windows::Win32::Media::MediaFoundation::{
    IMF2DBuffer, IMFActivate, IMFAttributes, IMFMediaSource, IMFMediaType, IMFSample,
    IMFSourceReader, MFCreateAttributes, MFCreateMediaType, MFCreateSourceReaderFromMediaSource,
    MFEnumDeviceSources, MFMediaType_Video, MFSampleExtension_DeviceTimestamp,
    MFSampleExtension_Discontinuity, MFShutdown, MFStartup, MFVideoFormat_NV12, MFVideoFormat_YUY2,
    MFSTARTUP_NOSOCKET, MF_DEVSOURCE_ATTRIBUTE_FRIENDLY_NAME, MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE,
    MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_VIDCAP_GUID,
    MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_VIDCAP_MAX_BUFFERS, MF_MT_DEFAULT_STRIDE, MF_MT_FRAME_RATE,
    MF_MT_FRAME_SIZE, MF_MT_MAJOR_TYPE, MF_MT_SUBTYPE, MF_SOURCE_READERF_CURRENTMEDIATYPECHANGED,
    MF_SOURCE_READERF_ENDOFSTREAM, MF_SOURCE_READERF_ERROR, MF_SOURCE_READERF_STREAMTICK,
    MF_SOURCE_READER_ALL_STREAMS, MF_SOURCE_READER_FIRST_VIDEO_STREAM, MF_VERSION,
};
use windows::Win32::System::Com::{
    CoInitializeEx, CoTaskMemFree, CoUninitialize, COINIT_MULTITHREADED,
};
use windows::Win32::System::Console::SetConsoleCtrlHandler;
use windows::Win32::System::Performance::{QueryPerformanceCounter, QueryPerformanceFrequency};

use crate::args::{CameraSel, CaptureRequest, TsChoice};
use crate::controls::{read_all, CameraControls, ControlGuard, CtlRange, CtlState, CtlValue, Prop};
use crate::luma::{extract_plane, extract_rows, PixelFormat};
use crate::mode::{choose_with_fallbacks, NativeMode};
use crate::source::{FrameMeta, FrameSource, SourceDesc};

const VIDEO: u32 = MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32;

fn err(what: &str, e: windows::core::Error) -> String {
    format!("{what} : {e} (0x{:08X})", e.code().0 as u32)
}

// ---------------------------------------------------------------------------------------------
// Services du système

static CTRL_C: AtomicU32 = AtomicU32::new(0);
static STOP_FLAG: std::sync::OnceLock<&'static AtomicBool> = std::sync::OnceLock::new();

unsafe extern "system" fn on_ctrl(_kind: u32) -> BOOL {
    // Premier appui : arrêt propre demandé ; second : sortie immédiate (le magasin reste
    // cohérent, comme après un arrêt forcé).
    if CTRL_C.fetch_add(1, Ordering::AcqRel) >= 1 {
        std::process::exit(130);
    }
    if let Some(f) = STOP_FLAG.get() {
        f.store(true, Ordering::Release);
    }
    BOOL(1)
}

/// Branche Ctrl+C (et la fermeture de la console) sur `flag`.
pub fn install_ctrl_c(flag: &'static AtomicBool) -> Result<(), String> {
    let _ = STOP_FLAG.set(flag);
    // SÛRETÉ : `on_ctrl` a la signature `PHANDLER_ROUTINE` attendue et ne touche que des
    // statiques atomiques ; il reste valide pendant toute la vie du processus.
    unsafe { SetConsoleCtrlHandler(Some(on_ctrl), true) }.map_err(|e| err("Ctrl+C", e))
}

/// Instant QPC courant (ns), base commune avec l'horodatage du pilote.
pub fn qpc_ns() -> Option<i64> {
    let (mut c, mut f) = (0i64, 0i64);
    // SÛRETÉ : deux appels Win32 qui écrivent un entier dans une variable locale.
    unsafe {
        QueryPerformanceFrequency(&mut f).ok()?;
        QueryPerformanceCounter(&mut c).ok()?;
    }
    (f > 0).then(|| (i128::from(c) * 1_000_000_000 / i128::from(f)) as i64)
}

// ---------------------------------------------------------------------------------------------
// Démarrage de COM et de Media Foundation

/// COM (multithread) et Media Foundation, arrêtés à la destruction.
pub struct MfRuntime {
    com: bool,
}

impl MfRuntime {
    /// Démarre COM puis Media Foundation (sans sockets).
    pub fn start() -> Result<MfRuntime, String> {
        // SÛRETÉ : initialisation COM du fil courant, équilibrée par `CoUninitialize` dans
        // `Drop` si elle a réussi ; `MFStartup` est équilibré par `MFShutdown`.
        unsafe {
            let hr = CoInitializeEx(None, COINIT_MULTITHREADED);
            let com = hr.is_ok();
            if let Err(e) = MFStartup(MF_VERSION, MFSTARTUP_NOSOCKET) {
                if com {
                    CoUninitialize();
                }
                return Err(err("MFStartup", e));
            }
            Ok(MfRuntime { com })
        }
    }
}

impl Drop for MfRuntime {
    fn drop(&mut self) {
        // SÛRETÉ : appariés à `start` ; tous les objets Media Foundation du paquet sont détruits
        // avant (champ déclaré en dernier dans `WebcamSource`, portée dans `list`).
        unsafe {
            let _ = MFShutdown();
            if self.com {
                CoUninitialize();
            }
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Énumération

/// Nom d'un sous-type vidéo (quatre caractères des formats `MFVideoFormat_*`).
fn subtype_name(g: &GUID) -> String {
    let base = g.data2 == 0x0000
        && g.data3 == 0x0010
        && g.data4 == [0x80, 0x00, 0x00, 0xaa, 0x00, 0x38, 0x9b, 0x71];
    if base {
        let b = g.data1.to_le_bytes();
        if b.iter().all(|c| c.is_ascii_graphic() || *c == b' ') {
            return String::from_utf8_lossy(&b).trim().to_string();
        }
        return format!("D3DFMT_{}", g.data1);
    }
    format!("{g:?}")
}

fn split64(v: u64) -> (u32, u32) {
    ((v >> 32) as u32, v as u32)
}

/// Type de média lu (sous-type, taille, cadence) ; champs absents à 0.
fn read_type(t: &IMFMediaType, index: u32) -> NativeMode {
    // SÛRETÉ : lectures d'attributs d'un objet COM valide (référence comptée).
    unsafe {
        let st = t.GetGUID(&MF_MT_SUBTYPE).unwrap_or_default();
        let (w, h) = split64(t.GetUINT64(&MF_MT_FRAME_SIZE).unwrap_or(0));
        let (n, d) = split64(t.GetUINT64(&MF_MT_FRAME_RATE).unwrap_or(0));
        NativeMode {
            index,
            subtype: subtype_name(&st),
            width: w,
            height: h,
            fps_num: n,
            fps_den: d,
        }
    }
}

/// Caméra énumérée (nom convivial et objet d'activation ; le lien symbolique n'est jamais lu).
struct Device {
    name: String,
    activate: IMFActivate,
}

fn devices() -> Result<Vec<Device>, String> {
    // SÛRETÉ : `MFEnumDeviceSources` rend un tableau de `n` pointeurs d'interface alloué par
    // `CoTaskMemAlloc` ; chaque élément est déplacé hors du tableau (`take`, qui laisse `None`)
    // avant la libération du tableau par `CoTaskMemFree` ; le nom convivial, alloué de même, est
    // copié puis libéré.
    unsafe {
        let mut attrs: Option<IMFAttributes> = None;
        MFCreateAttributes(&mut attrs, 1).map_err(|e| err("MFCreateAttributes", e))?;
        let attrs = attrs.ok_or("MFCreateAttributes : aucun objet")?;
        attrs
            .SetGUID(
                &MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE,
                &MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_VIDCAP_GUID,
            )
            .map_err(|e| err("attribut de source", e))?;
        let mut pp: *mut Option<IMFActivate> = std::ptr::null_mut();
        let mut n = 0u32;
        MFEnumDeviceSources(&attrs, &mut pp, &mut n).map_err(|e| err("MFEnumDeviceSources", e))?;
        let mut out = Vec::new();
        if !pp.is_null() {
            for i in 0..n as usize {
                if let Some(a) = (*pp.add(i)).take() {
                    let mut s = PWSTR::null();
                    let mut len = 0u32;
                    let name = if a
                        .GetAllocatedString(&MF_DEVSOURCE_ATTRIBUTE_FRIENDLY_NAME, &mut s, &mut len)
                        .is_ok()
                        && !s.is_null()
                    {
                        let v =
                            String::from_utf16_lossy(std::slice::from_raw_parts(s.0, len as usize));
                        CoTaskMemFree(Some(s.0 as *const _));
                        v
                    } else {
                        "(sans nom)".into()
                    };
                    out.push(Device { name, activate: a });
                }
            }
            CoTaskMemFree(Some(pp as *const _));
        }
        Ok(out)
    }
}

/// Types natifs et type courant de la source (première piste).
fn source_types(src: &IMFMediaSource) -> Result<(Vec<NativeMode>, Vec<IMFMediaType>), String> {
    // SÛRETÉ : appels COM sur des objets valides ; pointeurs de sortie locaux.
    unsafe {
        let pd = src
            .CreatePresentationDescriptor()
            .map_err(|e| err("descripteur de présentation", e))?;
        let mut sel = BOOL(0);
        let mut sd = None;
        pd.GetStreamDescriptorByIndex(0, &mut sel, &mut sd)
            .map_err(|e| err("descripteur de flux", e))?;
        let sd = sd.ok_or("aucun flux vidéo")?;
        let h = sd
            .GetMediaTypeHandler()
            .map_err(|e| err("gestionnaire de types", e))?;
        let n = h
            .GetMediaTypeCount()
            .map_err(|e| err("types de média", e))?;
        let (mut modes, mut types) = (Vec::new(), Vec::new());
        for i in 0..n {
            if let Ok(t) = h.GetMediaTypeByIndex(i) {
                modes.push(read_type(&t, i));
                types.push(t);
            }
        }
        Ok((modes, types))
    }
}

/// Type natif courant de la source (relu après configuration).
fn current_native(src: &IMFMediaSource) -> Option<NativeMode> {
    // SÛRETÉ : comme `source_types`.
    unsafe {
        let pd = src.CreatePresentationDescriptor().ok()?;
        let mut sel = BOOL(0);
        let mut sd = None;
        pd.GetStreamDescriptorByIndex(0, &mut sel, &mut sd).ok()?;
        let t = sd?.GetMediaTypeHandler().ok()?.GetCurrentMediaType().ok()?;
        Some(read_type(&t, u32::MAX))
    }
}

/// Commandes de la caméra (interfaces exposées par la source, si elle les expose) ; résolution,
/// réglage et remise en état dans le module portable `controls`.
struct Controls {
    cam: Option<IAMCameraControl>,
    amp: Option<IAMVideoProcAmp>,
}

impl Controls {
    fn of(src: &IMFMediaSource) -> Controls {
        Controls {
            cam: src.cast::<IAMCameraControl>().ok(),
            amp: src.cast::<IAMVideoProcAmp>().ok(),
        }
    }
}

// Les drapeaux « auto » et « manuel » ont les mêmes valeurs dans les deux interfaces (1 et 2) ;
// chacune garde néanmoins les siens ci-dessous.
impl CameraControls for Controls {
    fn state(&self, p: Prop) -> Result<CtlState, String> {
        let (mut min, mut max, mut step, mut def, mut caps) = (0, 0, 0, 0, 0);
        let (mut v, mut f) = (0, 0);
        let (read, auto, manual) = match p {
            Prop::Exposure | Prop::Focus => {
                let c = self
                    .cam
                    .as_ref()
                    .ok_or("interface IAMCameraControl absente")?;
                let id = if p == Prop::Exposure {
                    CameraControl_Exposure.0
                } else {
                    CameraControl_Focus.0
                };
                // SÛRETÉ : méthodes COM qui écrivent des entiers dans des variables locales.
                unsafe {
                    c.GetRange(id, &mut min, &mut max, &mut step, &mut def, &mut caps)
                        .map_err(|e| err("propriété non exposée par le pilote", e))?;
                    (
                        c.Get(id, &mut v, &mut f).is_ok(),
                        CameraControl_Flags_Auto.0,
                        CameraControl_Flags_Manual.0,
                    )
                }
            }
            Prop::Gain => {
                let a = self
                    .amp
                    .as_ref()
                    .ok_or("interface IAMVideoProcAmp absente")?;
                // SÛRETÉ : comme ci-dessus.
                unsafe {
                    a.GetRange(
                        VideoProcAmp_Gain.0,
                        &mut min,
                        &mut max,
                        &mut step,
                        &mut def,
                        &mut caps,
                    )
                    .map_err(|e| err("propriété non exposée par le pilote", e))?;
                    (
                        a.Get(VideoProcAmp_Gain.0, &mut v, &mut f).is_ok(),
                        VideoProcAmp_Flags_Auto.0,
                        VideoProcAmp_Flags_Manual.0,
                    )
                }
            }
        };
        Ok(CtlState {
            range: CtlRange {
                min,
                max,
                step,
                default: def,
                auto_possible: caps & auto != 0,
                manual_possible: caps & manual != 0,
            },
            current: read.then_some(CtlValue {
                value: v,
                auto: f & auto != 0,
            }),
        })
    }

    fn set(&self, p: Prop, v: CtlValue) -> Result<(), String> {
        match p {
            Prop::Exposure | Prop::Focus => {
                let c = self
                    .cam
                    .as_ref()
                    .ok_or("interface IAMCameraControl absente")?;
                let id = if p == Prop::Exposure {
                    CameraControl_Exposure.0
                } else {
                    CameraControl_Focus.0
                };
                let flags = if v.auto {
                    CameraControl_Flags_Auto.0
                } else {
                    CameraControl_Flags_Manual.0
                };
                // SÛRETÉ : méthode COM à arguments entiers.
                unsafe { c.Set(id, v.value, flags) }.map_err(|e| err("IAMCameraControl::Set", e))
            }
            Prop::Gain => {
                let a = self
                    .amp
                    .as_ref()
                    .ok_or("interface IAMVideoProcAmp absente")?;
                let flags = if v.auto {
                    VideoProcAmp_Flags_Auto.0
                } else {
                    VideoProcAmp_Flags_Manual.0
                };
                // SÛRETÉ : méthode COM à arguments entiers.
                unsafe { a.Set(VideoProcAmp_Gain.0, v.value, flags) }
                    .map_err(|e| err("IAMVideoProcAmp::Set", e))
            }
        }
    }
}

/// Active la caméra `d` (source Media Foundation).
fn activate(d: &Device, max_buffers: Option<u32>) -> Result<IMFMediaSource, String> {
    // SÛRETÉ : appels COM sur un objet d'activation valide.
    unsafe {
        if let Some(n) = max_buffers {
            d.activate
                .SetUINT32(&MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_VIDCAP_MAX_BUFFERS, n)
                .map_err(|e| err("MAX_BUFFERS", e))?;
        }
        d.activate.ActivateObject::<IMFMediaSource>().map_err(|e| {
            err(
                &format!(
                    "activation de « {} » (accès peut-être refusé par les réglages de \
                     confidentialité de la caméra, ou caméra occupée par une autre application)",
                    d.name
                ),
                e,
            )
        })
    }
}

fn release(d: &Device, src: &IMFMediaSource) {
    // SÛRETÉ : arrêt de la source et de l'objet d'activation, appels COM sans argument.
    unsafe {
        let _ = src.Shutdown();
        let _ = d.activate.ShutdownObject();
    }
}

/// `--list` : caméras, types natifs, commandes ; rend le relevé JSON (texte imprimé au fil).
/// `only` : seule cette caméra est activée (les autres sont nommées sans être ouvertes).
pub fn list(only: Option<&CameraSel>) -> Result<serde_json::Value, String> {
    let rt = MfRuntime::start()?;
    let out = (|| {
        let devs = devices()?;
        if devs.is_empty() {
            println!(
                "aucune caméra vue ; accès peut-être refusé par les réglages de confidentialité \
                 (Paramètres > Confidentialité et sécurité > Caméra > « Autoriser les applications \
                 de bureau à accéder à votre caméra »)"
            );
        }
        let names: Vec<String> = devs.iter().map(|d| d.name.clone()).collect();
        let keep = only.map(|s| s.pick(&names)).transpose()?;
        let mut all = Vec::new();
        for (i, d) in devs.iter().enumerate() {
            println!("[{i}] {}", d.name);
            let mut j = serde_json::json!({"rang": i, "nom": d.name});
            if keep.is_some_and(|k| k != i) {
                println!("    non activée (--camera)");
                all.push(j);
                continue;
            }
            match activate(d, None) {
                Err(e) => {
                    println!("    {e}");
                    j["erreur"] = e.into();
                }
                Ok(src) => {
                    match source_types(&src) {
                        Ok((modes, _)) => {
                            for m in &modes {
                                let note = if m.subtype_rank().is_none() {
                                    "  (non admis)"
                                } else {
                                    ""
                                };
                                println!("    type {:>3} : {}{note}", m.index, m.label());
                            }
                            j["types"] = modes
                                .iter()
                                .map(|m| serde_json::json!({"rang": m.index, "type": m.label()}))
                                .collect();
                        }
                        Err(e) => {
                            println!("    {e}");
                            j["erreur"] = e.into();
                        }
                    }
                    let c = read_all(&Controls::of(&src));
                    println!("    commandes : {c}");
                    j["commandes"] = c;
                    release(d, &src);
                }
            }
            all.push(j);
        }
        Ok::<_, String>(serde_json::Value::Array(all))
    })();
    drop(rt);
    out
}

/// Noms conviviaux des caméras, dans l'ordre de l'énumération (rang de `--camera`), SANS en
/// activer aucune : seule l'énumération Media Foundation est faite (écran Recevoir).
pub fn camera_names() -> Result<Vec<String>, String> {
    let rt = MfRuntime::start()?;
    let out = devices().map(|d| d.into_iter().map(|d| d.name).collect());
    drop(rt);
    out
}

/// Types natifs annoncés par la caméra `sel` : la caméra est ACTIVÉE (source Media Foundation)
/// le temps de lire ses types, sans flux ni image, puis arrêtée (comme `--list --camera`).
pub fn camera_modes(sel: &CameraSel) -> Result<Vec<NativeMode>, String> {
    let rt = MfRuntime::start()?;
    let out = (|| {
        let devs = devices()?;
        let names: Vec<String> = devs.iter().map(|d| d.name.clone()).collect();
        let d = &devs[sel.pick(&names)?];
        let src = activate(d, None)?;
        let modes = source_types(&src).map(|(m, _)| m);
        release(d, &src);
        modes
    })();
    drop(rt);
    out
}

// ---------------------------------------------------------------------------------------------
// Source webcam

/// Ouvre la caméra demandée ([`WebcamSource::open`]) pour la frontière [`crate::camera`].
pub fn open(req: &CaptureRequest) -> Result<Box<dyn FrameSource>, String> {
    Ok(Box::new(WebcamSource::open(req)?))
}

/// Origine des horodatages retenue.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TsOrigin {
    Device,
    Sample,
}

/// Webcam lue par le Source Reader.
pub struct WebcamSource {
    desc: SourceDesc,
    reader: IMFSourceReader,
    source: IMFMediaSource,
    device: Device,
    /// Commandes de la caméra, remises dans leur état d'avant à la fin de la réception
    /// ([`FrameSource::finish`]), sinon à la destruction de la source (garde).
    controls: ControlGuard<Controls>,
    fmt: PixelFormat,
    stride: i32,
    origin: Option<TsOrigin>,
    choice: TsChoice,
    start: Instant,
    ticks_pending: u64,
    stream_ticks: u64,
    ticks_before_first: u64,
    discontinuities: u64,
    type_changes: u64,
    bad_frames: u64,
    last_error: Option<String>,
    device_ts_seen: u64,
    samples: u64,
    // Dernier champ : arrêté après tous les objets Media Foundation ci-dessus.
    _rt: MfRuntime,
}

impl WebcamSource {
    /// Ouvre la caméra demandée et configure le Source Reader.
    pub fn open(req: &CaptureRequest) -> Result<WebcamSource, String> {
        let rt = MfRuntime::start()?;
        let mut devs = devices()?;
        if devs.is_empty() {
            return Err(
                "aucune caméra vue ; accès peut-être refusé par les réglages de \
                        confidentialité de Windows (« Autoriser les applications de bureau à \
                        accéder à votre caméra »)"
                    .into(),
            );
        }
        let names: Vec<String> = devs.iter().map(|d| d.name.clone()).collect();
        let rank = req.camera.pick(&names)?;
        let device = devs.swap_remove(rank);
        drop(devs);
        let source = activate(&device, req.max_buffers)?;
        let setup = (|| {
            let (modes, types) = source_types(&source)?;
            let (chosen, served) = choose_with_fallbacks(&modes, &req.mode, &req.mode_fallbacks)?;
            let chosen = chosen.clone();
            let native = types
                .get(modes.iter().position(|m| *m == chosen).unwrap_or(0))
                .ok_or("type natif introuvable")?
                .clone();
            // SÛRETÉ : création du Source Reader et réglage de ses types, appels COM sur des
            // objets valides.
            let reader = unsafe {
                let reader = MFCreateSourceReaderFromMediaSource(&source, None)
                    .map_err(|e| err("Source Reader", e))?;
                let _ = reader.SetStreamSelection(MF_SOURCE_READER_ALL_STREAMS.0 as u32, false);
                reader
                    .SetStreamSelection(VIDEO, true)
                    .map_err(|e| err("sélection du flux vidéo", e))?;
                reader
                    .SetCurrentMediaType(VIDEO, None, &native)
                    .map_err(|e| err(&format!("type natif {}", chosen.label()), e))?;
                reader
            };
            let (fmt, conversion) = match chosen.subtype.as_str() {
                "NV12" => (
                    PixelFormat::Nv12,
                    "aucune (NV12 natif lu tel quel)".to_string(),
                ),
                "YUY2" => (
                    PixelFormat::Yuy2,
                    "aucune (YUY2 natif lu tel quel)".to_string(),
                ),
                _ => {
                    // Le Source Reader peut satisfaire la sortie demandée en changeant de type
                    // natif (un NV12 de même taille offert par la source) au lieu d'insérer le
                    // décodeur : après chaque essai, le type natif courant est relu. Préférence :
                    // l'essai qui garde le type compressé choisi, puis celui dont le type natif
                    // relu garde la cadence choisie (jamais un YUY2 natif plus lent par
                    // défaut), puis le premier qui a réussi. YUY2 est essayé d'abord : une caméra
                    // USB 2.0 n'offre en général pas de YUY2 natif à la même cadence, le Source
                    // Reader doit alors décoder le flux choisi.
                    let set_output = |g: &GUID| -> Result<bool, String> {
                        // SÛRETÉ : le type natif choisi est reposé, puis un type partiel créé et
                        // rempli localement est proposé au Source Reader, qui insère le décodeur
                        // du système s'il en trouve un ; appels COM sur des objets valides.
                        unsafe {
                            let _ = reader.SetCurrentMediaType(VIDEO, None, &native);
                            let t = MFCreateMediaType().map_err(|e| err("type de sortie", e))?;
                            let _ = t.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video);
                            let _ = t.SetGUID(&MF_MT_SUBTYPE, g);
                            let _ = t.SetUINT64(
                                &MF_MT_FRAME_SIZE,
                                (u64::from(chosen.width) << 32) | u64::from(chosen.height),
                            );
                            let _ = t.SetUINT64(
                                &MF_MT_FRAME_RATE,
                                (u64::from(chosen.fps_num) << 32) | u64::from(chosen.fps_den),
                            );
                            Ok(reader.SetCurrentMediaType(VIDEO, None, &t).is_ok())
                        }
                    };
                    let tries = [
                        (MFVideoFormat_YUY2, PixelFormat::Yuy2),
                        (MFVideoFormat_NV12, PixelFormat::Nv12),
                    ];
                    let mut best: Option<(u8, usize)> = None;
                    let mut last_ok = None;
                    for (k, (g, _)) in tries.iter().enumerate() {
                        if !set_output(g)? {
                            continue;
                        }
                        last_ok = Some(k);
                        let n = current_native(&source);
                        let score = match &n {
                            Some(n) if n.subtype == chosen.subtype => 2,
                            Some(n) if (n.fps() - chosen.fps()).abs() <= 0.5 => 1,
                            _ => 0,
                        };
                        if best.is_none_or(|(b, _)| score > b) {
                            best = Some((score, k));
                        }
                        if score == 2 {
                            break;
                        }
                    }
                    // Le dernier essai réussi est en place ; sinon on repose le meilleur.
                    let got = match (best, last_ok) {
                        (Some((_, k)), Some(l)) if k == l => Some(tries[k].1),
                        (Some((_, k)), _) => set_output(&tries[k].0)?.then_some(tries[k].1),
                        (None, _) => None,
                    };
                    let f = got.ok_or_else(|| {
                        format!(
                            "{} : ni NV12 ni YUY2 obtenus du Source Reader (aucun décodeur du \
                             système) ; essayer --format nv12 ou --format yuy2",
                            chosen.label()
                        )
                    })?;
                    (
                        f,
                        format!(
                            "décodage {} vers {} par le Source Reader (décodeur du système)",
                            chosen.subtype,
                            f.name()
                        ),
                    )
                }
            };
            // Type de sortie effectif (dimensions et pas de ligne).
            // SÛRETÉ : lecture d'attributs d'un type rendu par le Source Reader.
            let (out_mode, stride) = unsafe {
                let t = reader
                    .GetCurrentMediaType(VIDEO)
                    .map_err(|e| err("type de sortie courant", e))?;
                (
                    read_type(&t, u32::MAX),
                    t.GetUINT32(&MF_MT_DEFAULT_STRIDE)
                        .map(|v| v as i32)
                        .unwrap_or(0),
                )
            };
            if out_mode.width < 2 || out_mode.height < 2 {
                return Err(format!(
                    "type de sortie sans dimensions : {}",
                    out_mode.label()
                ));
            }
            Ok::<_, String>((
                modes, chosen, served, reader, fmt, conversion, out_mode, stride,
            ))
        })();
        let (modes, chosen, served, reader, fmt, conversion, out_mode, stride) = match setup {
            Ok(v) => v,
            Err(e) => {
                release(&device, &source);
                return Err(e);
            }
        };
        // Commandes : relevé, réglage (jamais bloquant : un refus est publié), relevé. Le garde
        // remet chaque commande modifiée dans son état d'avant à la fin.
        let mut controls = ControlGuard::new(Controls::of(&source));
        let before = controls.read();
        let applied = controls.apply(&[
            (Prop::Exposure, req.exposure),
            (Prop::Focus, req.focus),
            (Prop::Gain, req.gain),
        ]);
        let after = controls.read();
        let native_now = current_native(&source);
        // Le Source Reader peut retenir un autre type natif que celui posé (par exemple le NV12
        // que la source offre à la même taille au lieu du MJPG suivi d'un décodeur) : la
        // conversion publiée suit le type natif relu, jamais la seule demande.
        let conversion = match &native_now {
            Some(n) if n.subtype != chosen.subtype => format!(
                "aucune dans le Source Reader : il a retenu le type natif {} de la source au lieu \
                 du {} demandé ; un type non compressé au-delà de la bande USB 2.0 de la caméra \
                 est probablement produit par le système à partir du flux compressé (HYPOTHÈSE)",
                n.label(),
                chosen.label()
            ),
            _ => conversion,
        };
        let desc = SourceDesc {
            kind: "webcam",
            capture_api: "Media Foundation, Source Reader",
            device: device.name.clone(),
            camera_id: format!("webcam:{rank}"),
            width: out_mode.width,
            height: out_mode.height,
            fps_nominal: Some(chosen.fps()).filter(|f| *f > 0.0),
            native_subtype: native_now
                .as_ref()
                .map_or_else(|| chosen.subtype.clone(), |m| m.subtype.clone()),
            output_subtype: fmt.name().into(),
            conversion,
            timestamp_origin: "décidée à la première image".into(),
            extra: serde_json::json!({
                "api": "Media Foundation, Source Reader synchrone (MFSTARTUP_NOSOCKET)",
                "types_natifs": modes.iter().map(NativeMode::label).collect::<Vec<_>>(),
                "demandes_de_type": std::iter::once(&req.mode)
                    .chain(&req.mode_fallbacks)
                    .map(|r| r.label())
                    .collect::<Vec<_>>(),
                "demande_servie": served,
                "type_natif_choisi": chosen.label(),
                "type_natif_relu_sur_la_source": native_now.as_ref().map(NativeMode::label),
                "type_de_sortie": out_mode.label(),
                "pas_de_ligne_par_defaut": stride,
                "max_buffers_demande": req.max_buffers,
                "commandes_avant": before,
                "commandes_demandees": applied,
                "commandes_relues_apres_reglage": after,
            }),
        };
        Ok(WebcamSource {
            desc,
            reader,
            source,
            device,
            controls,
            fmt,
            stride,
            origin: None,
            choice: req.timestamps,
            start: Instant::now(),
            ticks_pending: 0,
            stream_ticks: 0,
            ticks_before_first: 0,
            discontinuities: 0,
            type_changes: 0,
            bad_frames: 0,
            last_error: None,
            device_ts_seen: 0,
            samples: 0,
            _rt: rt,
        })
    }

    /// Relit le type de sortie après un changement signalé.
    fn refresh_output(&mut self) -> Result<(), String> {
        // SÛRETÉ : lecture d'attributs d'un type rendu par le Source Reader.
        let (m, stride) = unsafe {
            let t = self
                .reader
                .GetCurrentMediaType(VIDEO)
                .map_err(|e| err("type de sortie courant", e))?;
            (
                read_type(&t, u32::MAX),
                t.GetUINT32(&MF_MT_DEFAULT_STRIDE)
                    .map(|v| v as i32)
                    .unwrap_or(0),
            )
        };
        if m.width != self.desc.width || m.height != self.desc.height {
            return Err(format!(
                "le type de sortie a changé de dimensions ({}x{} vers {}x{}) : arrêt",
                self.desc.width, self.desc.height, m.width, m.height
            ));
        }
        self.stride = stride;
        Ok(())
    }

    /// Copie la luminance de l'échantillon dans `out`.
    fn copy_luma(&self, sample: &IMFSample, out: &mut Vec<u8>) -> Result<(), String> {
        let (w, h) = (self.desc.width as usize, self.desc.height as usize);
        let row = self.fmt.row_bytes(w);
        // SÛRETÉ : tampon de l'échantillon verrouillé (Lock2D ou Lock) pendant la seule copie,
        // puis déverrouillé dans tous les cas. Lock2D garantit jusqu'à Unlock2D une surface de
        // `h` rangées dont la rangée 0 commence à `p` et la rangée y à `p + y·pitch` (pas négatif
        // pour une image ascendante) ; on ne lit que `row ≤ |pitch|` octets par rangée. Lock
        // garantit jusqu'à Unlock un tampon de `len` octets ; `extract_plane` vérifie que les
        // `h` rangées y tiennent avant toute lecture.
        unsafe {
            let count = sample.GetBufferCount().map_err(|e| err("tampons", e))?;
            if count == 1 {
                let b = sample.GetBufferByIndex(0).map_err(|e| err("tampon", e))?;
                if let Ok(b2) = b.cast::<IMF2DBuffer>() {
                    let mut p: *mut u8 = std::ptr::null_mut();
                    let mut pitch = 0i32;
                    if b2.Lock2D(&mut p, &mut pitch).is_ok() {
                        let r = if p.is_null() || (pitch.unsigned_abs() as usize) < row {
                            Err(format!("surface 2D invalide (pas {pitch}, {row} attendus)"))
                        } else {
                            extract_rows(
                                self.fmt,
                                w,
                                h,
                                |y| {
                                    std::slice::from_raw_parts(
                                        p.offset(y as isize * pitch as isize),
                                        row,
                                    )
                                },
                                out,
                            )
                        };
                        let _ = b2.Unlock2D();
                        return r;
                    }
                }
            }
            let b = sample
                .ConvertToContiguousBuffer()
                .map_err(|e| err("tampon contigu", e))?;
            let mut p: *mut u8 = std::ptr::null_mut();
            let mut len = 0u32;
            b.Lock(&mut p, None, Some(&mut len))
                .map_err(|e| err("verrou du tampon", e))?;
            let r = if p.is_null() {
                Err("tampon nul".to_string())
            } else {
                let data = std::slice::from_raw_parts(p, len as usize);
                let stride = if self.stride.unsigned_abs() as usize >= row {
                    self.stride.unsigned_abs() as usize
                } else {
                    row
                };
                if self.stride < 0 {
                    // Image ascendante : rangée 0 de l'image en dernier dans le tampon.
                    if data.len() < h * stride {
                        Err(format!("tampon de {} octets, {} attendus", len, h * stride))
                    } else {
                        extract_rows(
                            self.fmt,
                            w,
                            h,
                            |y| &data[(h - 1 - y) * stride..(h - 1 - y) * stride + row],
                            out,
                        )
                    }
                } else {
                    extract_plane(self.fmt, data, w, h, stride, out)
                }
            };
            let _ = b.Unlock();
            r
        }
    }
}

impl FrameSource for WebcamSource {
    fn desc(&self) -> &SourceDesc {
        &self.desc
    }

    fn next_frame(
        &mut self,
        luma: &mut Vec<u8>,
        stop: &AtomicBool,
    ) -> Result<Option<FrameMeta>, String> {
        loop {
            if stop.load(Ordering::Acquire) {
                return Ok(None);
            }
            let (mut idx, mut flags, mut ts) = (0u32, 0u32, 0i64);
            let mut sample: Option<IMFSample> = None;
            // SÛRETÉ : lecture synchrone ; toutes les sorties sont des variables locales.
            unsafe {
                self.reader.ReadSample(
                    VIDEO,
                    0,
                    Some(&mut idx),
                    Some(&mut flags),
                    Some(&mut ts),
                    Some(&mut sample),
                )
            }
            .map_err(|e| err("ReadSample", e))?;
            let arrival = Instant::now();
            if flags & MF_SOURCE_READERF_ERROR.0 as u32 != 0 {
                return Err("ReadSample : erreur du flux (caméra débranchée ?)".into());
            }
            if flags & MF_SOURCE_READERF_STREAMTICK.0 as u32 != 0 {
                // Avant la première image, un « tick » marque le démarrage du flux, pas une perte.
                if self.samples == 0 {
                    self.ticks_before_first += 1;
                } else {
                    self.stream_ticks += 1;
                    self.ticks_pending += 1;
                }
            }
            if flags & MF_SOURCE_READERF_CURRENTMEDIATYPECHANGED.0 as u32 != 0 {
                self.type_changes += 1;
                self.refresh_output()?;
            }
            if flags & MF_SOURCE_READERF_ENDOFSTREAM.0 as u32 != 0 {
                return Ok(None);
            }
            let Some(sample) = sample else { continue };
            self.samples += 1;
            // SÛRETÉ : lectures d'attributs d'un échantillon valide.
            let (dev, disc) = unsafe {
                (
                    sample
                        .GetUINT64(&MFSampleExtension_DeviceTimestamp)
                        .ok()
                        .map(|v| (v as i64).saturating_mul(100)),
                    sample
                        .GetUINT32(&MFSampleExtension_Discontinuity)
                        .is_ok_and(|v| v != 0),
                )
            };
            if dev.is_some() {
                self.device_ts_seen += 1;
            }
            if disc && self.samples > 1 {
                self.discontinuities += 1;
                self.ticks_pending += 1;
            }
            let origin = *self.origin.get_or_insert(match self.choice {
                TsChoice::Device => TsOrigin::Device,
                TsChoice::Sample => TsOrigin::Sample,
                TsChoice::Auto if dev.is_some() => TsOrigin::Device,
                TsChoice::Auto => TsOrigin::Sample,
            });
            let sample_ns = ts.saturating_mul(100);
            if let Err(e) = self.copy_luma(&sample, luma) {
                self.bad_frames += 1;
                self.last_error = Some(e);
                continue;
            }
            let gaps = std::mem::take(&mut self.ticks_pending);
            let host_latency = match (dev, qpc_ns()) {
                (Some(d), Some(q)) => Some(q - d),
                _ => None,
            };
            return Ok(Some(FrameMeta {
                source_ts_ns: match origin {
                    TsOrigin::Device => dev,
                    TsOrigin::Sample => Some(sample_ns),
                },
                sample_time_ns: Some(sample_ns),
                arrival_ns: arrival.duration_since(self.start).as_nanos() as i64,
                host_latency_ns: host_latency,
                signalled_gaps: gaps,
                frame_number: None,
                declared_dropped: None,
            }));
        }
    }

    fn finish(&mut self) -> serde_json::Value {
        // Commandes relues pendant la réception, puis remises dans leur état d'avant.
        let at_end = self.controls.read();
        let restored = self.controls.restore();
        let after_restore = self.controls.read();
        let origin = match self.origin {
            Some(TsOrigin::Device) => "MFSampleExtension_DeviceTimestamp (pilote, QPC)",
            Some(TsOrigin::Sample) => "temps d'échantillon du Source Reader (repli)",
            None => "aucune image",
        };
        self.desc.timestamp_origin = origin.into();
        serde_json::json!({
            "origine_horodatage": origin,
            "echantillons": self.samples,
            "echantillons_avec_horodatage_pilote": self.device_ts_seen,
            "streamtick": self.stream_ticks,
            "streamtick_avant_la_premiere_image": self.ticks_before_first,
            "discontinuites": self.discontinuities,
            "changements_de_type": self.type_changes,
            "images_illisibles": self.bad_frames,
            "derniere_erreur_image": self.last_error,
            "commandes_relues_a_la_fin": at_end,
            "commandes_retablies": restored,
            "commandes_relues_apres_retablissement": after_restore,
        })
    }
}

impl Drop for WebcamSource {
    fn drop(&mut self) {
        // Remise en état AVANT l'arrêt de la source (sans effet si `finish` l'a déjà faite) :
        // erreur avant le bilan, panique, abandon de la source.
        let _ = self.controls.restore();
        release(&self.device, &self.source);
    }
}
