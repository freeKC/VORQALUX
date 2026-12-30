//! Profil universel, révision 1 : format du CANDIDAT (ADR 0023 ; `docs/spec/1.0/16-universal-profile.md`),
//! sous identifiants d'ESSAI. Ni qualifié, ni gelé, ni normatif.
//!
//! **Aucun émetteur n'appelle ce module et aucun récepteur ne lit ce profil** (lots 3 et 4 de
//! l'ADR 0023, § 8). Présent seulement avec la feature `universal-candidate`, qui n'est ni dans
//! `default` ni demandée par une autre crate : une version publiée ne permet pas de l'émettre (§ 13.5).
//!
//! | Module | Contenu |
//! |---|---|
//! | [`header`] | en-tête commun de 20 octets (§ 16.3) : profil, révision, drapeaux critiques et ignorables, dimensions, type de l'état ; clé de session |
//! | [`kinds`] | numéros de type (§ 16.4) |
//! | [`geometry`] | géométrie d'un état : celle de FF1 avec la permutation du candidat |
//! | [`state`] | codage et image d'UN état (référence, sans tampon réutilisé) |
//! | [`table`] | **données** de la règle « trame → type universel, module, part, ordre » (§ 16.5) |
//! | [`rule`] | lecture de cette table ; aucune valeur du candidat n'y est écrite |
//!
//! La règle est seule à dépendre des séances PU-1 et PU-1W (ADR 0023, § 7.4) : leur issue se porte dans
//! [`table`], sans toucher aux autres modules (essais : `tests/universal_candidate.rs`).
//!
//! Repris de FF1 sans changement : trame, marqueurs, rampes, règles, place et codage du bandeau
//! ([`crate::header`]), grille et pilotes, codes LDPC 0 à 3, charge des blocs ([`crate::packet`] : les
//! sortes de bloc 0, 1 et 2 du § 16.7 ont le sens et la disposition des types de bloc de FF1). Seules
//! changent les constantes pseudo-aléatoires ([`GEN`], [`SCR`], [`PRM`]). Il n'y a pas de mire : une
//! étiquette nulle se lit, et le transport refuse les blocs de l'état (TR-2).

pub mod geometry;
pub mod header;
pub mod kinds;
pub mod rule;
pub mod state;
pub mod table;

use vq_softfec::block::SCRAMBLE_DOMAIN;
use vq_softfec::prng::{mix64, GAMMA};

use crate::labgen::{absorb, symbol};

pub use geometry::UpGeometry;
pub use header::{UpHeader, UpHeaderError, UpSessionKey};
pub use kinds::UpType;
pub use rule::{Plan, RuleError};
pub use state::render_state;
pub use table::{RuleTable, CANDIDATE};

/// Version de l'en-tête (octet 0), valeur d'ESSAI (ADR 0014, « Attributions postérieures »). La valeur
/// normative proposée, `0x03`, n'est ni émise ni lue avant le gel (UP-15).
pub const HEADER_VERSION: u8 = 0xF2;
/// Identifiant du profil (octet 1), valeur d'ESSAI (même registre). Valeur normative proposée : `0x01`.
pub const PROFILE: u8 = 0xC0;
/// Révision du profil écrite par ce code (octet 2, 4 bits forts).
pub const REVISION: u8 = 1;

/// Domaine du générateur (`"UP01GEN1"`), à la place de la condition `0xF1` de FF1.
pub const GEN: u64 = u64::from_be_bytes(*b"UP01GEN1");
/// Domaine du brouillage des blocs (`"UP01SCR1"`), à la place de `"SFECSCR1"`.
pub const SCR: u64 = u64::from_be_bytes(*b"UP01SCR1");
/// Constante de la permutation π (`"UP01PRM1"`), à la place de `"FF1PERM1"`.
pub const PRM: u64 = u64::from_be_bytes(*b"UP01PRM1");

/// Clé du flux `stream` de l'état `counter` (spécification § 5.5, avec [`GEN`]) ; mêmes numéros de flux
/// que FF1 : [`crate::STREAM_PILOT`] et [`crate::STREAM_PAD`].
pub fn stream_key(tag: &[u8; 8], counter: u32, stream: u32) -> u64 {
    let k = mix64(crate::tag_u64(tag).wrapping_add(GAMMA));
    let k = absorb(k, GEN);
    let k = absorb(k, u64::from(counter));
    absorb(k, u64::from(stream))
}

/// Niveaux (0 ou 1) des `out.len()` pilotes de l'état `counter`.
pub fn pilot_levels_into(tag: &[u8; 8], counter: u32, out: &mut [u8]) {
    let key = stream_key(tag, counter, crate::STREAM_PILOT);
    for (i, v) in out.iter_mut().enumerate() {
        *v = (symbol(key, 3 * i as u64, 16) % 2) as u8;
    }
}

/// Graine à donner à [`vq_softfec::BlockCodec`] pour le bloc `block` de l'état `counter`.
///
/// Le codec calcule `clé = mix64(graine ⊕ SCRAMBLE_DOMAIN)`, constante de FF1. Le candidat veut
/// `clé = mix64(seed ⊕ SCR)`, où `seed` est celle de FF1 ([`crate::scramble_seed`]) : la différence des
/// deux constantes est donc portée par la graine, et le codec commun n'est pas modifié.
pub fn codec_seed(tag: &[u8; 8], counter: u32, block: u16) -> u64 {
    crate::scramble_seed(tag, counter, block) ^ SCRAMBLE_DOMAIN ^ SCR
}
