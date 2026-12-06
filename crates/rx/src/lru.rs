//! LRU borné générique : `HashMap` + ordre d'usage dans un `BTreeMap` (opérations en O(log n)).
//!
//! Toute insertion au-delà de la capacité rend l'entrée évincée à l'appelant : c'est lui qui
//! la compte (aucune éviction silencieuse, DOSSIER §8).

use std::collections::{BTreeMap, HashMap};
use std::hash::Hash;

pub(crate) struct Lru<K, V> {
    map: HashMap<K, (V, u64)>,
    order: BTreeMap<u64, K>,
    tick: u64,
    cap: usize,
}

impl<K: Hash + Eq + Clone, V> Lru<K, V> {
    /// Capacité au moins 1 : une capacité nulle rendrait toute insertion immédiatement évincée.
    pub(crate) fn new(cap: usize) -> Lru<K, V> {
        Lru {
            map: HashMap::new(),
            order: BTreeMap::new(),
            tick: 0,
            cap: cap.max(1),
        }
    }

    pub(crate) fn len(&self) -> usize {
        self.map.len()
    }

    pub(crate) fn capacity(&self) -> usize {
        self.cap
    }

    pub(crate) fn contains(&self, key: &K) -> bool {
        self.map.contains_key(key)
    }

    fn next_tick(&mut self) -> u64 {
        self.tick = self.tick.wrapping_add(1);
        self.tick
    }

    /// Accès sans modifier l'ordre d'usage.
    pub(crate) fn peek(&self, key: &K) -> Option<&V> {
        self.map.get(key).map(|(v, _)| v)
    }

    /// Accès mutable sans modifier l'ordre d'usage.
    pub(crate) fn peek_mut(&mut self, key: &K) -> Option<&mut V> {
        self.map.get_mut(key).map(|(v, _)| v)
    }

    /// Accès mutable qui marque l'entrée comme la plus récente.
    pub(crate) fn get_mut(&mut self, key: &K) -> Option<&mut V> {
        let tick = self.next_tick();
        let (value, stamp) = self.map.get_mut(key)?;
        self.order.remove(stamp);
        *stamp = tick;
        self.order.insert(tick, key.clone());
        Some(value)
    }

    /// Insère (ou remplace) ; retourne l'entrée la moins récente si la capacité est dépassée.
    pub(crate) fn insert(&mut self, key: K, value: V) -> Option<(K, V)> {
        let tick = self.next_tick();
        if let Some((old, stamp)) = self.map.get_mut(&key) {
            self.order.remove(stamp);
            *old = value;
            *stamp = tick;
            self.order.insert(tick, key);
            return None;
        }
        self.map.insert(key.clone(), (value, tick));
        self.order.insert(tick, key);
        if self.map.len() > self.cap {
            return self.pop_lru();
        }
        None
    }

    pub(crate) fn remove(&mut self, key: &K) -> Option<V> {
        let (value, stamp) = self.map.remove(key)?;
        self.order.remove(&stamp);
        Some(value)
    }

    /// Retire l'entrée la moins récemment utilisée.
    pub(crate) fn pop_lru(&mut self) -> Option<(K, V)> {
        let (_, key) = self.order.pop_first()?;
        let (value, _) = self.map.remove(&key)?;
        Some((key, value))
    }

    pub(crate) fn values(&self) -> impl Iterator<Item = &V> {
        self.map.values().map(|(v, _)| v)
    }

    pub(crate) fn keys(&self) -> impl Iterator<Item = &K> {
        self.map.keys()
    }

    pub(crate) fn clear(&mut self) {
        self.map.clear();
        self.order.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::Lru;

    #[test]
    fn evicts_least_recently_used() {
        let mut lru = Lru::new(2);
        assert!(lru.insert(1, "a").is_none());
        assert!(lru.insert(2, "b").is_none());
        assert!(lru.get_mut(&1).is_some());
        assert_eq!(lru.insert(3, "c"), Some((2, "b")));
        assert!(lru.contains(&1) && lru.contains(&3));
        assert_eq!(lru.insert(3, "d"), None);
        assert_eq!(lru.peek(&3), Some(&"d"));
        assert_eq!(lru.remove(&1), Some("a"));
        assert_eq!(lru.len(), 1);
        assert_eq!(lru.pop_lru(), Some((3, "d")));
        assert_eq!(lru.pop_lru(), None);
    }
}
