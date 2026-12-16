//! Liaison JNI d'ÉMISSION à paquet neutre (étape MIG-10e, ADR 0018 § 10) : fonctions
//! `Java_com_vorqalux_sdk_internal_TxNative_*` de la classe interne du SDK Kotlin
//! (`com.vorqalux.sdk.internal.TxNative`), dans la même bibliothèque `vorqalux_tx` que l'interface
//! C et sur la MÊME couche de poignées : chaque fonction convertit ses arguments Java et appelle le
//! cœur ([`crate::sender`]). Mêmes règles que la liaison de réception : aucune exception Java
//! (codes de la table unique, `null` pour une chaîne, dernier code et dernier message du fil),
//! garde anti-panique, seul accès mémoire brut l'écriture dans le `ByteBuffer` DIRECT de l'hôte
//! pendant `nativeStage`, aucun `JNI_OnLoad`, aucun symbole commun avec `vorqalux_rx` ; les
//! symboles de l'ABI JNI 2 (`libvq_ffi_tx.so`) ne changent pas.

#![allow(unsafe_code)]

use jni::errors::ErrorPolicy;
use jni::objects::{JByteArray, JByteBuffer, JClass, JLongArray, JString};
use jni::sys::{jdouble, jint, jlong};
use jni::{jni_sig, jni_str, Env, EnvUnowned};
use vq_abi::status::*;
use vq_capi::Fail;

use crate::sender::{self as core, ABI, ABI_MAJOR, ABI_MINOR};
use crate::types::{VqtxPrepared, VQTX_STAGE_STOPPED};

/// Erreur des fermetures JNI : une [`Fail`] du cœur ou une erreur de `jni` (argument refusé).
pub struct JniFail(Fail);

impl From<Fail> for JniFail {
    fn from(e: Fail) -> JniFail {
        JniFail(e)
    }
}

impl From<jni::errors::Error> for JniFail {
    fn from(e: jni::errors::Error) -> JniFail {
        JniFail(Fail::arg(format!("JNI : {e}")))
    }
}

/// Valeur rendue à Java pour un code d'erreur.
pub trait StatusValue: Default {
    /// Valeur du code `s`.
    fn of_status(s: i32) -> Self;
}

impl StatusValue for jint {
    fn of_status(s: i32) -> jint {
        s
    }
}

impl StatusValue for jlong {
    fn of_status(s: i32) -> jlong {
        jlong::from(s)
    }
}

impl StatusValue for JString<'_> {
    fn of_status(_: i32) -> Self {
        JString::default()
    }
}

/// Politique d'erreur : jamais d'exception ; code négatif ou `null`, dernier code et dernier
/// message du fil renseignés.
pub struct Status;

fn record(f: Fail) -> i32 {
    vq_abi::set_last_status(f.status);
    vq_abi::set_last_error(f.message);
    f.status
}

impl<T: StatusValue> ErrorPolicy<T, JniFail> for Status {
    type Captures<'unowned_env_local: 'native_method, 'native_method> = ();

    fn on_error<'unowned_env_local: 'native_method, 'native_method>(
        env: &mut Env<'unowned_env_local>,
        _cap: &mut (),
        err: JniFail,
    ) -> jni::errors::Result<T> {
        if env.exception_check() {
            env.exception_clear();
        }
        Ok(T::of_status(record(err.0)))
    }

    fn on_panic<'unowned_env_local: 'native_method, 'native_method>(
        env: &mut Env<'unowned_env_local>,
        _cap: &mut (),
        payload: Box<dyn std::any::Any + Send + 'static>,
    ) -> jni::errors::Result<T> {
        let text =
            vq_abi::panic_text(payload.as_ref()).unwrap_or_else(|| vq_abi::NON_TEXT_PANIC.into());
        std::mem::forget(payload);
        if env.exception_check() {
            env.exception_clear();
        }
        Ok(T::of_status(record(Fail::new(
            VQ_E_INTERNAL,
            format!("[INTERNAL] panique rattrapée : {text}"),
        ))))
    }
}

type R<T> = Result<T, JniFail>;

fn begin() {
    vq_abi::set_last_status(VQ_OK);
}

fn string(env: &Env<'_>, s: &JString<'_>, what: &str) -> R<String> {
    if s.is_null() {
        return Err(Fail::arg(format!("{what} est null")).into());
    }
    Ok(s.try_to_string(env)?)
}

fn opt_string(env: &Env<'_>, s: &JString<'_>) -> R<String> {
    if s.is_null() {
        return Ok(String::new());
    }
    Ok(s.try_to_string(env)?)
}

fn handle(h: jlong) -> u64 {
    u64::try_from(h).unwrap_or(0)
}

fn put_bytes(env: &Env<'_>, out: &JByteArray<'_>, bytes: &[u8], what: &str) -> R<()> {
    if out.is_null() || out.len(env)? < bytes.len() {
        return Err(Fail::arg(format!(
            "{what} : tableau de {} octets attendu",
            bytes.len()
        ))
        .into());
    }
    let signed: Vec<i8> = bytes.iter().map(|&b| b as i8).collect();
    out.set_region(env, 0, &signed)?;
    Ok(())
}

fn put_longs(env: &Env<'_>, out: &JLongArray<'_>, v: &[i64], what: &str) -> R<()> {
    if out.is_null() || out.len(env)? < v.len() {
        return Err(Fail::arg(format!("{what} : tableau de {} entiers attendu", v.len())).into());
    }
    out.set_region(env, 0, v)?;
    Ok(())
}

fn jstr<'l>(env: &mut Env<'l>, s: &str) -> R<JString<'l>> {
    Ok(JString::from_str(env, s)?)
}

fn dims(v: jint, what: &str) -> R<u32> {
    Ok(u32::try_from(v).map_err(|_| Fail::arg(format!("{what} négatif")))?)
}

/// Fichier préparé : `numbers` = taille, nombre de chunks, durée (ms) ; `sha256`, `sessionId` :
/// 32 octets.
fn put_prepared(
    env: &Env<'_>,
    p: &VqtxPrepared,
    numbers: &JLongArray<'_>,
    sha256: &JByteArray<'_>,
    session_id: &JByteArray<'_>,
) -> R<()> {
    put_longs(
        env,
        numbers,
        &[
            p.file_size as i64,
            i64::from(p.chunk_count),
            p.prepare_ms as i64,
        ],
        "numbers",
    )?;
    put_bytes(env, sha256, &p.file_sha256, "sha256")?;
    put_bytes(env, session_id, &p.session_id, "sessionId")
}

// ---------------------------------------------------------------------- version, erreurs, horloge

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_vorqalux_sdk_internal_TxNative_nativeAbiVersion<'l>(
    _env: EnvUnowned<'l>,
    _class: JClass<'l>,
) -> jint {
    ABI as jint
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_vorqalux_sdk_internal_TxNative_nativeCheckAbi<'l>(
    mut env: EnvUnowned<'l>,
    _class: JClass<'l>,
    major: jint,
    min_minor: jint,
) -> jint {
    env.with_env(|_env| -> R<jint> {
        begin();
        let ok = match (u32::try_from(major), u32::try_from(min_minor)) {
            (Ok(a), Ok(b)) => vq_capi::abi_accepts(a, b, ABI_MAJOR, ABI_MINOR),
            _ => false,
        };
        if ok {
            Ok(VQ_OK)
        } else {
            Err(Fail::new(
                VQ_E_ABI_MISMATCH,
                format!("[ABI_MISMATCH] bibliothèque {ABI_MAJOR}.{ABI_MINOR}, demandé {major}.{min_minor} au moins"),
            )
            .into())
        }
    })
    .resolve::<Status>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_vorqalux_sdk_internal_TxNative_nativeLastStatus<'l>(
    _env: EnvUnowned<'l>,
    _class: JClass<'l>,
) -> jint {
    vq_abi::last_status()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_vorqalux_sdk_internal_TxNative_nativeLastError<'l>(
    mut env: EnvUnowned<'l>,
    _class: JClass<'l>,
) -> JString<'l> {
    env.with_env(|env| -> R<JString<'l>> { jstr(env, &vq_abi::last_error()) })
        .resolve::<Status>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_vorqalux_sdk_internal_TxNative_nativeEngineInfoJson<'l>(
    mut env: EnvUnowned<'l>,
    _class: JClass<'l>,
) -> JString<'l> {
    env.with_env(|env| -> R<JString<'l>> {
        begin();
        jstr(env, &core::engine_info_json())
    })
    .resolve::<Status>()
}

/// Ancre l'horloge (`System.nanoTime()` sous Android) : `VQ_OK`, ou `VQ_NO_EVENT` si déjà ancrée.
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_vorqalux_sdk_internal_TxNative_nativeSetClockAnchor<'l>(
    mut env: EnvUnowned<'l>,
    _class: JClass<'l>,
    host_now_ns: jlong,
) -> jint {
    env.with_env(|_env| -> R<jint> {
        begin();
        let ns = u64::try_from(host_now_ns).map_err(|_| Fail::arg("instant négatif"))?;
        Ok(if core::set_clock_anchor(ns) {
            VQ_OK
        } else {
            VQ_NO_EVENT
        })
    })
    .resolve::<Status>()
}

// ---------------------------------------------------------------------- cycle de vie

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_vorqalux_sdk_internal_TxNative_nativeCreate<'l>(
    mut env: EnvUnowned<'l>,
    _class: JClass<'l>,
) -> jlong {
    env.with_env(|_env| -> R<jlong> {
        begin();
        Ok(core::create()? as jlong)
    })
    .resolve::<Status>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_vorqalux_sdk_internal_TxNative_nativeDestroy<'l>(
    mut env: EnvUnowned<'l>,
    _class: JClass<'l>,
    h: jlong,
) -> jint {
    env.with_env(|_env| -> R<jint> {
        begin();
        core::destroy(handle(h))?;
        Ok(VQ_OK)
    })
    .resolve::<Status>()
}

// ---------------------------------------------------------------------- préparation

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_vorqalux_sdk_internal_TxNative_nativePrepareFile<'l>(
    mut env: EnvUnowned<'l>,
    _class: JClass<'l>,
    h: jlong,
    path: JString<'l>,
    numbers: JLongArray<'l>,
    sha256: JByteArray<'l>,
    session_id: JByteArray<'l>,
) -> jint {
    env.with_env(|env| -> R<jint> {
        begin();
        let p = string(env, &path, "path")?;
        let info = core::with(handle(h), |tx| tx.prepare_file(&p))?;
        put_prepared(env, &info, &numbers, &sha256, &session_id)?;
        Ok(VQ_OK)
    })
    .resolve::<Status>()
}

#[unsafe(no_mangle)]
#[allow(clippy::too_many_arguments)]
pub extern "system" fn Java_com_vorqalux_sdk_internal_TxNative_nativePrepareBytes<'l>(
    mut env: EnvUnowned<'l>,
    _class: JClass<'l>,
    h: jlong,
    name: JString<'l>,
    data: JByteArray<'l>,
    numbers: JLongArray<'l>,
    sha256: JByteArray<'l>,
    session_id: JByteArray<'l>,
) -> jint {
    env.with_env(|env| -> R<jint> {
        begin();
        let n = string(env, &name, "name")?;
        if data.is_null() {
            return Err(Fail::arg("data est null").into());
        }
        let len = data.len(env)?;
        let mut signed = vec![0i8; len];
        data.get_region(env, 0, &mut signed)?;
        let bytes: Vec<u8> = signed.into_iter().map(|b| b as u8).collect();
        let info = core::with(handle(h), |tx| tx.prepare_bytes(&n, &bytes))?;
        put_prepared(env, &info, &numbers, &sha256, &session_id)?;
        Ok(VQ_OK)
    })
    .resolve::<Status>()
}

/// Progression de la préparation : `out` = octets lus, total.
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_vorqalux_sdk_internal_TxNative_nativePrepareProgress<'l>(
    mut env: EnvUnowned<'l>,
    _class: JClass<'l>,
    h: jlong,
    out: JLongArray<'l>,
) -> jint {
    env.with_env(|env| -> R<jint> {
        begin();
        let (d, t) = core::with(handle(h), |tx| Ok(tx.progress()))?;
        put_longs(env, &out, &[d as i64, t as i64], "out")?;
        Ok(VQ_OK)
    })
    .resolve::<Status>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_vorqalux_sdk_internal_TxNative_nativeCancel<'l>(
    mut env: EnvUnowned<'l>,
    _class: JClass<'l>,
    h: jlong,
) -> jint {
    env.with_env(|_env| -> R<jint> {
        begin();
        core::with(handle(h), |tx| {
            tx.cancel();
            Ok(())
        })?;
        Ok(VQ_OK)
    })
    .resolve::<Status>()
}

// ---------------------------------------------------------------------- zone, démarrage

#[unsafe(no_mangle)]
#[allow(clippy::too_many_arguments)]
pub extern "system" fn Java_com_vorqalux_sdk_internal_TxNative_nativePreviewJson<'l>(
    mut env: EnvUnowned<'l>,
    _class: JClass<'l>,
    settings_json: JString<'l>,
    width: jint,
    height: jint,
    refresh_hz: jdouble,
    mode_hz: jdouble,
    label: JString<'l>,
) -> JString<'l> {
    env.with_env(|env| -> R<JString<'l>> {
        begin();
        let settings = opt_string(env, &settings_json)?;
        let label = opt_string(env, &label)?;
        let screen = core::screen_json(
            dims(width, "width")?,
            dims(height, "height")?,
            refresh_hz,
            mode_hz,
            &label,
        )?;
        let s = core::preview_json(&settings, &screen)?;
        jstr(env, &s)
    })
    .resolve::<Status>()
}

/// Démarrage : `out` = largeur et hauteur de la trame, origine x et y, tenue, module.
#[unsafe(no_mangle)]
#[allow(clippy::too_many_arguments)]
pub extern "system" fn Java_com_vorqalux_sdk_internal_TxNative_nativeStart<'l>(
    mut env: EnvUnowned<'l>,
    _class: JClass<'l>,
    h: jlong,
    settings_json: JString<'l>,
    width: jint,
    height: jint,
    refresh_hz: jdouble,
    mode_hz: jdouble,
    label: JString<'l>,
    txlog_path: JString<'l>,
    out: JLongArray<'l>,
) -> jint {
    env.with_env(|env| -> R<jint> {
        begin();
        let settings = opt_string(env, &settings_json)?;
        let label = opt_string(env, &label)?;
        let log = opt_string(env, &txlog_path)?;
        let screen = core::screen_json(
            dims(width, "width")?,
            dims(height, "height")?,
            refresh_hz,
            mode_hz,
            &label,
        )?;
        let i = core::with(handle(h), |tx| {
            tx.start(
                &settings,
                &screen,
                (!log.is_empty()).then_some(log.as_str()),
            )
        })?;
        put_longs(
            env,
            &out,
            &[
                i64::from(i.frame_width),
                i64::from(i.frame_height),
                i64::from(i.origin_x),
                i64::from(i.origin_y),
                i64::from(i.hold),
                i64::from(i.module),
            ],
            "out",
        )?;
        Ok(VQ_OK)
    })
    .resolve::<Status>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_vorqalux_sdk_internal_TxNative_nativeStartJson<'l>(
    mut env: EnvUnowned<'l>,
    _class: JClass<'l>,
    h: jlong,
) -> JString<'l> {
    env.with_env(|env| -> R<JString<'l>> {
        begin();
        let s = core::with(handle(h), |tx| tx.start_json())?;
        jstr(env, &s)
    })
    .resolve::<Status>()
}

// ---------------------------------------------------------------------- boucle de présentation

/// Écrit l'état suivant dans le `ByteBuffer` DIRECT `dst` (`VQ_PIXEL_Y8` ou `VQ_PIXEL_RGBA8`) ;
/// rend l'issue `VQTX_STAGE_*` (≥ 0) ou un code négatif.
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_vorqalux_sdk_internal_TxNative_nativeStage<'l>(
    mut env: EnvUnowned<'l>,
    _class: JClass<'l>,
    h: jlong,
    dst: JByteBuffer<'l>,
    pixel_format: jint,
    timeout_ms: jint,
) -> jint {
    env.with_env(|env| -> R<jint> {
        begin();
        let tx = core::get(handle(h))?;
        // Arrêt déjà demandé : on ne touche pas au tampon.
        if tx.halted() {
            return Ok(VQTX_STAGE_STOPPED as jint);
        }
        if dst.is_null() {
            return Err(Fail::arg("dst est null").into());
        }
        // Un tampon en lecture seule (vue `asReadOnlyBuffer`, fichier projeté en lecture) n'est
        // jamais écrit : GetDirectBufferAddress en rend aussi l'adresse (relecture MIG-10, B1).
        if env
            .call_method(&dst, jni_str!("isReadOnly"), jni_sig!("()Z"), &[])?
            .z()?
        {
            return Err(Fail::arg("dst est en lecture seule").into());
        }
        let addr = env
            .get_direct_buffer_address(&dst)
            .map_err(|_| Fail::arg("dst n'est pas un ByteBuffer direct"))?;
        let capacity = env.get_direct_buffer_capacity(&dst)?;
        if addr.is_null() || capacity > isize::MAX as usize {
            return Err(Fail::arg("adresse ou capacité du tampon invalide").into());
        }
        let fmt = u32::try_from(pixel_format).unwrap_or(0);
        let timeout = u32::try_from(timeout_ms).unwrap_or(0);
        let mut copied = Ok(());
        let o = core::with(handle(h), |tx| {
            tx.stage(capacity, fmt, timeout, |state| {
                // SAFETY : `addr` est l'adresse de base d'un ByteBuffer direct vivant, inscriptible
                // (contrôlé ci-dessus), de `capacity` octets ; la référence locale `dst` garde
                // l'objet Java vivant pendant l'appel ; `state.len()` ≤ `capacity` (contrôlé par
                // `stage`) ; copie par pointeur brut, aucune référence Rust sur cette mémoire.
                copied = unsafe { vq_capi::write_bytes(addr, capacity, state) };
            })
        })?;
        copied?;
        Ok(o as jint)
    })
    .resolve::<Status>()
}

/// Rend 1 si l'image réservée devient montrable, 0 sinon, ou un code négatif.
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_vorqalux_sdk_internal_TxNative_nativeCommit<'l>(
    mut env: EnvUnowned<'l>,
    _class: JClass<'l>,
    h: jlong,
) -> jint {
    env.with_env(|_env| -> R<jint> {
        begin();
        Ok(core::with(handle(h), |tx| tx.commit())? as jint)
    })
    .resolve::<Status>()
}

/// Un rafraîchissement : décision `VQTX_VSYNC_*` (≥ 0) ou code négatif.
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_vorqalux_sdk_internal_TxNative_nativeOnVsync<'l>(
    mut env: EnvUnowned<'l>,
    _class: JClass<'l>,
    h: jlong,
    t_ns: jlong,
) -> jint {
    env.with_env(|_env| -> R<jint> {
        begin();
        let t = u64::try_from(t_ns).map_err(|_| Fail::arg("instant négatif"))?;
        Ok(core::with(handle(h), |tx| tx.on_vsync(t))? as jint)
    })
    .resolve::<Status>()
}

/// Arrêt immédiat, depuis tout fil.
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_vorqalux_sdk_internal_TxNative_nativeHalt<'l>(
    mut env: EnvUnowned<'l>,
    _class: JClass<'l>,
    h: jlong,
) -> jint {
    env.with_env(|_env| -> R<jint> {
        begin();
        core::halt(handle(h))?;
        Ok(VQ_OK)
    })
    .resolve::<Status>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_vorqalux_sdk_internal_TxNative_nativeFinishJson<'l>(
    mut env: EnvUnowned<'l>,
    _class: JClass<'l>,
    h: jlong,
    stopped_by: JString<'l>,
) -> JString<'l> {
    env.with_env(|env| -> R<JString<'l>> {
        begin();
        let by = opt_string(env, &stopped_by)?;
        let s = core::with(handle(h), |tx| tx.finish_json(&by))?;
        jstr(env, &s)
    })
    .resolve::<Status>()
}
