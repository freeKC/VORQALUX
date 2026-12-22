//! Profil rapide FF1 (ADR 0012), lot L3 : format de trame et bibliothèque hors E/S.
//!
//! Tout ce qu'il faut pour (1) fabriquer l'image d'un état FF1 à partir de charges utiles de
//! blocs ([`render`]) et (2) retrouver ces charges utiles à partir d'images de caméra, en
//! aveugle ([`receiver`]), sans fenêtre, sans caméra, sans fichier. La spécification normative
//! est `research/reports/FF1_L3_format.md` (§2) ; ce module en est l'implémentation de référence.
//!
//! | Module | Contenu |
//! |---|---|
//! | [`geometry`] | réglages annoncés (`L`, `H`, `M`, `c`, code), validation bornée, géométrie dérivée : zone de données, blocs par état, bourrage, permutation π (partagée), cache des géométries d'une session |
//! | [`banner`] | bandeau de 20 octets (version 0xF1) + CRC32C + RS(32, 24), ancré à `x = 10M` ; clé de session |
//! | [`program`] | programme de types d'une session mêlée (révision FF1-H) : grammaire `--program`, validation, disposition, table `T` |
//! | [`packet`] | charge utile d'un bloc : en-tête de 8 octets + `m` symboles de 256 octets |
//! | [`render`] | image luma d'un état (tampon réutilisable) |
//! | [`front`] | front de réception FF1 (marqueurs, amorçage sans connaître `L × H`, bandeaux, règles, démodulation) |
//! | [`decode`] | état assemblé → LLR (pilotes ET bourrage connus) → π⁻¹ → débrouillage → `BlockCodec` par lots de 16 |
//! | [`neighbor`] | égaliseur à voisinage aveugle avant l'étalonnage (lot L8c, EXPÉRIMENTAL, coupé par défaut) |
//! | [`receiver`] | enchaînement complet, époques, compte rendu par état |
//! | [`track`] | suivi des marqueurs par région (lot L8a) |
//! | [`types`] | session mêlée côté récepteur (révision FF1-H) : table `T` apprise des bandeaux, filtre `--types`, politique de saut |
//! | `realtime` | pipeline temps réel : fils à grain grossier, files bornées, dégradation graduée (lot L8a) ; feature `threads` |
//!
//! Générateur (`FORMAT.md` §2) : les niveaux des pilotes, les bits de bourrage et la charge de
//! la mire sont tirés de `stream_key(étiquette_u64, GEN_COND, compteur, flux)` (flux 3, 4, 5) ;
//! `étiquette_u64` = les 8 octets de l'étiquette lus en gros-boutiste.

pub mod decode;
pub mod front;
pub mod neighbor;
// Pipeline temps réel à fils (MIG-9d) : feature `threads`, active par défaut. Sans elle, le
// récepteur hors ligne (`Ff1Receiver`) reste entier, sur le fil appelant.
#[cfg(feature = "threads")]
pub mod realtime;
pub mod receiver;
pub mod track;
pub mod types;
mod view;

// Modules et éléments de format : définis dans vq-ff1 depuis MIG-4, réexportés ici sous leurs
// anciens chemins (mêmes éléments).
pub use vq_ff1::{banner, geometry, packet, program, render};
pub use vq_ff1::{
    cond_format, flags_period, flags_valid, mire_payload, mire_payload_into, mixed_flags, pad_bit,
    pilot_levels, pilot_levels_into, scramble_seed, stream_key, tag_u64, COUNTER_CYCLE,
    FLAGS_KNOWN, FLAGS_PERIOD_MASK, FLAGS_PERIOD_SHIFT, FLAG_MIRE, FLAG_MIXED, GEN_COND,
    LEVEL_CODES, NOMINAL_STATES_PER_S, PILOT_SPACING, RAMP, STREAM_MIRE, STREAM_PAD, STREAM_PILOT,
    VERSION,
};
// Identité du profil (ABI C 3.1, sorties d'identité), même source que `VERSION`.
pub use vq_ff1::{PROFILE_ID, PROFILE_REVISION};

pub use banner::{BannerError, Ff1Header, SessionKey};
pub use decode::{
    DecodedBlock, Ff1StateDecoder, LdpcWorker, PreparedState, StateDecoded, StateReport,
};
pub use front::{BootstrapInfo, BootstrapMethod, Ff1FrameOutput, Ff1Front};
pub use geometry::{
    Ff1CodeSet, Ff1Format, Ff1Geometry, Ff1GeometryCache, Ff1Permutation, FormatError,
};
pub use neighbor::{NeighborEqConfig, NeighborEqualizer, NeighborReport};
pub use packet::{BlockHeader, BlockKind, BlockView, PacketError};
pub use program::{Ff1Program, Ff1Type, ProgramError, MAX_TYPES};
#[cfg(feature = "threads")]
pub use realtime::{Ff1Realtime, FramePlane, RealtimeConfig, RealtimeEvent, RealtimeStats, Submit};
pub use receiver::{
    AssemblyStep, DecodeJob, Ff1Assembly, Ff1DecodeStage, Ff1Receiver, Ff1ReceiverConfig, Ff1Step,
    FrameReport, FF1_RULER_PURITY,
};
pub use render::{render_state, Ff1Renderer, RenderError};
pub use track::{LocateMode, MarkerTracker, TrackingOptions, TrackingStats};
pub use types::{SkipPolicy, TypeEntry, TypeFilter, TypeReading, TypeTable};
