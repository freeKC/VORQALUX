//! Table de poignées opaques.
//!
//! Une poignée est un identifiant (entier ≥ 1, jamais réutilisé dans la vie du processus tant
//! que le compteur ne repasse pas par i64::MAX, ce qui demanderait 2^63 créations), pas un
//! pointeur : une poignée détruite, inventée ou corrompue est simplement introuvable. Les objets
//! sont rangés tels quels ; une liaison y range des `Arc` et en clone un par appel, de sorte
//! qu'une destruction concurrente d'un appel en cours ne libère rien sous ses pieds.
//!
//! Numérotation : un compteur UNIQUE par bibliothèque (une copie de cette crate par
//! bibliothèque liée), partagé par toutes ses tables. Une bibliothèque qui n'a qu'une table
//! numérote donc 1, 2, 3… exactement comme les tables recopiées auparavant dans chaque liaison.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};

/// Prochaine poignée de la bibliothèque : 1 au départ, repli à 1 au-delà de i64::MAX (les
/// liaisons rendent des entiers signés positifs).
static NEXT: AtomicU64 = AtomicU64::new(1);

/// Poignée qui suit `n`.
fn successor(n: u64) -> u64 {
    if n >= i64::MAX as u64 {
        1
    } else {
        n + 1
    }
}

fn next_handle() -> u64 {
    // Boucle d'échange explicite : `fetch_update` est déprécié par les compilateurs récents et
    // son remplaçant n'existe pas dans la version minimale du workspace (rust-version 1.85).
    let mut n = NEXT.load(Ordering::Relaxed);
    loop {
        match NEXT.compare_exchange_weak(n, successor(n), Ordering::Relaxed, Ordering::Relaxed) {
            Ok(id) => return id,
            Err(current) => n = current,
        }
    }
}

/// Table de poignées, utilisable dans un `static` ([`HandleTable::new`] est `const`).
///
/// Le verrou est repris s'il est empoisonné : une panique rattrapée pendant un appel ne rend pas
/// la table inutilisable (les opérations de la table ne laissent jamais d'état intermédiaire).
pub struct HandleTable<T> {
    entries: Mutex<Vec<(u64, T)>>,
}

impl<T> Default for HandleTable<T> {
    fn default() -> Self {
        HandleTable::new()
    }
}

impl<T> HandleTable<T> {
    /// Table vide.
    pub const fn new() -> Self {
        HandleTable {
            entries: Mutex::new(Vec::new()),
        }
    }

    fn lock(&self) -> MutexGuard<'_, Vec<(u64, T)>> {
        self.entries.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Range `value` et rend sa poignée (≥ 1, au plus i64::MAX).
    pub fn insert(&self, value: T) -> u64 {
        let mut entries = self.lock();
        let id = next_handle();
        entries.push((id, value));
        id
    }

    /// Applique `f` à l'objet de la poignée `handle`, sous le verrou de la table, et rend son
    /// résultat ; `None` si la poignée est inconnue ou si `f` rend `None` (objet d'une autre
    /// sorte). `f` doit être brève (typiquement : cloner un `Arc`) et ne pas rappeler la table.
    pub fn find_map<R>(&self, handle: u64, f: impl FnOnce(&T) -> Option<R>) -> Option<R> {
        self.lock()
            .iter()
            .find(|(h, _)| *h == handle)
            .and_then(|(_, v)| f(v))
    }

    /// Retire l'objet de la poignée `handle` si `keep_out` l'accepte, et le RENDS : l'appelant le
    /// ferme hors du verrou (une fermeture peut attendre des fils ou relire la table). `None` si
    /// la poignée est inconnue ou refusée par `keep_out` (l'objet reste alors dans la table).
    pub fn remove_if(&self, handle: u64, keep_out: impl Fn(&T) -> bool) -> Option<T> {
        let mut entries = self.lock();
        entries
            .iter()
            .position(|(h, v)| *h == handle && keep_out(v))
            .map(|i| entries.swap_remove(i).1)
    }

    /// Nombre de poignées vivantes (diagnostic, tests).
    pub fn len(&self) -> usize {
        self.lock().len()
    }

    /// Aucune poignée vivante.
    pub fn is_empty(&self) -> bool {
        self.lock().is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    #[derive(Debug, Clone, PartialEq)]
    enum Kind {
        A(u32),
        B(u32),
    }

    #[test]
    fn handles_are_positive_and_never_reused() {
        let t = HandleTable::new();
        let a = t.insert(Kind::A(1));
        let b = t.insert(Kind::A(2));
        assert!(a >= 1 && b > a);
        assert_eq!(t.find_map(a, |k| Some(k.clone())), Some(Kind::A(1)));
        assert_eq!(t.remove_if(a, |_| true), Some(Kind::A(1)));
        // Détruite : introuvable, deuxième retrait refusé ; une nouvelle poignée est neuve.
        assert_eq!(t.find_map(a, |k| Some(k.clone())), None);
        assert_eq!(t.remove_if(a, |_| true), None);
        let c = t.insert(Kind::A(3));
        assert!(c > b && c != a);
        // 0 et une poignée jamais rendue : introuvables.
        assert_eq!(t.find_map(0, |k| Some(k.clone())), None);
        assert_eq!(t.find_map(u64::MAX, |k| Some(k.clone())), None);
        assert_eq!(t.len(), 2);
    }

    #[test]
    fn a_handle_of_another_kind_is_refused_and_kept() {
        let t = HandleTable::new();
        let h = t.insert(Kind::B(7));
        let only_a = |k: &Kind| match k {
            Kind::A(x) => Some(*x),
            Kind::B(_) => None,
        };
        assert_eq!(t.find_map(h, only_a), None);
        assert_eq!(t.remove_if(h, |k| matches!(k, Kind::A(_))), None);
        assert_eq!(t.len(), 1, "un retrait de la mauvaise sorte laisse l'objet");
        assert_eq!(t.remove_if(h, |_| true), Some(Kind::B(7)));
        assert!(t.is_empty());
    }

    /// Le compteur est commun à toutes les tables de la bibliothèque : deux tables ne rendent
    /// jamais la même poignée.
    #[test]
    fn tables_share_one_counter() {
        static T1: HandleTable<u8> = HandleTable::new();
        static T2: HandleTable<u8> = HandleTable::new();
        let mut seen = Vec::new();
        for i in 0..50 {
            seen.push(T1.insert(i));
            seen.push(T2.insert(i));
        }
        let n = seen.len();
        seen.sort_unstable();
        seen.dedup();
        assert_eq!(seen.len(), n);
        // Une poignée de T1 n'est pas dans T2.
        let h = T1.insert(99);
        assert_eq!(T2.find_map(h, |v| Some(*v)), None);
    }

    /// L'objet retiré est rendu, donc fermé (et libéré) hors du verrou : une fermeture qui
    /// relit la table et en retire une autre poignée ne se bloque pas ; un retrait refusé ne
    /// libère rien.
    #[test]
    fn removed_value_is_closed_outside_the_lock() {
        static TABLE: HandleTable<Reentrant> = HandleTable::new();
        struct Reentrant(Option<u64>);
        impl Reentrant {
            fn close(&self) {
                if let Some(other) = self.0 {
                    assert!(TABLE.remove_if(other, |_| true).is_some());
                }
                let _ = TABLE.len();
            }
        }
        impl Drop for Reentrant {
            fn drop(&mut self) {
                let _ = TABLE.len();
            }
        }
        let b = TABLE.insert(Reentrant(None));
        let a = TABLE.insert(Reentrant(Some(b)));
        assert!(TABLE.remove_if(a, |r| r.0.is_none()).is_none());
        let removed = TABLE.remove_if(a, |_| true).expect("a");
        removed.close();
        drop(removed);
        assert!(TABLE.is_empty());
    }

    #[test]
    fn concurrent_inserts_lookups_and_removals() {
        let t = Arc::new(HandleTable::new());
        let threads: Vec<_> = (0..8u32)
            .map(|k| {
                let t = Arc::clone(&t);
                std::thread::spawn(move || {
                    let mut mine = Vec::new();
                    for i in 0..200u32 {
                        let h = t.insert(Arc::new(k * 1000 + i));
                        mine.push(h);
                    }
                    for (i, h) in mine.iter().enumerate() {
                        let v = t.find_map(*h, |v| Some(Arc::clone(v))).expect("présente");
                        assert_eq!(*v, k * 1000 + i as u32);
                    }
                    for h in &mine {
                        assert!(t.remove_if(*h, |_| true).is_some());
                    }
                    mine
                })
            })
            .collect();
        let mut all: Vec<u64> = threads
            .into_iter()
            .flat_map(|j| j.join().expect("fil"))
            .collect();
        let n = all.len();
        all.sort_unstable();
        all.dedup();
        assert_eq!(all.len(), n, "poignées toutes distinctes");
        assert!(all.iter().all(|&h| h >= 1 && h <= i64::MAX as u64));
        assert!(t.is_empty());
    }

    /// Verrou empoisonné par une panique pendant un appel : la table reste utilisable.
    #[test]
    fn a_poisoned_lock_is_taken_over() {
        let t = Arc::new(HandleTable::new());
        let h = t.insert(5u32);
        let t2 = Arc::clone(&t);
        let r = std::thread::spawn(move || {
            t2.find_map(h, |_| -> Option<()> { panic!("panique pendant un appel") })
        })
        .join();
        assert!(r.is_err());
        assert_eq!(t.find_map(h, |v| Some(*v)), Some(5));
        assert_eq!(t.remove_if(h, |_| true), Some(5));
    }

    /// Repli du compteur au-delà de i64::MAX, comme les tables d'avant : 1.
    #[test]
    fn counter_wraps_to_one_beyond_i64_max() {
        assert_eq!(successor(1), 2);
        assert_eq!(successor(i64::MAX as u64 - 1), i64::MAX as u64);
        assert_eq!(successor(i64::MAX as u64), 1);
        assert_eq!(successor(u64::MAX), 1);
    }
}
