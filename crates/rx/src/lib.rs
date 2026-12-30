//! `vq-rx` : récepteur persistant VORQALUX (contrat docs/ARCHITECTURE.md §3.7).
//!
//! Chaîne : paquets V1 (fragments de 32 octets) ou symboles bulk de 256 octets → assemblage
//! avec détection de conflits → tampon borné avant manifeste → session attachée au
//! manifest_id complet → magasin de symboles sur disque → décodage RaptorQ (vq-fountain) →
//! preuve Merkle (vq-content) → `file.part` + `commits.log` → SHA-256 final → publication.
//!
//! Invariants (DOSSIER §1.1, §5, §8 ; ARCHITECTURE §5) :
//! - seuls des octets prouvés par Merkle entrent dans `file.part` comme VERIFIED ; aucun fichier
//!   n'est publié avant le SHA-256 complet ;
//! - un chunk VERIFIED n'est jamais perdu : son entrée de journal n'est écrite qu'après fsync
//!   de ses octets, et la reprise tronque seulement des queues déchirées ;
//! - mémoire bornée : 12 octets d'état par chunk, LRU pour l'assemblage, la déduplication,
//!   les décodeurs actifs et l'index des fragments persistés de quelques blocs, tampon avant
//!   manifeste de 4 Mio ; aucun index global par symbole ni par fragment ;
//! - fragments V1 des symboles sources incomplets persistés à leur éviction du LRU
//!   d'assemblage (DOSSIER §8), sous plafond disque, pour être complétés à la visite suivante
//!   du bloc ou après un redémarrage ([`Limits::persist_fragments`]) ;
//! - identité d'une version de symbole : empreinte SHA-256 tronquée à 64 bits, jamais le CRC32C
//!   (affine, donc falsifiable à CRC égal) ;
//! - aucune éviction ni aucun rejet silencieux : chaque perte est comptée ([`Counters`]) ;
//! - aucun accès réseau, aucun `unsafe`, aucun appel à l'horloge système dans la logique.
//!
//! Profil rapide FF1 (ADR 0012, lot L4) : [`ff1`] remet les blocs des états décodés au même
//! récepteur par `ingest_manifest` et `ingest_symbol` (limites [`ff1::ff1_limits`]).
//!
//! Stockage (MIG-9c, docs/product/SDK_ARCHITECTURE.md § 10.1) : tous les fichiers passent par le
//! trait synchrone [`Storage`] ; [`Receiver::open`] l'enracine dans un répertoire
//! ([`FsStorage`]), [`Receiver::with_storage`] accepte tout stockage, dont [`MemoryStorage`].
//!
//! Contenu livré (ADR 0019) : [`delivered::classify_delivered`] reconnaît, après la
//! vérification du SHA-256, un fichier livré comme fichier, texte ou lien ; fonction pure, sans
//! entrée ni sortie, disponible avec ou sans features.
//!
//! Features (actives par défaut) : `fs` ([`FsStorage`], [`Receiver::open`],
//! [`Receiver::session_dir`], [`FinalFile::path`]) et `threads` (fils de décodage de
//! [`Limits::worker_threads`] ; sans elle, décodage sur le fil appelant, mêmes résultats). Sans
//! features, la crate ne touche ni au système de fichiers ni aux fils (WebAssembly).
//! `experimental` (MIG-9e, règle DEP-6, active par défaut) : transmise à `vq-ff1`, elle rend
//! admissible le jeu de codes FF1 expérimental (`Ff1CodeSet::WithExperimental`) par
//! [`ff1::Ff1Ingest`] ; sans elle, codes décidés 0 à 3 seuls.
//!
//! Usage :
//!
//! ```no_run
//! # #[cfg(feature = "fs")]
//! # fn main() -> Result<(), vq_rx::RxError> {
//! use vq_rx::{Limits, Receiver};
//! let mut rx = Receiver::open(std::path::Path::new("recv"), Limits::default())?;
//! # let packets: Vec<vq_wire::PacketV1> = Vec::new();
//! for (t, pkt) in packets.iter().enumerate() {
//!     rx.set_time(t as u64);
//!     rx.ingest_v1(pkt);
//!     if let Some(m) = rx.pending_manifest() {
//!         // L'interface affiche m.name / m.file_size et demande l'accord de l'utilisateur.
//!         rx.confirm(m.manifest_id)?;
//!     }
//!     rx.poll()?;
//! }
//! if rx.snapshot().chunks.verified == rx.snapshot().chunk_count {
//!     let done = rx.finalize()?;
//!     println!("{} vérifié", done.path.display());
//! }
//! # Ok(()) }
//! # #[cfg(not(feature = "fs"))]
//! # fn main() {}
//! ```

#![forbid(unsafe_code)]

mod assembly;
mod commits;
mod decode;
pub mod delivered;
mod error;
pub mod ff1;
#[cfg(feature = "fs")]
mod fs_storage;
mod funnel;
mod limits;
mod lru;
pub mod multi;
mod progress;
mod receiver;
mod session;
mod short;
mod storage;
mod store;
mod util;

pub use commits::verified_entry_len;
pub use error::RxError;
#[cfg(feature = "fs")]
pub use fs_storage::FsStorage;
pub use funnel::{Funnel, FunnelGeometry, FunnelRates, PhyCounters, FUNNEL_VERSION};
pub use limits::{Limits, GIB, MIB};
pub use progress::{
    ChunkCell, ChunkCounts, ChunkState, Counters, FinalFile, ManifestInfo, MemoryReport, Progress,
    RxState, MAX_MAP_CELLS,
};
pub use receiver::{
    FragmentOutcome, IngestOutcome, ManifestOutcome, ManifestReject, Receiver, ResumeRule,
    SymbolOutcome,
};
pub use short::ShortPathCounters;
pub use storage::{
    ListVisitor, MemoryStorage, OpenMode, Storage, StorageEntry, StorageFile, StorePath,
};

/// Taille d'un enregistrement de symbole sur disque (bloc, ESI, 256 octets, CRC32C).
pub const SYMBOL_RECORD_LEN: usize = store::RECORD_LEN;

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_petits;
