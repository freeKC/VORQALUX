//! Géométrie d'un état du candidat : trame, grille, tailles et codec de FF1, permutation π propre
//! ([`PRM`] à la place de `FF1PERM1`).
//!
//! Type distinct de [`Ff1Geometry`] : ses pilotes et son bourrage viennent d'un autre générateur, et une
//! π de FF1 ne doit jamais être prise pour la sienne (même nombre de cellules).

use std::sync::Arc;

use super::kinds::UpType;
use super::{stream_key, PRM};
use crate::geometry::{Capacity, Ff1CodeSet, Ff1Geometry, Ff1Permutation, FormatError};
use crate::interleave;

/// Géométrie complète d'un type sur une trame.
#[derive(Clone, Debug)]
pub struct UpGeometry {
    kind: UpType,
    inner: Ff1Geometry,
}

impl UpGeometry {
    /// Géométrie du type `kind` sur la trame `(L, H, M)`. OP-1 est contrôlée avant toute allocation.
    pub fn new(
        (width, height, module): (u16, u16, u8),
        kind: UpType,
    ) -> Result<UpGeometry, FormatError> {
        let format = kind.kind().format(width, height, module);
        let d = format.validate()?;
        let perm = interleave::permutation(d, PRM ^ d as u64);
        let perm = Arc::new(Ff1Permutation::from_perm(perm));
        let inner = Ff1Geometry::new_sharing(format, Ff1CodeSet::Decided, Some(&perm))?;
        Ok(UpGeometry { kind, inner })
    }

    /// Type.
    pub fn kind(&self) -> UpType {
        self.kind
    }

    /// Tailles (`D`, `B`, `n`, symboles par état).
    pub fn capacity(&self) -> Capacity {
        self.inner.capacity
    }

    /// π : `flux[i]` est porté par la cellule de données de rang `perm()[i]`.
    pub fn perm(&self) -> &[u32] {
        self.inner.perm()
    }

    /// Octets de charge utile d'un bloc.
    pub fn payload_len(&self) -> usize {
        self.inner.payload_len()
    }

    /// Bits de bourrage de l'état `counter`, dans l'ordre du flux.
    pub fn padding_bits(&self, tag: &[u8; 8], counter: u32) -> Vec<u8> {
        let key = stream_key(tag, counter, crate::STREAM_PAD);
        (0..self.inner.capacity.padding as u64)
            .map(|k| crate::pad_bit(key, k))
            .collect()
    }

    /// Trame, grille et codec communs avec FF1. Interne : [`Ff1Geometry::padding_bits`] et
    /// [`Ff1Geometry::known_cells`] y donneraient le bourrage de FF1.
    pub(super) fn common(&self) -> &Ff1Geometry {
        &self.inner
    }

    /// Trame (rectangles des éléments).
    pub fn layout(&self) -> &crate::layout::FrameLayout {
        &self.inner.layout
    }

    /// Grille de cellules et pilotes.
    pub fn grid(&self) -> crate::layout::CellGrid {
        self.inner.grid
    }

    /// Codec des blocs ; graine : [`super::codec_seed`].
    pub fn codec(&self) -> &vq_softfec::BlockCodec {
        &self.inner.codec
    }
}
