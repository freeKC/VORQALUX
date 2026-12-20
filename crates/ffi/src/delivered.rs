//! Contrat de `nativeClassifyDelivered` (ABI 2.6, ADR 0019, `IND-I2-20`) en Rust pur, sans JNI,
//! testable sur PC (`tests/delivered.rs`).
//!
//! La liaison ne recopie pas la règle : elle appelle
//! [`vorqalux_rx::delivered::classify_delivered`] et rend [`Delivered::to_json`]
//! (`{"schema":"vorqalux-delivered-1","kind":"file"|"text"|"link",…}`). Elle ne lit au plus que
//! [`BYTES_READ_MAX`] octets du tableau Java : un fichier plus long que la borne d'affichage du
//! cœur est un fichier ordinaire, et un octet de plus que cette borne suffit pour que le cœur le
//! dise lui-même.
//!
//! [`Delivered::to_json`]: vorqalux_rx::delivered::Delivered::to_json

use vorqalux_rx::delivered::{classify_delivered, MAX_TEXT_BYTES};

/// Octets lus au plus par la liaison : la borne d'affichage du cœur plus un.
pub const BYTES_READ_MAX: usize = MAX_TEXT_BYTES + 1;

/// JSON de la reconnaissance du fichier livré `name` dont `head` est le DÉBUT (au moins
/// [`BYTES_READ_MAX`] octets, ou le fichier entier s'il est plus court) : c'est la réponse de
/// `nativeClassifyDelivered`. Fonction pure, sans panique.
pub fn classify_json(name: &str, head: &[u8]) -> String {
    // Borne REDONDANTE, gardée exprès : le cœur répond déjà « fichier » au-delà de
    // `MAX_TEXT_BYTES`, et `jni_api.rs` ne copie déjà pas plus de `BYTES_READ_MAX` octets ; le
    // résultat ne change pas sans elle (relecture adverse, mutant R1), elle évite seulement de
    // passer au cœur une tranche plus longue que nécessaire si un autre appelant en donne une.
    let head = &head[..head.len().min(BYTES_READ_MAX)];
    classify_delivered(name, head).to_json()
}
