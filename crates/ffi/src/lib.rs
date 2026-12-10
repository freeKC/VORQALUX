//! `vq-ffi` : pont JNI Android du récepteur VORQALUX.
//!
//! Deux couches :
//!
//! * [`session`] : **cœur en Rust pur**, sans JNI ni `unsafe`, testable sur PC. Une
//!   [`session::NativeSession`] possède un démodulateur ([`vq_phy::Demodulator`], appelé sur le
//!   thread caméra) et un récepteur persistant ([`vq_rx::Receiver`], possédé par un thread de
//!   réception dédié qui fait l'ingestion, les commits et les fsync ; le décodage RaptorQ/Merkle
//!   tourne sur les threads de travail de vq-rx). Le thread caméra ne touche jamais au disque.
//! * [`jni_api`] : fonctions `extern "system"` exportées pour la classe Kotlin
//!   `com.vorqalux.receiver.core.NativeCore` (référence : `crates/ffi/kotlin/NativeCore.kt`).
//!   Seul module de `vq-ffi` où `unsafe` est permis ; aucune panique ne traverse la frontière
//!   (chaque appel passe par `catch_unwind` via `EnvUnowned::with_env`, et le cœur rattrape
//!   lui-même les paniques de ses dépendances).
//!
//! Les handles remis à Kotlin sont des identifiants opaques résolus par [`registry`], jamais des
//! pointeurs : un handle périmé ou inventé produit une erreur propre, pas un accès mémoire
//! invalide.
//!
//! Profil rapide FF1 (lot L8, ADR 0012 D6) : [`session::fast::FastSession`] possède le pipeline
//! temps réel `vq_fast::ff1::Ff1Realtime` et la même chaîne de transport `vq-rx` persistante ;
//! fonctions JNI `nativeFast…` de la même classe `NativeCore`. L'épinglage des fils du pipeline
//! et le relevé du cœur courant ([`affinity`]) ainsi que les mesures du processus ([`sysprobe`])
//! vivent dans la crate système `vq-sys` (étape MIG-6 bis), qui porte leurs appels non sûrs
//! (`sched_setaffinity`, `sched_getcpu`, `clock_gettime`) ; `vq-ffi` les réexporte sous leurs
//! anciens chemins (`vq_ffi::affinity`, `vq_ffi::sysprobe`, `crate::affinity` dans `session`).
//!
//! Aucune dépendance réseau, aucun socket, aucune télémétrie : les traces JSONL sont écrites
//! seulement dans le fichier local demandé par l'application.

pub mod jni_api;
pub mod registry;
pub mod session;

/// Modules système déplacés dans `vq-sys` (MIG-6 bis), réexportés sous leurs anciens chemins.
pub use vq_sys::{affinity, sysprobe};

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
/// bandeau, veille, entre deux états vus).
pub const ABI_MINOR: u32 = 2;
