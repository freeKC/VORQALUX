//! Arbre Merkle propre à VQ (DOSSIER §6) et vérification des records.
//!
//! Feuille réelle   : `SHA256(0x00 || u32be(i) || u32be(longueur) || données)` pour i < C.
//! Feuille bourrage : `SHA256(0x02 || u32be(i))` pour C ≤ i < 2^d.
//! Parent           : `SHA256(0x01 || gauche || droite)`.
//! Les préfixes distincts séparent les domaines : une feuille ne peut pas être rejouée comme
//! nœud interne ni comme bourrage.

use sha2::{Digest, Sha256};

use crate::{finalize, ContentError, Hash, CHUNK_SIZE, HASH_LEN};

/// Profondeur maximale : C ≤ 0xfffffffe impose d ≤ 32.
pub const MAX_DEPTH: u32 = 32;

const TAG_LEAF: u8 = 0x00;
const TAG_PARENT: u8 = 0x01;
const TAG_PADDING: u8 = 0x02;

/// Feuille d'un chunk réel. Retourne `None` si `data` dépasse [`CHUNK_SIZE`]
/// (la longueur ne tiendrait plus dans la sémantique du record).
pub fn leaf_hash(index: u32, data: &[u8]) -> Option<Hash> {
    if data.len() > CHUNK_SIZE {
        return None;
    }
    let len = u32::try_from(data.len()).ok()?;
    let mut h = Sha256::new();
    h.update([TAG_LEAF]);
    h.update(index.to_be_bytes());
    h.update(len.to_be_bytes());
    h.update(data);
    Some(finalize(h))
}

/// Feuille de bourrage pour un index i ≥ C.
pub fn padding_leaf_hash(index: u32) -> Hash {
    let mut h = Sha256::new();
    h.update([TAG_PADDING]);
    h.update(index.to_be_bytes());
    finalize(h)
}

/// Nœud parent.
pub fn parent_hash(left: &Hash, right: &Hash) -> Hash {
    let mut h = Sha256::new();
    h.update([TAG_PARENT]);
    h.update(left);
    h.update(right);
    finalize(h)
}

/// d = ceil(log2(C)), avec d = 0 pour C ≤ 1.
pub fn depth_for_chunk_count(chunk_count: u32) -> u32 {
    if chunk_count <= 1 {
        0
    } else {
        u32::BITS - (chunk_count - 1).leading_zeros()
    }
}

/// F = 262144 + 32·d. `None` si d > 32.
pub fn record_len_for_depth(depth: u32) -> Option<usize> {
    if depth > MAX_DEPTH {
        return None;
    }
    let proof_len = usize::try_from(depth).ok()?.checked_mul(HASH_LEN)?;
    CHUNK_SIZE.checked_add(proof_len)
}

/// Remonte une preuve (frères du bas vers le haut, bit faible de l'index en premier) et
/// compare à la racine.
pub fn verify_proof(leaf: &Hash, index: u32, proof: &[Hash], root: &Hash) -> bool {
    if proof.len() > MAX_DEPTH as usize {
        return false;
    }
    let mut node = *leaf;
    let mut pos = u64::from(index);
    for sibling in proof {
        node = if pos & 1 == 1 {
            parent_hash(sibling, &node)
        } else {
            parent_hash(&node, sibling)
        };
        pos >>= 1;
    }
    // Les bits d'index au-delà de la profondeur désigneraient une feuille hors de l'arbre :
    // les accepter permettrait d'aliaser plusieurs index sur la même preuve.
    pos == 0 && node == *root
}

/// Vérifie un record de bloc et retourne la tranche des octets réels.
///
/// Contrôles, dans l'ordre : profondeur et index cohérents, longueur réelle ≤ 262144,
/// longueur du record = F, bourrage entièrement nul, preuve Merkle jusqu'à `root`.
/// Le bourrage est vérifié explicitement : la feuille n'engage que les `chunk_len` premiers
/// octets, et un bourrage non nul accepté serait un canal d'injection silencieux.
pub fn verify_record<'a>(
    record: &'a [u8],
    index: u32,
    chunk_len: u32,
    depth: u32,
    root: &Hash,
) -> Result<&'a [u8], ContentError> {
    let expected_len = record_len_for_depth(depth).ok_or(ContentError::InvalidDepth(depth))?;
    if depth < MAX_DEPTH && u64::from(index) >= (1u64 << depth) {
        return Err(ContentError::IndexOutOfRange {
            index: u64::from(index),
            bound: 1u64 << depth,
        });
    }
    let data_len = usize::try_from(chunk_len)
        .ok()
        .filter(|&l| l <= CHUNK_SIZE)
        .ok_or(ContentError::InvalidChunkLength(u64::from(chunk_len)))?;
    if record.len() != expected_len {
        return Err(ContentError::RecordLength {
            expected: expected_len,
            actual: record.len(),
        });
    }
    let (payload, proof_bytes) = record.split_at(CHUNK_SIZE);
    let (data, padding) = payload.split_at(data_len);
    if let Some(pos) = padding.iter().position(|&b| b != 0) {
        return Err(ContentError::NonZeroPadding {
            offset: data_len + pos,
        });
    }
    // data_len ≤ CHUNK_SIZE : leaf_hash ne peut pas échouer, mais on garde le chemin d'erreur.
    let leaf =
        leaf_hash(index, data).ok_or(ContentError::InvalidChunkLength(u64::from(chunk_len)))?;
    let mut node = leaf;
    let mut pos = index;
    for sibling in proof_bytes.chunks_exact(HASH_LEN) {
        let mut s = [0u8; HASH_LEN];
        s.copy_from_slice(sibling);
        node = if pos & 1 == 1 {
            parent_hash(&s, &node)
        } else {
            parent_hash(&node, &s)
        };
        pos >>= 1;
    }
    if node != *root {
        return Err(ContentError::ProofMismatch);
    }
    Ok(data)
}

/// Racine d'un sous-arbre entièrement composé de feuilles de bourrage.
///
/// `pos` est la position du nœud à son niveau. Coût 2^(level+1) hachages courts ; au plus un
/// tel nœud par niveau est nécessaire, soit au total moins de 2·2^d hachages d'un bloc.
fn padding_subtree(level: u32, pos: u64) -> Result<Hash, ContentError> {
    if level == 0 {
        let index = u32::try_from(pos).map_err(|_| ContentError::IndexOutOfRange {
            index: pos,
            bound: 1u64 << 32,
        })?;
        return Ok(padding_leaf_hash(index));
    }
    let left_pos = pos
        .checked_mul(2)
        .ok_or(ContentError::InvalidDepth(level))?;
    let left = padding_subtree(level - 1, left_pos)?;
    let right = padding_subtree(level - 1, left_pos | 1)?;
    Ok(parent_hash(&left, &right))
}

/// Construit les niveaux de l'arbre à partir des C feuilles réelles.
///
/// Chaque niveau ne contient que les nœuds couvrant au moins une feuille réelle, plus, si leur
/// nombre est impair, le frère entièrement bourrage nécessaire aux preuves. Total ≈ 2·C
/// empreintes (64 octets par chunk) au lieu de 2·2^d pour l'arbre complet.
pub(crate) fn build_levels(leaves: Vec<Hash>) -> Result<Vec<Vec<Hash>>, ContentError> {
    let chunk_count =
        u32::try_from(leaves.len()).map_err(|_| ContentError::FileTooLarge { size: u64::MAX })?;
    if chunk_count == 0 {
        return Err(ContentError::InvalidParameter("arbre sans feuille"));
    }
    let depth = depth_for_chunk_count(chunk_count);
    let mut levels: Vec<Vec<Hash>> = Vec::with_capacity(depth as usize + 1);
    levels.push(leaves);
    for level in 0..depth {
        let current = levels
            .last_mut()
            .ok_or(ContentError::InvalidParameter("arbre vide"))?;
        if current.len() % 2 == 1 {
            let pos = current.len() as u64;
            let pad = padding_subtree(level, pos)?;
            current
                .try_reserve_exact(1)
                .map_err(|_| ContentError::OutOfMemory { chunk_count })?;
            current.push(pad);
        }
        let mut next = Vec::new();
        next.try_reserve_exact(current.len() / 2)
            .map_err(|_| ContentError::OutOfMemory { chunk_count })?;
        for pair in current.chunks_exact(2) {
            next.push(parent_hash(&pair[0], &pair[1]));
        }
        levels.push(next);
    }
    Ok(levels)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Arbre complet naïf (2^d feuilles), calqué sur `reference_vectors.py::tree`.
    fn naive_root(leaves: &[Hash]) -> Hash {
        let c = leaves.len() as u32;
        let n = 1usize << depth_for_chunk_count(c);
        let mut level: Vec<Hash> = leaves.to_vec();
        for i in leaves.len()..n {
            level.push(padding_leaf_hash(i as u32));
        }
        while level.len() > 1 {
            level = level
                .chunks_exact(2)
                .map(|p| parent_hash(&p[0], &p[1]))
                .collect();
        }
        level[0]
    }

    #[test]
    fn depth_values() {
        assert_eq!(depth_for_chunk_count(0), 0);
        assert_eq!(depth_for_chunk_count(1), 0);
        assert_eq!(depth_for_chunk_count(2), 1);
        assert_eq!(depth_for_chunk_count(3), 2);
        assert_eq!(depth_for_chunk_count(4), 2);
        assert_eq!(depth_for_chunk_count(5), 3);
        assert_eq!(depth_for_chunk_count(40_960), 16);
        assert_eq!(depth_for_chunk_count(0xffff_fffe), 32);
        assert_eq!(record_len_for_depth(0), Some(CHUNK_SIZE));
        assert_eq!(record_len_for_depth(16), Some(CHUNK_SIZE + 512));
        assert_eq!(record_len_for_depth(33), None);
    }

    #[test]
    fn compact_tree_matches_naive_tree() {
        for c in 1u32..=70 {
            let leaves: Vec<Hash> = (0..c)
                .map(|i| leaf_hash(i, &i.to_le_bytes()).unwrap())
                .collect();
            let levels = build_levels(leaves.clone()).unwrap();
            let root = levels.last().unwrap()[0];
            assert_eq!(root, naive_root(&leaves), "C = {c}");
            assert_eq!(levels.len() as u32, depth_for_chunk_count(c) + 1);
            // Taille compacte : Σ ceil(C/2^l) + un bourrage par niveau ≤ 2·C + 2·d + 1
            // (l'arbre complet en compterait 2·2^d − 1, jusqu'à ≈ 4·C).
            let d = depth_for_chunk_count(c) as usize;
            let total: usize = levels.iter().map(Vec::len).sum();
            assert!(
                total <= 2 * c as usize + 2 * d + 1,
                "C = {c}, total = {total}"
            );
            // Chaque preuve d'une feuille réelle est disponible et valide.
            for i in 0..c {
                let mut pos = i as usize;
                let mut proof = Vec::new();
                for level in &levels[..levels.len() - 1] {
                    proof.push(level[pos ^ 1]);
                    pos >>= 1;
                }
                assert!(verify_proof(&leaves[i as usize], i, &proof, &root));
                assert!(!verify_proof(&leaves[i as usize], i ^ 1, &proof, &root) || c == 1);
            }
        }
    }

    #[test]
    fn verify_proof_rejects_index_beyond_depth() {
        let leaves: Vec<Hash> = (0..2u32).map(|i| leaf_hash(i, b"x").unwrap()).collect();
        let levels = build_levels(leaves.clone()).unwrap();
        let root = levels[1][0];
        let proof = [levels[0][1]];
        assert!(verify_proof(&leaves[0], 0, &proof, &root));
        // Index 2 a le même bit faible que 0 : sans le contrôle de débordement il passerait.
        assert!(!verify_proof(&leaves[0], 2, &proof, &root));
    }

    #[test]
    fn leaf_rejects_oversized_data() {
        let big = vec![0u8; CHUNK_SIZE + 1];
        assert!(leaf_hash(0, &big).is_none());
        assert!(leaf_hash(0, &big[..CHUNK_SIZE]).is_some());
    }

    #[test]
    fn verify_record_rejects_bad_parameters() {
        let root = [0u8; 32];
        let rec = vec![0u8; CHUNK_SIZE];
        assert!(matches!(
            verify_record(&rec, 0, 0, 33, &root),
            Err(ContentError::InvalidDepth(33))
        ));
        assert!(matches!(
            verify_record(&rec, 1, 0, 0, &root),
            Err(ContentError::IndexOutOfRange { .. })
        ));
        assert!(matches!(
            verify_record(&rec, 0, CHUNK_SIZE as u32 + 1, 0, &root),
            Err(ContentError::InvalidChunkLength(_))
        ));
        assert!(matches!(
            verify_record(&rec[..10], 0, 0, 0, &root),
            Err(ContentError::RecordLength { .. })
        ));
        assert!(matches!(
            verify_record(&rec, 0, 0, 0, &root),
            Err(ContentError::ProofMismatch)
        ));
        let empty_root = leaf_hash(0, b"").unwrap();
        assert_eq!(verify_record(&rec, 0, 0, 0, &empty_root).unwrap(), b"");
    }
}
