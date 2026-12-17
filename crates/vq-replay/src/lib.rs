//! Rejeu des jeux de capture `vqlab-capture-1` (format de l'application de labo,
//! `research/lab/docs/FORMAT.md` § 7 et `research/lab/docs/CAPTURE_ANDROID.md`) : crate d'OUTIL (étape MIG-9f de
//! `docs/product/SDK_ARCHITECTURE.md` § 17, duplication n° 4), employée par la CLI
//! (`vorqalux-lab fast-decode`, `fast-synth`), le banc `crates/fast/devbench` et l'outil de recherche
//! `crates/fast/labreplay`. Elle n'entre dans aucune façade (`vorqalux-tx`, `vorqalux-rx`).
//!
//! Un seul lecteur du format, en briques partagées, et des POLITIQUES explicites, choisies par
//! chaque outil sans rien changer à ce qu'il lit, refuse ou rapporte :
//!
//! | Politique | Outil | Lignes | Ligne illisible | Plan hors de `luma.raw` |
//! |---|---|---|---|---|
//! | tolérante ([`CaptureReader`]) | CLI | [`BoundedLines`] (64 Kio, UTF-8 « lossy ») | sautée et comptée | [`FrameIssue::BadOffset`] (sautée) ou [`FrameIssue::Truncated`] (fin) |
//! | stricte | devbench | [`Utf8Lines`] | erreur | erreur ([`LumaFile::fits`]) |
//! | brute | labreplay | [`Utf8Lines`] (texte non trimé) | erreur | aucun contrôle ([`read_plane_at`]) |
//!
//! Communs aux trois : identifiant du format ([`CAPTURE_FORMAT`]), rang d'une ligne (numéro de
//! ligne non vide), extraction des champs d'une ligne ([`FrameRecord::from_json`]), lecture d'un
//! plan ([`read_plane_at`]) ; communs à la CLI et à devbench : contrôle du format et des
//! dimensions de `meta.json` ([`meta_format`], [`meta_dim`]) et position du plan
//! ([`plane_offset`]). Les messages d'erreur restent ceux de chaque outil (les briques rendent
//! des erreurs typées ou d'E/S brutes) ; ceux de [`CaptureReader`] sont ceux de la CLI.
//!
//! [`CaptureSource`] présente un jeu comme une [`vq_frame::FrameSource`] (politique tolérante).
//!
//! Ce n'est PAS une capture : c'est le REJEU d'images enregistrées.

mod capture;
mod source;

pub use capture::{
    meta_dim, meta_format, plane_offset, read_meta, read_plane_at, BoundedLines, CaptureMeta,
    CaptureReader, CaptureWriter, DimError, FrameFields, FrameIssue, FrameRecord, Line, LumaFile,
    ReplayError, Utf8Lines, CAPTURE_FORMAT, MAX_LINE, MAX_META_BYTES, MAX_PLANE, MAX_SIDE,
};
pub use source::CaptureSource;
