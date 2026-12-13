//! Table des handles remis à Kotlin.
//!
//! Un handle est un identifiant opaque (entier ≥ 1, jamais réutilisé dans la vie du processus),
//! pas un pointeur : un handle détruit, inventé ou corrompu est simplement introuvable. Chaque
//! appel obtient un `Arc` de la session : une destruction concurrente d'un appel en cours ne
//! libère rien sous ses pieds (la session est fermée, puis libérée au dernier `Arc`).
//!
//! Deux sortes de sessions partagent la même numérotation : P0 ([`NativeSession`]) et rapide
//! FF1 ([`FastSession`]). Un handle d'une sorte passé à une fonction de l'autre est refusé
//! comme un handle inconnu (`[INVALID_HANDLE]`).
//!
//! La table est une [`vq_abi::HandleTable`] (étape MIG-10a) : même numérotation qu'avant (1, 2,
//! 3… dans `libvq_ffi.so`, seule table de la bibliothèque), verrou empoisonné repris.

use std::sync::Arc;

use vq_abi::HandleTable;

use crate::session::fast::FastSession;
use crate::session::{FfiError, NativeSession};

enum Entry {
    P0(Arc<NativeSession>),
    Fast(Arc<FastSession>),
}

impl Entry {
    fn close(&self) {
        match self {
            Entry::P0(s) => s.close(),
            Entry::Fast(s) => s.close(),
        }
    }
}

static REGISTRY: HandleTable<Entry> = HandleTable::new();

fn insert_entry(e: Entry) -> i64 {
    // Poignées de 1 à i64::MAX (repli à 1 au-delà, 2^63 créations n'étant pas atteignables) :
    // toujours des i64 positifs.
    REGISTRY.insert(e) as i64
}

/// Enregistre une session P0 et rend son handle (> 0).
pub fn insert(session: NativeSession) -> i64 {
    insert_entry(Entry::P0(Arc::new(session)))
}

/// Enregistre une session rapide et rend son handle (> 0).
pub fn insert_fast(session: FastSession) -> i64 {
    insert_entry(Entry::Fast(Arc::new(session)))
}

/// Session P0 d'un handle.
pub fn get(handle: i64) -> Result<Arc<NativeSession>, FfiError> {
    let id = u64::try_from(handle).map_err(|_| FfiError::InvalidHandle)?;
    REGISTRY
        .find_map(id, |e| match e {
            Entry::P0(s) => Some(Arc::clone(s)),
            Entry::Fast(_) => None,
        })
        .ok_or(FfiError::InvalidHandle)
}

/// Session rapide d'un handle.
pub fn get_fast(handle: i64) -> Result<Arc<FastSession>, FfiError> {
    let id = u64::try_from(handle).map_err(|_| FfiError::InvalidHandle)?;
    REGISTRY
        .find_map(id, |e| match e {
            Entry::Fast(s) => Some(Arc::clone(s)),
            Entry::P0(_) => None,
        })
        .ok_or(FfiError::InvalidHandle)
}

/// Retire le handle de la table et ferme la session, quelle que soit sa sorte (attend la fin
/// de ses fils et rend les données durables). Retourne `false` si le handle était inconnu.
pub fn destroy(handle: i64) -> bool {
    destroy_if(handle, |_| true)
}

/// Comme [`destroy`], pour une session rapide seulement (un handle P0 est laissé intact).
pub fn destroy_fast(handle: i64) -> bool {
    destroy_if(handle, |e| matches!(e, Entry::Fast(_)))
}

fn destroy_if(handle: i64, kind: impl Fn(&Entry) -> bool) -> bool {
    let Ok(id) = u64::try_from(handle) else {
        return false;
    };
    match REGISTRY.remove_if(id, kind) {
        Some(e) => {
            // Hors du verrou de la table : la fermeture attend les fils de la session.
            e.close();
            true
        }
        None => false,
    }
}

/// Nombre de handles vivants (diagnostic, tests).
pub fn live_handles() -> usize {
    REGISTRY.len()
}
