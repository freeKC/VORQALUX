//! Liaison JNI de RÉCEPTION à paquet neutre (étape MIG-10e, ADR 0018 § 10) : fonctions
//! `Java_com_vorqalux_sdk_internal_RxNative_*` de la classe interne du SDK Kotlin
//! (`com.vorqalux.sdk.internal.RxNative`, méthodes `@JvmStatic external fun` d'un `object`),
//! dans la même bibliothèque `vorqalux_rx` que l'interface C et sur la MÊME couche de poignées :
//! chaque fonction convertit ses arguments Java et appelle le cœur ([`crate::receiver`]).
//!
//! Règles :
//! * aucune exception Java : chaque fonction rend un code de la table unique (`Int` ou `Long`
//!   négatif) ou `null` pour une chaîne, et renseigne le dernier code et le dernier message du fil
//!   (`nativeLastStatus`, `nativeLastError`) ; le SDK Kotlin en fait des exceptions ;
//! * chaque fonction passe par `EnvUnowned::with_env` (garde anti-panique de `jni`) et le cœur par
//!   `receiver::with` (une panique ferme la poignée) ;
//! * le seul accès mémoire brut est la lecture du `ByteBuffer` DIRECT du plan Y pendant
//!   `nativeSubmitFrame` et `nativeSubmitSourceFrame` (justification dans [`direct_plane`]) ;
//! * symboles exportés propres à la classe du SDK (aucun `JNI_OnLoad`, aucun symbole commun avec
//!   `vorqalux_tx`) ; les symboles de l'ABI JNI 2 (`libvq_ffi.so`) ne changent pas.

#![allow(unsafe_code)]

use jni::errors::ErrorPolicy;
use jni::objects::{JByteArray, JByteBuffer, JClass, JLongArray, JString};
use jni::sys::{jint, jlong};
use jni::{Env, EnvUnowned};
use vq_abi::status::*;
use vq_capi::Fail;

use crate::receiver::{self as core, ABI, ABI_MAJOR, ABI_MINOR};
use crate::types::{
    VqrxObservation, VqrxSourceConfig, VQRX_DELIVERED_HEAD_BYTES, VQRX_FRAME_HAS_DROPPED_BEFORE,
    VQRX_FRAME_HAS_FRAME_NUMBER, VQRX_FRAME_HAS_TIMESTAMP, VQRX_OBSERVATION_HAS_GENERATION,
    VQRX_OBSERVATION_HAS_ISO,
};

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

/// Politique d'erreur : jamais d'exception (une exception pendante est effacée) ; code négatif ou
/// `null`, dernier code et dernier message du fil renseignés.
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
        // La charge peut elle-même paniquer en étant libérée : on la laisse fuir.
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

/// Début d'un appel : dernier code remis à `VQ_OK` (une chaîne `null` sans erreur se lit alors
/// `VQ_OK` ou `VQ_NO_EVENT`).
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

/// Entier Java non négatif.
fn unsigned(v: jint, what: &str) -> Result<u32, Fail> {
    u32::try_from(v).map_err(|_| Fail::arg(format!("{what} négatif")))
}

/// Vue en lecture seule du `ByteBuffer` DIRECT d'un plan Y, valable pendant l'appel seulement.
fn direct_plane<'b>(env: &Env<'_>, plane: &'b JByteBuffer<'_>) -> R<&'b [u8]> {
    if plane.is_null() {
        return Err(Fail::arg("plane est null").into());
    }
    // Tampon non direct : GetDirectBufferAddress rend NULL, converti en erreur par jni.
    let addr = env
        .get_direct_buffer_address(plane)
        .map_err(|_| Fail::arg("plane n'est pas un ByteBuffer direct"))?;
    let capacity = env.get_direct_buffer_capacity(plane)?;
    if addr.is_null() || capacity > isize::MAX as usize {
        return Err(Fail::arg("adresse ou capacité du tampon invalide").into());
    }
    // SAFETY : `addr` est l'adresse de base d'un ByteBuffer direct vivant de `capacity` octets
    // (GetDirectBufferAddress/GetDirectBufferCapacity) ; la référence locale `plane`, empruntée
    // pour `'b`, garde l'objet Java vivant pendant tout l'appel ; le contrat des fonctions de
    // soumission du SDK interdit d'écrire ce tampon pendant l'appel. La tranche, en lecture seule,
    // n'est pas conservée : la session copie le plan Y avant de rendre la main. Alignement de `u8` : 1.
    Ok(unsafe { std::slice::from_raw_parts(addr as *const u8, capacity) })
}

fn handle(h: jlong) -> u64 {
    // Une poignée négative n'existe pas : 0 est toujours refusée par la table.
    u64::try_from(h).unwrap_or(0)
}

/// Copie `bytes` dans le tableau Java `out` (longueur exigée).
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

fn get_id(env: &Env<'_>, a: &JByteArray<'_>, what: &str) -> R<[u8; 32]> {
    if a.is_null() || a.len(env)? != 32 {
        return Err(Fail::arg(format!("{what} : 32 octets attendus")).into());
    }
    let mut b = [0i8; 32];
    a.get_region(env, 0, &mut b)?;
    Ok(b.map(|x| x as u8))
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

// ---------------------------------------------------------------------- version, erreurs

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_vorqalux_sdk_internal_RxNative_nativeAbiVersion<'l>(
    _env: EnvUnowned<'l>,
    _class: JClass<'l>,
) -> jint {
    ABI as jint
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_vorqalux_sdk_internal_RxNative_nativeCheckAbi<'l>(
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
pub extern "system" fn Java_com_vorqalux_sdk_internal_RxNative_nativeLastStatus<'l>(
    _env: EnvUnowned<'l>,
    _class: JClass<'l>,
) -> jint {
    vq_abi::last_status()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_vorqalux_sdk_internal_RxNative_nativeLastError<'l>(
    mut env: EnvUnowned<'l>,
    _class: JClass<'l>,
) -> JString<'l> {
    env.with_env(|env| -> R<JString<'l>> { jstr(env, &vq_abi::last_error()) })
        .resolve::<Status>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_vorqalux_sdk_internal_RxNative_nativeEngineInfoJson<'l>(
    mut env: EnvUnowned<'l>,
    _class: JClass<'l>,
) -> JString<'l> {
    env.with_env(|env| -> R<JString<'l>> {
        begin();
        jstr(env, &core::engine_info_json())
    })
    .resolve::<Status>()
}

// ---------------------------------------------------------------------- cycle de vie

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_vorqalux_sdk_internal_RxNative_nativeOpen<'l>(
    mut env: EnvUnowned<'l>,
    _class: JClass<'l>,
    storage_root: JString<'l>,
    consent: jint,
    disk_budget: jlong,
    max_file_size: jlong,
    expected_sha256: JByteArray<'l>,
    advanced_json: JString<'l>,
) -> jlong {
    env.with_env(|env| -> R<jlong> {
        begin();
        let root = string(env, &storage_root, "storageRoot")?;
        let adv = opt_string(env, &advanced_json)?;
        let sha = if expected_sha256.is_null() {
            [0u8; 32]
        } else {
            get_id(env, &expected_sha256, "expectedSha256")?
        };
        let consent =
            u32::try_from(consent).map_err(|_| Fail::arg(format!("consentement {consent}")))?;
        let budget = u64::try_from(disk_budget).map_err(|_| Fail::arg("diskBudget négatif"))?;
        let max = u64::try_from(max_file_size).map_err(|_| Fail::arg("maxFileSize négatif"))?;
        let json = core::session_config(consent, budget, max, sha, &adv)?;
        let h = core::open(&root, &json)?;
        Ok(h as jlong)
    })
    .resolve::<Status>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_vorqalux_sdk_internal_RxNative_nativeDestroy<'l>(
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

// ---------------------------------------------------------------------- images

/// Soumet le plan Y d'une image (`ByteBuffer` DIRECT, lu pendant l'appel seulement). `present` :
/// masque `VQRX_FRAME_HAS_*` de `timestampNs`, `frameNumber`.
#[unsafe(no_mangle)]
#[allow(clippy::too_many_arguments)]
pub extern "system" fn Java_com_vorqalux_sdk_internal_RxNative_nativeSubmitFrame<'l>(
    mut env: EnvUnowned<'l>,
    _class: JClass<'l>,
    h: jlong,
    plane: JByteBuffer<'l>,
    width: jint,
    height: jint,
    row_stride: jint,
    timestamp_ns: jlong,
    frame_number: jlong,
    present: jint,
) -> jint {
    env.with_env(|env| -> R<jint> {
        begin();
        let (w, hh, stride) = (
            unsigned(width, "width")?,
            unsigned(height, "height")?,
            unsigned(row_stride, "rowStride")?,
        );
        let luma = direct_plane(env, &plane)?;
        let p = present as u32;
        let code = core::with(handle(h), |rx| {
            rx.submit(&facade::runtime::fast::FastFrame {
                luma,
                width: w,
                height: hh,
                row_stride: stride,
                pixel_stride: 1,
                timestamp_ns: (p & VQRX_FRAME_HAS_TIMESTAMP != 0).then_some(timestamp_ns),
                frame_number: (p & VQRX_FRAME_HAS_FRAME_NUMBER != 0)
                    .then(|| u64::try_from(frame_number).unwrap_or(0)),
                dropped_before: None,
            })
        })?;
        Ok(code)
    })
    .resolve::<Status>()
}

// ---------------------------------------------------------------------- plusieurs sources (3.4)

/// Déclare la source `source` : champs de `vqrx_source_config` (0 : défaut). BLOQUANTE.
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_vorqalux_sdk_internal_RxNative_nativeDeclareSource<'l>(
    mut env: EnvUnowned<'l>,
    _class: JClass<'l>,
    h: jlong,
    source: jint,
    front_threads: jint,
    ldpc_threads: jint,
    standby: jint,
) -> jint {
    env.with_env(|_env| -> R<jint> {
        begin();
        let source = unsigned(source, "source")?;
        let config = VqrxSourceConfig {
            front_threads: unsigned(front_threads, "frontThreads")?,
            ldpc_threads: unsigned(ldpc_threads, "ldpcThreads")?,
            standby: unsigned(standby, "standby")?,
            ..VqrxSourceConfig::zeroed()
        };
        core::with(handle(h), |rx| rx.declare_source(source, &config))?;
        Ok(VQ_OK)
    })
    .resolve::<Status>()
}

/// Soumet le plan Y d'une image de la source `source` (`vqrx_submit_source_frame`), même contrat
/// que `nativeSubmitFrame`. `present` : masque `VQRX_FRAME_HAS_*` de `timestampNs`, `frameNumber`,
/// `droppedBefore` ; `observed` : masque `VQRX_OBSERVATION_HAS_*` de `generation`, `exposureNs`,
/// `iso`. Une valeur annoncée présente et négative est refusée ; un indice de source négatif est une
/// source inconnue, comme tout indice hors bornes.
#[unsafe(no_mangle)]
#[allow(clippy::too_many_arguments)]
pub extern "system" fn Java_com_vorqalux_sdk_internal_RxNative_nativeSubmitSourceFrame<'l>(
    mut env: EnvUnowned<'l>,
    _class: JClass<'l>,
    h: jlong,
    source: jint,
    plane: JByteBuffer<'l>,
    width: jint,
    height: jint,
    row_stride: jint,
    timestamp_ns: jlong,
    frame_number: jlong,
    dropped_before: jlong,
    present: jint,
    generation: jlong,
    exposure_ns: jlong,
    iso: jint,
    observed: jint,
) -> jint {
    env.with_env(|env| -> R<jint> {
        begin();
        let source = u32::try_from(source).unwrap_or(u32::MAX);
        let (p, o) = (present as u32, observed as u32);
        let count = |mask: u32, bit: u32, v: jlong, what: &str| match mask & bit != 0 {
            false => Ok(None),
            true => u64::try_from(v)
                .map(Some)
                .map_err(|_| Fail::arg(format!("{what} négatif"))),
        };
        let image = facade::runtime::fast::FastFrame {
            luma: direct_plane(env, &plane)?,
            width: unsigned(width, "width")?,
            height: unsigned(height, "height")?,
            row_stride: unsigned(row_stride, "rowStride")?,
            pixel_stride: 1,
            timestamp_ns: (p & VQRX_FRAME_HAS_TIMESTAMP != 0).then_some(timestamp_ns),
            frame_number: count(p, VQRX_FRAME_HAS_FRAME_NUMBER, frame_number, "frameNumber")?,
            dropped_before: count(
                p,
                VQRX_FRAME_HAS_DROPPED_BEFORE,
                dropped_before,
                "droppedBefore",
            )?,
        };
        let observation = VqrxObservation {
            present: o,
            generation: count(o, VQRX_OBSERVATION_HAS_GENERATION, generation, "generation")?
                .unwrap_or(0),
            exposure_ns,
            iso: if o & VQRX_OBSERVATION_HAS_ISO != 0 {
                unsigned(iso, "iso")?
            } else {
                0
            },
            ..VqrxObservation::zeroed()
        };
        Ok(core::with(handle(h), |rx| {
            rx.submit_source(source, &image, Some(&observation))
        })?)
    })
    .resolve::<Status>()
}

/// Arrête la source `source` (`vqrx_stop_source`). BLOQUANTE.
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_vorqalux_sdk_internal_RxNative_nativeStopSource<'l>(
    mut env: EnvUnowned<'l>,
    _class: JClass<'l>,
    h: jlong,
    source: jint,
) -> jint {
    env.with_env(|_env| -> R<jint> {
        begin();
        let source = unsigned(source, "source")?;
        core::with(handle(h), |rx| rx.stop_source(source))?;
        Ok(VQ_OK)
    })
    .resolve::<Status>()
}

// ---------------------------------------------------------------------- appareil, trace (3.4)

/// État de l'appareil (`vqrx_set_device_state`).
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_vorqalux_sdk_internal_RxNative_nativeSetDeviceState<'l>(
    mut env: EnvUnowned<'l>,
    _class: JClass<'l>,
    h: jlong,
    device_json: JString<'l>,
) -> jint {
    env.with_env(|env| -> R<jint> {
        begin();
        let json = string(env, &device_json, "deviceJson")?;
        core::with(handle(h), |rx| rx.set_device_state(&json))?;
        Ok(VQ_OK)
    })
    .resolve::<Status>()
}

/// Démarre la trace locale dans `path` (`vqrx_start_trace` ; `maxBytes` 0 : borne par défaut).
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_vorqalux_sdk_internal_RxNative_nativeStartTrace<'l>(
    mut env: EnvUnowned<'l>,
    _class: JClass<'l>,
    h: jlong,
    path: JString<'l>,
    max_bytes: jlong,
) -> jint {
    env.with_env(|env| -> R<jint> {
        begin();
        let path = string(env, &path, "path")?;
        let max = u64::try_from(max_bytes).map_err(|_| Fail::arg("maxBytes négatif"))?;
        core::with(handle(h), |rx| rx.start_trace(&path, max))?;
        Ok(VQ_OK)
    })
    .resolve::<Status>()
}

/// Ferme la trace en cours (`vqrx_stop_trace`) ; rend `VQRX_TRACE_*` ou un code négatif.
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_vorqalux_sdk_internal_RxNative_nativeStopTrace<'l>(
    mut env: EnvUnowned<'l>,
    _class: JClass<'l>,
    h: jlong,
) -> jint {
    env.with_env(|_env| -> R<jint> {
        begin();
        Ok(core::with(handle(h), |rx| rx.stop_trace())? as jint)
    })
    .resolve::<Status>()
}

// ---------------------------------------------------------------------- consentement

/// Offre en attente : rend le nom (et remplit `sessionId`, `fileSha256` : 32 octets ; `numbers` :
/// taille, nombre de chunks, drapeaux `VQRX_OFFER_*`), ou `null` (dernier code `VQ_NO_EVENT` s'il
/// n'y a aucune offre).
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_vorqalux_sdk_internal_RxNative_nativePendingOffer<'l>(
    mut env: EnvUnowned<'l>,
    _class: JClass<'l>,
    h: jlong,
    session_id: JByteArray<'l>,
    file_sha256: JByteArray<'l>,
    numbers: JLongArray<'l>,
) -> JString<'l> {
    env.with_env(|env| -> R<JString<'l>> {
        begin();
        let Some((o, name)) = core::with(handle(h), |rx| rx.pending_offer())? else {
            vq_abi::set_last_status(VQ_NO_EVENT);
            return Ok(JString::default());
        };
        put_bytes(env, &session_id, &o.session_id, "sessionId")?;
        put_bytes(env, &file_sha256, &o.file_sha256, "fileSha256")?;
        put_longs(
            env,
            &numbers,
            &[
                o.file_size as i64,
                i64::from(o.chunk_count),
                i64::from(o.flags),
            ],
            "numbers",
        )?;
        jstr(env, &name)
    })
    .resolve::<Status>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_vorqalux_sdk_internal_RxNative_nativeConfirm<'l>(
    mut env: EnvUnowned<'l>,
    _class: JClass<'l>,
    h: jlong,
    session_id: JByteArray<'l>,
) -> jint {
    env.with_env(|env| -> R<jint> {
        begin();
        let id = get_id(env, &session_id, "sessionId")?;
        core::with(handle(h), |rx| rx.confirm(&id))?;
        Ok(VQ_OK)
    })
    .resolve::<Status>()
}

// ---------------------------------------------------------------------- suivi, pause, fin

/// Progression dans `out` (11 entiers : état, drapeaux, chunks, chunks vérifiés, taille, octets
/// prouvés, symboles nécessaires, symboles utiles, images soumises, acceptées, traitées).
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_vorqalux_sdk_internal_RxNative_nativeProgress<'l>(
    mut env: EnvUnowned<'l>,
    _class: JClass<'l>,
    h: jlong,
    out: JLongArray<'l>,
) -> jint {
    env.with_env(|env| -> R<jint> {
        begin();
        let p = core::with(handle(h), |rx| rx.progress())?;
        let v = [
            i64::from(p.state),
            i64::from(p.flags),
            i64::from(p.chunk_count),
            i64::from(p.chunks_verified),
            p.file_size as i64,
            p.verified_bytes as i64,
            p.symbols_needed as i64,
            p.symbols_useful as i64,
            p.frames_submitted as i64,
            p.frames_accepted as i64,
            p.frames_processed as i64,
        ];
        put_longs(env, &out, &v, "out")?;
        Ok(VQ_OK)
    })
    .resolve::<Status>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_vorqalux_sdk_internal_RxNative_nativeSnapshotJson<'l>(
    mut env: EnvUnowned<'l>,
    _class: JClass<'l>,
    h: jlong,
) -> JString<'l> {
    env.with_env(|env| -> R<JString<'l>> {
        begin();
        let s = core::with(handle(h), |rx| rx.snapshot_json())?;
        jstr(env, &s)
    })
    .resolve::<Status>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_vorqalux_sdk_internal_RxNative_nativePause<'l>(
    mut env: EnvUnowned<'l>,
    _class: JClass<'l>,
    h: jlong,
) -> jint {
    env.with_env(|_env| -> R<jint> {
        begin();
        core::with(handle(h), |rx| rx.pause())?;
        Ok(VQ_OK)
    })
    .resolve::<Status>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_vorqalux_sdk_internal_RxNative_nativeResume<'l>(
    mut env: EnvUnowned<'l>,
    _class: JClass<'l>,
    h: jlong,
) -> jint {
    env.with_env(|_env| -> R<jint> {
        begin();
        core::with(handle(h), |rx| rx.resume())?;
        Ok(VQ_OK)
    })
    .resolve::<Status>()
}

/// Finalisation (bloquante) : `out` = statut `VQRX_RESULT_*`, taille publiée ; `sha256` et
/// `sessionId` (32 octets) remplis.
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_vorqalux_sdk_internal_RxNative_nativeFinalize<'l>(
    mut env: EnvUnowned<'l>,
    _class: JClass<'l>,
    h: jlong,
    out: JLongArray<'l>,
    sha256: JByteArray<'l>,
    session_id: JByteArray<'l>,
) -> jint {
    env.with_env(|env| -> R<jint> {
        begin();
        let r = core::with(handle(h), |rx| rx.finalize())?;
        put_longs(env, &out, &[i64::from(r.status), r.file_size as i64], "out")?;
        put_bytes(env, &sha256, &r.sha256, "sha256")?;
        put_bytes(env, &session_id, &r.session_id, "sessionId")?;
        Ok(VQ_OK)
    })
    .resolve::<Status>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_vorqalux_sdk_internal_RxNative_nativeResultJson<'l>(
    mut env: EnvUnowned<'l>,
    _class: JClass<'l>,
    h: jlong,
) -> JString<'l> {
    env.with_env(|env| -> R<JString<'l>> {
        begin();
        let s = core::with(handle(h), |rx| rx.result_json())?;
        jstr(env, &s)
    })
    .resolve::<Status>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_vorqalux_sdk_internal_RxNative_nativeFinalPath<'l>(
    mut env: EnvUnowned<'l>,
    _class: JClass<'l>,
    h: jlong,
) -> JString<'l> {
    env.with_env(|env| -> R<JString<'l>> {
        begin();
        let s = core::with(handle(h), |rx| rx.final_path())?;
        jstr(env, &s)
    })
    .resolve::<Status>()
}

// ---------------------------------------------------------------------- contenu livré

/// Sens d'un fichier livré et VÉRIFIÉ : fichier, texte ou lien (ADR 0019). Sans poignée. Même
/// fonction du cœur que `vqrx_classify_delivered` ([`core::classify_delivered_json`]), donc même
/// réponse à l'octet : un JSON d'une ligne, schéma `vorqalux-delivered-1`. Elle classe, elle n'ouvre
/// rien. `head` : le fichier entier, ou ses `VQRX_DELIVERED_HEAD_BYTES` premiers octets au moins ;
/// la suite n'est pas copiée (au-delà de 64 Kio, la réponse est « file » de toute façon).
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_vorqalux_sdk_internal_RxNative_nativeClassifyDelivered<'l>(
    mut env: EnvUnowned<'l>,
    _class: JClass<'l>,
    name: JString<'l>,
    head: JByteArray<'l>,
) -> JString<'l> {
    env.with_env(|env| -> R<JString<'l>> {
        begin();
        let name = string(env, &name, "name")?;
        if head.is_null() {
            return Err(Fail::arg("head est null").into());
        }
        let len = head.len(env)?.min(VQRX_DELIVERED_HEAD_BYTES as usize);
        let mut signed = vec![0i8; len];
        head.get_region(env, 0, &mut signed)?;
        let bytes: Vec<u8> = signed.into_iter().map(|b| b as u8).collect();
        jstr(env, &core::classify_delivered_json(&name, &bytes))
    })
    .resolve::<Status>()
}

// ---------------------------------------------------------------------- magasin sans poignée

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_vorqalux_sdk_internal_RxNative_nativeSessionsJson<'l>(
    mut env: EnvUnowned<'l>,
    _class: JClass<'l>,
    storage_root: JString<'l>,
) -> JString<'l> {
    env.with_env(|env| -> R<JString<'l>> {
        begin();
        let root = string(env, &storage_root, "storageRoot")?;
        let s = core::sessions_json(&root)?;
        jstr(env, &s)
    })
    .resolve::<Status>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_vorqalux_sdk_internal_RxNative_nativeDeleteSession<'l>(
    mut env: EnvUnowned<'l>,
    _class: JClass<'l>,
    storage_root: JString<'l>,
    session_id: JByteArray<'l>,
) -> jint {
    env.with_env(|env| -> R<jint> {
        begin();
        let root = string(env, &storage_root, "storageRoot")?;
        let id = get_id(env, &session_id, "sessionId")?;
        core::delete_session(&root, &id)?;
        Ok(VQ_OK)
    })
    .resolve::<Status>()
}
