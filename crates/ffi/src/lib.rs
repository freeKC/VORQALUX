//! `vq-ffi` : pont JNI Android du récepteur VORQALUX.
//!
//! Depuis l'étape MIG-7a (`docs/product/SDK_ARCHITECTURE.md` § 17), `vq-ffi` ne garde que la
//! liaison JNI et la table des poignées ; le cœur vit dans la crate `vorqalux-rx` :
//!
//! * [`session`] : **cœur en Rust pur**, sans JNI ni `unsafe`, testable sur PC, réexport sous
//!   son ancien chemin du runtime de réception `vorqalux_rx::runtime` (EXPÉRIMENTAL, mêmes
//!   types). Une [`session::NativeSession`] possède un démodulateur (`vq_phy::Demodulator`,
//!   appelé sur le thread caméra) et un récepteur persistant (`vq_rx::Receiver`, possédé par un
//!   thread de réception dédié qui fait l'ingestion, les commits et les fsync ; le décodage
//!   RaptorQ/Merkle tourne sur les threads de travail de vq-rx). Le thread caméra ne touche
//!   jamais au disque.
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
//! anciens chemins (`vq_ffi::affinity`, `vq_ffi::sysprobe`) et le runtime les appelle
//! directement. Les constantes [`ABI_VERSION`] et [`ABI_MINOR`] sont définies avec le runtime et
//! réexportées ici sous leurs anciens chemins.
//!
//! Reconnaissance du contenu livré (ADR 0019, ABI 2.6) : [`delivered`] porte en Rust pur le
//! contrat de `nativeClassifyDelivered`, qui appelle la règle unique du cœur
//! (`vorqalux_rx::delivered`) sans la recopier.
//!
//! Aucune dépendance réseau, aucun socket, aucune télémétrie : les traces JSONL sont écrites
//! seulement dans le fichier local demandé par l'application.

pub mod delivered;
pub mod jni_api;
pub mod registry;

/// Runtime de réception descendu dans `vorqalux-rx` (MIG-7a), réexporté sous son ancien chemin
/// (`vq_ffi::session::…` désigne les mêmes éléments que `vorqalux_rx::runtime::…`).
pub use vorqalux_rx::runtime as session;

/// Constantes de l'interface native, définies avec le runtime (MIG-7a), réexportées sous leurs
/// anciens chemins : voir [`vorqalux_rx::runtime::ABI_VERSION`] et
/// [`vorqalux_rx::runtime::ABI_MINOR`] (mêmes valeurs : 2 et 7).
pub use vorqalux_rx::runtime::{ABI_MINOR, ABI_VERSION};

/// Modules système déplacés dans `vq-sys` (MIG-6 bis), réexportés sous leurs anciens chemins.
pub use vq_sys::{affinity, sysprobe};
