//! Format expérimental E3 / EXT_XOR (RECHERCHE_V2 §4.3), réservé au laboratoire.
//!
//! 304 octets, entiers big-endian : magic « VQ » (0..1), version = 3 (2), type = 3 EXT_XOR (3),
//! manifest_id complet (4..35), equation_id u64 (36..43), payload (44..299), CRC32C de 0..299
//! (300..303). Les versions distinctes (1, 2, 3) garantissent qu'aucun parseur V1/V2
//! n'accepte E3 et inversement. Aucun mapping PHY n'est défini ici : E3 n'est pas émis.
//!
//! Le module fournit aussi la dérivation déterministe de l'équation (fenêtre, stripe, blocs),
//! validée contre `docs/spec/fixtures/research_v2.json`.

use sha2::{Digest, Sha256};

use crate::error::WireError;
use crate::header::{check_crc, MAGIC};

/// Paquet E3 décodé.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct E3Packet {
    pub manifest_id: [u8; 32],
    pub equation_id: u64,
    pub payload: [u8; 256],
}

impl E3Packet {
    pub const VERSION: u8 = 3;
    pub const TYPE_EXT_XOR: u8 = 3;
    pub const LEN: usize = 304;
    const CRC_OFFSET: usize = 300;

    /// Sérialise les 304 octets, CRC compris (tous les champs sont valides par construction).
    pub fn to_bytes(&self) -> [u8; 304] {
        let mut m = [0u8; 304];
        m[0..2].copy_from_slice(&MAGIC);
        m[2] = Self::VERSION;
        m[3] = Self::TYPE_EXT_XOR;
        m[4..36].copy_from_slice(&self.manifest_id);
        m[36..44].copy_from_slice(&self.equation_id.to_be_bytes());
        m[44..300].copy_from_slice(&self.payload);
        let crc = crate::crc32c(&m[..Self::CRC_OFFSET]);
        m[300..304].copy_from_slice(&crc.to_be_bytes());
        m
    }

    /// Valide CRC, magic, version et type.
    pub fn parse(bytes: &[u8; 304]) -> Result<E3Packet, WireError> {
        check_crc(bytes, Self::CRC_OFFSET)?;
        if bytes[0..2] != MAGIC {
            return Err(WireError::Magic);
        }
        if bytes[2] != Self::VERSION {
            return Err(WireError::Version {
                expected: Self::VERSION,
                got: bytes[2],
            });
        }
        if bytes[3] != Self::TYPE_EXT_XOR {
            return Err(WireError::PacketType(bytes[3]));
        }
        let mut manifest_id = [0u8; 32];
        manifest_id.copy_from_slice(&bytes[4..36]);
        let mut id = [0u8; 8];
        id.copy_from_slice(&bytes[36..44]);
        let mut payload = [0u8; 256];
        payload.copy_from_slice(&bytes[44..300]);
        Ok(E3Packet {
            manifest_id,
            equation_id: u64::from_be_bytes(id),
            payload,
        })
    }

    /// Comme [`E3Packet::parse`] pour un tampon de longueur quelconque.
    pub fn parse_slice(bytes: &[u8]) -> Result<E3Packet, WireError> {
        let bytes: &[u8; 304] = bytes.try_into().map_err(|_| WireError::Length {
            expected: Self::LEN,
            got: bytes.len(),
        })?;
        Self::parse(bytes)
    }
}

/// Plus grand nombre de chunks admis par le protocole V1.
pub const MAX_CHUNK_COUNT: u32 = 0xffff_fffe;
/// Plus grand K admis (ESI sur 24 bits).
pub const MAX_K: u32 = 0x00ff_ffff;

/// Équation E3 dérivée : XOR des symboles d'indice `stripe` des blocs `blocks` (triés).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct E3Equation {
    pub stripe: u32,
    pub blocks: Vec<u32>,
}

/// Flux de tirages uniformes de RECHERCHE_V2 §4.3 (SHA-256 en mode compteur, rejet).
struct Draw {
    seed: [u8; 32],
    counter: u64,
    words: [u64; 4],
    next: usize,
}

impl Draw {
    fn new(manifest_id: &[u8; 32], equation_id: u64) -> Draw {
        let mut h = Sha256::new();
        h.update(b"VQ-R2-STRIPE-v1");
        h.update(manifest_id);
        h.update(equation_id.to_be_bytes());
        Draw {
            seed: h.finalize().into(),
            counter: 0,
            words: [0; 4],
            next: 4,
        }
    }

    fn word(&mut self) -> u64 {
        if self.next == 4 {
            let mut h = Sha256::new();
            h.update(self.seed);
            h.update(self.counter.to_be_bytes());
            let digest: [u8; 32] = h.finalize().into();
            for (w, chunk) in self.words.iter_mut().zip(digest.chunks_exact(8)) {
                let mut b = [0u8; 8];
                b.copy_from_slice(chunk);
                *w = u64::from_be_bytes(b);
            }
            // 2^64 condensés ne seront jamais consommés : l'enroulement est inatteignable.
            self.counter = self.counter.wrapping_add(1);
            self.next = 0;
        }
        let w = self.words[self.next];
        self.next += 1;
        w
    }

    /// Tirage uniforme dans [0, n), n >= 1, par rejet des valeurs >= floor(2^64/n)·n.
    fn below(&mut self, n: u64) -> u64 {
        let n = n.max(1);
        let limit = (1u128 << 64) / u128::from(n) * u128::from(n);
        loop {
            let x = self.word();
            if u128::from(x) < limit {
                return x % n;
            }
        }
    }
}

/// Dérive l'équation `equation_id` pour C = `chunk_count` blocs de K = `k` symboles.
/// Ordre des tirages : fenêtre, stripe, puis blocs par rejet séquentiel (RECHERCHE_V2 §4.3).
pub fn equation_mapping(
    manifest_id: &[u8; 32],
    equation_id: u64,
    chunk_count: u32,
    k: u32,
) -> Result<E3Equation, WireError> {
    if !(1..=MAX_CHUNK_COUNT).contains(&chunk_count) || !(1..=MAX_K).contains(&k) {
        return Err(WireError::E3Parameters { chunk_count, k });
    }
    const DEGREES: [u64; 7] = [2, 4, 8, 16, 32, 64, 128];
    let c = u64::from(chunk_count);
    let class = match equation_id % 3 {
        0 => 32,
        1 => 256,
        _ => c,
    };
    let width = c.min(class);
    let mut draw = Draw::new(manifest_id, equation_id);
    let start = draw.below(c.div_ceil(width)) * width;
    let size = width.min(c - start);
    let stripe = draw.below(u64::from(k));
    // (equation_id / 3) % 7 < 7 : l'indexation est toujours dans les bornes.
    let degree = size.min(DEGREES[((equation_id / 3) % 7) as usize]);
    let mut blocks: Vec<u32> = Vec::with_capacity(degree as usize);
    while (blocks.len() as u64) < degree {
        // start + tirage < C <= 0xfffffffe : la conversion en u32 est exacte.
        let b = (start + draw.below(size)) as u32;
        if !blocks.contains(&b) {
            blocks.push(b);
        }
    }
    blocks.sort_unstable();
    Ok(E3Equation {
        stripe: stripe as u32,
        blocks,
    })
}
