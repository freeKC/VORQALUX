//! Table numérique UNIQUE des codes de retour des liaisons (ABI C 3.0, puis JNI ABI 3) : valeurs
//! de `docs/product/PUBLIC_API_DESIGN.md` § 7.2, complétées et arrêtées par l'ADR 0018
//! (`docs/adr/0018-abi-c-experimentale.md`). Un code n'est jamais renuméroté ; les valeurs
//! réservées ne sont pas encore rendues. Miroir exact des macros `VQ_*` de
//! `crates/capi/include/vorqalux.h` (contrôlé par `crates/capi/rx/src/entete.rs` et
//! `crates/capi/tx/src/entete.rs`, contrôles communs `crates/capi/testsupport/entete_checks.rs`).
//!
//! Les liaisons JNI de l'ABI 2 gardent leurs propres codes (`crates/ffi`, `crates/ffi-tx`) : cette
//! table ne les change pas.

/// Succès.
pub const VQ_OK: i32 = 0;
/// Information : rien à rendre (aucune offre en attente).
pub const VQ_NO_EVENT: i32 = 1;
/// Information, réservé : opération pas à pas à poursuivre.
pub const VQ_IN_PROGRESS: i32 = 2;
/// Information : image ignorée sans copie (source en veille).
pub const VQ_SKIPPED: i32 = 3;
/// Poignée inconnue, détruite ou inventée.
pub const VQ_E_INVALID_HANDLE: i32 = -1;
/// Pointeur nul, chaîne non UTF-8, valeur hors bornes.
pub const VQ_E_INVALID_ARGUMENT: i32 = -2;
/// Tampon de sortie, ou image, trop court.
pub const VQ_E_BUFFER_TOO_SMALL: i32 = -3;
/// Réservé.
pub const VQ_E_BUSY: i32 = -4;
/// Réception en pause : image refusée, comptée.
pub const VQ_E_PAUSED: i32 = -5;
/// Poignée fermée (finalisée, ou après une erreur interne).
pub const VQ_E_CLOSED: i32 = -6;
/// Réservé.
pub const VQ_E_BACKLOG_FULL: i32 = -7;
/// Erreur interne, panique rattrapée.
pub const VQ_E_INTERNAL: i32 = -8;
/// File d'entrée pleine : image perdue, comptée, non fatale.
pub const VQ_E_QUEUE_FULL: i32 = -9;
/// Appel hors de l'ordre prévu.
pub const VQ_E_INVALID_STATE: i32 = -10;
/// Magasin déjà ouvert par une autre poignée.
pub const VQ_E_STORE_IN_USE: i32 = -11;
/// Entrée ou sortie.
pub const VQ_E_IO: i32 = -12;
/// Configuration refusée.
pub const VQ_E_INVALID_CONFIG: i32 = -13;
/// Session (manifeste) inconnue.
pub const VQ_E_UNKNOWN_SESSION: i32 = -14;
/// Fichier au-delà de la taille admise.
pub const VQ_E_FILE_TOO_LARGE: i32 = -15;
/// Budget disque insuffisant.
pub const VQ_E_INSUFFICIENT_STORAGE: i32 = -16;
/// SHA-256 final différent du manifeste.
pub const VQ_E_FINAL_HASH_MISMATCH: i32 = -17;
/// Mémoire insuffisante.
pub const VQ_E_OUT_OF_MEMORY: i32 = -18;
/// Magasin corrompu.
pub const VQ_E_CORRUPT: i32 = -19;
/// Réservé.
pub const VQ_E_EXPERIMENTAL_DISABLED: i32 = -20;
/// Version d'ABI non prise en charge.
pub const VQ_E_ABI_MISMATCH: i32 = -21;
/// Fichier non publié (réception incomplète).
pub const VQ_E_NOT_COMPLETE: i32 = -22;
/// Aucune session active.
pub const VQ_E_NO_ACTIVE_SESSION: i32 = -23;
/// Collision d'étiquette.
pub const VQ_E_TAG_COLLISION: i32 = -24;
/// Session suspendue.
pub const VQ_E_SUSPENDED: i32 = -25;
/// Réservé (familles de reconstruction, MIG-2 bis).
pub const VQ_E_UNSUPPORTED_FAMILY: i32 = -26;
/// Réservé.
pub const VQ_E_HALTED: i32 = -27;
/// Préparation annulée, ou émission arrêtée avant son départ.
pub const VQ_E_CANCELLED: i32 = -28;
/// Erreur de la session ou du pré-calcul d'émission.
pub const VQ_E_EMISSION: i32 = -29;

/// Tous les codes, avec leur nom de macro C (contrôle de l'en-tête, tests).
pub const ALL: [(&str, i32); 33] = [
    ("VQ_OK", VQ_OK),
    ("VQ_NO_EVENT", VQ_NO_EVENT),
    ("VQ_IN_PROGRESS", VQ_IN_PROGRESS),
    ("VQ_SKIPPED", VQ_SKIPPED),
    ("VQ_E_INVALID_HANDLE", VQ_E_INVALID_HANDLE),
    ("VQ_E_INVALID_ARGUMENT", VQ_E_INVALID_ARGUMENT),
    ("VQ_E_BUFFER_TOO_SMALL", VQ_E_BUFFER_TOO_SMALL),
    ("VQ_E_BUSY", VQ_E_BUSY),
    ("VQ_E_PAUSED", VQ_E_PAUSED),
    ("VQ_E_CLOSED", VQ_E_CLOSED),
    ("VQ_E_BACKLOG_FULL", VQ_E_BACKLOG_FULL),
    ("VQ_E_INTERNAL", VQ_E_INTERNAL),
    ("VQ_E_QUEUE_FULL", VQ_E_QUEUE_FULL),
    ("VQ_E_INVALID_STATE", VQ_E_INVALID_STATE),
    ("VQ_E_STORE_IN_USE", VQ_E_STORE_IN_USE),
    ("VQ_E_IO", VQ_E_IO),
    ("VQ_E_INVALID_CONFIG", VQ_E_INVALID_CONFIG),
    ("VQ_E_UNKNOWN_SESSION", VQ_E_UNKNOWN_SESSION),
    ("VQ_E_FILE_TOO_LARGE", VQ_E_FILE_TOO_LARGE),
    ("VQ_E_INSUFFICIENT_STORAGE", VQ_E_INSUFFICIENT_STORAGE),
    ("VQ_E_FINAL_HASH_MISMATCH", VQ_E_FINAL_HASH_MISMATCH),
    ("VQ_E_OUT_OF_MEMORY", VQ_E_OUT_OF_MEMORY),
    ("VQ_E_CORRUPT", VQ_E_CORRUPT),
    ("VQ_E_EXPERIMENTAL_DISABLED", VQ_E_EXPERIMENTAL_DISABLED),
    ("VQ_E_ABI_MISMATCH", VQ_E_ABI_MISMATCH),
    ("VQ_E_NOT_COMPLETE", VQ_E_NOT_COMPLETE),
    ("VQ_E_NO_ACTIVE_SESSION", VQ_E_NO_ACTIVE_SESSION),
    ("VQ_E_TAG_COLLISION", VQ_E_TAG_COLLISION),
    ("VQ_E_SUSPENDED", VQ_E_SUSPENDED),
    ("VQ_E_UNSUPPORTED_FAMILY", VQ_E_UNSUPPORTED_FAMILY),
    ("VQ_E_HALTED", VQ_E_HALTED),
    ("VQ_E_CANCELLED", VQ_E_CANCELLED),
    ("VQ_E_EMISSION", VQ_E_EMISSION),
];

/// Code numérique d'un code textuel stable des runtimes (`[CODE] …` des erreurs de
/// `vorqalux_rx::runtime::FfiError` et de `vorqalux_tx::runtime::host::error::TxCoreError`).
/// Correspondances de l'ADR 0018 : `UNKNOWN_MANIFEST` devient `VQ_E_UNKNOWN_SESSION` ; `RX`
/// (erreur générique du récepteur), `JNI` et tout code inconnu deviennent `VQ_E_INTERNAL`.
pub fn of_code(code: &str) -> i32 {
    match code {
        "INVALID_HANDLE" => VQ_E_INVALID_HANDLE,
        "INVALID_ARGUMENT" => VQ_E_INVALID_ARGUMENT,
        "INVALID_STATE" => VQ_E_INVALID_STATE,
        "CLOSED" => VQ_E_CLOSED,
        "STORE_IN_USE" => VQ_E_STORE_IN_USE,
        "IO" => VQ_E_IO,
        "INVALID_CONFIG" => VQ_E_INVALID_CONFIG,
        "UNKNOWN_MANIFEST" => VQ_E_UNKNOWN_SESSION,
        "NO_ACTIVE_SESSION" => VQ_E_NO_ACTIVE_SESSION,
        "TAG_COLLISION" => VQ_E_TAG_COLLISION,
        "FILE_TOO_LARGE" => VQ_E_FILE_TOO_LARGE,
        "INSUFFICIENT_STORAGE" => VQ_E_INSUFFICIENT_STORAGE,
        "NOT_COMPLETE" => VQ_E_NOT_COMPLETE,
        "FINAL_HASH_MISMATCH" => VQ_E_FINAL_HASH_MISMATCH,
        "OUT_OF_MEMORY" => VQ_E_OUT_OF_MEMORY,
        "CORRUPT" => VQ_E_CORRUPT,
        "SUSPENDED" => VQ_E_SUSPENDED,
        "CANCELLED" => VQ_E_CANCELLED,
        "EMISSION" => VQ_E_EMISSION,
        _ => VQ_E_INTERNAL,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Codes distincts ; erreurs négatives, informations positives ; valeurs de § 7.2 gardées.
    #[test]
    fn codes_are_distinct_and_keep_the_design_values() {
        let mut v: Vec<i32> = ALL.iter().map(|&(_, c)| c).collect();
        v.sort_unstable();
        v.dedup();
        assert_eq!(v.len(), ALL.len());
        for (name, c) in ALL {
            assert_eq!(name.starts_with("VQ_E_"), c < 0, "{name}");
        }
        assert_eq!(
            (VQ_E_INTERNAL, VQ_E_QUEUE_FULL, VQ_E_INVALID_STATE),
            (-8, -9, -10)
        );
        assert_eq!((VQ_E_UNSUPPORTED_FAMILY, VQ_E_HALTED), (-26, -27));
    }

    #[test]
    fn textual_codes_map_to_the_table() {
        assert_eq!(of_code("UNKNOWN_MANIFEST"), VQ_E_UNKNOWN_SESSION);
        assert_eq!(of_code("STORE_IN_USE"), VQ_E_STORE_IN_USE);
        assert_eq!(of_code("CANCELLED"), VQ_E_CANCELLED);
        assert_eq!(of_code("RX"), VQ_E_INTERNAL);
        assert_eq!(of_code("JNI"), VQ_E_INTERNAL);
        assert_eq!(of_code("NOUVEAU"), VQ_E_INTERNAL);
    }
}
