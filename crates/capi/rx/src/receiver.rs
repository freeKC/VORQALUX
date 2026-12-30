//! Cœur de la bibliothèque C de réception, en Rust sûr : configuration, poignées, appels de la
//! session rapide FF1 (`facade::runtime::fast::FastSession`) et traduction des résultats en
//! structures C et en codes de la table unique. Les points d'entrée (`exports`) n'y ajoutent que
//! la lecture et l'écriture des arguments bruts.

#![forbid(unsafe_code)]

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use facade::multi::ObservationMeta;
use facade::runtime::fast::{FastFrame, FastSession, FastSnapshot, FastSubmit, TraceEnd};
use facade::runtime::util::{hex, parse_hex32};
use facade::runtime::FfiError;
use serde_json::{Map, Value};
use vq_abi::status::*;
use vq_capi::{Fail, Res};

use crate::types::*;

/// Version de l'ABI C de cette bibliothèque : `(majeur << 16) | mineur`.
pub const ABI: u32 = (ABI_MAJOR << 16) | ABI_MINOR;
/// Majeur (un seul espace de numéros avec le JNI : 3 = première ABI commune).
pub const ABI_MAJOR: u32 = 3;
/// Mineur (3.1 : `VQ_PIXEL_YUYV`, `profile_details` du JSON d'identité,
/// `vqrx_classify_delivered` ; ajouts seulement. 3.2 : aucune signature changée ; valeurs de
/// `symbols_needed` et `symbols_useful`, instant de fin d'un petit fichier, `host` garanti en
/// minuscules ; ADR 0018, précision du 2026-12-23. 3.3 : fonction JNI `nativeClassifyDelivered` de
/// `RxNative`, rien d'autre ; précision du 2026-12-28. 3.4 : plusieurs sources, état de l'appareil,
/// trace ; ajouts seulement ; seconde précision du 2026-12-28. 3.5 : consentement
/// `VQRX_CONSENT_MANUAL_AUTO_RESUME`, rien d'autre ; précision du 2026-12-30).
pub const ABI_MINOR: u32 = 5;

/// Clés de la configuration avancée réservées aux champs de [`VqrxConfig`] (consentement,
/// budgets) : refusées dans `advanced_json` pour que le consentement ne se contourne pas.
const RESERVED_KEYS: [&str; 6] = [
    "accept",
    "resume",
    "expect_sha256",
    "tag",
    "disk_budget_bytes",
    "max_file_size_bytes",
];

/// Erreur du runtime en erreur de l'ABI (code numérique de son code textuel).
pub fn fail(e: FfiError) -> Fail {
    Fail::new(of_code(e.code()), e.to_string())
}

fn config_fail(message: impl Into<String>) -> Fail {
    Fail::new(
        VQ_E_INVALID_CONFIG,
        format!("[INVALID_CONFIG] {}", message.into()),
    )
}

/// Configuration de la session rapide (JSON) à partir des champs de `vqrx_config` : objet
/// `advanced` (vide : `{}`) complété du consentement et des budgets. Refus : consentement
/// inconnu, budget disque nul, SHA-256 attendu nul, JSON qui n'est pas un objet, clé réservée.
pub fn session_config(
    consent: u32,
    disk_budget: u64,
    max_file_size: u64,
    expected_sha256: [u8; 32],
    advanced: &str,
) -> Res<String> {
    let mut obj: Map<String, Value> = if advanced.trim().is_empty() {
        Map::new()
    } else {
        match serde_json::from_str::<Value>(advanced) {
            Ok(Value::Object(m)) => m,
            Ok(_) => return Err(config_fail("advanced_json : objet JSON attendu")),
            Err(e) => return Err(config_fail(format!("advanced_json : {e}"))),
        }
    };
    if let Some(k) = RESERVED_KEYS.iter().find(|k| obj.contains_key(**k)) {
        return Err(config_fail(format!(
            "advanced_json : clé « {k} » réservée aux champs de vqrx_config (consentement, budgets)"
        )));
    }
    if disk_budget == 0 {
        return Err(config_fail("disk_budget obligatoire (octets, > 0)"));
    }
    // Une session persistée du magasin ne reprend qu'avec l'accord (manuel, ou SHA-256 attendu :
    // relecture MIG-10, C5), sauf si l'hôte a choisi la reprise automatique (ABI 3.5) ; elle ne passe
    // jamais outre une offre et ne suit jamais un autre contenu (`vq_rx::ResumeRule`). Jamais avec un
    // SHA-256 attendu : la reprise du moteur ne lit pas ce filtre.
    let mut resume = "manual";
    match consent {
        VQRX_CONSENT_MANUAL | VQRX_CONSENT_MANUAL_AUTO_RESUME => {
            if consent == VQRX_CONSENT_MANUAL_AUTO_RESUME {
                resume = "auto_unless_offered";
            }
            obj.insert("accept".into(), "manual".into());
        }
        VQRX_CONSENT_EXPECTED_SHA256 => {
            if expected_sha256 == [0u8; 32] {
                return Err(config_fail(
                    "VQRX_CONSENT_EXPECTED_SHA256 sans expected_sha256",
                ));
            }
            obj.insert("accept".into(), "first".into());
            obj.insert("expect_sha256".into(), hex(&expected_sha256).into());
        }
        c => return Err(config_fail(format!("consentement {c} inconnu"))),
    }
    obj.insert("resume".into(), resume.into());
    obj.insert("disk_budget_bytes".into(), disk_budget.into());
    if max_file_size > 0 {
        obj.insert("max_file_size_bytes".into(), max_file_size.into());
    }
    Ok(Value::Object(obj).to_string())
}

/// Résultat de la finalisation, gardé pour les appels suivants.
struct Finished {
    result: VqrxResult,
    json: String,
    path: Option<String>,
}

/// Objet tenu derrière une poignée.
pub struct Rx {
    session: FastSession,
    /// Vrai après une panique rattrapée : la poignée est fermée (seule la destruction reste).
    poisoned: AtomicBool,
    /// L'hôte a dit lui-même si la source 0 est exempte de veille (`vqrx_source_config.standby`).
    /// Le verrou met les déclarations l'une après l'autre : lire ce drapeau puis poser
    /// l'exemption ne doit pas croiser une déclaration de la source 0.
    zero_standby_set: Mutex<bool>,
    /// Essais : appelé entre la lecture du drapeau et la pose de l'exemption.
    #[cfg(test)]
    pub(crate) between: Mutex<Option<Box<dyn FnOnce() + Send>>>,
    /// Issue de la PREMIÈRE finalisation (succès ou erreur), rendue telle quelle ensuite.
    finished: Mutex<Option<Result<Finished, Fail>>>,
}

static TABLE: vq_capi::TaggedTable<Arc<Rx>> = vq_capi::TaggedTable::new(vq_capi::RX_HANDLE_TAG);

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// Ouvre le magasin `root` avec la configuration JSON `config` ; rend la poignée.
pub fn open(root: &str, config: &str) -> Res<u64> {
    if root.is_empty() {
        return Err(config_fail("storage_root obligatoire"));
    }
    let session = FastSession::create(Path::new(root), config).map_err(|e| match e {
        // Refus de la configuration avancée par le runtime : erreur de configuration.
        FfiError::InvalidArgument(m) => config_fail(m),
        e => fail(e),
    })?;
    TABLE
        .insert(Arc::new(Rx {
            session,
            poisoned: AtomicBool::new(false),
            zero_standby_set: Mutex::new(false),
            #[cfg(test)]
            between: Mutex::new(None),
            finished: Mutex::new(None),
        }))
        .map_err(|rx| {
            rx.session.close();
            Fail::new(
                VQ_E_INTERNAL,
                "[INTERNAL] numérotation des poignées épuisée",
            )
        })
}

/// Objet d'une poignée vivante.
pub fn get(h: u64) -> Res<Arc<Rx>> {
    let rx = TABLE.find_map(h, |r| Some(Arc::clone(r))).ok_or_else(|| {
        Fail::new(
            VQ_E_INVALID_HANDLE,
            "[INVALID_HANDLE] poignée de réception inconnue ou détruite",
        )
    })?;
    if rx.poisoned.load(Ordering::Acquire) {
        return Err(Fail::new(
            VQ_E_CLOSED,
            "[CLOSED] poignée fermée après une erreur interne",
        ));
    }
    Ok(rx)
}

/// Appel sur une poignée vivante sous la garde anti-panique (liaison JNI) : une panique ferme la
/// poignée et devient `VQ_E_INTERNAL`.
pub fn with<T>(h: u64, f: impl FnOnce(&Rx) -> Res<T>) -> Res<T> {
    let rx = get(h)?;
    match vq_abi::guard(std::panic::AssertUnwindSafe(|| f(&rx))) {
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

/// Ferme la poignée après une panique rattrapée pendant un appel.
pub fn poison(h: u64) {
    if let Some(rx) = TABLE.find_map(h, |r| Some(Arc::clone(r))) {
        rx.poisoned.store(true, Ordering::Release);
    }
}

/// Retire la poignée et ferme la session (bloquant) hors du verrou de la table.
pub fn destroy(h: u64) -> Res<()> {
    let rx = TABLE.remove_if(h, |_| true).ok_or_else(|| {
        Fail::new(
            VQ_E_INVALID_HANDLE,
            "[INVALID_HANDLE] poignée de réception inconnue ou détruite",
        )
    })?;
    rx.session.close();
    Ok(())
}

/// Nombre de poignées vivantes (tests).
pub fn live() -> usize {
    TABLE.len()
}

fn snapshot(rx: &Rx) -> Res<FastSnapshot> {
    rx.session.snapshot().map_err(fail)
}

fn id_of(hex_text: &str) -> [u8; 32] {
    parse_hex32(hex_text).unwrap_or([0u8; 32])
}

/// Coupe `name` à `max` octets au plus, sur une frontière de caractère.
fn cut(name: &str, max: usize) -> &str {
    if name.len() <= max {
        return name;
    }
    let mut end = max;
    while !name.is_char_boundary(end) {
        end -= 1;
    }
    &name[..end]
}

/// Pas de pixel d'un format d'image de `vqrx_frame` : 1 pour `VQ_PIXEL_Y8`, 2 pour
/// `VQ_PIXEL_YUYV` (largeur paire exigée : deux pixels par groupe `Y0 U Y1 V`) ; tout autre
/// format est refusé.
pub fn pixel_stride(pixel_format: u32, width: u32) -> Res<u32> {
    match pixel_format {
        VQ_PIXEL_Y8 => Ok(1),
        VQ_PIXEL_YUYV if width % 2 != 0 => Err(Fail::arg(format!(
            "VQ_PIXEL_YUYV : largeur {width} impaire (deux pixels par groupe Y0 U Y1 V)"
        ))),
        VQ_PIXEL_YUYV => Ok(2),
        c => Err(Fail::arg(format!(
            "pixel_format {c} : VQ_PIXEL_Y8 ou VQ_PIXEL_YUYV attendu"
        ))),
    }
}

/// Refuse un JSON de l'hôte qui n'est pas un objet : le moteur lit aussi un tableau, champ par champ
/// dans l'ordre, ce que l'en-tête ne promet pas. Vide : rien de connu.
fn object_only(json: &str, what: &str) -> Res<()> {
    if json.trim().is_empty() {
        return Ok(());
    }
    match serde_json::from_str::<Value>(json) {
        Ok(Value::Object(_)) => Ok(()),
        Ok(_) => Err(Fail::arg(format!("{what} : objet JSON attendu"))),
        Err(e) => Err(Fail::arg(format!("{what} : {e}"))),
    }
}

/// Métadonnées d'une image de source (`vqrx_observation`), complétées de l'horodatage et du numéro
/// de l'image. Refus : bit de présence inconnu, `reserved` non nul, pose annoncée négative.
fn observation_meta(f: &FastFrame<'_>, o: Option<&VqrxObservation>) -> Res<ObservationMeta> {
    let mut meta = ObservationMeta {
        capture_number: f.frame_number,
        timestamp_ns: f.timestamp_ns,
        ..ObservationMeta::default()
    };
    let Some(o) = o else {
        return Ok(meta);
    };
    const KNOWN: u32 =
        VQRX_OBSERVATION_HAS_GENERATION | VQRX_OBSERVATION_HAS_EXPOSURE | VQRX_OBSERVATION_HAS_ISO;
    if o.present & !KNOWN != 0 {
        return Err(Fail::arg(format!(
            "vqrx_observation.present : bits inconnus {:#x}",
            o.present & !KNOWN
        )));
    }
    if o.reserved != 0 {
        return Err(Fail::arg("vqrx_observation.reserved : 0 exigé"));
    }
    let has = |bit: u32| o.present & bit != 0;
    if has(VQRX_OBSERVATION_HAS_EXPOSURE) {
        if o.exposure_ns < 0 {
            return Err(Fail::arg(format!(
                "vqrx_observation.exposure_ns négatif : {}",
                o.exposure_ns
            )));
        }
        meta.exposure_ns = Some(o.exposure_ns);
    }
    meta.generation = has(VQRX_OBSERVATION_HAS_GENERATION).then_some(o.generation);
    meta.iso = has(VQRX_OBSERVATION_HAS_ISO).then_some(o.iso);
    Ok(meta)
}

/// Code de la table unique pour une issue de la soumission ; `yuyv` : seul le message d'un
/// tampon trop court en dépend (celui d'une image Y8 est celui de la 3.0).
fn submit_code(out: FastSubmit, yuyv: bool) -> Res<i32> {
    let (status, message) = match out {
        FastSubmit::Accepted => return Ok(VQ_OK),
        FastSubmit::SkippedStandby => return Ok(VQ_SKIPPED),
        FastSubmit::RefusedQueueFull => (
            VQ_E_QUEUE_FULL,
            "[QUEUE_FULL] file d'entrée pleine : image perdue (comptée)",
        ),
        FastSubmit::InvalidArgument => {
            return Err(Fail::arg("dimensions ou pas de ligne invalides"))
        }
        FastSubmit::BufferTooSmall if yuyv => (
            VQ_E_BUFFER_TOO_SMALL,
            "[BUFFER_TOO_SMALL] image YUYV plus courte que (height - 1) * row_stride + 2 * width",
        ),
        FastSubmit::BufferTooSmall => (
            VQ_E_BUFFER_TOO_SMALL,
            "[BUFFER_TOO_SMALL] plan Y plus court que (height - 1) * row_stride + width",
        ),
        FastSubmit::Paused => (VQ_E_PAUSED, "[PAUSED] réception en pause : image refusée"),
        FastSubmit::Closed => (VQ_E_CLOSED, "[CLOSED] réception finalisée ou fermée"),
        FastSubmit::UnknownSource => (VQ_E_INVALID_STATE, "[INVALID_STATE] source inconnue"),
        FastSubmit::Internal => (
            VQ_E_INTERNAL,
            "[INTERNAL] erreur interne pendant la soumission",
        ),
    };
    Err(Fail::new(status, message))
}

impl Rx {
    /// Soumet une image (plan Y emprunté, pas de pixel 1).
    pub fn submit(&self, f: &FastFrame<'_>) -> Res<i32> {
        submit_code(self.session.submit(f), false)
    }

    /// Soumet une image de pas de pixel 1 ou 2 (luminance de YUYV, `VQ_PIXEL_YUYV`).
    pub fn submit_strided(&self, f: &FastFrame<'_>) -> Res<i32> {
        submit_code(self.session.submit_strided(f), f.pixel_stride == 2)
    }

    /// Déclare la source `index`. Champs nuls : réglages de l'ouverture (source nouvelle), inchangés
    /// (source connue).
    ///
    /// Veille : le moteur exempte la première source déclarée tant qu'AUCUNE ne l'est explicitement.
    /// Exempter la source 1 retirerait donc la sienne à la source 0, celle de `vqrx_submit_frame`,
    /// que l'hôte n'a pas touchée. La source 0 est rendue exempte pour de bon avant la première autre
    /// déclaration, sauf si l'hôte en a décidé lui-même ; une réception à une source ne change pas.
    pub fn declare_source(&self, index: u32, c: &VqrxSourceConfig) -> Res<()> {
        let mut json = Map::new();
        for (key, n) in [
            ("front_threads", c.front_threads),
            ("ldpc_threads", c.ldpc_threads),
        ] {
            if n > 0 {
                json.insert(key.into(), n.into());
            }
        }
        match c.standby {
            VQRX_STANDBY_DEFAULT => {}
            VQRX_STANDBY_EXEMPT => drop(json.insert("standby_exempt".into(), true.into())),
            VQRX_STANDBY_ALLOWED => drop(json.insert("standby_exempt".into(), false.into())),
            v => return Err(Fail::arg(format!("vqrx_source_config.standby {v} inconnu"))),
        }
        let mut set = lock(&self.zero_standby_set);
        if index != 0 && !*set {
            #[cfg(test)]
            if let Some(f) = lock(&self.between).take() {
                f();
            }
            self.session.set_standby_exempt(0, true);
        }
        self.session
            .declare_source(index, &Value::Object(json).to_string())
            .map_err(fail)?;
        if index == 0 && c.standby != VQRX_STANDBY_DEFAULT {
            *set = true;
        }
        Ok(())
    }

    /// Soumet une image de la source `index`, de pas de pixel 1 ou 2.
    pub fn submit_source(
        &self,
        index: u32,
        f: &FastFrame<'_>,
        o: Option<&VqrxObservation>,
    ) -> Res<i32> {
        let meta = observation_meta(f, o)?;
        submit_code(
            self.session.submit_source_strided(index, f, &meta),
            f.pixel_stride == 2,
        )
    }

    /// Arrête la source `index` (bloquant).
    pub fn stop_source(&self, index: u32) -> Res<()> {
        self.session.stop_source(index).map_err(fail)
    }

    /// État de l'appareil relevé par l'hôte (JSON de `runtime::fast::DeviceState`).
    pub fn set_device_state(&self, json: &str) -> Res<()> {
        object_only(json, "device_json")?;
        self.session.set_device_state(json).map_err(fail)
    }

    /// Démarre la trace locale dans `path`, bornée à `max_bytes` octets (0 : borne par défaut).
    pub fn start_trace(&self, path: &str, max_bytes: u64) -> Res<()> {
        if path.is_empty() {
            return Err(Fail::arg("chemin de la trace vide"));
        }
        let max = match max_bytes {
            0 => u64::from(VQRX_TRACE_DEFAULT_MAX_BYTES),
            n => n,
        };
        self.session
            .start_trace_limited(Path::new(path), max)
            .map_err(fail)
    }

    /// Ferme la trace en cours et rend `VQRX_TRACE_*` ; l'erreur d'écriture qui l'avait arrêtée,
    /// même avant cet appel, est rendue une fois.
    pub fn stop_trace(&self) -> Res<u32> {
        match self.session.end_trace().map_err(fail)? {
            TraceEnd::None => Ok(VQRX_TRACE_NONE),
            TraceEnd::Closed => Ok(VQRX_TRACE_CLOSED),
            TraceEnd::LimitReached => Ok(VQRX_TRACE_LIMIT_REACHED),
        }
    }

    /// Fichier offert en attente d'accord, s'il y en a un, avec son nom complet.
    pub fn pending_offer(&self) -> Res<Option<(VqrxOffer, String)>> {
        let snap = snapshot(self)?;
        let Some(m) = snap.pending_manifest else {
            return Ok(None);
        };
        let mut o = VqrxOffer::zeroed();
        o.flags = if m.resumable { VQRX_OFFER_RESUMABLE } else { 0 };
        o.session_id = id_of(&m.manifest_id);
        o.file_sha256 = id_of(&m.file_sha256);
        o.file_size = m.file_size;
        o.chunk_count = m.chunk_count;
        o.name_len = u32::try_from(m.safe_name.len()).unwrap_or(u32::MAX);
        let n = cut(&m.safe_name, o.name.len() - 1);
        for (d, &b) in o.name.iter_mut().zip(n.as_bytes()) {
            *d = b as std::ffi::c_char;
        }
        Ok(Some((o, m.safe_name)))
    }

    /// Accord pour la session `id`.
    pub fn confirm(&self, id: &[u8; 32]) -> Res<()> {
        self.session.confirm(&hex(id)).map_err(fail)
    }

    /// Progression.
    pub fn progress(&self) -> Res<VqrxProgressInfo> {
        let s = snapshot(self)?;
        let mut p = VqrxProgressInfo::zeroed();
        p.state = state_code(&s.state);
        p.flags = if s.paused { VQRX_PROGRESS_PAUSED } else { 0 }
            | if s.finished {
                VQRX_PROGRESS_FINISHED
            } else {
                0
            };
        if let Some(g) = &s.progress {
            p.flags |= VQRX_PROGRESS_HAS_SESSION;
            p.chunk_count = g.chunk_count;
            p.chunks_verified = g.verified;
            p.file_size = g.file_size;
            p.verified_bytes = g.verified_bytes;
            p.symbols_needed = g.symbols_needed;
            p.symbols_useful = g.symbols_useful;
        }
        p.frames_submitted = s.frames.submitted;
        p.frames_accepted = s.frames.accepted;
        p.frames_processed = s.frames.processed;
        Ok(p)
    }

    /// Instantané JSON.
    pub fn snapshot_json(&self) -> Res<String> {
        self.session.snapshot_json().map_err(fail)
    }

    /// Pause (bloquante).
    pub fn pause(&self) -> Res<()> {
        self.session.pause().map_err(fail)
    }

    /// Reprise.
    pub fn resume(&self) -> Res<()> {
        self.session.resume().map_err(fail)
    }

    /// Finalisation (une fois ; ensuite, le même résultat).
    pub fn finalize(&self) -> Res<VqrxResult> {
        let mut done = lock(&self.finished);
        remember(&mut done, || self.finalize_once()).map(|f| f.result)
    }

    fn finalize_once(&self) -> Res<Finished> {
        let fin = self.session.finalize().map_err(fail)?;
        let json = serde_json::to_string(&fin)
            .map_err(|e| Fail::new(VQ_E_INTERNAL, format!("[INTERNAL] JSON : {e}")))?;
        let mut r = VqrxResult::zeroed();
        r.status = result_code(&fin.status);
        let mut path = None;
        if let Some(f) = fin.final_file.as_ref().filter(|_| fin.status == "PASS") {
            r.file_size = f.size;
            r.sha256 = id_of(f.sha256_reread.as_deref().unwrap_or(&f.sha256));
            r.session_id = id_of(&f.manifest_id);
            path = Some(f.path.clone());
        }
        Ok(Finished {
            result: r,
            json,
            path,
        })
    }

    fn with_finished<T>(&self, f: impl FnOnce(&Finished) -> Res<T>) -> Res<T> {
        match lock(&self.finished).as_ref() {
            Some(Ok(x)) => f(x),
            Some(Err(e)) => Err(e.clone()),
            None => Err(Fail::new(
                VQ_E_INVALID_STATE,
                "[INVALID_STATE] réception non finalisée (vqrx_finalize)",
            )),
        }
    }

    /// Bilan JSON de la finalisation.
    pub fn result_json(&self) -> Res<String> {
        self.with_finished(|f| Ok(f.json.clone()))
    }

    /// Chemin du fichier publié.
    pub fn final_path(&self) -> Res<String> {
        self.with_finished(|f| {
            f.path.clone().ok_or_else(|| {
                Fail::new(
                    VQ_E_NOT_COMPLETE,
                    "[NOT_COMPLETE] aucun fichier publié par cette réception",
                )
            })
        })
    }
}

/// Exécute `first` la première fois seulement et retient son issue, succès OU erreur ; les appels
/// suivants rendent la même (relecture MIG-10, C9 : une finalisation échouée ne devient pas
/// « déjà faite »).
fn remember<T>(slot: &mut Option<Result<T, Fail>>, first: impl FnOnce() -> Res<T>) -> Res<&T> {
    let r = slot.get_or_insert_with(first);
    r.as_ref().map_err(Fail::clone)
}

/// Code d'un état affiché (énumération ouverte : inconnu = 0).
pub fn state_code(s: &str) -> u32 {
    match s {
        "SEARCHING" => VQRX_STATE_SEARCHING,
        "MANIFEST_PENDING" => VQRX_STATE_MANIFEST_PENDING,
        "AWAIT_CONFIRMATION" => VQRX_STATE_AWAIT_CONFIRMATION,
        "RECEIVING" => VQRX_STATE_RECEIVING,
        "FINAL_VERIFY" => VQRX_STATE_FINAL_VERIFY,
        "COMPLETE" => VQRX_STATE_COMPLETE,
        "PAUSED" => VQRX_STATE_PAUSED,
        "LOW_STORAGE" => VQRX_STATE_LOW_STORAGE,
        "ERROR" => VQRX_STATE_ERROR,
        "LOST" => VQRX_STATE_LOST,
        _ => VQRX_STATE_UNKNOWN,
    }
}

/// Code d'une issue de finalisation (inconnue = 0).
pub fn result_code(s: &str) -> u32 {
    match s {
        "PASS" => VQRX_RESULT_PASS,
        "FAIL" => VQRX_RESULT_FAIL,
        "INCOMPLETE" => VQRX_RESULT_INCOMPLETE,
        "REFUSED" => VQRX_RESULT_REFUSED,
        "SUSPENDED" => VQRX_RESULT_SUSPENDED,
        "NOTHING_RECEIVED" => VQRX_RESULT_NOTHING_RECEIVED,
        _ => VQRX_RESULT_UNKNOWN,
    }
}

/// Identité de la bibliothèque (JSON). `profile_details` (ABI 3.1, ajouté à côté de `profiles`,
/// inchangé) : pour chaque profil lu, son identifiant, sa révision et l'octet de version de son
/// bandeau, pris dans le code du profil (`vq-ff1`, par la façade).
pub fn engine_info_json() -> String {
    serde_json::json!({
        "library": "vorqalux_rx",
        "package": env!("CARGO_PKG_NAME"),
        "version": env!("CARGO_PKG_VERSION"),
        "abi_major": ABI_MAJOR,
        "abi_minor": ABI_MINOR,
        "experimental": true,
        "direction": "rx",
        "profiles": [facade::ff1::PROFILE_ID],
        "profile_details": [{
            "id": facade::ff1::PROFILE_ID,
            "revision": facade::ff1::PROFILE_REVISION,
            "banner_version": facade::ff1::VERSION,
        }],
        "accelerations": [],
        "runtime": facade::runtime::version(),
    })
    .to_string()
}

/// Sessions persistées d'un magasin (JSON), sans poignée.
pub fn sessions_json(root: &str) -> Res<String> {
    facade::runtime::list_sessions_json(&PathBuf::from(root)).map_err(fail)
}

/// Sens d'un fichier livré et vérifié (ADR 0019) : JSON `vorqalux-delivered-1` de la règle
/// unique du cœur (`vorqalux_rx::delivered::classify_delivered`, fonction pure, sans fichier ni
/// réseau), sans seconde implémentation. Au-delà de 64 Kio, la règle rend `file` sans lire la
/// suite.
pub fn classify_delivered_json(name: &str, bytes: &[u8]) -> String {
    facade::delivered::classify_delivered(name, bytes).to_json()
}

/// Supprime une session persistée.
pub fn delete_session(root: &str, id: &[u8; 32]) -> Res<()> {
    match facade::runtime::delete_session(Path::new(root), &hex(id)) {
        Ok(true) => Ok(()),
        Ok(false) => Err(Fail::new(
            VQ_E_UNKNOWN_SESSION,
            "[UNKNOWN_SESSION] aucune session de cet identifiant dans le magasin",
        )),
        Err(e) => Err(fail(e)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn consent_and_budgets_are_written_by_the_library_only() {
        let c = session_config(VQRX_CONSENT_MANUAL, 1 << 30, 0, [0; 32], "").unwrap();
        let v: Value = serde_json::from_str(&c).unwrap();
        assert_eq!(v["accept"], "manual");
        assert_eq!(v["resume"], "manual");
        assert_eq!(v["disk_budget_bytes"], 1u64 << 30);
        assert!(v.get("max_file_size_bytes").is_none());
        let c = session_config(
            VQRX_CONSENT_EXPECTED_SHA256,
            9,
            77,
            [0xAB; 32],
            r#"{"input_queue": 64}"#,
        )
        .unwrap();
        let v: Value = serde_json::from_str(&c).unwrap();
        assert_eq!(v["accept"], "first");
        assert_eq!(v["resume"], "manual");
        assert_eq!(v["expect_sha256"], "ab".repeat(32));
        assert_eq!(v["max_file_size_bytes"], 77);
        assert_eq!(v["input_queue"], 64);
        let c = session_config(VQRX_CONSENT_MANUAL_AUTO_RESUME, 9, 0, [0; 32], "").unwrap();
        let v: Value = serde_json::from_str(&c).unwrap();
        assert_eq!(
            (&v["accept"], &v["resume"]),
            (&"manual".into(), &"auto_unless_offered".into())
        );
        let refuse = |consent, budget, sha, adv: &str| {
            session_config(consent, budget, 0, sha, adv)
                .unwrap_err()
                .status
        };
        assert_eq!(
            refuse(VQRX_CONSENT_MANUAL, 0, [0; 32], ""),
            VQ_E_INVALID_CONFIG
        );
        assert_eq!(
            refuse(VQRX_CONSENT_EXPECTED_SHA256, 1, [0; 32], ""),
            VQ_E_INVALID_CONFIG
        );
        assert_eq!(refuse(7, 1, [0; 32], ""), VQ_E_INVALID_CONFIG);
        assert_eq!(refuse(0, 1, [0; 32], "[1]"), VQ_E_INVALID_CONFIG);
        assert_eq!(refuse(0, 1, [0; 32], "{"), VQ_E_INVALID_CONFIG);
        for k in RESERVED_KEYS {
            assert_eq!(
                refuse(0, 1, [0; 32], &format!(r#"{{"{k}": null}}"#)),
                VQ_E_INVALID_CONFIG,
                "{k}"
            );
        }
    }

    #[test]
    fn the_first_finalization_outcome_is_kept_even_an_error() {
        let mut slot: Option<Result<u32, Fail>> = None;
        let e = remember(&mut slot, || Err(Fail::new(VQ_E_IO, "[IO] disque plein"))).unwrap_err();
        assert_eq!(e.status, VQ_E_IO);
        // Le second appel ne refait rien et rend la même erreur.
        let again = remember(&mut slot, || panic!("jamais rappelé")).unwrap_err();
        assert_eq!(again, e);
        let mut ok: Option<Result<u32, Fail>> = None;
        assert_eq!(remember(&mut ok, || Ok(7)).copied(), Ok(7));
        assert_eq!(remember(&mut ok, || Ok(8)).copied(), Ok(7));
    }

    #[test]
    fn names_are_cut_on_a_character_boundary() {
        assert_eq!(cut("abc", 5), "abc");
        assert_eq!(cut("éé", 3), "é");
        assert_eq!(cut("aé", 2), "a");
    }

    /// Relecture du 2026-12-21 (m2) : codes ET messages de toutes les issues de la soumission
    /// d'une image Y8 figés à l'octet (ceux de la 3.0, regroupés dans `submit_code` par la 3.1) ;
    /// seul le message d'un tampon trop court diffère pour une image YUYV.
    #[test]
    fn submit_outcomes_keep_the_3_0_codes_and_messages() {
        let y8 = |o| submit_code(o, false);
        assert_eq!(y8(FastSubmit::Accepted), Ok(VQ_OK));
        assert_eq!(y8(FastSubmit::SkippedStandby), Ok(VQ_SKIPPED));
        let want = [
            (
                FastSubmit::RefusedQueueFull,
                VQ_E_QUEUE_FULL,
                "[QUEUE_FULL] file d'entrée pleine : image perdue (comptée)",
            ),
            (
                FastSubmit::InvalidArgument,
                VQ_E_INVALID_ARGUMENT,
                "[INVALID_ARGUMENT] dimensions ou pas de ligne invalides",
            ),
            (
                FastSubmit::BufferTooSmall,
                VQ_E_BUFFER_TOO_SMALL,
                "[BUFFER_TOO_SMALL] plan Y plus court que (height - 1) * row_stride + width",
            ),
            (
                FastSubmit::Paused,
                VQ_E_PAUSED,
                "[PAUSED] réception en pause : image refusée",
            ),
            (
                FastSubmit::Closed,
                VQ_E_CLOSED,
                "[CLOSED] réception finalisée ou fermée",
            ),
            (
                FastSubmit::UnknownSource,
                VQ_E_INVALID_STATE,
                "[INVALID_STATE] source inconnue",
            ),
            (
                FastSubmit::Internal,
                VQ_E_INTERNAL,
                "[INTERNAL] erreur interne pendant la soumission",
            ),
        ];
        for (o, status, message) in want {
            assert_eq!(y8(o), Err(Fail::new(status, message)), "{o:?}");
            if o != FastSubmit::BufferTooSmall {
                assert_eq!(submit_code(o, true), y8(o), "{o:?} (YUYV)");
            }
        }
        assert_eq!(
            submit_code(FastSubmit::BufferTooSmall, true),
            Err(Fail::new(
                VQ_E_BUFFER_TOO_SMALL,
                "[BUFFER_TOO_SMALL] image YUYV plus courte que (height - 1) * row_stride + 2 * width"
            ))
        );
    }

    #[test]
    fn open_enumerations_tolerate_unknown_values() {
        assert_eq!(state_code("RECEIVING"), VQRX_STATE_RECEIVING);
        assert_eq!(state_code("NOUVEAU"), VQRX_STATE_UNKNOWN);
        assert_eq!(result_code("PASS"), VQRX_RESULT_PASS);
        assert_eq!(result_code("?"), VQRX_RESULT_UNKNOWN);
    }
}
