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

/// Décode exactement 64 chiffres hexadécimaux (minuscules ou majuscules). Aussi employée par
/// la CLI de recherche (`--expect-sha256` de `fast-decode`) : aucune promesse de stabilité.
#[doc(hidden)]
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

/// Refus de [`parse_tag_hex`].
#[doc(hidden)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TagHexError {
    /// Pas exactement 16 octets, ou un caractère non ASCII.
    Length,
    /// Une paire que `u8::from_str_radix(.., 16)` refuse.
    Digit,
}

/// Analyse une étiquette de session FF1 : exactement 16 octets ASCII, lus par paires avec
/// `u8::from_str_radix(.., 16)` (8 octets). Ne retire pas les blancs : à l'appelant de le faire.
///
/// Règle commune au filtre `tag` du runtime ([`FastConfig::expected_tag`]) et à `--tag` de la
/// CLI de recherche (`fast-decode`), qui gardent chacun leurs messages d'erreur. Comportement
/// historique conservé tel quel : `from_str_radix` admet un « + » en tête de paire, si bien que
/// « +f » vaut 0x0f (« -f », « ++ » et « f+ » sont refusés). Aucune promesse de stabilité.
///
/// [`FastConfig::expected_tag`]: crate::runtime::fast::FastConfig::expected_tag
#[doc(hidden)]
pub fn parse_tag_hex(s: &str) -> Result<[u8; 8], TagHexError> {
    if s.len() != 16 || !s.is_ascii() {
        return Err(TagHexError::Length);
    }
    let mut out = [0u8; 8];
    for (i, o) in out.iter_mut().enumerate() {
        *o = u8::from_str_radix(&s[2 * i..2 * i + 2], 16).map_err(|_| TagHexError::Digit)?;
    }
    Ok(out)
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

    /// Table de `parse_tag_hex` : cas admis, refus de longueur (octets, pas caractères), refus
    /// de chiffre, et « + » en tête de paire admis (comportement historique documenté).
    #[test]
    fn tag_hex_table() {
        use TagHexError::{Digit, Length};
        let cases: &[(&str, Result<[u8; 8], TagHexError>)] = &[
            (
                "0011223344556677",
                Ok([0, 0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77]),
            ),
            (
                "0123456789abcdef",
                Ok([0x01, 0x23, 0x45, 0x67, 0x89, 0xab, 0xcd, 0xef]),
            ),
            (
                "0123456789ABCDEF",
                Ok([0x01, 0x23, 0x45, 0x67, 0x89, 0xab, 0xcd, 0xef]),
            ),
            ("+f+f+f+f+f+f+f+f", Ok([0x0f; 8])),
            (
                "+0112233445566ff",
                Ok([0, 0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0xff]),
            ),
            ("", Err(Length)),
            ("0123", Err(Length)),
            ("0123456789abcdef0", Err(Length)),
            (" 0123456789abcde", Err(Digit)),
            ("0123456789abcdef ", Err(Length)),
            // 16 octets dont un caractère de deux octets : refus de longueur, pas de découpe.
            ("é123456789abcde", Err(Length)),
            ("zz23456789abcdef", Err(Digit)),
            ("-f23456789abcdef", Err(Digit)),
            ("++23456789abcdef", Err(Digit)),
            ("f+23456789abcdef", Err(Digit)),
            ("0x23456789abcdef", Err(Digit)),
        ];
        for (s, want) in cases {
            assert_eq!(parse_tag_hex(s), *want, "« {s} »");
        }
    }
}
