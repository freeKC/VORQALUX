//! Parallélisme interne de `vq-fast` (lecture des règles, recalage par tuiles, échantillonnage,
//! égalisation) : `rayon` par défaut (outils hors ligne), ou SÉQUENTIEL sur le fil appelant
//! quand le fil l'a demandé ([`serial_scope`]) : mode des fils du pipeline temps réel
//! (ADR 0012 D6 : fils à grain grossier, aucun fork-join par image ; sur l'Exynos 2400 la
//! démodulation parallèle fine est 2 à 4 fois plus lente). Les deux modes rendent exactement
//! les mêmes valeurs : chaque élément est calculé indépendamment et l'ordre de collecte est
//! conservé.
//!
//! Sans la feature `rayon` (MIG-9d, active par défaut), tout est calculé sur le fil appelant,
//! comme en mode séquentiel ; [`serial_scope`] et [`is_serial`] restent disponibles.

use std::cell::Cell;

#[cfg(feature = "rayon")]
use rayon::prelude::*;

thread_local! {
    static SERIAL: Cell<bool> = const { Cell::new(false) };
}

/// Vrai si le fil courant calcule en séquentiel.
pub fn is_serial() -> bool {
    SERIAL.with(Cell::get)
}

/// Exécute `f` en mode séquentiel sur le fil courant (aucune tâche confiée au pool `rayon`
/// global par le front ni par le LDPC de `vq-fast`), puis rétablit le mode précédent.
pub fn serial_scope<R>(f: impl FnOnce() -> R) -> R {
    struct Restore(bool);
    impl Drop for Restore {
        fn drop(&mut self) {
            SERIAL.with(|s| s.set(self.0));
        }
    }
    let _restore = Restore(SERIAL.with(|s| s.replace(true)));
    f()
}

/// `v.iter().map(f).collect()`, en parallèle sauf en mode séquentiel.
pub(crate) fn map_collect<T, R, F>(v: &[T], f: F) -> Vec<R>
where
    T: Sync,
    R: Send,
    F: Fn(&T) -> R + Sync + Send,
{
    #[cfg(feature = "rayon")]
    if !is_serial() {
        return v.par_iter().map(f).collect();
    }
    v.iter().map(f).collect()
}

/// `f(rang, morceau)` sur chaque morceau de `size` éléments de `v`.
pub(crate) fn for_each_chunk_mut<T, F>(v: &mut [T], size: usize, f: F)
where
    T: Send,
    F: Fn(usize, &mut [T]) + Sync + Send,
{
    #[cfg(feature = "rayon")]
    if !is_serial() {
        v.par_chunks_mut(size)
            .enumerate()
            .for_each(|(i, c)| f(i, c));
        return;
    }
    v.chunks_mut(size).enumerate().for_each(|(i, c)| f(i, c));
}

/// `f(rang, tranche)` sur chaque tranche.
pub(crate) fn for_each_slice<T, F>(slices: Vec<&mut [T]>, f: F)
where
    T: Send,
    F: Fn(usize, &mut [T]) + Sync + Send,
{
    #[cfg(feature = "rayon")]
    if !is_serial() {
        slices
            .into_par_iter()
            .enumerate()
            .for_each(|(i, s)| f(i, s));
        return;
    }
    slices.into_iter().enumerate().for_each(|(i, s)| f(i, s));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serial_scope_is_scoped_and_results_match() {
        let v: Vec<u32> = (0..1000).collect();
        let par = map_collect(&v, |x| x * 3 + 1);
        assert!(!is_serial());
        let ser = serial_scope(|| {
            assert!(is_serial());
            map_collect(&v, |x| x * 3 + 1)
        });
        assert!(!is_serial());
        assert_eq!(par, ser);
        let mut a = vec![0u32; 100];
        let mut b = vec![0u32; 100];
        for_each_chunk_mut(&mut a, 7, |i, c| c.iter_mut().for_each(|x| *x = i as u32));
        serial_scope(|| {
            for_each_chunk_mut(&mut b, 7, |i, c| c.iter_mut().for_each(|x| *x = i as u32))
        });
        assert_eq!(a, b);
    }
}
