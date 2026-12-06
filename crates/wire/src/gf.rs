//! Arithmétique dans GF(256), polynôme primitif 0x11d, alpha = 2 (DOSSIER §5).
//!
//! Les tables sont calculées à la compilation : aucune initialisation paresseuse, aucun état
//! global mutable. La table de multiplication complète (64 Kio) sert aux boucles chaudes
//! (encodage, syndromes) où une seule indirection par produit fait la différence de débit.

const PRIMITIVE: u16 = 0x11d;

/// `EXP[i] = alpha^i`, doublée pour éviter un modulo après addition de deux logarithmes.
pub(crate) static EXP: [u8; 512] = build_exp();
/// `LOG[alpha^i] = i` ; `LOG[0]` n'a pas de sens et vaut 0 : les appelants testent zéro.
pub(crate) static LOG: [u8; 256] = build_log();
/// `MUL[a][b] = a * b`.
pub(crate) static MUL: [[u8; 256]; 256] = build_mul();

const fn build_exp() -> [u8; 512] {
    let mut table = [0u8; 512];
    let mut x: u16 = 1;
    let mut i = 0;
    while i < 255 {
        table[i] = x as u8;
        x <<= 1;
        if x & 0x100 != 0 {
            x ^= PRIMITIVE;
        }
        i += 1;
    }
    while i < 512 {
        table[i] = table[i - 255];
        i += 1;
    }
    table
}

const fn build_log() -> [u8; 256] {
    let exp = build_exp();
    let mut table = [0u8; 256];
    let mut i = 0;
    while i < 255 {
        table[exp[i] as usize] = i as u8;
        i += 1;
    }
    table
}

const fn build_mul() -> [[u8; 256]; 256] {
    let exp = build_exp();
    let log = build_log();
    let mut table = [[0u8; 256]; 256];
    let mut a = 1;
    while a < 256 {
        let mut b = 1;
        while b < 256 {
            table[a][b] = exp[log[a] as usize + log[b] as usize];
            b += 1;
        }
        a += 1;
    }
    table
}

#[inline]
pub(crate) fn mul(a: u8, b: u8) -> u8 {
    MUL[a as usize][b as usize]
}

/// alpha^e pour tout exposant entier positif.
#[inline]
pub(crate) fn alpha_pow(e: usize) -> u8 {
    EXP[e % 255]
}

/// alpha^(-e).
#[inline]
pub(crate) fn alpha_pow_neg(e: usize) -> u8 {
    EXP[(255 - e % 255) % 255]
}

/// Inverse multiplicatif ; `None` pour zéro.
#[inline]
pub(crate) fn inv(a: u8) -> Option<u8> {
    if a == 0 {
        None
    } else {
        Some(EXP[255 - LOG[a as usize] as usize])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Multiplication de l'oracle Python (`reference_vectors.py`), sans table.
    fn mul_slow(mut a: u8, mut b: u8) -> u8 {
        let mut r = 0u8;
        while b != 0 {
            if b & 1 != 0 {
                r ^= a;
            }
            b >>= 1;
            let carry = a & 0x80 != 0;
            a <<= 1;
            if carry {
                a ^= (PRIMITIVE & 0xff) as u8;
            }
        }
        r
    }

    #[test]
    fn tables_match_shift_and_add() {
        for a in 0..=255u8 {
            for b in 0..=255u8 {
                assert_eq!(mul(a, b), mul_slow(a, b), "{a} * {b}");
            }
        }
    }

    #[test]
    fn alpha_is_primitive_and_inverse_works() {
        let mut seen = [false; 256];
        for e in 0..255 {
            let x = alpha_pow(e);
            assert!(!seen[x as usize]);
            seen[x as usize] = true;
            assert_eq!(mul(x, alpha_pow_neg(e)), 1);
        }
        assert_eq!(inv(0), None);
        for a in 1..=255u8 {
            assert_eq!(inv(a).map(|i| mul(a, i)), Some(1));
        }
    }
}
