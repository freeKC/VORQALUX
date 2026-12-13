//! Sortie en deux temps sur une tranche fournie par l'appelant (texte JSON, octets) : l'appelant
//! demande la taille nécessaire, alloue, puis rappelle.

/// Copie `src` au début de `dst` si elle y tient, et rend la taille NÉCESSAIRE (`src.len()`)
/// dans tous les cas. Tranche trop petite (vide comprise) : rien n'est écrit, l'appelant
/// recommence avec au moins la taille rendue. Les octets de `dst` au-delà de `src.len()` ne
/// sont pas touchés.
pub fn copy_out(src: &[u8], dst: &mut [u8]) -> usize {
    let needed = src.len();
    if let Some(head) = dst.get_mut(..needed) {
        head.copy_from_slice(src);
    }
    needed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn needed_size_first_then_copy() {
        let src = br#"{"abi":3}"#;
        // Premier temps : aucune place, taille rendue.
        assert_eq!(copy_out(src, &mut []), src.len());
        // Trop petit : rien d'écrit.
        let mut small = [0xAAu8; 4];
        assert_eq!(copy_out(src, &mut small), src.len());
        assert_eq!(small, [0xAA; 4]);
        // Assez grand : copie au début, reste intact.
        let mut big = [0xAAu8; 12];
        assert_eq!(copy_out(src, &mut big), src.len());
        assert_eq!(&big[..src.len()], src);
        assert_eq!(&big[src.len()..], &[0xAA; 3]);
        // Taille exacte et source vide.
        let mut exact = [0u8; 9];
        assert_eq!(copy_out(src, &mut exact), 9);
        assert_eq!(&exact, src);
        assert_eq!(copy_out(&[], &mut exact), 0);
        assert_eq!(&exact, src);
    }
}
