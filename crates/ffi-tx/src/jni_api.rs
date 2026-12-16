//! Fonctions JNI de `com.vorqalux.receiver.tx.TxNative` (méthodes statiques : `@JvmStatic
//! external fun` dans un `object` Kotlin ; contrat : `apps/android/app/src/main/java/com/vorqalux/
//! receiver/tx/TxNative.kt`). Couche MINCE au-dessus du cœur [`crate::engine::TxEngine`] : chaque
//! fonction résout la poignée, convertit ses arguments et appelle une seule méthode du cœur.
//!
//! Règles (celles du pont de réception `crates/ffi/src/jni_api.rs`) :
//! * chaque fonction passe par `EnvUnowned::with_env`, qui enveloppe le corps dans
//!   `catch_unwind` : aucune panique ne traverse la frontière ; une erreur ou une panique devient
//!   une exception Java ([`ThrowJava`]) ou, pour les quatre appels de la boucle de présentation
//!   (`nativeStage`, `nativeCommit`, `nativeOnVsync`, `nativeStop`), un code de retour négatif
//!   ([`ReturnCode`]) ;
//! * les poignées sont des identifiants opaques résolus par [`crate::registry`], jamais des
//!   pointeurs ;
//! * le seul accès mémoire brut est l'écriture dans le `ByteBuffer` DIRECT de l'hôte pendant
//!   `nativeStage` (justification au point d'utilisation).
//!
//! `unsafe` n'est permis dans `vq-ffi-tx` que dans ce module (`#[unsafe(no_mangle)]` des
//! symboles exportés et la vue sur le tampon direct) ; les autres modules portent
//! `#![forbid(unsafe_code)]`. Seuls les symboles `Java_com_vorqalux_receiver_tx_TxNative_*` sont
//! exportés : aucun symbole commun avec `libvq_ffi.so` (SDK_ARCHITECTURE.md § 15).

#![allow(unsafe_code)]

use std::path::PathBuf;
use std::time::Duration;

use jni::errors::ErrorPolicy;
use jni::objects::{JByteBuffer, JClass, JString};
use jni::strings::JNIString;
use jni::sys::{jint, jlong};
use jni::{jni_str, Env, EnvUnowned};

use crate::engine::{PixelFormat, Stage, TxEngine, Vsync, ANDROID_PLATFORM};
use crate::error::{panic_message, JavaException, TxCoreError};
use crate::registry;

/// Version de l'interface JNI d'émission (EXPÉRIMENTALE ; changera avec l'ABI 3, MIG-10).
/// 2 (2026-12-13) : `nativePreview` ajouté ; la zone donnée à `nativeStart` est la zone
/// disponible, la trame est décidée par la règle partagée (`fit` dans les JSON).
pub const TX_ABI_VERSION: u32 = 2;

/// Codes de `nativeStage`.
pub mod stage {
    /// Aucun état prêt (rien n'est écrit).
    pub const NOT_READY: i32 = 0;
    /// Un état a été écrit dans le tampon.
    pub const STAGED: i32 = 1;
    /// Production finie.
    pub const ENDED: i32 = 2;
    /// Émission arrêtée : rien n'est écrit.
    pub const STOPPED: i32 = 3;
    /// Un état attend déjà d'être montré.
    pub const BUSY: i32 = 4;
}

/// Codes de `nativeOnVsync`.
pub mod vsync {
    /// Garder l'image affichée.
    pub const KEEP: i32 = 0;
    /// Afficher l'image en attente.
    pub const SHOW: i32 = 1;
    /// Production finie, dernier état tenu.
    pub const FINISHED: i32 = 2;
    /// Émission arrêtée.
    pub const STOPPED: i32 = 3;
    /// Garder l'image affichée, état prolongé faute d'état prêt.
    pub const UNDERFLOW: i32 = 4;
    /// Rien n'a encore été écrit.
    pub const NOT_STARTED: i32 = 5;
}

/// Codes d'erreur des appels de la boucle de présentation (négatifs).
pub mod codes {
    /// Poignée inconnue.
    pub const E_INVALID_HANDLE: i32 = -1;
    /// Argument refusé (tampon trop petit, non direct, format inconnu).
    pub const E_INVALID_ARGUMENT: i32 = -2;
    /// Appel hors de l'ordre prévu.
    pub const E_INVALID_STATE: i32 = -3;
    /// Erreur de l'émission (pré-calcul arrêté en erreur).
    pub const E_EMISSION: i32 = -4;
    /// Erreur interne ou panique rattrapée.
    pub const E_INTERNAL: i32 = -9;
}

/// Erreur des fermetures JNI (étape MIG-10b) : une [`TxCoreError`] du cœur, ou une erreur de
/// `jni` convertie en `TxCoreError::InvalidArgument` (même texte qu'avant). `EnvUnowned::with_env`
/// exige `From<jni::errors::Error>` du type d'erreur de la fermeture ; depuis que `TxCoreError`
/// vit dans la façade `vorqalux-tx` (qui ne dépend pas de `jni`), la règle des implémentations
/// orphelines interdit de l'écrire pour `TxCoreError` ici : cette enveloppe locale la porte, comme
/// `JniError` de la liaison de réception. Mêmes exceptions, mêmes messages et mêmes codes que
/// lorsque les fermetures rendaient `TxCoreError`.
pub struct JniError(TxCoreError);

/// Erreur `jni` vue comme une erreur du cœur (conversion d'avant MIG-10b, inchangée).
fn jni_error(e: jni::errors::Error) -> TxCoreError {
    TxCoreError::InvalidArgument(format!("JNI : {e}"))
}

impl From<jni::errors::Error> for JniError {
    fn from(e: jni::errors::Error) -> JniError {
        JniError(jni_error(e))
    }
}

impl From<TxCoreError> for JniError {
    fn from(e: TxCoreError) -> JniError {
        JniError(e)
    }
}

/// Politique d'erreur : lève l'exception Java correspondant à l'erreur (message préfixé par son
/// code stable) et rend la valeur par défaut (0, `null`).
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

impl<T: Default> ErrorPolicy<T, JniError> for ThrowJava {
    type Captures<'unowned_env_local: 'native_method, 'native_method> = ();

    fn on_error<'unowned_env_local: 'native_method, 'native_method>(
        env: &mut Env<'unowned_env_local>,
        _cap: &mut (),
        err: JniError,
    ) -> jni::errors::Result<T> {
        let err = err.0;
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
            panic_message(payload.as_ref())
        );
        // La charge peut elle-même paniquer en étant libérée : on la laisse fuir plutôt.
        std::mem::forget(payload);
        if !env.exception_check() {
            throw(env, JavaException::Runtime, &msg);
        }
        Ok(T::default())
    }
}

/// Politique de la boucle de présentation : jamais d'exception, un code négatif ([`codes`]).
/// Une exception JNI éventuellement pendante est effacée.
pub struct ReturnCode;

/// Code négatif d'une erreur.
pub fn error_code(err: &TxCoreError) -> i32 {
    match err {
        TxCoreError::InvalidHandle => codes::E_INVALID_HANDLE,
        TxCoreError::InvalidArgument(_) => codes::E_INVALID_ARGUMENT,
        TxCoreError::InvalidState(_) | TxCoreError::Cancelled => codes::E_INVALID_STATE,
        TxCoreError::Emission(_) | TxCoreError::Io(_) => codes::E_EMISSION,
        TxCoreError::Internal(_) => codes::E_INTERNAL,
    }
}

impl ErrorPolicy<jint, JniError> for ReturnCode {
    type Captures<'unowned_env_local: 'native_method, 'native_method> = ();

    fn on_error<'unowned_env_local: 'native_method, 'native_method>(
        env: &mut Env<'unowned_env_local>,
        _cap: &mut (),
        err: JniError,
    ) -> jni::errors::Result<jint> {
        if env.exception_check() {
            env.exception_clear();
        }
        Ok(error_code(&err.0))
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
fn arg_string(env: &Env<'_>, s: &JString<'_>, name: &str) -> Result<String, JniError> {
    if s.is_null() {
        return Err(TxCoreError::InvalidArgument(format!("{name} est null")).into());
    }
    Ok(s.try_to_string(env)?)
}

/// Chaîne Java facultative (`null` : absente).
fn opt_string(env: &Env<'_>, s: &JString<'_>) -> Result<Option<String>, JniError> {
    if s.is_null() {
        return Ok(None);
    }
    Ok(Some(s.try_to_string(env)?))
}

fn to_json<T: serde::Serialize>(v: &T) -> Result<String, TxCoreError> {
    serde_json::to_string(v).map_err(|e| TxCoreError::Internal(format!("JSON : {e}")))
}

// ---------------------------------------------------------------------- version, horloge

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_vorqalux_receiver_tx_TxNative_nativeVersion<'l>(
    mut env: EnvUnowned<'l>,
    _class: JClass<'l>,
) -> JString<'l> {
    env.with_env(|env| -> Result<JString<'l>, JniError> {
        Ok(JString::from_str(env, crate::version_json())?)
    })
    .resolve::<ThrowJava>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_vorqalux_receiver_tx_TxNative_nativeSetClockAnchor<'l>(
    mut env: EnvUnowned<'l>,
    _class: JClass<'l>,
    host_nano_time: jlong,
) {
    env.with_env(|_env| -> Result<(), JniError> {
        let ns = u64::try_from(host_nano_time).map_err(|_| {
            TxCoreError::InvalidArgument(format!("instant négatif : {host_nano_time}"))
        })?;
        // Déjà ancrée : la première ancre reste (même horloge monotone).
        let _ = crate::engine::set_clock_anchor(ns);
        Ok(())
    })
    .resolve::<ThrowJava>()
}

// ---------------------------------------------------------------------- cycle de vie

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_vorqalux_receiver_tx_TxNative_nativeCreate<'l>(
    mut env: EnvUnowned<'l>,
    _class: JClass<'l>,
) -> jlong {
    env.with_env(|_env| -> Result<jlong, JniError> {
        Ok(registry::insert(TxEngine::new(ANDROID_PLATFORM)))
    })
    .resolve::<ThrowJava>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_vorqalux_receiver_tx_TxNative_nativeDestroy<'l>(
    mut env: EnvUnowned<'l>,
    _class: JClass<'l>,
    handle: jlong,
) {
    env.with_env(|_env| -> Result<(), JniError> {
        registry::destroy(handle);
        Ok(())
    })
    .resolve::<ThrowJava>()
}

// ---------------------------------------------------------------------- préparation

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_vorqalux_receiver_tx_TxNative_nativePrepareFile<'l>(
    mut env: EnvUnowned<'l>,
    _class: JClass<'l>,
    handle: jlong,
    path: JString<'l>,
) -> JString<'l> {
    env.with_env(|env| -> Result<JString<'l>, JniError> {
        let p = PathBuf::from(arg_string(env, &path, "path")?);
        let info = registry::get(handle)?.prepare_file(&p)?;
        Ok(JString::from_str(env, to_json(&info)?)?)
    })
    .resolve::<ThrowJava>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_vorqalux_receiver_tx_TxNative_nativeProgressJson<'l>(
    mut env: EnvUnowned<'l>,
    _class: JClass<'l>,
    handle: jlong,
) -> JString<'l> {
    env.with_env(|env| -> Result<JString<'l>, JniError> {
        let (done, total) = registry::get(handle)?.progress();
        let json = serde_json::json!({"done": done, "total": total}).to_string();
        Ok(JString::from_str(env, json)?)
    })
    .resolve::<ThrowJava>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_vorqalux_receiver_tx_TxNative_nativeCancel<'l>(
    mut env: EnvUnowned<'l>,
    _class: JClass<'l>,
    handle: jlong,
) {
    env.with_env(|_env| -> Result<(), JniError> {
        registry::get(handle)?.cancel();
        Ok(())
    })
    .resolve::<ThrowJava>()
}

// ---------------------------------------------------------------------- prévisualisation

/// Trame qui serait émise dans une zone (JSON de `PreviewInfo` : `ok`, `error`, `fit`), sans
/// poignée, sans préparation ni émission : règle partagée de la façade (`fit_surface`). Un refus
/// (réglages, zone trop petite) est une réponse `ok: false`, pas une exception ; seules une
/// chaîne `screenJson` nulle ou une panique lèvent une exception. Appel court (calcul pur).
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_vorqalux_receiver_tx_TxNative_nativePreview<'l>(
    mut env: EnvUnowned<'l>,
    _class: JClass<'l>,
    settings_json: JString<'l>,
    screen_json: JString<'l>,
) -> JString<'l> {
    env.with_env(|env| -> Result<JString<'l>, JniError> {
        let settings = opt_string(env, &settings_json)?.unwrap_or_default();
        let screen = arg_string(env, &screen_json, "screenJson")?;
        let info = crate::engine::preview(&settings, &screen);
        Ok(JString::from_str(env, to_json(&info)?)?)
    })
    .resolve::<ThrowJava>()
}

// ---------------------------------------------------------------------- émission

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_vorqalux_receiver_tx_TxNative_nativeStart<'l>(
    mut env: EnvUnowned<'l>,
    _class: JClass<'l>,
    handle: jlong,
    settings_json: JString<'l>,
    screen_json: JString<'l>,
    txlog_path: JString<'l>,
) -> JString<'l> {
    env.with_env(|env| -> Result<JString<'l>, JniError> {
        let settings = opt_string(env, &settings_json)?.unwrap_or_default();
        let screen = arg_string(env, &screen_json, "screenJson")?;
        let txlog = opt_string(env, &txlog_path)?.map(PathBuf::from);
        let info = registry::get(handle)?.start(&settings, &screen, txlog)?;
        Ok(JString::from_str(env, to_json(&info)?)?)
    })
    .resolve::<ThrowJava>()
}

/// Écrit l'état suivant dans le `ByteBuffer` DIRECT `dst` (format 1 = luminance, 4 = RGBA) ;
/// `timeout_ms` > 0 : attente bornée (amorçage), sinon sans attente. L'état est RÉSERVÉ : il ne
/// sera montré qu'après `nativeCommit`, que l'hôte appelle quand il a copié `dst` dans son image
/// d'affichage. Rend un code de [`stage`] ou un code négatif de [`codes`]. Contrat : l'hôte
/// n'accède pas à `dst` pendant l'appel ; le verrou natif n'est pas tenu pendant l'attente ni la
/// copie (la boucle de présentation n'attend jamais).
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_vorqalux_receiver_tx_TxNative_nativeStage<'l>(
    mut env: EnvUnowned<'l>,
    _class: JClass<'l>,
    handle: jlong,
    dst: JByteBuffer<'l>,
    pixel_format: jint,
    timeout_ms: jlong,
) -> jint {
    env.with_env(|env| -> Result<jint, JniError> {
        let engine = registry::get(handle)?;
        let fmt = PixelFormat::from_code(pixel_format).ok_or_else(|| {
            TxCoreError::InvalidArgument(format!("format de pixel inconnu : {pixel_format}"))
        })?;
        let timeout = u64::try_from(timeout_ms)
            .ok()
            .filter(|&t| t > 0)
            .map(Duration::from_millis);
        // Arrêt déjà demandé : on ne touche pas au tampon.
        if engine.control().stopped() {
            return Ok(stage::STOPPED);
        }
        if dst.is_null() {
            return Err(TxCoreError::InvalidArgument("dst est null".into()).into());
        }
        // Tampon non direct : GetDirectBufferAddress rend NULL, converti en erreur par jni.
        let addr = env.get_direct_buffer_address(&dst).map_err(|_| {
            TxCoreError::InvalidArgument("dst n'est pas un ByteBuffer direct".into())
        })?;
        let capacity = env.get_direct_buffer_capacity(&dst)?;
        if addr.is_null() {
            return Err(TxCoreError::InvalidArgument("adresse du tampon nulle".into()).into());
        }
        if capacity > isize::MAX as usize {
            return Err(TxCoreError::InvalidArgument("capacité du tampon aberrante".into()).into());
        }
        // SAFETY : `addr` est l'adresse de base d'un ByteBuffer direct vivant de `capacity`
        // octets (GetDirectBufferAddress/GetDirectBufferCapacity). La référence locale `dst`
        // garde l'objet Java (propriétaire de la mémoire) vivant pendant tout l'appel ; le
        // contrat de `nativeStage` interdit à l'hôte de lire ou d'écrire ce tampon pendant
        // l'appel (un seul fil de présentation l'emploie), il n'y a donc aucun alias. La tranche
        // mutable n'est jamais conservée au-delà de cet appel (`TxEngine::stage` y copie l'état
        // et rend la main). Alignement de `u8` : 1.
        let buf: &mut [u8] = unsafe { std::slice::from_raw_parts_mut(addr, capacity) };
        Ok(match engine.stage(buf, fmt, timeout)? {
            Stage::Staged(_) => stage::STAGED,
            Stage::NotReady => stage::NOT_READY,
            Stage::Busy => stage::BUSY,
            Stage::Ended => stage::ENDED,
            Stage::Stopped => stage::STOPPED,
        })
    })
    .resolve::<ReturnCode>()
}

/// L'image écrite par `nativeStage` est prête chez l'hôte : elle devient montrable. Rend 1, 0 si
/// rien n'était réservé ou si l'émission est arrêtée, ou un code négatif de [`codes`].
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_vorqalux_receiver_tx_TxNative_nativeCommit<'l>(
    mut env: EnvUnowned<'l>,
    _class: JClass<'l>,
    handle: jlong,
) -> jint {
    env.with_env(|_env| -> Result<jint, JniError> {
        Ok(jint::from(registry::get(handle)?.commit()?))
    })
    .resolve::<ReturnCode>()
}

/// Un rafraîchissement (`frame_time_nanos` : instant de la synchronisation verticale, base
/// `System.nanoTime`). Rend un code de [`vsync`] ou un code négatif de [`codes`].
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_vorqalux_receiver_tx_TxNative_nativeOnVsync<'l>(
    mut env: EnvUnowned<'l>,
    _class: JClass<'l>,
    handle: jlong,
    frame_time_nanos: jlong,
) -> jint {
    env.with_env(|_env| -> Result<jint, JniError> {
        let ns = u64::try_from(frame_time_nanos).map_err(|_| {
            TxCoreError::InvalidArgument(format!("instant négatif : {frame_time_nanos}"))
        })?;
        Ok(match registry::get(handle)?.on_vsync(ns)? {
            Vsync::Show => vsync::SHOW,
            Vsync::Keep => vsync::KEEP,
            Vsync::Underflow => vsync::UNDERFLOW,
            Vsync::NotStarted => vsync::NOT_STARTED,
            Vsync::Finished => vsync::FINISHED,
            Vsync::Stopped => vsync::STOPPED,
        })
    })
    .resolve::<ReturnCode>()
}

/// Arrêt immédiat, sans verrou ni attente (appelable depuis le fil d'interface) : rend 0, ou un
/// code négatif si la poignée est inconnue.
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_vorqalux_receiver_tx_TxNative_nativeStop<'l>(
    mut env: EnvUnowned<'l>,
    _class: JClass<'l>,
    handle: jlong,
) -> jint {
    env.with_env(|_env| -> Result<jint, JniError> {
        registry::get(handle)?.stop();
        Ok(0)
    })
    .resolve::<ReturnCode>()
}

/// Arrête (si ce n'est fait), attend la fin du pré-calcul, ferme le journal et rend le bilan
/// JSON (appel bloquant : hors du fil d'interface).
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_vorqalux_receiver_tx_TxNative_nativeFinish<'l>(
    mut env: EnvUnowned<'l>,
    _class: JClass<'l>,
    handle: jlong,
    stopped_by: JString<'l>,
) -> JString<'l> {
    env.with_env(|env| -> Result<JString<'l>, JniError> {
        let by = opt_string(env, &stopped_by)?.unwrap_or_default();
        let report = registry::get(handle)?.finish(&by)?;
        Ok(JString::from_str(env, to_json(&report)?)?)
    })
    .resolve::<ThrowJava>()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Codes de la boucle de présentation : distincts, négatifs pour les erreurs.
    #[test]
    fn return_codes_are_distinct() {
        let s = [
            stage::NOT_READY,
            stage::STAGED,
            stage::ENDED,
            stage::STOPPED,
            stage::BUSY,
        ];
        let v = [
            vsync::KEEP,
            vsync::SHOW,
            vsync::FINISHED,
            vsync::STOPPED,
            vsync::UNDERFLOW,
            vsync::NOT_STARTED,
        ];
        for a in [&s[..], &v[..]] {
            let mut x = a.to_vec();
            x.sort_unstable();
            x.dedup();
            assert_eq!(x.len(), a.len());
            assert!(a.iter().all(|&c| c >= 0));
        }
        assert_eq!(
            error_code(&TxCoreError::InvalidHandle),
            codes::E_INVALID_HANDLE
        );
        assert_eq!(
            error_code(&TxCoreError::InvalidArgument(String::new())),
            codes::E_INVALID_ARGUMENT
        );
        assert_eq!(
            error_code(&TxCoreError::Emission(String::new())),
            codes::E_EMISSION
        );
        assert_eq!(
            error_code(&TxCoreError::Internal(String::new())),
            codes::E_INTERNAL
        );
    }
}
