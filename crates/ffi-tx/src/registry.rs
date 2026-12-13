//! Table des poignées d'émission remises à Kotlin, sur le modèle de celle du pont de réception
//! (`crates/ffi/src/registry.rs`) : une poignée est un identifiant opaque (entier ≥ 1, jamais
//! réutilisé dans la vie du processus), pas un pointeur ; une poignée détruite, inventée ou
//! corrompue est simplement introuvable. Chaque appel obtient un `Arc` du moteur : une
//! destruction concurrente d'un appel en cours ne libère rien sous ses pieds.

#![forbid(unsafe_code)]

use std::sync::{Arc, Mutex, MutexGuard};

use crate::engine::TxEngine;
use crate::error::TxCoreError;

struct Registry {
    next: u64,
    entries: Vec<(u64, Arc<TxEngine>)>,
}

static REGISTRY: Mutex<Registry> = Mutex::new(Registry {
    next: 1,
    entries: Vec::new(),
});

fn lock() -> MutexGuard<'static, Registry> {
    REGISTRY.lock().unwrap_or_else(|e| e.into_inner())
}

/// Enregistre un moteur et rend sa poignée (> 0).
pub fn insert(engine: TxEngine) -> i64 {
    let mut r = lock();
    let id = r.next;
    r.next = if r.next >= i64::MAX as u64 {
        1
    } else {
        r.next + 1
    };
    r.entries.push((id, Arc::new(engine)));
    id as i64
}

/// Moteur d'une poignée.
pub fn get(handle: i64) -> Result<Arc<TxEngine>, TxCoreError> {
    let id = u64::try_from(handle).map_err(|_| TxCoreError::InvalidHandle)?;
    lock()
        .entries
        .iter()
        .find(|(h, _)| *h == id)
        .map(|(_, e)| Arc::clone(e))
        .ok_or(TxCoreError::InvalidHandle)
}

/// Retire la poignée et ferme le moteur (arrêt, fin du pré-calcul, journal fermé) hors du verrou
/// de la table. Rend faux si la poignée était inconnue.
pub fn destroy(handle: i64) -> bool {
    let Ok(id) = u64::try_from(handle) else {
        return false;
    };
    let removed = {
        let mut r = lock();
        r.entries
            .iter()
            .position(|(h, _)| *h == id)
            .map(|i| r.entries.swap_remove(i).1)
    };
    match removed {
        Some(e) => {
            e.close();
            true
        }
        None => false,
    }
}

/// Nombre de poignées vivantes (diagnostic, tests).
pub fn live_handles() -> usize {
    lock().entries.len()
}

#[cfg(test)]
mod tests {
    use super::*;
    use vorqalux_tx::runtime::TxPlatform;

    #[test]
    fn handles_are_opaque_and_never_reused() {
        let a = insert(TxEngine::new(TxPlatform::PORTABLE));
        let b = insert(TxEngine::new(TxPlatform::PORTABLE));
        assert!(a > 0 && b > a);
        assert!(get(a).is_ok());
        assert!(destroy(a));
        assert!(!destroy(a));
        assert_eq!(get(a).err(), Some(TxCoreError::InvalidHandle));
        assert_eq!(get(-5).err(), Some(TxCoreError::InvalidHandle));
        assert_eq!(get(0).err(), Some(TxCoreError::InvalidHandle));
        assert!(destroy(b));
    }
}
