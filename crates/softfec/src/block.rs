//! Bloc complet : charge utile + CRC32C, code LDPC, brouillage.
//!
//! # Format normatif d'un bloc
//!
//! 1. Bits d'information (`k` bits) = charge utile (`k/8 − 4` octets, longueur FIXE du code)
//!    suivie de `CRC32C(charge utile)` en gros-boutiste (même CRC et même ordre d'octets que les
//!    paquets V1 de `vq-wire`), chaque octet MSB d'abord.
//! 2. Mot de code `c` (`n` bits) = encodeur systématique IRA de [`crate::LdpcCode`].
//! 3. Bits émis `t_i = c_i ⊕ s_i`, `s` = suite de brouillage de `scramble_seed` :
//!    `key = mix64(scramble_seed ^ SCRAMBLE_DOMAIN)`, `s_i = (word(key, ⌊i/64⌋) >> (i mod 64)) & 1`
//!    avec `word(key, j) = mix64(key + (j + 1)·0x9E3779B97F4A7C15)` (SplitMix64 à accès direct).
//!    L'émetteur DOIT donner à chaque bloc une graine différente (par exemple dérivée de
//!    l'identité du bloc) : CODES.md §2.1 et §9 (un contenu constant ne doit pas donner un
//!    motif constant ; les estimations du labo ne valent que pour un émetteur brouillé).
//!
//! # Décodage
//!
//! Le récepteur fournit un LLR `i8` par bit ÉMIS (`ln P(t=0)/P(t=1)` à l'échelle de
//! [`crate::LLR_SCALE`], positif = « 0 »). Il les débrouille (`λ·(1 − 2 s_i)`), décode avec
//! [`crate::IntMinSum`], et ne rend la charge utile que si le syndrome est nul ET le CRC juste.
//! Un bloc dont tous les LLR sont nuls (entièrement effacé) est refusé avant tout décodage
//! ([`DecodeError::Erased`]) ; il ne pourrait de toute façon pas passer le CRC (un a posteriori
//! nul est décidé « 1 », et ni le mot d'information tout à 0 ni le mot tout à 1 n'ont un CRC
//! juste, test `degenerate_information_words_fail_the_crc`).

use crate::code::LdpcCode;
use crate::float::Outcome;
use crate::int::{BatchScratch, IntMinSum, IntScratch, BATCH};
use crate::prng::{mix64, word};

/// Séparation de domaine de la suite de brouillage (« SFECSCR1 »).
pub const SCRAMBLE_DOMAIN: u64 = 0x5346_4543_5343_5231;

/// Octets de CRC32C dans chaque bloc.
pub const CRC_LEN: usize = 4;

/// Erreur d'encodage.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum EncodeError {
    /// La charge utile n'a pas la longueur fixe du code, ou le tampon de sortie n'a pas `n` bits.
    #[error("longueur invalide : {got} au lieu de {expected}")]
    InvalidLength {
        /// Longueur attendue.
        expected: usize,
        /// Longueur reçue.
        got: usize,
    },
}

/// Erreur de décodage d'un bloc. Aucune charge utile n'est rendue dans ces cas.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum DecodeError {
    /// `llr` n'a pas `n` valeurs, ou le tampon de sortie n'a pas la longueur de la charge utile.
    #[error("longueur invalide : {got} au lieu de {expected}")]
    InvalidLength {
        /// Longueur attendue.
        expected: usize,
        /// Longueur reçue.
        got: usize,
    },
    /// Tous les LLR sont nuls : aucune information.
    #[error("bloc entièrement effacé")]
    Erased,
    /// Le syndrome n'est pas nul après le nombre maximal d'itérations.
    #[error("non-convergence après {iterations} itérations")]
    NotConverged {
        /// Itérations effectuées.
        iterations: u32,
    },
    /// Le décodeur a convergé vers un mot de code dont le CRC est faux (erreur que le code seul
    /// n'aurait pas détectée).
    #[error("CRC32C faux après convergence ({iterations} itérations)")]
    CrcMismatch {
        /// Itérations effectuées.
        iterations: u32,
    },
}

/// Compte rendu d'un décodage réussi.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DecodeReport {
    /// Itérations effectuées.
    pub iterations: u32,
}

/// Mémoire de travail réutilisable d'un [`BlockCodec`].
#[derive(Clone, Debug, Default)]
pub struct BlockScratch {
    llr: Vec<i8>,
    info: Vec<u8>,
    dec: IntScratch,
}

impl BlockScratch {
    /// Mémoire dimensionnée pour `codec` : aucun décodage n'alloue ensuite.
    pub fn for_codec(codec: &BlockCodec) -> BlockScratch {
        BlockScratch {
            llr: vec![0; codec.code.n()],
            info: vec![0; codec.code.k() / 8],
            dec: IntScratch::for_code(&codec.code),
        }
    }

    /// Décisions dures (bits de code débrouillés) du dernier décodage.
    pub fn hard(&self) -> &[u8] {
        &self.dec.hard
    }
}

/// Mémoire de travail réutilisable de [`BlockCodec::decode_batch_into`].
#[derive(Clone, Debug, Default)]
pub struct BlockBatchScratch {
    llr: Vec<Vec<i8>>,
    info: Vec<u8>,
    dec: BatchScratch<BATCH>,
}

impl BlockBatchScratch {
    /// Mémoire dimensionnée pour `codec` : aucun décodage par lots n'alloue ensuite.
    pub fn for_codec(codec: &BlockCodec) -> BlockBatchScratch {
        BlockBatchScratch {
            llr: vec![vec![0; codec.code.n()]; BATCH],
            info: vec![0; codec.code.k() / 8],
            dec: BatchScratch::for_code(&codec.code),
        }
    }
}

/// Codeur / décodeur de blocs d'un code LDPC (`k` multiple de 8, `k ≥ 40`).
#[derive(Clone, Debug)]
pub struct BlockCodec {
    code: LdpcCode,
    decoder: IntMinSum,
}

impl BlockCodec {
    /// Codec du code `code` avec le décodeur entier par défaut (50 itérations au plus).
    /// `None` si `k` n'est pas un multiple de 8 ou laisse moins d'un octet de charge utile.
    pub fn new(code: LdpcCode) -> Option<BlockCodec> {
        Self::with_decoder(code, IntMinSum::default())
    }

    /// Codec avec un décodeur entier paramétré.
    pub fn with_decoder(code: LdpcCode, decoder: IntMinSum) -> Option<BlockCodec> {
        (code.k() % 8 == 0 && code.k() / 8 > CRC_LEN).then_some(BlockCodec { code, decoder })
    }

    /// Code utilisé.
    pub fn code(&self) -> &LdpcCode {
        &self.code
    }

    /// Bits codés (émis) par bloc.
    pub fn coded_bits(&self) -> usize {
        self.code.n()
    }

    /// Capacité utile d'un bloc en octets : `k/8 − 4`.
    pub fn payload_len(&self) -> usize {
        self.code.k() / 8 - CRC_LEN
    }

    /// Encode `payload` (exactement [`Self::payload_len`] octets) en `n` bits émis 0/1 dans `out`.
    pub fn encode_into(
        &self,
        payload: &[u8],
        scramble_seed: u64,
        out: &mut [u8],
    ) -> Result<(), EncodeError> {
        if payload.len() != self.payload_len() {
            return Err(EncodeError::InvalidLength {
                expected: self.payload_len(),
                got: payload.len(),
            });
        }
        if out.len() != self.code.n() {
            return Err(EncodeError::InvalidLength {
                expected: self.code.n(),
                got: out.len(),
            });
        }
        let k = self.code.k();
        let crc = vq_wire::crc32c(payload).to_be_bytes();
        // Bits d'information écrits directement dans `out[..k]` (MSB d'abord).
        for (i, &byte) in payload.iter().chain(crc.iter()).enumerate() {
            for b in 0..8 {
                out[8 * i + b] = (byte >> (7 - b)) & 1;
            }
        }
        // Parité (même récurrence que `LdpcCode::encode_into`, en place).
        let mut prev = 0u8;
        for r in 0..self.code.m() {
            let mut s = prev;
            for &c in self.code.row(r) {
                if (c as usize) < k {
                    s ^= out[c as usize];
                }
            }
            out[k + r] = s;
            prev = s;
        }
        let key = scramble_key(scramble_seed);
        for (j, chunk) in out.chunks_mut(64).enumerate() {
            let w = word(key, j as u64);
            for (b, o) in chunk.iter_mut().enumerate() {
                *o ^= ((w >> b) & 1) as u8;
            }
        }
        Ok(())
    }

    /// Encode `payload` en `n` bits émis 0/1.
    pub fn encode(&self, payload: &[u8], scramble_seed: u64) -> Result<Vec<u8>, EncodeError> {
        let mut out = vec![0u8; self.code.n()];
        self.encode_into(payload, scramble_seed, &mut out)?;
        Ok(out)
    }

    /// Décode les LLR `i8` des `n` bits émis ; écrit la charge utile dans `out`
    /// ([`Self::payload_len`] octets) seulement si le syndrome est nul ET le CRC juste. N'alloue
    /// pas si `scratch` vient de [`BlockScratch::for_codec`].
    pub fn decode_into(
        &self,
        llr: &[i8],
        scramble_seed: u64,
        scratch: &mut BlockScratch,
        out: &mut [u8],
    ) -> Result<DecodeReport, DecodeError> {
        let (n, k) = (self.code.n(), self.code.k());
        if llr.len() != n {
            return Err(DecodeError::InvalidLength {
                expected: n,
                got: llr.len(),
            });
        }
        if out.len() != self.payload_len() {
            return Err(DecodeError::InvalidLength {
                expected: self.payload_len(),
                got: out.len(),
            });
        }
        scratch.llr.resize(n, 0);
        scratch.info.resize(k / 8, 0);
        if !descramble(llr, scramble_seed, &mut scratch.llr) {
            return Err(DecodeError::Erased);
        }
        let o = self
            .decoder
            .decode(&self.code, &scratch.llr, &mut scratch.dec)
            .map_err(|e| DecodeError::InvalidLength {
                expected: e.expected,
                got: e.got,
            })?;
        self.finish(o, &scratch.dec.hard, &mut scratch.info, out)
    }

    /// Fin commune d'un décodage : convergence, puis CRC, puis copie de la charge utile.
    fn finish(
        &self,
        o: Outcome,
        hard: &[u8],
        info: &mut [u8],
        out: &mut [u8],
    ) -> Result<DecodeReport, DecodeError> {
        if !o.converged {
            return Err(DecodeError::NotConverged {
                iterations: o.iterations,
            });
        }
        let k = self.code.k();
        for (byte, bits) in info.iter_mut().zip(hard[..k].chunks(8)) {
            *byte = bits.iter().fold(0u8, |a, &b| (a << 1) | (b & 1));
        }
        let p = self.payload_len();
        let crc = vq_wire::crc32c(&info[..p]).to_be_bytes();
        if crc != info[p..p + CRC_LEN] {
            return Err(DecodeError::CrcMismatch {
                iterations: o.iterations,
            });
        }
        out.copy_from_slice(&info[..p]);
        Ok(DecodeReport {
            iterations: o.iterations,
        })
    }

    /// Décode jusqu'à [`BATCH`] blocs ensemble avec le décodeur entier par lots (débit par fil
    /// plusieurs fois supérieur, voir `ADR 0011` ; chaque bloc a exactement l'issue de
    /// [`Self::decode_into`]). `llrs[i]`, `seeds[i]` : bloc `i` ; sa charge utile va dans
    /// `out[i·p .. (i+1)·p]` (`p` = [`Self::payload_len`]) et son issue dans `results[i]`.
    /// Erreur globale (rien n'est décodé) si les nombres de blocs, de graines et de résultats
    /// diffèrent, dépassent [`BATCH`], ou si `out` n'a pas `llrs.len() · p` octets ; un bloc de
    /// mauvaise longueur n'invalide que lui-même. N'alloue pas si `scratch` vient de
    /// [`BlockBatchScratch::for_codec`].
    pub fn decode_batch_into(
        &self,
        llrs: &[&[i8]],
        seeds: &[u64],
        scratch: &mut BlockBatchScratch,
        out: &mut [u8],
        results: &mut [Result<DecodeReport, DecodeError>],
    ) -> Result<(), DecodeError> {
        let (n, k, p) = (self.code.n(), self.code.k(), self.payload_len());
        let cnt = llrs.len();
        if cnt > BATCH || seeds.len() != cnt || results.len() != cnt {
            return Err(DecodeError::InvalidLength {
                expected: cnt.min(BATCH),
                got: seeds.len().max(results.len()).max(cnt),
            });
        }
        if out.len() != cnt * p {
            return Err(DecodeError::InvalidLength {
                expected: cnt * p,
                got: out.len(),
            });
        }
        scratch.llr.resize(BATCH, Vec::new());
        for l in scratch.llr.iter_mut() {
            l.resize(n, 0);
        }
        scratch.info.resize(k / 8, 0);
        let mut idx = [0usize; BATCH];
        let mut act = 0usize;
        for (i, (l, &seed)) in llrs.iter().zip(seeds).enumerate() {
            if l.len() != n {
                results[i] = Err(DecodeError::InvalidLength {
                    expected: n,
                    got: l.len(),
                });
            } else if !descramble(l, seed, &mut scratch.llr[act]) {
                results[i] = Err(DecodeError::Erased);
            } else {
                idx[act] = i;
                act += 1;
            }
        }
        let refs: [&[i8]; BATCH] = std::array::from_fn(|j| scratch.llr[j].as_slice());
        let outcomes = self
            .decoder
            .decode_batch(&self.code, &refs[..act], &mut scratch.dec)
            .map_err(|e| DecodeError::InvalidLength {
                expected: e.expected,
                got: e.got,
            })?;
        for (j, &i) in idx[..act].iter().enumerate() {
            results[i] = self.finish(
                outcomes[j],
                scratch.dec.hard(j),
                &mut scratch.info,
                &mut out[i * p..(i + 1) * p],
            );
        }
        Ok(())
    }

    /// Décode et rend la charge utile (voir [`Self::decode_into`]).
    pub fn decode(
        &self,
        llr: &[i8],
        scramble_seed: u64,
        scratch: &mut BlockScratch,
    ) -> Result<Vec<u8>, DecodeError> {
        let mut out = vec![0u8; self.payload_len()];
        self.decode_into(llr, scramble_seed, scratch, &mut out)?;
        Ok(out)
    }
}

/// Débrouille `llr` (LLR des bits émis) dans `dst` (LLR des bits de code), `−128` lu `−127` ;
/// rend `false` si tous les LLR sont nuls (bloc entièrement effacé).
fn descramble(llr: &[i8], scramble_seed: u64, dst: &mut [i8]) -> bool {
    let key = scramble_key(scramble_seed);
    let mut any = 0u8;
    for (j, (src, d)) in llr.chunks(64).zip(dst.chunks_mut(64)).enumerate() {
        let w = word(key, j as u64);
        for (b, (&x, d)) in src.iter().zip(d.iter_mut()).enumerate() {
            let x = x.max(-127);
            any |= x as u8;
            *d = if (w >> b) & 1 == 1 { -x } else { x };
        }
    }
    any != 0
}

/// Clé de la suite de brouillage d'une graine.
#[inline]
pub fn scramble_key(scramble_seed: u64) -> u64 {
    mix64(scramble_seed ^ SCRAMBLE_DOMAIN)
}

/// Bit `i` de la suite de brouillage de `scramble_seed`.
pub fn scramble_bit(scramble_seed: u64, i: usize) -> u8 {
    ((word(scramble_key(scramble_seed), (i / 64) as u64) >> (i % 64)) & 1) as u8
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn degenerate_information_words_fail_the_crc() {
        // Pour chaque capacité standard, ni le mot d'information tout à 0 ni le mot tout à 1
        // n'ont un CRC juste : un décodage « tout effacé » ou « tout inversé » qui convergerait
        // vers ces mots serait refusé.
        for (n, num, den) in crate::STANDARD_CODES {
            let p = n / den as usize * num as usize / 8 - CRC_LEN;
            for fill in [0x00u8, 0xFF] {
                let payload = vec![fill; p];
                let crc = vq_wire::crc32c(&payload).to_be_bytes();
                assert_ne!(crc, [fill; 4], "n = {n}, {num}/{den}, octet {fill:#x}");
            }
        }
    }

    #[test]
    fn scramble_bits_are_balanced_and_seed_dependent() {
        let ones: u32 = (0..16128).map(|i| u32::from(scramble_bit(7, i))).sum();
        assert!((7700..8430).contains(&ones), "{ones}");
        let diff: u32 = (0..2016)
            .map(|i| u32::from(scramble_bit(7, i) ^ scramble_bit(8, i)))
            .sum();
        assert!((900..1116).contains(&diff), "{diff}");
    }
}
