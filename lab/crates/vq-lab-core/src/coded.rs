//! Mode « codé » : octets pseudo-aléatoires protégés par blocs Reed-Solomon + CRC32C
//! (FORMAT.md §6), pour MESURER corrigé, nouveaux/doublons et utile_final.
//!
//! Pour l'état `s` de la condition `c`, le bloc `m` (0..nblocs) porte :
//! - `charge` = `k − 4` octets du flux `STREAM_PAYLOAD` de (graine, c, s), à partir de l'octet
//!   `m·(k − 4)` ;
//! - `crc` = CRC32C de `c (u16 BE) ‖ s (u32 BE) ‖ m (u32 BE) ‖ charge`, en gros-boutiste ;
//! - mot de code = RS(n, k) systématique (`vq_wire::RsCodec`) de `charge ‖ crc`.
//!
//! Le CRC couvre l'identité du bloc : un bloc lu au mauvais endroit ou dans le mauvais état est
//! rejeté. Les octets des mots de code forment un flux (blocs contigus, ou entrelacés octet par
//! octet si `interleave`), découpé MSB d'abord en symboles de `b` bits ; le dernier symbole
//! partiel est complété par des zéros. Les symboles restants (moins d'un bloc) prennent les
//! symboles du flux `STREAM_DATA` de même rang, comme en mode non codé.
//!
//! **Plages.** Une modulation peut demander que des plages de symboles soient codées
//! séparément ([`crate::modulation::DataModulation::coding_segments`] : une plage par classe de
//! cellule du témoin `binary_mix`) : chaque plage reçoit `⌊bits de la plage / 8n⌋` blocs, rangés
//! (ou entrelacés) dans la plage seule, et ses symboles en surplus prennent `STREAM_DATA` de même
//! rang. Un bloc ne chevauche donc jamais deux plages. Les blocs sont numérotés à la suite d'une
//! plage à l'autre (charge et CRC d'identité inchangés). Avec une seule plage couvrant tous les
//! symboles (défaut : binaire, PAM, Haar), le plan est identique octet pour octet à l'ancien.

use std::ops::Range;

use rayon::prelude::*;
use vq_wire::RsCodec;

use crate::modulation::{Decision, SymbolLayout};
use crate::prng::{LabStream, STREAM_DATA, STREAM_PAYLOAD};

/// Plage de symboles codée séparément.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CodedSegment {
    /// Premier symbole de la plage.
    pub start: usize,
    /// Fin de la plage (exclue).
    pub end: usize,
    /// Indice (dans l'état) du premier bloc de la plage.
    pub first_block: usize,
    /// Blocs de la plage.
    pub blocks: usize,
}

/// Plan de codage d'une condition.
#[derive(Clone, Debug)]
pub struct CodedPlan {
    /// Codec RS(n, k).
    pub codec: RsCodec,
    /// Blocs par état (toutes plages).
    pub blocks: usize,
    /// Entrelacement octet par octet (à l'intérieur de chaque plage).
    pub interleave: bool,
    /// Bits par symbole.
    pub bits: u32,
    /// Symboles par état.
    pub symbols: usize,
    /// Plages codées séparément, dans l'ordre des symboles (une seule par défaut).
    pub segments: Vec<CodedSegment>,
}

/// Issue du décodage d'un bloc.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BlockOutcome {
    /// Aucun octet observé.
    Unobserved,
    /// Trop d'effacements (octets non observés) pour tenter RS.
    TooManyErasures,
    /// RS en échec.
    RsFailed,
    /// RS a rendu un mot mais le CRC est faux.
    CrcFailed,
    /// RS + CRC valides et charge identique à la vérité terrain.
    Verified,
    /// RS + CRC valides mais charge DIFFÉRENTE de la vérité (faux positif : doit rester nul).
    FalsePositive,
}

/// Résultat d'un bloc.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BlockResult {
    /// Indice du bloc dans l'état.
    pub block: u32,
    /// Issue.
    pub outcome: BlockOutcome,
    /// Octets corrigés par RS (si décodé).
    pub corrected: u32,
    /// Octets effacés.
    pub erased: u32,
}

impl CodedPlan {
    /// Plan pour RS(n, k) sur une disposition de symboles (une seule plage).
    pub fn new(n: u32, k: u32, interleave: bool, layout: SymbolLayout) -> Option<CodedPlan> {
        Self::with_segments(
            n,
            k,
            interleave,
            layout,
            std::slice::from_ref(&(0..layout.count)),
        )
    }

    /// Plan pour RS(n, k) avec des plages de symboles codées séparément (croissantes, disjointes,
    /// dans `0..layout.count` ; les symboles hors plage prennent `STREAM_DATA`). `None` si le
    /// codec ou les plages sont invalides.
    pub fn with_segments(
        n: u32,
        k: u32,
        interleave: bool,
        layout: SymbolLayout,
        ranges: &[Range<usize>],
    ) -> Option<CodedPlan> {
        let codec = RsCodec::new(n as usize, k as usize).ok()?;
        if ranges.is_empty() {
            return None;
        }
        let mut segments = Vec::with_capacity(ranges.len());
        let (mut first, mut prev_end) = (0usize, 0usize);
        for r in ranges {
            if r.start < prev_end || r.end < r.start || r.end > layout.count {
                return None;
            }
            let blocks = (r.end - r.start) * layout.bits as usize / (8 * n as usize);
            segments.push(CodedSegment {
                start: r.start,
                end: r.end,
                first_block: first,
                blocks,
            });
            first += blocks;
            prev_end = r.end;
        }
        Some(CodedPlan {
            codec,
            blocks: first,
            interleave,
            bits: layout.bits,
            symbols: layout.count,
            segments,
        })
    }

    /// Symboles portant les blocs d'une plage (à partir de son début).
    pub fn segment_coded_symbols(&self, seg: &CodedSegment) -> usize {
        (seg.blocks * self.codec.n() * 8)
            .div_ceil(self.bits as usize)
            .min(seg.end - seg.start)
    }

    /// Octets utiles par bloc.
    pub fn payload_len(&self) -> usize {
        self.codec.k() - 4
    }

    /// Octets utiles par état.
    pub fn payload_per_state(&self) -> usize {
        self.blocks * self.payload_len()
    }

    /// Symboles portant des blocs (toutes plages).
    pub fn coded_symbols(&self) -> usize {
        self.segments
            .iter()
            .map(|s| self.segment_coded_symbols(s))
            .sum()
    }

    /// Position (bloc de l'état, octet) de l'octet `q` du flux de la plage `seg`.
    #[inline]
    fn stream_byte(&self, seg: &CodedSegment, q: usize) -> (usize, usize) {
        let n = self.codec.n();
        let (m, i) = if self.interleave {
            (q % seg.blocks, q / seg.blocks)
        } else {
            (q / n, q % n)
        };
        (seg.first_block + m, i)
    }

    /// Charge utile (vérité) du bloc `m`.
    pub fn payload(&self, seed: u64, cond: u16, state: u32, m: u32) -> Vec<u8> {
        let s = LabStream::new(seed, cond, state, STREAM_PAYLOAD);
        let mut p = vec![0u8; self.payload_len()];
        s.fill_bytes(u64::from(m) * self.payload_len() as u64, &mut p);
        p
    }

    /// CRC d'identité du bloc.
    pub fn block_crc(cond: u16, state: u32, m: u32, payload: &[u8]) -> u32 {
        let mut buf = Vec::with_capacity(10 + payload.len());
        buf.extend_from_slice(&cond.to_be_bytes());
        buf.extend_from_slice(&state.to_be_bytes());
        buf.extend_from_slice(&m.to_be_bytes());
        buf.extend_from_slice(payload);
        vq_wire::crc32c(&buf)
    }

    /// Mot de code du bloc `m`.
    pub fn codeword(&self, seed: u64, cond: u16, state: u32, m: u32) -> Vec<u8> {
        let mut msg = self.payload(seed, cond, state, m);
        let crc = Self::block_crc(cond, state, m, &msg);
        msg.extend_from_slice(&crc.to_be_bytes());
        self.codec.encode(&msg)
    }

    /// Flux d'octets des mots de code de l'état, dans l'ordre d'émission : plage après plage,
    /// les `blocs × n` octets de la plage `s` à partir de l'octet `first_block × n`.
    pub fn stream_bytes(&self, seed: u64, cond: u16, state: u32) -> Vec<u8> {
        let n = self.codec.n();
        let words: Vec<Vec<u8>> = (0..self.blocks as u32)
            .into_par_iter()
            .map(|m| self.codeword(seed, cond, state, m))
            .collect();
        let mut stream = vec![0u8; self.blocks * n];
        for seg in &self.segments {
            let dst = &mut stream[seg.first_block * n..(seg.first_block + seg.blocks) * n];
            let ws = &words[seg.first_block..seg.first_block + seg.blocks];
            if self.interleave {
                for (m, w) in ws.iter().enumerate() {
                    for (i, &b) in w.iter().enumerate() {
                        dst[i * seg.blocks + m] = b;
                    }
                }
            } else {
                for (m, w) in ws.iter().enumerate() {
                    dst[m * n..(m + 1) * n].copy_from_slice(w);
                }
            }
        }
        stream
    }

    /// Symboles de l'état (blocs de chaque plage, puis remplissage pseudo-aléatoire de même rang).
    pub fn encode_state(&self, seed: u64, cond: u16, state: u32) -> Vec<u16> {
        let stream = self.stream_bytes(seed, cond, state);
        let n = self.codec.n();
        let b = self.bits as usize;
        let mut out = vec![0u16; self.symbols];
        const CHUNK: usize = 1 << 15;
        let mut gaps: Vec<Range<usize>> = Vec::new();
        let mut done = 0usize;
        for seg in &self.segments {
            let coded = self.segment_coded_symbols(seg);
            let bytes = &stream[seg.first_block * n..(seg.first_block + seg.blocks) * n];
            out[seg.start..seg.start + coded]
                .par_chunks_mut(CHUNK)
                .enumerate()
                .for_each(|(c, chunk)| {
                    for (k, o) in chunk.iter_mut().enumerate() {
                        *o = read_bits(bytes, (c * CHUNK + k) * b, b);
                    }
                });
            gaps.push(done..seg.start);
            gaps.push(seg.start + coded..seg.end);
            done = seg.end;
        }
        gaps.push(done..self.symbols);
        let s = LabStream::new(seed, cond, state, STREAM_DATA);
        for g in gaps.into_iter().filter(|g| g.start < g.end) {
            s.fill_symbols(g.start as u64, self.bits, &mut out[g]);
        }
        out
    }

    /// Décode les blocs d'un état à partir des décisions (dans l'ordre des symboles), en
    /// effaçant les octets dont un bit provient d'un symbole non observé.
    pub fn decode_state(
        &self,
        seed: u64,
        cond: u16,
        state: u32,
        decisions: &[Decision],
    ) -> Vec<BlockResult> {
        let n = self.codec.n();
        let b = self.bits as usize;
        let mut words = vec![vec![0u8; n]; self.blocks];
        let mut erased = vec![vec![false; n]; self.blocks];
        let mut seen = vec![false; self.blocks];
        for seg in &self.segments {
            let total_bits = seg.blocks * n * 8;
            let ds = decisions.get(seg.start..).unwrap_or(&[]);
            for (j, d) in ds.iter().enumerate().take(self.segment_coded_symbols(seg)) {
                for t in 0..b {
                    let bit_index = j * b + t;
                    if bit_index >= total_bits {
                        break;
                    }
                    let (m, i) = self.stream_byte(seg, bit_index / 8);
                    if !d.valid {
                        erased[m][i] = true;
                        continue;
                    }
                    seen[m] = true;
                    let bit = (d.symbol >> (b - 1 - t)) & 1;
                    if bit == 1 {
                        words[m][i] |= 1 << (7 - bit_index % 8);
                    }
                }
            }
        }
        let parity = self.codec.parity_len();
        (0..self.blocks)
            .map(|m| {
                let er: Vec<usize> = (0..n).filter(|&i| erased[m][i]).collect();
                let mut r = BlockResult {
                    block: m as u32,
                    outcome: BlockOutcome::Unobserved,
                    corrected: 0,
                    erased: er.len() as u32,
                };
                if !seen[m] {
                    return r;
                }
                if er.len() > parity {
                    r.outcome = BlockOutcome::TooManyErasures;
                    return r;
                }
                let mut w = words[m].clone();
                match self.codec.decode(&mut w, &er) {
                    Err(_) => r.outcome = BlockOutcome::RsFailed,
                    Ok(c) => {
                        r.corrected = c as u32;
                        let k = self.codec.k();
                        let pl = &w[..k - 4];
                        let crc = u32::from_be_bytes([w[k - 4], w[k - 3], w[k - 2], w[k - 1]]);
                        if Self::block_crc(cond, state, m as u32, pl) != crc {
                            r.outcome = BlockOutcome::CrcFailed;
                        } else if pl == self.payload(seed, cond, state, m as u32).as_slice() {
                            r.outcome = BlockOutcome::Verified;
                        } else {
                            r.outcome = BlockOutcome::FalsePositive;
                        }
                    }
                }
                r
            })
            .collect()
    }
}

/// `b` bits (≤ 16) lus MSB d'abord à partir du bit `pos` de `bytes` (zéros au-delà de la fin).
#[inline]
fn read_bits(bytes: &[u8], pos: usize, b: usize) -> u16 {
    let i = pos / 8;
    let off = pos % 8;
    let at = |k: usize| u32::from(bytes.get(k).copied().unwrap_or(0));
    let w = (at(i) << 16) | (at(i + 1) << 8) | at(i + 2);
    ((w >> (24 - off - b)) & ((1u32 << b) - 1)) as u16
}

#[cfg(test)]
mod tests {
    use super::*;

    fn decisions(symbols: &[u16]) -> Vec<Decision> {
        symbols
            .iter()
            .map(|&s| Decision {
                symbol: s,
                soft: 0.0,
                valid: true,
            })
            .collect()
    }

    #[test]
    fn roundtrip_errors_and_erasures() {
        for (bits, interleave) in [(1u32, false), (2, true), (3, false), (4, true)] {
            let layout = SymbolLayout {
                count: 20_000,
                bits,
            };
            let plan = CodedPlan::new(64, 48, interleave, layout).unwrap();
            assert!(plan.blocks >= 4);
            let syms = plan.encode_state(11, 2, 5);
            assert_eq!(syms.len(), 20_000);
            let mut d = decisions(&syms);
            let ok = plan.decode_state(11, 2, 5, &d);
            assert!(
                ok.iter().all(|r| r.outcome == BlockOutcome::Verified),
                "{ok:?}"
            );
            // Quelques symboles faux : corrigés par RS(64,48) (8 octets).
            for j in (0..plan.coded_symbols()).step_by(997) {
                d[j].symbol ^= 1;
            }
            let res = plan.decode_state(11, 2, 5, &d);
            assert!(
                res.iter().all(|r| r.outcome == BlockOutcome::Verified),
                "{res:?}"
            );
            // Mauvais état : le CRC d'identité rejette.
            let wrong = plan.decode_state(11, 2, 6, &decisions(&syms));
            assert!(wrong.iter().all(|r| r.outcome != BlockOutcome::Verified));
            // Effacements : symboles non observés.
            let mut e = decisions(&syms);
            for x in e.iter_mut().take((64 / bits) as usize) {
                x.valid = false;
            }
            let res = plan.decode_state(11, 2, 5, &e);
            assert_eq!(res[0].outcome, BlockOutcome::Verified, "{:?}", res[0]);
            assert!(res[0].erased > 0 || interleave);
        }
    }

    #[test]
    fn segments_never_straddle_and_single_segment_is_unchanged() {
        for interleave in [false, true] {
            let layout = SymbolLayout {
                count: 30_000,
                bits: 1,
            };
            // Une plage couvrant tout : identique au plan historique.
            let a = CodedPlan::new(64, 48, interleave, layout).unwrap();
            let b = CodedPlan::with_segments(
                64,
                48,
                interleave,
                layout,
                std::slice::from_ref(&(0..30_000)),
            )
            .unwrap();
            assert_eq!(a.blocks, b.blocks);
            assert_eq!(a.encode_state(5, 1, 2), b.encode_state(5, 1, 2));
            // Trois plages (classes) : 1 700, 9 000 et 19 300 symboles → 3, 17 et 37 blocs de
            // 512 bits, aucun ne chevauche deux plages ; le surplus de chaque plage et ce qui
            // suit prennent STREAM_DATA au même rang.
            let ranges = [0..1_700, 1_700..10_700, 10_700..30_000];
            let p = CodedPlan::with_segments(64, 48, interleave, layout, &ranges).unwrap();
            let blocks: Vec<usize> = p.segments.iter().map(|s| s.blocks).collect();
            assert_eq!(blocks, vec![3, 17, 37]);
            assert_eq!(p.blocks, 57);
            let syms = p.encode_state(5, 1, 2);
            let mut data = vec![0u16; 30_000];
            LabStream::new(5, 1, 2, STREAM_DATA).fill_symbols(0, 1, &mut data);
            for seg in &p.segments {
                let c = p.segment_coded_symbols(seg);
                assert_eq!(c, seg.blocks * 512);
                assert_eq!(&syms[seg.start + c..seg.end], &data[seg.start + c..seg.end]);
            }
            let d = decisions(&syms);
            let ok = p.decode_state(5, 1, 2, &d);
            assert!(ok.iter().all(|r| r.outcome == BlockOutcome::Verified));
            // Un récepteur qui ne lit que la première plage : ses 3 blocs, et aucun autre.
            let mut coarse = d.clone();
            for x in coarse.iter_mut().skip(1_700) {
                x.valid = false;
            }
            let res = p.decode_state(5, 1, 2, &coarse);
            let verified: Vec<u32> = res
                .iter()
                .filter(|r| r.outcome == BlockOutcome::Verified)
                .map(|r| r.block)
                .collect();
            assert_eq!(verified, vec![0, 1, 2]);
            assert!(res[3..]
                .iter()
                .all(|r| r.outcome == BlockOutcome::Unobserved));
        }
        // Plages invalides.
        let layout = SymbolLayout {
            count: 1_000,
            bits: 1,
        };
        assert!(CodedPlan::with_segments(64, 48, false, layout, &[]).is_none());
        assert!(CodedPlan::with_segments(64, 48, false, layout, &[0..600, 500..1_000]).is_none());
        assert!(
            CodedPlan::with_segments(64, 48, false, layout, std::slice::from_ref(&(0..1_001)))
                .is_none()
        );
    }
}
