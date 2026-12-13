//! Table des poignées d'émission remises à Kotlin, sur le modèle de celle du pont de réception
//! (`crates/ffi/src/registry.rs`) : une poignée est un identifiant opaque (entier ≥ 1, jamais
//! réutilisé dans la vie du processus), pas un pointeur ; une poignée détruite, inventée ou
//! corrompue est simplement introuvable. Chaque appel obtient un `Arc` du moteur : une
//! destruction concurrente d'un appel en cours ne libère rien sous ses pieds.
//!
//! La table est une [`vq_abi::HandleTable`] (étape MIG-10a), commune aux deux liaisons : même
//! numérotation qu'avant (1, 2, 3… dans `libvq_ffi_tx.so`, seule table de la bibliothèque),
//! verrou empoisonné repris.

#![forbid(unsafe_code)]

use std::sync::Arc;

use vq_abi::HandleTable;

use crate::engine::TxEngine;
use crate::error::TxCoreError;

static REGISTRY: HandleTable<Arc<TxEngine>> = HandleTable::new();

/// Enregistre un moteur et rend sa poignée (> 0).
pub fn insert(engine: TxEngine) -> i64 {
    // De 1 à i64::MAX (repli à 1 au-delà) : toujours un i64 positif.
    REGISTRY.insert(Arc::new(engine)) as i64
}

/// Moteur d'une poignée.
pub fn get(handle: i64) -> Result<Arc<TxEngine>, TxCoreError> {
    let id = u64::try_from(handle).map_err(|_| TxCoreError::InvalidHandle)?;
    REGISTRY
        .find_map(id, |e| Some(Arc::clone(e)))
        .ok_or(TxCoreError::InvalidHandle)
}

/// Retire la poignée et ferme le moteur (arrêt, fin du pré-calcul, journal fermé) hors du verrou
/// de la table. Rend faux si la poignée était inconnue.
pub fn destroy(handle: i64) -> bool {
    let Ok(id) = u64::try_from(handle) else {
        return false;
    };
    match REGISTRY.remove_if(id, |_| true) {
        Some(e) => {
            e.close();
            true
        }
        None => false,
    }
}

/// Nombre de poignées vivantes (diagnostic, tests).
pub fn live_handles() -> usize {
    REGISTRY.len()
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
