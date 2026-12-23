//! Cœur natif en Rust pur (aucun JNI, aucun `unsafe`), piloté par `jni_api` sur Android et
//! directement par les tests sur PC.
//!
//! # Threads
//!
//! * **Thread caméra** (appelant de [`NativeSession::process_frame`]) : valide le plan Y,
//!   démodule (éventuellement sur un pool rayon dédié), copie les paquets valides dans un lot
//!   de taille fixe et le dépose par `try_send` dans une file bornée. Jamais d'E/S disque, jamais
//!   d'attente sur le récepteur, aucune allocation sur le chemin nominal (tampons du
//!   démodulateur et du rapport réutilisés, lot sur la pile, cases de la file préallouées).
//!   Le tampon de l'image n'est jamais conservé après le retour.
//! * **Thread de réception** (`vq-rx-ingest`) : possède le [`vq_rx::Receiver`] ; ingestion,
//!   commits, fsync par lots, finalisation automatique, fenêtre de débit, trace JSONL.
//! * **Threads de décodage** de vq-rx (`decode_threads`, 0 à 2) : RaptorQ + preuve Merkle.
//! * **Appels de l'interface** (instantané, confirmation, pause…) : verrou court sur l'état de
//!   réception ; la finalisation manuelle (SHA-256 complet) est bloquante et doit être appelée
//!   hors du thread principal.
//!
//! # Horloge
//!
//! L'horloge du récepteur (`Receiver::set_time`) est une horloge monotone native
//! ([`std::time::Instant`], `CLOCK_MONOTONIC` sur Android) partant de la création du handle.

pub mod config;
pub mod error;
pub mod fast;
pub mod frame;
pub mod framedump;
pub mod funnel;
pub(crate) mod rxcore;
pub mod snapshot;
pub mod store;
pub mod telemetry;
pub mod trace;
pub mod util;
pub mod window;

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{sync_channel, SyncSender, TrySendError};
use std::sync::{Arc, Mutex, TryLockError};
use std::thread::JoinHandle;
use std::time::Instant;

use serde::Serialize;
use vq_phy::demod::{CaptureReport, CaptureStatus, DemodConfig, Demodulator};
use vq_phy::frame::FrameMeta;
use vq_rx::Receiver;

pub use config::Config;
pub use error::{FfiError, JavaException};
pub use frame::{codes, FrameInput, FrameRejection};
pub use rxcore::LaneRx;
pub use snapshot::Snapshot;
pub use store::{delete_session, list_sessions, SessionSummary};

use error::panic_message;
use frame::Batch;
use framedump::{DumpStatus, FrameDumper, FrameResult};
use rxcore::RxCore;
use store::StoreLease;
use telemetry::Telemetry;
use util::{hex, lock, parse_hex32};

/// Démodulateur et tampons réutilisés d'une image à l'autre.
pub(crate) struct DemodCore {
    demod: Demodulator,
    config: DemodConfig,
    report: Option<CaptureReport>,
    pool: Option<rayon::ThreadPool>,
    seq: u64,
}

impl DemodCore {
    fn new(demod_threads: usize) -> Result<DemodCore, FfiError> {
        let config = DemodConfig {
            parallel: demod_threads > 0,
            ..DemodConfig::default()
        };
        let pool = if demod_threads > 0 {
            Some(
                rayon::ThreadPoolBuilder::new()
                    .num_threads(demod_threads)
                    .thread_name(|i| format!("vq-demod-{i}"))
                    .build()
                    .map_err(|e| FfiError::Internal(format!("pool de démodulation : {e}")))?,
            )
        } else {
            None
        };
        Ok(DemodCore {
            demod: Demodulator::new(config.clone()),
            config,
            report: None,
            pool,
            seq: 0,
        })
    }

    /// Démodule ; `false` si une panique a été rattrapée (démodulateur réinitialisé).
    fn decode(&mut self, plane: &[u8], meta: &FrameMeta) -> bool {
        let DemodCore {
            demod,
            report,
            pool,
            ..
        } = self;
        let r = catch_unwind(AssertUnwindSafe(|| {
            let mut run = || match report.as_mut() {
                Some(rep) => demod.decode_capture_into(plane, meta, rep),
                None => *report = Some(demod.decode_capture(plane, meta)),
            };
            match pool.as_ref() {
                Some(p) => p.install(run),
                None => run(),
            }
        }));
        if r.is_err() {
            self.demod = Demodulator::new(self.config.clone());
            self.report = None;
            return false;
        }
        true
    }
}

/// État partagé entre le thread caméra, le thread de réception et l'interface.
pub(crate) struct Shared {
    pub config: Config,
    epoch: Instant,
    pub closed: AtomicBool,
    pub paused: AtomicBool,
    pub demod: Mutex<DemodCore>,
    pub telemetry: Mutex<Telemetry>,
    pub rx: Mutex<Option<RxCore>>,
    pub tx: SyncSender<Batch>,
    /// Enregistreur d'images (diagnostic opt-in) : le thread caméra n'y accède que par
    /// `try_lock` (jamais d'attente).
    pub dump: Mutex<DumpSlot>,
    lease: Mutex<Option<StoreLease>>,
    store: PathBuf,
}

impl Shared {
    /// Horloge monotone de la session (ms depuis la création du handle).
    pub fn now_ms(&self) -> u64 {
        u64::try_from(self.epoch.elapsed().as_millis()).unwrap_or(u64::MAX)
    }

    pub fn now_ns(&self) -> u64 {
        u64::try_from(self.epoch.elapsed().as_nanos()).unwrap_or(u64::MAX)
    }
}

/// Enregistreur d'images actif et bilan du dernier enregistrement arrêté.
#[derive(Default)]
pub(crate) struct DumpSlot {
    pub active: Option<FrameDumper>,
    pub last: Option<DumpStatus>,
}

impl DumpSlot {
    /// État à afficher : l'enregistrement en cours, sinon le bilan du dernier.
    pub fn status(&self) -> Option<DumpStatus> {
        self.active
            .as_ref()
            .map(FrameDumper::status)
            .or_else(|| self.last.clone())
    }

    /// Arrête l'enregistrement en cours (hors de tout autre verrou de la session).
    fn take_active(&mut self) -> Option<FrameDumper> {
        self.active.take()
    }
}

/// Fichier final vérifié rendu par [`NativeSession::finalize`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FinalResult {
    pub path: String,
    pub size: u64,
    /// SHA-256 calculé par le récepteur sur la totalité du fichier, égal à celui du manifeste.
    pub sha256: String,
    pub safe_name: String,
    pub manifest_id: String,
}

/// Session native : un magasin, un démodulateur, un récepteur.
pub struct NativeSession {
    shared: Arc<Shared>,
    thread: Mutex<Option<JoinHandle<()>>>,
}

impl NativeSession {
    /// Ouvre le magasin `store` (créé si absent, ouvert par un seul handle à la fois) avec la
    /// configuration JSON `config_json` (voir [`config`]).
    pub fn create(store: &Path, config_json: &str) -> Result<NativeSession, FfiError> {
        let config = Config::parse(config_json)?;
        let lease = StoreLease::acquire(store)?;
        let rx = Receiver::open(lease.path(), config.limits())?;
        let demod = DemodCore::new(config.demod_threads)?;
        let (tx, batches) = sync_channel::<Batch>(config.backlog_frames);
        let shared = Arc::new(Shared {
            store: lease.path().to_path_buf(),
            config,
            epoch: Instant::now(),
            closed: AtomicBool::new(false),
            paused: AtomicBool::new(false),
            demod: Mutex::new(demod),
            telemetry: Mutex::new(Telemetry::default()),
            rx: Mutex::new(Some(RxCore::new(rx))),
            tx,
            dump: Mutex::new(DumpSlot::default()),
            lease: Mutex::new(Some(lease)),
        });
        let worker = Arc::clone(&shared);
        let thread = std::thread::Builder::new()
            .name("vq-rx-ingest".into())
            .spawn(move || rxcore::run(worker, batches))
            .map_err(|e| FfiError::io("création du thread de réception", e))?;
        Ok(NativeSession {
            shared,
            thread: Mutex::new(Some(thread)),
        })
    }

    /// Magasin ouvert (chemin canonique).
    pub fn store_dir(&self) -> &Path {
        &self.shared.store
    }

    pub fn config(&self) -> &Config {
        &self.shared.config
    }

    /// Démodule le plan Y `plane` et dépose ses paquets valides pour ingestion. Retourne le
    /// nombre de paquets valides (≥ 0) ou un code négatif de [`codes`]. N'échoue jamais par
    /// panique ; ne conserve aucune référence à `plane` après le retour.
    pub fn process_frame(&self, plane: &[u8], input: &FrameInput) -> i32 {
        let s = &*self.shared;
        if s.closed.load(Ordering::Acquire) {
            return codes::E_CLOSED;
        }
        if s.paused.load(Ordering::Acquire) {
            lock(&s.telemetry).frames_paused += 1;
            return codes::E_PAUSED;
        }
        let mut demod = match s.demod.try_lock() {
            Ok(g) => g,
            Err(TryLockError::WouldBlock) => {
                lock(&s.telemetry).frames_busy += 1;
                return codes::E_BUSY;
            }
            Err(TryLockError::Poisoned(p)) => p.into_inner(),
        };
        let seq = demod.seq;
        demod.seq = demod.seq.wrapping_add(1);
        let meta = match input.to_meta(seq, plane.len()) {
            Ok(m) => m,
            Err(r) => {
                let mut t = lock(&s.telemetry);
                t.frames_invalid += 1;
                t.last_frame_error = Some(r.message());
                return r.code();
            }
        };
        let t0 = Instant::now();
        let ok = demod.decode(plane, &meta);
        let proc_ns = u64::try_from(t0.elapsed().as_nanos()).unwrap_or(u64::MAX);
        let now = s.now_ms();
        if !ok {
            let mut t = lock(&s.telemetry);
            t.demod_panics += 1;
            t.last_frame_error = Some("panique du démodulateur rattrapée".into());
            return codes::E_INTERNAL;
        }
        let Some(report) = demod.report.as_ref() else {
            return codes::E_INTERNAL;
        };
        if let CaptureStatus::InvalidInput(msg) = &report.status {
            let mut t = lock(&s.telemetry);
            t.frames_invalid += 1;
            t.last_frame_error = Some(msg.clone());
            return codes::E_INVALID_ARGUMENT;
        }
        let mut batch = Batch::empty();
        let n = batch.fill(&report.observations);
        // Les paquets de l'image sont comptés (télémétrie) AVANT d'être déposés : un paquet ingéré
        // par le thread de réception est toujours déjà compté côté PHY, ce qui garantit
        // l'invariant I6 de docs/TRACE_FUNNEL.md (`phy_packets_valid − phy_packets_dropped ≥
        // packets_accepted + packets_invalid`) pour tout relevé. `try_send` ne bloque jamais.
        let rc = {
            let mut t = lock(&s.telemetry);
            t.record_frame(report, now, proc_ns, (input, meta.rotation_deg));
            if matches!(report.status, CaptureStatus::Locked) {
                t.record_tiles(report, demod.config.min_decode_snr);
            }
            let sent = if n == 0 { Ok(()) } else { s.tx.try_send(batch) };
            match sent {
                Ok(()) => {
                    if n > 0 {
                        t.batches_sent += 1;
                    }
                    n as i32
                }
                Err(TrySendError::Full(_)) | Err(TrySendError::Disconnected(_)) => {
                    t.frames_backlog_dropped += 1;
                    t.packets_backlog_dropped += n as u64;
                    codes::E_BACKLOG_FULL
                }
            }
        };
        // Enregistreur d'images : copie + dépôt non bloquant, jamais d'attente du verrou.
        let mut slot = match s.dump.try_lock() {
            Ok(g) => Some(g),
            Err(TryLockError::WouldBlock) => None,
            Err(TryLockError::Poisoned(p)) => Some(p.into_inner()),
        };
        if let Some(dumper) = slot.as_deref_mut().and_then(|g| g.active.as_mut()) {
            dumper.offer(plane, input, seq, now, FrameResult::of(report, proc_ns));
        }
        drop(slot);
        rc
    }

    /// Exécute `f` sur l'état de réception (verrou court), erreurs fatales comprises.
    fn with_core<T>(
        &self,
        f: impl FnOnce(&mut RxCore, &Shared) -> Result<T, FfiError>,
    ) -> Result<T, FfiError> {
        let s = &*self.shared;
        let mut guard = lock(&s.rx);
        let core = guard.as_mut().ok_or(FfiError::Closed)?;
        core.check()?;
        match catch_unwind(AssertUnwindSafe(|| f(core, s))) {
            Ok(r) => r,
            Err(p) => {
                let m = panic_message(p.as_ref());
                core.fatal = Some(m.clone());
                Err(FfiError::Internal(format!("panique rattrapée : {m}")))
            }
        }
    }

    /// Instantané complet (structures Rust).
    pub fn snapshot(&self) -> Result<Snapshot, FfiError> {
        let paused = self.shared.paused.load(Ordering::Acquire);
        let s = &*self.shared;
        let mut guard = lock(&s.rx);
        let core = guard.as_mut().ok_or(FfiError::Closed)?;
        let r = catch_unwind(AssertUnwindSafe(|| {
            let progress = core.rx.snapshot();
            let tele = lock(&s.telemetry).clone();
            let now = s.now_ms();
            let backlog = tele.batches_sent.saturating_sub(core.batches_ingested);
            let dump = lock(&s.dump).status();
            let inputs = snapshot::Inputs {
                core,
                progress: &progress,
                tele: &tele,
                now_ms: now,
                paused,
                dump,
            };
            snapshot::build(&inputs, now, backlog)
        }));
        r.map_err(|p| FfiError::Internal(format!("instantané : {}", panic_message(p.as_ref()))))
    }

    /// Instantané JSON (contrat de `nativeSnapshotJson`).
    pub fn snapshot_json(&self) -> Result<String, FfiError> {
        let snap = self.snapshot()?;
        serde_json::to_string(&snap).map_err(|e| FfiError::Internal(e.to_string()))
    }

    /// Accord de l'utilisateur pour le manifeste `manifest_id_hex` (en attente, ou session
    /// persistée de même identifiant : reprise). Annule un refus local antérieur.
    pub fn confirm(&self, manifest_id_hex: &str) -> Result<(), FfiError> {
        let id = parse_id(manifest_id_hex)?;
        self.with_core(|core, s| {
            core.rejected.retain(|r| r != &id);
            core.rx.confirm(id)?;
            core.refresh_attach(s.now_ms(), s);
            Ok(())
        })
    }

    /// Refus local : le manifeste n'est plus proposé pendant la vie du handle ; rien n'est écrit.
    pub fn reject(&self, manifest_id_hex: &str) -> Result<(), FfiError> {
        let id = parse_id(manifest_id_hex)?;
        self.with_core(|core, _| {
            let known = core
                .rx
                .pending_manifest()
                .is_some_and(|m| m.manifest_id == id)
                || core.rx.sessions().iter().any(|m| m.manifest_id == id);
            if !known {
                return Err(FfiError::from(vq_rx::RxError::UnknownManifest));
            }
            core.reject(id);
            Ok(())
        })
    }

    /// Reprise explicite d'une session persistée (écran « Reprendre »), sans attendre son
    /// manifeste à l'écran.
    pub fn resume_session(&self, manifest_id_hex: &str) -> Result<(), FfiError> {
        let id = parse_id(manifest_id_hex)?;
        self.with_core(|core, s| {
            core.rejected.retain(|r| r != &id);
            core.rx.resume_session(id)?;
            core.refresh_attach(s.now_ms(), s);
            Ok(())
        })
    }

    /// Pause de la réception : images ignorées sans démodulation, tampons rendus durables.
    pub fn pause(&self) -> Result<(), FfiError> {
        self.shared.paused.store(true, Ordering::Release);
        self.with_core(|core, s| {
            if core.paused {
                return Ok(());
            }
            core.paused = true;
            core.rx.pause();
            core.rx.flush()?;
            core.trace_event("pause", s.now_ms(), s, None)
        })
    }

    pub fn resume(&self) -> Result<(), FfiError> {
        let r = self.with_core(|core, s| {
            if !core.paused {
                return Ok(());
            }
            core.paused = false;
            core.rx.resume();
            core.trace_event("resume", s.now_ms(), s, None)
        });
        self.shared.paused.store(false, Ordering::Release);
        r
    }

    /// Rend durable tout ce qui est tamponné (mise en arrière-plan).
    pub fn flush(&self) -> Result<(), FfiError> {
        self.with_core(|core, _| Ok(core.rx.flush()?))
    }

    /// Finalisation : termine les décodages, vérifie le SHA-256 de la totalité du fichier
    /// reconstruit contre le manifeste, publie `final/<nom assaini>`. Bloquant (lecture
    /// complète du fichier). Idempotent : rend le fichier déjà publié.
    pub fn finalize(&self) -> Result<FinalResult, FfiError> {
        self.with_core(|core, _| {
            core.rx.run_until_idle()?;
            let f = core.rx.finalize()?;
            let manifest_id = core
                .rx
                .snapshot()
                .manifest
                .map(|m| hex(&m.manifest_id))
                .unwrap_or_default();
            Ok(FinalResult {
                path: f.path.to_string_lossy().into_owned(),
                size: f.size,
                sha256: hex(&f.sha256),
                safe_name: f.safe_name,
                manifest_id,
            })
        })
    }

    /// Finalisation, résultat en JSON (contrat de `nativeFinalize`).
    pub fn finalize_json(&self) -> Result<String, FfiError> {
        let f = self.finalize()?;
        serde_json::to_string(&f).map_err(|e| FfiError::Internal(e.to_string()))
    }

    /// Démarre une trace JSONL locale dans `path` (remplace la trace en cours).
    pub fn start_trace(&self, path: &Path) -> Result<(), FfiError> {
        let w = trace::TraceWriter::create(path)?;
        self.with_core(|core, s| {
            if core.trace.is_some() {
                core.stop_trace(s.now_ms(), s)?;
            }
            core.start_trace(w, s.now_ms(), s)
        })
    }

    pub fn stop_trace(&self) -> Result<(), FfiError> {
        self.with_core(|core, s| core.stop_trace(s.now_ms(), s))
    }

    /// Démarre l'enregistrement d'images caméra (diagnostic opt-in) dans `dir` : une image
    /// démodulée sur `every_n`, au plus `max_frames` images et `max_bytes` octets (budget fixé
    /// par l'application, ramené à [`framedump::MAX_BYTES`] au plus ; 0 refusé). Remplace un
    /// enregistrement en cours.
    pub fn start_frame_dump(
        &self,
        dir: &Path,
        every_n: u32,
        max_frames: u32,
        max_bytes: u64,
    ) -> Result<(), FfiError> {
        if self.shared.closed.load(Ordering::Acquire) {
            return Err(FfiError::Closed);
        }
        let dumper = FrameDumper::start(dir, every_n, max_frames, max_bytes)?;
        let previous = {
            let mut slot = lock(&self.shared.dump);
            let previous = slot.take_active();
            slot.active = Some(dumper);
            previous
        };
        // Arrêt de l'ancien hors du verrou (attente de son thread d'écriture).
        drop(previous.map(FrameDumper::stop));
        Ok(())
    }

    /// Arrête l'enregistrement d'images (les images déjà confiées sont écrites). Sans effet si
    /// aucun enregistrement n'est en cours.
    pub fn stop_frame_dump(&self) -> Result<(), FfiError> {
        let active = lock(&self.shared.dump).take_active();
        if let Some(d) = active {
            let last = d.stop();
            lock(&self.shared.dump).last = Some(last);
        }
        Ok(())
    }

    /// État de l'enregistreur d'images (en cours, sinon bilan du dernier).
    pub fn frame_dump_status(&self) -> Option<DumpStatus> {
        lock(&self.shared.dump).status()
    }

    /// Statut thermique Android (`PowerManager.THERMAL_STATUS_*`, -1 : inconnu).
    pub fn set_thermal_status(&self, status: i32) -> Result<(), FfiError> {
        self.with_core(|core, _| {
            core.thermal_status = (status >= 0).then_some(status);
            Ok(())
        })
    }

    /// Ferme la session : arrête le thread de réception après ingestion de la file, rend tout
    /// durable, ferme la trace, libère le magasin. Idempotent.
    pub fn close(&self) {
        let s = &*self.shared;
        s.closed.store(true, Ordering::Release);
        if let Some(h) = lock(&self.thread).take() {
            // Une panique hors des zones rattrapées du thread ne doit pas se propager ici.
            let _ = h.join();
        }
        let _ = self.stop_frame_dump();
        let core = lock(&s.rx).take();
        if let Some(mut core) = core {
            let now = s.now_ms();
            let _ = catch_unwind(AssertUnwindSafe(|| {
                let _ = core.stop_trace(now, s);
                let _ = core.rx.flush();
                drop(core);
            }));
        }
        drop(lock(&s.lease).take());
    }
}

impl Drop for NativeSession {
    fn drop(&mut self) {
        self.close();
    }
}

fn parse_id(s: &str) -> Result<[u8; 32], FfiError> {
    parse_hex32(s.trim()).ok_or_else(|| {
        FfiError::InvalidArgument("manifest_id : 64 chiffres hexadécimaux attendus".into())
    })
}

/// Version de l'interface native (JSON + signatures JNI). Incrémentée à toute modification
/// incompatible ; Kotlin la compare à sa propre constante au chargement. 2 : profil rapide FF1
/// (fonctions `nativeFast…`, lot L8).
pub const ABI_VERSION: u32 = 2;

/// Version mineure de l'interface (règle de `docs/product/PUBLIC_API_DESIGN.md` § 16 : nouvelles
/// fonctions et nouveaux champs JSON = mineure ; retrait ou changement de sens = majeure). Kotlin
/// exige `abi == ABI_VERSION` et `abi_minor ≥` son minimum. 1 : sources multiples EXPÉRIMENTALES
/// de la session rapide (`nativeFastSubmitFrameSource`, `nativeFastDeclareSource`,
/// `nativeFastStopSource`, champs `sources` et `fusion` de l'instantané). 2 : veille des sources
/// sans bandeau (code de soumission 1 `SKIPPED_STANDBY` ; entrée après `standby_after_frames`
/// images TRAITÉES sans bandeau, exemption `standby_exempt`), mesures par source (temps visé,
/// gels mesurés au front, retards, types, coût des réveils), jamais vus séparés (absence de
/// bandeau, veille, entre deux états vus). 3 : champ `ruler_purity` de la configuration rapide
/// (pureté minimale des règles latérales, REC-H-01 ; défaut 0.95, décodage inchangé), tracé dans
/// `config` ; une bibliothèque plus ancienne refuse ce champ (champ inconnu), l'appelant vérifie
/// `abi_minor ≥ 3` avant de l'envoyer. 4 : défaut de `ruler_purity` passé à 0.70 (décision du
/// 2026-12-12, REC-H-01) ; un appelant qui veut l'ancien comportement envoie 0.95. 5 : champs
/// `symbols_needed` (C·K) et `symbols_useful` (Σ min(symboles complets du chunk, K), K par chunk
/// vérifié, reprise comprise) dans l'objet `progress` des instantanés P0 et FF1 (progression
/// exacte de la collecte) ; absents avant 2.5, l'appelant garde alors son estimation. 6 :
/// fonction `nativeClassifyDelivered` de la liaison JNI (ADR 0019, `IND-I2-20`), sans poignée :
/// JSON `vorqalux-delivered-1` de la règle `crate::delivered::classify_delivered` ; aucun champ
/// ni aucun comportement existant ne change ; une bibliothèque plus ancienne lève
/// `UnsatisfiedLinkError` à son premier appel. 7 : aucune fonction ni aucun champ nouveau, des
/// valeurs changent (mineure prise sur le précédent de la 4 : écart à la règle ci-dessus, décrit dans
/// l'ADR 0018, précision du 2026-12-23, confirmée par le propriétaire le même jour) : `symbols_needed` et
/// `symbols_useful` ne comptent plus le bourrage connu du dernier chunk (`vq_rx::Progress`,
/// ADR 0022) ; un petit fichier peut finir avant K symboles reçus ; `host` de `nativeClassifyDelivered` est garanti en minuscules ASCII
/// (des bibliothèques 2.6 ont porté les deux formes).
pub const ABI_MINOR: u32 = 7;

/// Version et ABI (contrat de `nativeVersion`).
#[derive(Debug, Clone, Serialize)]
pub struct VersionInfo {
    pub abi: u32,
    /// Version mineure (fonctions et champs ajoutés sans rupture).
    pub abi_minor: u32,
    pub crate_name: &'static str,
    pub version: &'static str,
    pub git_commit: Option<&'static str>,
    pub target_arch: &'static str,
    pub target_os: &'static str,
    pub build_profile: &'static str,
    pub profile: &'static str,
    pub packet_format: &'static str,
    /// Profils pris en charge : `P0` (`nativeCreate`…) et `FF1` (`nativeFast…`, ABI 2).
    pub profiles: [&'static str; 2],
}

pub fn version() -> VersionInfo {
    VersionInfo {
        abi: crate::runtime::ABI_VERSION,
        abi_minor: crate::runtime::ABI_MINOR,
        // Le runtime porte encore l'identité du paquet de liaison (vq-ffi), figée ici depuis MIG-7a
        // (égalité avec le Cargo.toml de vq-ffi vérifiée par crates/ffi/tests/runtime_reexport.rs) ;
        // à régler avec l'ABI 3 (MIG-10).
        crate_name: "vq-ffi",
        version: "0.3.0",
        git_commit: trace::GIT_COMMIT,
        target_arch: std::env::consts::ARCH,
        target_os: std::env::consts::OS,
        build_profile: if cfg!(debug_assertions) {
            "debug"
        } else {
            "release"
        },
        profile: "P0",
        packet_format: "V1",
        profiles: ["P0", "FF1"],
    }
}

pub fn version_json() -> String {
    serde_json::to_string(&version())
        .unwrap_or_else(|_| format!("{{\"abi\":{}}}", crate::runtime::ABI_VERSION))
}

/// Liste JSON des sessions persistées du magasin (contrat de `nativeListSessionsJson`).
pub fn list_sessions_json(store: &Path) -> Result<String, FfiError> {
    #[derive(Serialize)]
    struct Listing {
        abi: u32,
        store_open: bool,
        sessions: Vec<SessionSummary>,
    }
    let listing = Listing {
        abi: crate::runtime::ABI_VERSION,
        store_open: store::is_open(store),
        sessions: list_sessions(store)?,
    };
    serde_json::to_string(&listing).map_err(|e| FfiError::Internal(e.to_string()))
}
