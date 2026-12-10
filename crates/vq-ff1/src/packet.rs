//! Charge utile d'un bloc FF1 (ADR 0012 D5) : en-tête de 8 octets puis `m` cases de 256 octets.
//!
//! | Octets | Contenu |
//! |---|---|
//! | [0] | type : 0 données ; 1 manifeste et données ; 2 bourrage |
//! | [1..4] | ESI du premier symbole de données (u24, gros-boutiste) |
//! | [4..8] | numéro de chunk (u32, gros-boutiste) |
//! | [8 + 256·i .. 8 + 256·(i+1)] | case `i`, `i = 0..m` |
//!
//! Type 0 : les `m` cases portent les symboles d'ESI `esi, esi + 1, …, esi + m − 1` du chunk.
//! Type 1 : la case 0 porte le `ManifestV1` (256 octets), les cases 1 à `m − 1` les symboles
//! d'ESI `esi … esi + m − 2`. Type 2 : aucune donnée pour le transport, qui ignore ses champs
//! et ses cases (à 0 à l'émission, [`padding_payload`] ; en mode mire, charge publique
//! [`super::mire_payload`] : en-tête de type 2, chunk = compteur, cases tirées du générateur).
//! L'étiquette n'est pas répétée : le bandeau et la graine de brouillage la portent.
//!
//! Ce module ne dépend pas de `vq-fountain` : il transporte des octets. Ses types sont ceux de
//! `vq-rx` (`Receiver::ingest_symbol(tag: [u8; 8], block: u32, esi: u32, &[u8; 256])` et
//! `ingest_manifest(tag, &[u8; 256])`) : le chunk est le `block` de `vq-rx`, l'ESI un `u32`
//! inférieur à 2²⁴, chaque symbole un `&[u8; 256]` emprunté à la charge sans copie.

use std::fmt;

/// Octets d'un symbole RaptorQ (T = 256, `vq-fountain`).
pub const SYMBOL_LEN: usize = 256;
/// Octets de l'en-tête de bloc.
pub const BLOCK_HEADER_LEN: usize = 8;
/// ESI maximal sur 24 bits.
pub const MAX_ESI: u32 = 0x00FF_FFFF;

/// Type d'un bloc.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BlockKind {
    /// `m` symboles de données.
    Data,
    /// Manifeste en case 0 puis `m − 1` symboles.
    ManifestAndData,
    /// Bourrage (rien à transmettre).
    Padding,
}

impl BlockKind {
    /// Octet du type.
    pub fn byte(self) -> u8 {
        match self {
            BlockKind::Data => 0,
            BlockKind::ManifestAndData => 1,
            BlockKind::Padding => 2,
        }
    }

    /// Type d'un octet (`None` : réservé).
    pub fn from_byte(b: u8) -> Option<BlockKind> {
        match b {
            0 => Some(BlockKind::Data),
            1 => Some(BlockKind::ManifestAndData),
            2 => Some(BlockKind::Padding),
            _ => None,
        }
    }
}

/// En-tête d'un bloc.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct BlockHeader {
    /// Type.
    pub kind: BlockKind,
    /// ESI du premier symbole de données (< 2²⁴).
    pub first_esi: u32,
    /// Numéro de chunk (le `block` de `vq-rx`).
    pub chunk: u32,
}

/// Charge utile mal formée.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PacketError {
    /// Longueur différente de `8 + 256·m`, ou `m` nul.
    Length {
        /// Longueur attendue.
        expected: usize,
        /// Longueur reçue.
        got: usize,
    },
    /// Type réservé.
    Kind(u8),
    /// ESI au-delà de 24 bits (premier ou dernier symbole).
    Esi(u32),
    /// Nombre de symboles fourni différent des cases de données du type.
    Symbols {
        /// Attendu.
        expected: usize,
        /// Reçu.
        got: usize,
    },
    /// Manifeste manquant (type 1) ou fourni à tort (types 0 et 2).
    Manifest,
}

impl fmt::Display for PacketError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PacketError::Length { expected, got } => {
                write!(f, "charge de {got} octets au lieu de {expected}")
            }
            PacketError::Kind(k) => write!(f, "type de bloc réservé : {k}"),
            PacketError::Esi(e) => write!(f, "ESI hors de 24 bits : {e}"),
            PacketError::Symbols { expected, got } => {
                write!(f, "{got} symboles au lieu de {expected}")
            }
            PacketError::Manifest => write!(f, "manifeste incohérent avec le type"),
        }
    }
}

impl std::error::Error for PacketError {}

/// Longueur de la charge d'un bloc de `m` cases.
pub const fn payload_len(m: usize) -> usize {
    BLOCK_HEADER_LEN + SYMBOL_LEN * m
}

impl BlockHeader {
    /// Cases de données (symboles) d'un bloc de ce type à `m` cases.
    pub fn data_symbols(&self, m: usize) -> usize {
        match self.kind {
            BlockKind::Data => m,
            BlockKind::ManifestAndData => m.saturating_sub(1),
            BlockKind::Padding => 0,
        }
    }

    /// Huit octets de l'en-tête.
    pub fn to_bytes(&self) -> [u8; BLOCK_HEADER_LEN] {
        let e = self.first_esi.to_be_bytes();
        let c = self.chunk.to_be_bytes();
        [self.kind.byte(), e[1], e[2], e[3], c[0], c[1], c[2], c[3]]
    }

    /// En-tête de huit octets (le type doit être connu).
    pub fn from_bytes(b: &[u8; BLOCK_HEADER_LEN]) -> Result<BlockHeader, PacketError> {
        Ok(BlockHeader {
            kind: BlockKind::from_byte(b[0]).ok_or(PacketError::Kind(b[0]))?,
            first_esi: u32::from_be_bytes([0, b[1], b[2], b[3]]),
            chunk: u32::from_be_bytes([b[4], b[5], b[6], b[7]]),
        })
    }

    fn check_esi(&self, m: usize) -> Result<(), PacketError> {
        let count = self.data_symbols(m) as u64;
        if count == 0 {
            return Ok(());
        }
        let last = u64::from(self.first_esi) + count - 1;
        if self.first_esi > MAX_ESI || last > u64::from(MAX_ESI) {
            return Err(PacketError::Esi(last.min(u64::from(u32::MAX)) as u32));
        }
        Ok(())
    }
}

/// Écrit la charge d'un bloc de `m` cases dans `out` (`8 + 256·m` octets) : en-tête,
/// manifeste (type 1 seulement), symboles ; tout ce qui n'est pas écrit est mis à 0.
pub fn build_payload(
    header: &BlockHeader,
    manifest: Option<&[u8; SYMBOL_LEN]>,
    symbols: &[[u8; SYMBOL_LEN]],
    m: usize,
    out: &mut [u8],
) -> Result<(), PacketError> {
    if m == 0 || out.len() != payload_len(m) {
        return Err(PacketError::Length {
            expected: payload_len(m.max(1)),
            got: out.len(),
        });
    }
    let want = header.data_symbols(m);
    if symbols.len() != want {
        return Err(PacketError::Symbols {
            expected: want,
            got: symbols.len(),
        });
    }
    if manifest.is_some() != (header.kind == BlockKind::ManifestAndData) {
        return Err(PacketError::Manifest);
    }
    header.check_esi(m)?;
    out.fill(0);
    out[..BLOCK_HEADER_LEN].copy_from_slice(&header.to_bytes());
    let mut cases = out[BLOCK_HEADER_LEN..].chunks_exact_mut(SYMBOL_LEN);
    if let Some(mf) = manifest {
        if let Some(c) = cases.next() {
            c.copy_from_slice(mf);
        }
    }
    for (c, s) in cases.zip(symbols) {
        c.copy_from_slice(s);
    }
    Ok(())
}

/// Charge d'un bloc de bourrage (type 2, tout à 0 sauf le type) de `m` cases.
pub fn padding_payload(m: usize) -> Vec<u8> {
    let mut v = vec![0u8; payload_len(m)];
    v[0] = BlockKind::Padding.byte();
    v
}

/// Vue d'une charge décodée (empruntée, aucune copie).
#[derive(Clone, Copy, Debug)]
pub struct BlockView<'a> {
    /// En-tête.
    pub header: BlockHeader,
    m: usize,
    cases: &'a [u8],
}

impl<'a> BlockView<'a> {
    /// Lit la charge `payload` d'un bloc de `m` cases.
    pub fn parse(payload: &'a [u8], m: usize) -> Result<BlockView<'a>, PacketError> {
        if m == 0 || payload.len() != payload_len(m) {
            return Err(PacketError::Length {
                expected: payload_len(m.max(1)),
                got: payload.len(),
            });
        }
        let mut h = [0u8; BLOCK_HEADER_LEN];
        h.copy_from_slice(&payload[..BLOCK_HEADER_LEN]);
        let header = BlockHeader::from_bytes(&h)?;
        header.check_esi(m)?;
        Ok(BlockView {
            header,
            m,
            cases: &payload[BLOCK_HEADER_LEN..],
        })
    }

    fn case(&self, i: usize) -> Option<&'a [u8; SYMBOL_LEN]> {
        if i >= self.m {
            return None;
        }
        <&[u8; SYMBOL_LEN]>::try_from(&self.cases[i * SYMBOL_LEN..(i + 1) * SYMBOL_LEN]).ok()
    }

    /// Manifeste (type 1).
    pub fn manifest(&self) -> Option<&'a [u8; SYMBOL_LEN]> {
        (self.header.kind == BlockKind::ManifestAndData)
            .then(|| self.case(0))
            .flatten()
    }

    /// Symboles de données : `(ESI, symbole)`, dans l'ordre des ESI.
    pub fn symbols(&self) -> impl Iterator<Item = (u32, &'a [u8; SYMBOL_LEN])> + '_ {
        let skip = usize::from(self.header.kind == BlockKind::ManifestAndData);
        let n = self.header.data_symbols(self.m);
        (0..n).filter_map(move |i| {
            self.case(skip + i)
                .map(|s| (self.header.first_esi + i as u32, s))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn build_and_parse_every_kind() {
        let m = 3;
        let syms: Vec<[u8; SYMBOL_LEN]> = (0..3u8).map(|i| [i + 1; SYMBOL_LEN]).collect();
        let mf = [0xAA; SYMBOL_LEN];
        let mut out = vec![0u8; payload_len(m)];
        let h = BlockHeader {
            kind: BlockKind::Data,
            first_esi: 0x00AB_CDEF,
            chunk: 0x0102_0304,
        };
        build_payload(&h, None, &syms, m, &mut out).unwrap();
        assert_eq!(&out[..8], &[0, 0xAB, 0xCD, 0xEF, 1, 2, 3, 4]);
        let v = BlockView::parse(&out, m).unwrap();
        assert_eq!(v.header, h);
        assert!(v.manifest().is_none());
        let got: Vec<(u32, u8)> = v.symbols().map(|(e, s)| (e, s[0])).collect();
        assert_eq!(got, vec![(0xAB_CDEF, 1), (0xAB_CDF0, 2), (0xAB_CDF1, 3)]);
        let h1 = BlockHeader {
            kind: BlockKind::ManifestAndData,
            first_esi: 7,
            chunk: 9,
        };
        build_payload(&h1, Some(&mf), &syms[..2], m, &mut out).unwrap();
        let v = BlockView::parse(&out, m).unwrap();
        assert_eq!(v.manifest(), Some(&mf));
        let got: Vec<(u32, u8)> = v.symbols().map(|(e, s)| (e, s[0])).collect();
        assert_eq!(got, vec![(7, 1), (8, 2)]);
        let pad = padding_payload(m);
        let v = BlockView::parse(&pad, m).unwrap();
        assert_eq!(v.header.kind, BlockKind::Padding);
        assert_eq!(v.symbols().count(), 0);
    }

    #[test]
    fn malformed_payloads_are_errors() {
        let m = 4;
        let syms = vec![[0u8; SYMBOL_LEN]; 4];
        let mut out = vec![0u8; payload_len(m)];
        let h = BlockHeader {
            kind: BlockKind::Data,
            first_esi: MAX_ESI - 2,
            chunk: 0,
        };
        assert_eq!(
            build_payload(&h, None, &syms, m, &mut out),
            Err(PacketError::Esi(MAX_ESI + 1))
        );
        let h = BlockHeader { first_esi: 0, ..h };
        assert!(matches!(
            build_payload(&h, None, &syms[..3], m, &mut out),
            Err(PacketError::Symbols { .. })
        ));
        assert_eq!(
            build_payload(&h, Some(&[0; SYMBOL_LEN]), &syms, m, &mut out),
            Err(PacketError::Manifest)
        );
        assert!(matches!(
            build_payload(&h, None, &syms, m, &mut out[..10]),
            Err(PacketError::Length { .. })
        ));
        assert!(matches!(
            build_payload(&h, None, &syms, 0, &mut out),
            Err(PacketError::Length { .. })
        ));
        for len in [0usize, 7, 8, payload_len(m) - 1, payload_len(m) + 1] {
            assert!(matches!(
                BlockView::parse(&vec![0u8; len], m),
                Err(PacketError::Length { .. })
            ));
        }
        let mut bad = vec![0u8; payload_len(m)];
        bad[0] = 3;
        assert_eq!(BlockView::parse(&bad, m).err(), Some(PacketError::Kind(3)));
        bad[0] = 0;
        bad[1..4].copy_from_slice(&[0xFF, 0xFF, 0xFE]);
        assert!(matches!(
            BlockView::parse(&bad, m),
            Err(PacketError::Esi(_))
        ));
    }
}
