//! Petits utilitaires du cœur natif.

use std::sync::{Mutex, MutexGuard, PoisonError};

use vq_phy::Lane;

/// Verrouille sans propager l'empoisonnement : une panique rattrapée ailleurs ne doit pas
/// rendre la session inutilisable ; les états fragiles sont protégés par leurs propres
/// indicateurs (démodulateur réinitialisé, récepteur marqué en erreur fatale).
#[doc(hidden)]
pub fn lock<T: ?Sized>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Hexadécimal minuscule.
pub fn hex(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut s = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        s.push(char::from(DIGITS[usize::from(b >> 4)]));
        s.push(char::from(DIGITS[usize::from(b & 15)]));
    }
    s
}

/// Décode exactement 64 chiffres hexadécimaux (minuscules ou majuscules).
pub fn parse_hex32(s: &str) -> Option<[u8; 32]> {
    let bytes = s.as_bytes();
    if bytes.len() != 64 {
        return None;
    }
    let mut out = [0u8; 32];
    for (i, pair) in bytes.chunks_exact(2).enumerate() {
        let hi = char::from(pair[0]).to_digit(16)?;
        let lo = char::from(pair[1]).to_digit(16)?;
        out[i] = u8::try_from(hi * 16 + lo).ok()?;
    }
    Some(out)
}

/// Nom court d'une voie.
pub fn lane_name(lane: Lane) -> &'static str {
    match lane {
        Lane::B => "B",
        Lane::H => "H",
        Lane::V => "V",
        Lane::D => "D",
    }
}

/// Nom de la voie d'indice `i` (0..4).
pub fn lane_name_at(i: usize) -> &'static str {
    Lane::from_index(i).map(lane_name).unwrap_or("?")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_round_trip_and_rejects() {
        let id = [0xABu8; 32];
        assert_eq!(parse_hex32(&hex(&id)), Some(id));
        assert_eq!(parse_hex32(&hex(&id).to_uppercase()), Some(id));
        assert_eq!(parse_hex32("ab"), None);
        assert_eq!(parse_hex32(&"zz".repeat(32)), None);
        assert_eq!(parse_hex32(&"é".repeat(32)), None);
        assert_eq!(
            parse_hex32("../../../../etc/passwd/../../../../../../../../../../../../x"),
            None
        );
    }
}
