//! Fonctions JNI de `com.vorqalux.receiver.core.NativeCore` (méthodes statiques :
//! `@JvmStatic external fun` dans un `object` Kotlin ; voir `crates/ffi/kotlin/NativeCore.kt`).
//!
//! Règles :
//! * chaque fonction passe par `EnvUnowned::with_env`, qui enveloppe le corps dans
//!   `catch_unwind` : aucune panique ne traverse la frontière ; une erreur ou une panique
//!   devient une exception Java ([`ThrowJava`]) ou, pour `nativeProcessFrame` appelée à chaque
//!   image, un code de retour négatif ([`ReturnCode`]) ;
//! * les handles sont des identifiants opaques résolus par [`crate::registry`], jamais des
//!   pointeurs ;
//! * le seul accès mémoire brut est la lecture du `ByteBuffer` direct du plan Y, pendant
//!   l'appel uniquement (voir la justification au point d'utilisation) : `nativeProcessFrame`
//!   (P0), `nativeFastSubmitFrame` (profil rapide FF1, ABI 2) et `nativeFastSubmitFrameSource`
//!   (sources multiples, ABI 2.1).
//!
//! `unsafe` n'est autorisé que dans ce module (`#[unsafe(no_mangle)]` des symboles exportés, la
//! vue sur le tampon direct et, en fin de module, les deux appels système de l'épinglage des fils
//! du pipeline FF1 : `sched_setaffinity` et `sched_getcpu`, sans enveloppe sûre dans `std`,
//! appelés par le code sûr de [`crate::affinity`]). Seule exception antérieure : la lecture du
//! temps CPU du processus dans `sysprobe` (`clock_gettime`, avant le lot L8).

#![allow(unsafe_code)]

use std::path::PathBuf;

use jni::errors::ErrorPolicy;
use jni::objects::{JByteBuffer, JClass, JString};
use jni::strings::JNIString;
use jni::sys::{jboolean, jint, jlong};
use jni::{jni_str, Env, EnvUnowned};

use crate::registry;
use crate::session::fast::{FastFrame, FastSession};
use crate::session::{
    self, codes, delete_session, FfiError, FrameInput, JavaException, NativeSession,
};
use vq_rx::multi::ObservationMeta;

impl From<jni::errors::Error> for FfiError {
    fn from(e: jni::errors::Error) -> FfiError {
        FfiError::Jni(e.to_string())
    }
}

/// Politique d'erreur : lève l'exception Java correspondant à l'erreur (message préfixé par
/// son code stable) et rend la valeur par défaut (0, `null`, `false`).
pub struct ThrowJava;

fn throw(env: &mut Env<'_>, kind: JavaException, msg: &str) {
    let class = match kind {
        JavaException::IllegalArgument => jni_str!("java/lang/IllegalArgumentException"),
        JavaException::IllegalState => jni_str!("java/lang/IllegalStateException"),
        JavaException::Io => jni_str!("java/io/IOException"),
        JavaException::Runtime => jni_str!("java/lang/RuntimeException"),
    };
    // `throw_new` rend Err(JavaException) une fois l'exception posée : c'est l'effet voulu.
    let _ = env.throw_new(class, JNIString::new(msg));
}

impl<T: Default> ErrorPolicy<T, FfiError> for ThrowJava {
    type Captures<'unowned_env_local: 'native_method, 'native_method> = ();

    fn on_error<'unowned_env_local: 'native_method, 'native_method>(
        env: &mut Env<'unowned_env_local>,
        _cap: &mut (),
        err: FfiError,
    ) -> jni::errors::Result<T> {
        if !env.exception_check() {
            throw(env, err.java_exception(), &err.to_string());
        }
        Ok(T::default())
    }

    fn on_panic<'unowned_env_local: 'native_method, 'native_method>(
        env: &mut Env<'unowned_env_local>,
        _cap: &mut (),
        payload: Box<dyn std::any::Any + Send + 'static>,
    ) -> jni::errors::Result<T> {
        let msg = format!(
            "[INTERNAL] panique native rattrapée : {}",
            session::error::panic_message(payload.as_ref())
        );
        // La charge peut elle-même paniquer en étant libérée : on la laisse fuir plutôt.
        std::mem::forget(payload);
        if !env.exception_check() {
            throw(env, JavaException::Runtime, &msg);
        }
        Ok(T::default())
    }
}

/// Politique de `nativeProcessFrame` : jamais d'exception, un code négatif (voir
/// [`codes`]). Une exception JNI éventuellement pendante est effacée.
pub struct ReturnCode;

impl ErrorPolicy<jint, FfiError> for ReturnCode {
    type Captures<'unowned_env_local: 'native_method, 'native_method> = ();

    fn on_error<'unowned_env_local: 'native_method, 'native_method>(
        env: &mut Env<'unowned_env_local>,
        _cap: &mut (),
        err: FfiError,
    ) -> jni::errors::Result<jint> {
        if env.exception_check() {
            env.exception_clear();
        }
        Ok(match err {
            FfiError::InvalidHandle => codes::E_INVALID_HANDLE,
            FfiError::InvalidArgument(_) | FfiError::Jni(_) => codes::E_INVALID_ARGUMENT,
            FfiError::Closed => codes::E_CLOSED,
            _ => codes::E_INTERNAL,
        })
    }

    fn on_panic<'unowned_env_local: 'native_method, 'native_method>(
        env: &mut Env<'unowned_env_local>,
        _cap: &mut (),
        payload: Box<dyn std::any::Any + Send + 'static>,
    ) -> jni::errors::Result<jint> {
        std::mem::forget(payload);
        if env.exception_check() {
            env.exception_clear();
        }
        Ok(codes::E_INTERNAL)
    }
}

/// Chaîne Java non nulle.
fn arg_string(env: &Env<'_>, s: &JString<'_>, name: &str) -> Result<String, FfiError> {
    if s.is_null() {
        return Err(FfiError::InvalidArgument(format!("{name} est null")));
    }
    Ok(s.try_to_string(env)?)
}

fn arg_u32(v: jint, name: &str) -> Result<u32, FfiError> {
    u32::try_from(v).map_err(|_| FfiError::InvalidArgument(format!("{name} négatif : {v}")))
}

/// Valeur facultative : négative = inconnue.
fn opt_u64(v: jlong) -> Option<u64> {
    u64::try_from(v).ok()
}

fn opt_u32(v: jint) -> Option<u32> {
    u32::try_from(v).ok()
}

/// Valeur signée facultative : négative = inconnue.
fn opt_i64(v: jlong) -> Option<i64> {
    (v >= 0).then_some(v)
}

/// Vue en lecture seule du `ByteBuffer` DIRECT d'un plan Y (profil rapide), valable pendant
/// l'appel JNI seulement.
fn direct_plane<'b>(env: &Env<'_>, y_plane: &'b JByteBuffer<'_>) -> Result<&'b [u8], FfiError> {
    if y_plane.is_null() {
        return Err(FfiError::InvalidArgument("yPlane est null".into()));
    }
    // Tampon non direct : GetDirectBufferAddress rend NULL, converti en erreur par jni.
    let addr = env
        .get_direct_buffer_address(y_plane)
        .map_err(|_| FfiError::InvalidArgument("yPlane n'est pas un ByteBuffer direct".into()))?;
    let capacity = env.get_direct_buffer_capacity(y_plane)?;
    if addr.is_null() {
        return Err(FfiError::InvalidArgument("adresse du tampon nulle".into()));
    }
    if capacity > isize::MAX as usize {
        return Err(FfiError::InvalidArgument(
            "capacité du tampon aberrante".into(),
        ));
    }
    // SAFETY : mêmes garanties que dans `nativeProcessFrame` : `addr` est l'adresse de base
    // d'un ByteBuffer direct vivant de `capacity` octets, gardé vivant par la référence locale
    // `y_plane` (empruntée pour `'b`, qui ne dépasse pas l'appel JNI) ; le contrat des fonctions
    // de soumission impose de ne fermer l'`Image` qu'après le retour. La tranche est en lecture
    // seule et n'est jamais conservée : `FastSession::submit_source` copie le plan Y dans un
    // tampon du pipeline avant de rendre la main. Alignement de `u8` : 1.
    Ok(unsafe { std::slice::from_raw_parts(addr as *const u8, capacity) })
}

// ---------------------------------------------------------------------- cycle de vie

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_vorqalux_receiver_core_NativeCore_nativeVersion<'l>(
    mut env: EnvUnowned<'l>,
    _class: JClass<'l>,
) -> JString<'l> {
    env.with_env(|env| -> Result<JString<'l>, FfiError> {
        Ok(JString::from_str(env, session::version_json())?)
    })
    .resolve::<ThrowJava>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_vorqalux_receiver_core_NativeCore_nativeCreate<'l>(
    mut env: EnvUnowned<'l>,
    _class: JClass<'l>,
    store_dir: JString<'l>,
    config_json: JString<'l>,
) -> jlong {
    env.with_env(|env| -> Result<jlong, FfiError> {
        let store = PathBuf::from(arg_string(env, &store_dir, "storeDir")?);
        let config = if config_json.is_null() {
            String::new()
        } else {
            config_json.try_to_string(env)?
        };
        let session = NativeSession::create(&store, &config)?;
        Ok(registry::insert(session))
    })
    .resolve::<ThrowJava>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_vorqalux_receiver_core_NativeCore_nativeDestroy<'l>(
    mut env: EnvUnowned<'l>,
    _class: JClass<'l>,
    handle: jlong,
) {
    env.with_env(|_env| -> Result<(), FfiError> {
        registry::destroy(handle);
        Ok(())
    })
    .resolve::<ThrowJava>()
}

// ---------------------------------------------------------------------- images

#[unsafe(no_mangle)]
#[allow(clippy::too_many_arguments)]
pub extern "system" fn Java_com_vorqalux_receiver_core_NativeCore_nativeProcessFrame<'l>(
    mut env: EnvUnowned<'l>,
    _class: JClass<'l>,
    handle: jlong,
    y_plane: JByteBuffer<'l>,
    width: jint,
    height: jint,
    row_stride: jint,
    pixel_stride: jint,
    rotation_deg: jint,
    timestamp_ns: jlong,
    exposure_ns: jlong,
    iso: jint,
    frame_duration_ns: jlong,
    readout_skew_ns: jlong,
) -> jint {
    env.with_env(|env| -> Result<jint, FfiError> {
        let session = registry::get(handle)?;
        if y_plane.is_null() {
            return Err(FfiError::InvalidArgument("yPlane est null".into()));
        }
        let input = FrameInput {
            width: arg_u32(width, "width")?,
            height: arg_u32(height, "height")?,
            row_stride: arg_u32(row_stride, "rowStride")?,
            pixel_stride: arg_u32(pixel_stride, "pixelStride")?,
            rotation_deg: u16::try_from(rotation_deg)
                .map_err(|_| FfiError::InvalidArgument(format!("rotation {rotation_deg}")))?,
            timestamp_ns: opt_u64(timestamp_ns),
            exposure_ns: opt_u64(exposure_ns),
            iso: opt_u32(iso),
            frame_duration_ns: opt_u64(frame_duration_ns),
            readout_skew_ns: opt_u64(readout_skew_ns),
        };
        // Tampon non direct : GetDirectBufferAddress rend NULL, converti en erreur par jni.
        let addr = env.get_direct_buffer_address(&y_plane).map_err(|_| {
            FfiError::InvalidArgument("yPlane n'est pas un ByteBuffer direct".into())
        })?;
        let capacity = env.get_direct_buffer_capacity(&y_plane)?;
        if addr.is_null() {
            return Err(FfiError::InvalidArgument("adresse du tampon nulle".into()));
        }
        if capacity > isize::MAX as usize {
            return Err(FfiError::InvalidArgument(
                "capacité du tampon aberrante".into(),
            ));
        }
        // SAFETY : `addr` est l'adresse de base d'un ByteBuffer direct vivant de `capacity`
        // octets (GetDirectBufferAddress/GetDirectBufferCapacity). La référence locale
        // `y_plane` garde l'objet Java vivant pendant tout l'appel, et le contrat de
        // `nativeProcessFrame` impose à l'appelant de ne fermer l'`Image` (qui possède la
        // mémoire) qu'après le retour. La tranche est en lecture seule, n'est jamais conservée
        // au-delà de cet appel (`process_frame` ne garde aucune référence : le démodulateur
        // n'a pas de durée de vie liée à l'entrée), et l'alignement de `u8` est 1.
        let plane: &[u8] = unsafe { std::slice::from_raw_parts(addr as *const u8, capacity) };
        Ok(session.process_frame(plane, &input))
    })
    .resolve::<ReturnCode>()
}

// ---------------------------------------------------------------------- état

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_vorqalux_receiver_core_NativeCore_nativeSnapshotJson<'l>(
    mut env: EnvUnowned<'l>,
    _class: JClass<'l>,
    handle: jlong,
) -> JString<'l> {
    env.with_env(|env| -> Result<JString<'l>, FfiError> {
        let json = registry::get(handle)?.snapshot_json()?;
        Ok(JString::from_str(env, json)?)
    })
    .resolve::<ThrowJava>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_vorqalux_receiver_core_NativeCore_nativeConfirm<'l>(
    mut env: EnvUnowned<'l>,
    _class: JClass<'l>,
    handle: jlong,
    manifest_id_hex: JString<'l>,
) {
    env.with_env(|env| -> Result<(), FfiError> {
        let id = arg_string(env, &manifest_id_hex, "manifestIdHex")?;
        registry::get(handle)?.confirm(&id)
    })
    .resolve::<ThrowJava>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_vorqalux_receiver_core_NativeCore_nativeReject<'l>(
    mut env: EnvUnowned<'l>,
    _class: JClass<'l>,
    handle: jlong,
    manifest_id_hex: JString<'l>,
) {
    env.with_env(|env| -> Result<(), FfiError> {
        let id = arg_string(env, &manifest_id_hex, "manifestIdHex")?;
        registry::get(handle)?.reject(&id)
    })
    .resolve::<ThrowJava>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_vorqalux_receiver_core_NativeCore_nativeResumeSession<'l>(
    mut env: EnvUnowned<'l>,
    _class: JClass<'l>,
    handle: jlong,
    manifest_id_hex: JString<'l>,
) {
    env.with_env(|env| -> Result<(), FfiError> {
        let id = arg_string(env, &manifest_id_hex, "manifestIdHex")?;
        registry::get(handle)?.resume_session(&id)
    })
    .resolve::<ThrowJava>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_vorqalux_receiver_core_NativeCore_nativePause<'l>(
    mut env: EnvUnowned<'l>,
    _class: JClass<'l>,
    handle: jlong,
) {
    env.with_env(|_env| -> Result<(), FfiError> { registry::get(handle)?.pause() })
        .resolve::<ThrowJava>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_vorqalux_receiver_core_NativeCore_nativeResume<'l>(
    mut env: EnvUnowned<'l>,
    _class: JClass<'l>,
    handle: jlong,
) {
    env.with_env(|_env| -> Result<(), FfiError> { registry::get(handle)?.resume() })
        .resolve::<ThrowJava>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_vorqalux_receiver_core_NativeCore_nativeFlush<'l>(
    mut env: EnvUnowned<'l>,
    _class: JClass<'l>,
    handle: jlong,
) {
    env.with_env(|_env| -> Result<(), FfiError> { registry::get(handle)?.flush() })
        .resolve::<ThrowJava>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_vorqalux_receiver_core_NativeCore_nativeFinalize<'l>(
    mut env: EnvUnowned<'l>,
    _class: JClass<'l>,
    handle: jlong,
) -> JString<'l> {
    env.with_env(|env| -> Result<JString<'l>, FfiError> {
        let json = registry::get(handle)?.finalize_json()?;
        Ok(JString::from_str(env, json)?)
    })
    .resolve::<ThrowJava>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_vorqalux_receiver_core_NativeCore_nativeSetThermalStatus<'l>(
    mut env: EnvUnowned<'l>,
    _class: JClass<'l>,
    handle: jlong,
    status: jint,
) {
    env.with_env(|_env| -> Result<(), FfiError> {
        registry::get(handle)?.set_thermal_status(status)
    })
    .resolve::<ThrowJava>()
}

// ---------------------------------------------------------------------- traces

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_vorqalux_receiver_core_NativeCore_nativeStartTrace<'l>(
    mut env: EnvUnowned<'l>,
    _class: JClass<'l>,
    handle: jlong,
    path: JString<'l>,
) {
    env.with_env(|env| -> Result<(), FfiError> {
        let p = PathBuf::from(arg_string(env, &path, "path")?);
        registry::get(handle)?.start_trace(&p)
    })
    .resolve::<ThrowJava>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_vorqalux_receiver_core_NativeCore_nativeStopTrace<'l>(
    mut env: EnvUnowned<'l>,
    _class: JClass<'l>,
    handle: jlong,
) {
    env.with_env(|_env| -> Result<(), FfiError> { registry::get(handle)?.stop_trace() })
        .resolve::<ThrowJava>()
}

// ---------------------------------------------------------------------- images de diagnostic

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_vorqalux_receiver_core_NativeCore_nativeStartFrameDump<'l>(
    mut env: EnvUnowned<'l>,
    _class: JClass<'l>,
    handle: jlong,
    dir: JString<'l>,
    every_n: jint,
    max_frames: jint,
    max_bytes: jlong,
) {
    env.with_env(|env| -> Result<(), FfiError> {
        let d = PathBuf::from(arg_string(env, &dir, "dir")?);
        let every_n = arg_u32(every_n, "everyN")?;
        let max_frames = arg_u32(max_frames, "maxFrames")?;
        let max_bytes = u64::try_from(max_bytes)
            .map_err(|_| FfiError::InvalidArgument(format!("maxBytes négatif : {max_bytes}")))?;
        registry::get(handle)?.start_frame_dump(&d, every_n, max_frames, max_bytes)
    })
    .resolve::<ThrowJava>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_vorqalux_receiver_core_NativeCore_nativeStopFrameDump<'l>(
    mut env: EnvUnowned<'l>,
    _class: JClass<'l>,
    handle: jlong,
) {
    env.with_env(|_env| -> Result<(), FfiError> { registry::get(handle)?.stop_frame_dump() })
        .resolve::<ThrowJava>()
}

// ---------------------------------------------------------------------- magasin

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_vorqalux_receiver_core_NativeCore_nativeListSessionsJson<'l>(
    mut env: EnvUnowned<'l>,
    _class: JClass<'l>,
    store_dir: JString<'l>,
) -> JString<'l> {
    env.with_env(|env| -> Result<JString<'l>, FfiError> {
        let store = PathBuf::from(arg_string(env, &store_dir, "storeDir")?);
        let json = session::list_sessions_json(&store)?;
        Ok(JString::from_str(env, json)?)
    })
    .resolve::<ThrowJava>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_vorqalux_receiver_core_NativeCore_nativeDeleteSession<'l>(
    mut env: EnvUnowned<'l>,
    _class: JClass<'l>,
    store_dir: JString<'l>,
    manifest_id_hex: JString<'l>,
) -> jboolean {
    env.with_env(|env| -> Result<jboolean, FfiError> {
        let store = PathBuf::from(arg_string(env, &store_dir, "storeDir")?);
        let id = arg_string(env, &manifest_id_hex, "manifestIdHex")?;
        delete_session(&store, id.trim())
    })
    .resolve::<ThrowJava>()
}

// ---------------------------------------------------------------------- profil rapide FF1 (ABI 2)
//
// Session rapide (`session::fast::FastSession`, lot L8) : mêmes règles que ci-dessus. Les
// handles rapides et P0 partagent la numérotation ; un handle de l'autre sorte est refusé comme
// un handle inconnu.

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_vorqalux_receiver_core_NativeCore_nativeFastCreate<'l>(
    mut env: EnvUnowned<'l>,
    _class: JClass<'l>,
    store_dir: JString<'l>,
    config_json: JString<'l>,
) -> jlong {
    env.with_env(|env| -> Result<jlong, FfiError> {
        let store = PathBuf::from(arg_string(env, &store_dir, "storeDir")?);
        let config = if config_json.is_null() {
            String::new()
        } else {
            config_json.try_to_string(env)?
        };
        let session = FastSession::create(&store, &config)?;
        Ok(registry::insert_fast(session))
    })
    .resolve::<ThrowJava>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_vorqalux_receiver_core_NativeCore_nativeFastDestroy<'l>(
    mut env: EnvUnowned<'l>,
    _class: JClass<'l>,
    handle: jlong,
) {
    env.with_env(|_env| -> Result<(), FfiError> {
        registry::destroy_fast(handle);
        Ok(())
    })
    .resolve::<ThrowJava>()
}

#[unsafe(no_mangle)]
#[allow(clippy::too_many_arguments)]
pub extern "system" fn Java_com_vorqalux_receiver_core_NativeCore_nativeFastSubmitFrame<'l>(
    mut env: EnvUnowned<'l>,
    _class: JClass<'l>,
    handle: jlong,
    y_plane: JByteBuffer<'l>,
    width: jint,
    height: jint,
    row_stride: jint,
    pixel_stride: jint,
    timestamp_ns: jlong,
    frame_number: jlong,
    dropped_before: jint,
) -> jint {
    env.with_env(|env| -> Result<jint, FfiError> {
        let session = registry::get_fast(handle)?;
        if y_plane.is_null() {
            return Err(FfiError::InvalidArgument("yPlane est null".into()));
        }
        let (width, height) = (arg_u32(width, "width")?, arg_u32(height, "height")?);
        let row_stride = arg_u32(row_stride, "rowStride")?;
        let pixel_stride = arg_u32(pixel_stride, "pixelStride")?;
        // Tampon non direct : GetDirectBufferAddress rend NULL, converti en erreur par jni.
        let addr = env.get_direct_buffer_address(&y_plane).map_err(|_| {
            FfiError::InvalidArgument("yPlane n'est pas un ByteBuffer direct".into())
        })?;
        let capacity = env.get_direct_buffer_capacity(&y_plane)?;
        if addr.is_null() {
            return Err(FfiError::InvalidArgument("adresse du tampon nulle".into()));
        }
        if capacity > isize::MAX as usize {
            return Err(FfiError::InvalidArgument(
                "capacité du tampon aberrante".into(),
            ));
        }
        // SAFETY : mêmes garanties que dans `nativeProcessFrame` : `addr` est l'adresse de base
        // d'un ByteBuffer direct vivant de `capacity` octets, gardé vivant par la référence
        // locale `y_plane` pendant tout l'appel ; le contrat de `nativeFastSubmitFrame` impose
        // de ne fermer l'`Image` qu'après le retour. La tranche est en lecture seule et n'est
        // jamais conservée : `FastSession::submit` copie le plan Y dans un tampon du pipeline
        // avant de rendre la main. Alignement de `u8` : 1.
        let plane: &[u8] = unsafe { std::slice::from_raw_parts(addr as *const u8, capacity) };
        let frame = FastFrame {
            luma: plane,
            width,
            height,
            row_stride,
            pixel_stride,
            timestamp_ns: (timestamp_ns >= 0).then_some(timestamp_ns),
            frame_number: opt_u64(frame_number),
            dropped_before: u64::try_from(dropped_before).ok(),
        };
        Ok(session.submit(&frame).code())
    })
    .resolve::<ReturnCode>()
}

/// Image d'une source (sources multiples EXPÉRIMENTALES, ABI 2.1) : métadonnées par image en
/// arguments numériques (négatif = inconnu), aucune allocation. `capture_number` (numéro d'image
/// de la caméra) sert à compter les pertes caméra de la source ; un changement de `generation`
/// (session de capture rouverte) fait repartir sa numérotation sans perte inventée.
#[unsafe(no_mangle)]
#[allow(clippy::too_many_arguments)]
pub extern "system" fn Java_com_vorqalux_receiver_core_NativeCore_nativeFastSubmitFrameSource<
    'l,
>(
    mut env: EnvUnowned<'l>,
    _class: JClass<'l>,
    handle: jlong,
    source_index: jint,
    y_plane: JByteBuffer<'l>,
    width: jint,
    height: jint,
    row_stride: jint,
    pixel_stride: jint,
    timestamp_ns: jlong,
    exposure_ns: jlong,
    iso: jint,
    rolling_shutter_skew_ns: jlong,
    capture_number: jlong,
    generation: jint,
) -> jint {
    env.with_env(|env| -> Result<jint, FfiError> {
        let session = registry::get_fast(handle)?;
        let index = arg_u32(source_index, "sourceIndex")?;
        let plane = direct_plane(env, &y_plane)?;
        let frame = FastFrame {
            luma: plane,
            width: arg_u32(width, "width")?,
            height: arg_u32(height, "height")?,
            row_stride: arg_u32(row_stride, "rowStride")?,
            pixel_stride: arg_u32(pixel_stride, "pixelStride")?,
            timestamp_ns: opt_i64(timestamp_ns),
            frame_number: opt_u64(capture_number),
            dropped_before: None,
        };
        let meta = ObservationMeta {
            generation: opt_u32(generation).map(u64::from),
            capture_number: opt_u64(capture_number),
            timestamp_ns: opt_i64(timestamp_ns),
            exposure_ns: opt_i64(exposure_ns),
            iso: opt_u32(iso),
            rolling_shutter_skew_ns: opt_i64(rolling_shutter_skew_ns),
            ..ObservationMeta::default()
        };
        Ok(session.submit_source(index, &frame, &meta).code())
    })
    .resolve::<ReturnCode>()
}

/// Déclare une source (JSON de `session::fast::SourceSpec`) et démarre son pipeline si besoin.
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_vorqalux_receiver_core_NativeCore_nativeFastDeclareSource<'l>(
    mut env: EnvUnowned<'l>,
    _class: JClass<'l>,
    handle: jlong,
    source_index: jint,
    source_json: JString<'l>,
) {
    env.with_env(|env| -> Result<(), FfiError> {
        let index = arg_u32(source_index, "sourceIndex")?;
        let json = if source_json.is_null() {
            String::new()
        } else {
            source_json.try_to_string(env)?
        };
        registry::get_fast(handle)?.declare_source(index, &json)
    })
    .resolve::<ThrowJava>()
}

/// Arrête une source (pipeline vidé, états ingérés, rien de perdu).
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_vorqalux_receiver_core_NativeCore_nativeFastStopSource<'l>(
    mut env: EnvUnowned<'l>,
    _class: JClass<'l>,
    handle: jlong,
    source_index: jint,
) {
    env.with_env(|_env| -> Result<(), FfiError> {
        let index = arg_u32(source_index, "sourceIndex")?;
        registry::get_fast(handle)?.stop_source(index)
    })
    .resolve::<ThrowJava>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_vorqalux_receiver_core_NativeCore_nativeFastSnapshotJson<'l>(
    mut env: EnvUnowned<'l>,
    _class: JClass<'l>,
    handle: jlong,
) -> JString<'l> {
    env.with_env(|env| -> Result<JString<'l>, FfiError> {
        let json = registry::get_fast(handle)?.snapshot_json()?;
        Ok(JString::from_str(env, json)?)
    })
    .resolve::<ThrowJava>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_vorqalux_receiver_core_NativeCore_nativeFastConfirm<'l>(
    mut env: EnvUnowned<'l>,
    _class: JClass<'l>,
    handle: jlong,
    manifest_id_hex: JString<'l>,
) {
    env.with_env(|env| -> Result<(), FfiError> {
        let id = arg_string(env, &manifest_id_hex, "manifestIdHex")?;
        registry::get_fast(handle)?.confirm(&id)
    })
    .resolve::<ThrowJava>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_vorqalux_receiver_core_NativeCore_nativeFastPause<'l>(
    mut env: EnvUnowned<'l>,
    _class: JClass<'l>,
    handle: jlong,
) {
    env.with_env(|_env| -> Result<(), FfiError> { registry::get_fast(handle)?.pause() })
        .resolve::<ThrowJava>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_vorqalux_receiver_core_NativeCore_nativeFastResume<'l>(
    mut env: EnvUnowned<'l>,
    _class: JClass<'l>,
    handle: jlong,
) {
    env.with_env(|_env| -> Result<(), FfiError> { registry::get_fast(handle)?.resume() })
        .resolve::<ThrowJava>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_vorqalux_receiver_core_NativeCore_nativeFastFinalize<'l>(
    mut env: EnvUnowned<'l>,
    _class: JClass<'l>,
    handle: jlong,
) -> JString<'l> {
    env.with_env(|env| -> Result<JString<'l>, FfiError> {
        let json = registry::get_fast(handle)?.finalize_json()?;
        Ok(JString::from_str(env, json)?)
    })
    .resolve::<ThrowJava>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_vorqalux_receiver_core_NativeCore_nativeFastSetDeviceState<'l>(
    mut env: EnvUnowned<'l>,
    _class: JClass<'l>,
    handle: jlong,
    device_json: JString<'l>,
) {
    env.with_env(|env| -> Result<(), FfiError> {
        let json = arg_string(env, &device_json, "deviceJson")?;
        registry::get_fast(handle)?.set_device_state(&json)
    })
    .resolve::<ThrowJava>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_vorqalux_receiver_core_NativeCore_nativeFastStartTrace<'l>(
    mut env: EnvUnowned<'l>,
    _class: JClass<'l>,
    handle: jlong,
    path: JString<'l>,
) {
    env.with_env(|env| -> Result<(), FfiError> {
        let p = PathBuf::from(arg_string(env, &path, "path")?);
        registry::get_fast(handle)?.start_trace(&p)
    })
    .resolve::<ThrowJava>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_vorqalux_receiver_core_NativeCore_nativeFastStopTrace<'l>(
    mut env: EnvUnowned<'l>,
    _class: JClass<'l>,
    handle: jlong,
) {
    env.with_env(|_env| -> Result<(), FfiError> { registry::get_fast(handle)?.stop_trace() })
        .resolve::<ThrowJava>()
}

// ---------------------------------------------------------------------------- appels système

/// Masque d'affinité de `sched_setaffinity` : 1024 cœurs (`cpu_set_t` de bionic et de glibc en
/// 64 bits : 16 mots de 64 bits).
pub(crate) type CpuMask = [u64; 16];

/// Épingle le fil appelant sur les cœurs du masque `set` (appelé seulement par
/// [`crate::affinity::pin_current_thread`], qui construit et vérifie le masque en code sûr).
#[cfg(all(
    any(target_os = "android", target_os = "linux"),
    target_pointer_width = "64"
))]
pub(crate) fn sys_pin_current_thread(set: &CpuMask) -> std::io::Result<()> {
    // SAFETY : `set` est un tableau de 16 mots de 64 bits entièrement initialisé, de même taille
    // et d'alignement au moins égal à celui de `cpu_set_t` en 64 bits (bionic et glibc : 1024
    // bits, mots `unsigned long`) ; il est emprunté pendant tout l'appel ; pid 0 vise le seul fil
    // appelant ; le noyau ne lit que la taille annoncée et ne retient pas le pointeur. Un code
    // non nul signale le refus (errno relu aussitôt).
    let r = unsafe {
        libc::sched_setaffinity(
            0,
            std::mem::size_of_val(set),
            set.as_ptr().cast::<libc::cpu_set_t>(),
        )
    };
    if r == 0 {
        Ok(())
    } else {
        Err(std::io::Error::last_os_error())
    }
}

/// Cœur logique sur lequel tourne le fil appelant (`sched_getcpu`), `None` en cas d'échec.
#[cfg(any(target_os = "android", target_os = "linux"))]
pub(crate) fn sys_current_cpu() -> Option<usize> {
    // SAFETY : appel sans argument ni pointeur ; rend -1 en cas d'erreur.
    let c = unsafe { libc::sched_getcpu() };
    usize::try_from(c).ok()
}
