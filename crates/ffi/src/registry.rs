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

use std::sync::{Arc, Mutex};

use crate::session::fast::FastSession;
use crate::session::util::lock;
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

struct Registry {
    next: u64,
    entries: Vec<(u64, Entry)>,
}

static REGISTRY: Mutex<Registry> = Mutex::new(Registry {
    next: 1,
    entries: Vec::new(),
});

fn insert_entry(e: Entry) -> i64 {
    let mut r = lock(&REGISTRY);
    let id = r.next;
    // 2^63 créations ne sont pas atteignables ; on reste néanmoins dans les i64 positifs.
    r.next = if r.next >= i64::MAX as u64 {
        1
    } else {
        r.next + 1
    };
    r.entries.push((id, e));
    id as i64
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
    lock(&REGISTRY)
        .entries
        .iter()
        .find_map(|(h, e)| match e {
            Entry::P0(s) if *h == id => Some(Arc::clone(s)),
            _ => None,
        })
        .ok_or(FfiError::InvalidHandle)
}

/// Session rapide d'un handle.
pub fn get_fast(handle: i64) -> Result<Arc<FastSession>, FfiError> {
    let id = u64::try_from(handle).map_err(|_| FfiError::InvalidHandle)?;
    lock(&REGISTRY)
        .entries
        .iter()
        .find_map(|(h, e)| match e {
            Entry::Fast(s) if *h == id => Some(Arc::clone(s)),
            _ => None,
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
    let removed = {
        let mut r = lock(&REGISTRY);
        r.entries
            .iter()
            .position(|(h, e)| *h == id && kind(e))
            .map(|i| r.entries.swap_remove(i).1)
    };
    match removed {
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
    lock(&REGISTRY).entries.len()
}
