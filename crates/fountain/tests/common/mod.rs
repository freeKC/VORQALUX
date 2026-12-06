//! Outils partagés des tests : PRNG seedé déterministe (sans dépendance) et aides de décodage.
#![allow(dead_code)]

use vq_fountain::{BlockDecoder, BlockEncoder, SYMBOL_SIZE};

/// SplitMix64 : suffisant pour tirer des pertes et des permutations reproductibles.
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Rng {
        Rng(seed)
    }

    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    /// Entier uniforme dans [0, n) (biais négligeable pour n << 2^64).
    pub fn below(&mut self, n: u64) -> u64 {
        assert!(n > 0);
        ((u128::from(self.next_u64()) * u128::from(n)) >> 64) as u64
    }

    /// Vrai avec probabilité `p`.
    pub fn chance(&mut self, p: f64) -> bool {
        (self.next_u64() >> 11) as f64 / (1u64 << 53) as f64 <= p
    }

    pub fn shuffle<T>(&mut self, v: &mut [T]) {
        for i in (1..v.len()).rev() {
            let j = self.below(i as u64 + 1) as usize;
            v.swap(i, j);
        }
    }

    pub fn bytes(&mut self, n: usize) -> Vec<u8> {
        let mut out = Vec::with_capacity(n + 8);
        while out.len() < n {
            out.extend_from_slice(&self.next_u64().to_le_bytes());
        }
        out.truncate(n);
        out
    }
}

/// Record pseudo-aléatoire de F octets.
pub fn record(len: usize, seed: u64) -> Vec<u8> {
    Rng::new(seed).bytes(len)
}

/// Pousse les ESI dans l'ordre donné ; retourne le record décodé et le nombre de symboles
/// distincts poussés au moment du succès. Tente un décodage après chaque symbole utile
/// (le décodeur ne retente de lui-même que si l'ensemble a changé).
pub fn decode_stream(
    enc: &BlockEncoder,
    dec: &mut BlockDecoder,
    esis: impl IntoIterator<Item = u32>,
) -> Option<(Vec<u8>, u32)> {
    for esi in esis {
        let sym = enc.symbol(esi);
        dec.push(esi, &sym);
        if let Some(rec) = dec.try_decode() {
            return Some((rec, dec.symbols_received()));
        }
    }
    None
}

/// Décode exactement l'ensemble d'ESI fourni (une seule tentative).
pub fn decode_set(enc: &BlockEncoder, record_len: u64, esis: &[u32]) -> Option<Vec<u8>> {
    let mut dec = BlockDecoder::new(record_len).expect("paramètres valides");
    for &esi in esis {
        let sym: [u8; SYMBOL_SIZE] = enc.symbol(esi);
        dec.push(esi, &sym);
    }
    dec.try_decode()
}
