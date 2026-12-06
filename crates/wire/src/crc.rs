//! CRC32C (Castagnoli), forme réfléchie 0x82f63b78, init et xorout 0xffffffff (DOSSIER §5).
//!
//! Implémentation table par octet plutôt que la crate `crc32c` : les messages protégés font au
//! plus 300 octets, une table de 1 Kio calculée à la compilation suffit largement et évite une
//! dépendance contenant du code `unsafe` (intrinsèques SIMD) et un script de build.

const POLY_REFLECTED: u32 = 0x82f6_3b78;

static TABLE: [u32; 256] = build_table();

const fn build_table() -> [u32; 256] {
    let mut table = [0u32; 256];
    let mut i = 0;
    while i < 256 {
        let mut crc = i as u32;
        let mut bit = 0;
        while bit < 8 {
            crc = if crc & 1 != 0 {
                (crc >> 1) ^ POLY_REFLECTED
            } else {
                crc >> 1
            };
            bit += 1;
        }
        table[i] = crc;
        i += 1;
    }
    table
}

/// CRC32C de `data` ; `crc32c(b"123456789") == 0xe306_9283`.
pub fn crc32c(data: &[u8]) -> u32 {
    let mut crc = 0xffff_ffffu32;
    for &byte in data {
        crc = (crc >> 8) ^ TABLE[((crc ^ u32::from(byte)) & 0xff) as usize];
    }
    crc ^ 0xffff_ffff
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Version bit à bit, recopiée de l'oracle `reference_vectors.py`.
    fn crc32c_bitwise(data: &[u8]) -> u32 {
        let mut crc = 0xffff_ffffu32;
        for &b in data {
            crc ^= u32::from(b);
            for _ in 0..8 {
                crc = (crc >> 1) ^ if crc & 1 != 0 { POLY_REFLECTED } else { 0 };
            }
        }
        crc ^ 0xffff_ffff
    }

    #[test]
    fn check_vector() {
        assert_eq!(crc32c(b"123456789"), 0xe306_9283);
        assert_eq!(crc32c(b""), 0);
    }

    #[test]
    fn table_matches_bitwise_oracle() {
        let mut data = Vec::new();
        let mut x = 0x1234_5678u32;
        for len in 0..400 {
            assert_eq!(crc32c(&data), crc32c_bitwise(&data), "longueur {len}");
            x = x.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            data.push((x >> 16) as u8);
        }
    }
}
