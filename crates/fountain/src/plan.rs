//! Plan d'encodage partagé entre blocs de même K.
//!
//! Le calcul des symboles intermédiaires (inversion de la matrice de contraintes, RFC 6330
//! §5.3.3.4) ne dépend que de K, pas des données. `raptorq` sait l'enregistrer une fois sous
//! forme d'opérations (`SourceBlockEncodingPlan`) puis le rejouer sur chaque bloc. Dans un
//! fichier VORQALUX tous les records ont la même longueur F, donc le même K : le plan est
//! calculé une seule fois par K et partagé (via `Arc`) entre tous les encodeurs.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex, OnceLock};

use raptorq::SourceBlockEncodingPlan;

use crate::{FountainError, MAX_SOURCE_SYMBOLS};

/// Nombre de plans gardés en cache. Un fichier n'utilise qu'un K ; quelques entrées suffisent
/// pour plusieurs sessions ou tests, tout en bornant la mémoire (un plan pour K≈1026 pèse de
/// l'ordre du mégaoctet).
const PLAN_CACHE_CAPACITY: usize = 8;

/// Plan d'encodage RaptorQ pour un K donné, partageable entre threads.
#[derive(Clone)]
pub struct EncodingPlan {
    k: u32,
    plan: Arc<SourceBlockEncodingPlan>,
}

impl std::fmt::Debug for EncodingPlan {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // Le plan contient des centaines de milliers d'opérations : ne jamais les imprimer.
        f.debug_struct("EncodingPlan")
            .field("k", &self.k)
            .finish_non_exhaustive()
    }
}

fn check_k(k: u32) -> Result<u16, FountainError> {
    if k == 0 {
        return Err(FountainError::EmptyRecord);
    }
    if k > MAX_SOURCE_SYMBOLS {
        return Err(FountainError::RecordTooLarge {
            len: u64::from(k) * 256,
            k: u64::from(k),
            max: MAX_SOURCE_SYMBOLS,
        });
    }
    u16::try_from(k)
        .map_err(|_| FountainError::UnexpectedMapping("K non représentable sur 16 bits"))
}

fn cache() -> &'static Mutex<VecDeque<EncodingPlan>> {
    static CACHE: OnceLock<Mutex<VecDeque<EncodingPlan>>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(VecDeque::with_capacity(PLAN_CACHE_CAPACITY)))
}

impl EncodingPlan {
    /// Calcule un plan neuf, sans consulter ni remplir le cache (coûteux : utile pour mesurer).
    pub fn generate(k: u32) -> Result<EncodingPlan, FountainError> {
        let k16 = check_k(k)?;
        Ok(EncodingPlan {
            k,
            plan: Arc::new(SourceBlockEncodingPlan::generate(k16)),
        })
    }

    /// Plan pour K, pris dans le cache de processus ou calculé puis inséré (éviction FIFO).
    pub fn cached(k: u32) -> Result<EncodingPlan, FountainError> {
        check_k(k)?;
        // Un mutex empoisonné ne contient qu'un cache cohérent (aucune écriture partielle
        // possible entre deux opérations de VecDeque) : on le récupère au lieu de paniquer.
        {
            let guard = cache().lock().unwrap_or_else(|p| p.into_inner());
            if let Some(plan) = guard.iter().find(|p| p.k == k) {
                return Ok(plan.clone());
            }
        }
        // Calcul hors verrou : deux threads peuvent calculer le même plan en parallèle, ce qui
        // gaspille un calcul mais ne bloque jamais les encodeurs des autres K.
        let generated = EncodingPlan::generate(k)?;
        let mut guard = cache().lock().unwrap_or_else(|p| p.into_inner());
        if let Some(plan) = guard.iter().find(|p| p.k == k) {
            return Ok(plan.clone());
        }
        if guard.len() >= PLAN_CACHE_CAPACITY {
            guard.pop_front();
        }
        guard.push_back(generated.clone());
        Ok(generated)
    }

    /// K pour lequel ce plan a été calculé.
    pub fn k(&self) -> u32 {
        self.k
    }

    pub(crate) fn inner(&self) -> &SourceBlockEncodingPlan {
        &self.plan
    }

    /// Vrai si les deux poignées partagent le même plan en mémoire (diagnostic du cache).
    pub fn ptr_eq(&self, other: &EncodingPlan) -> bool {
        Arc::ptr_eq(&self.plan, &other.plan)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cache_shares_plans() {
        let a = EncodingPlan::cached(7).unwrap();
        let b = EncodingPlan::cached(7).unwrap();
        assert!(a.ptr_eq(&b));
        let c = EncodingPlan::generate(7).unwrap();
        assert!(!a.ptr_eq(&c));
        assert_eq!(c.k(), 7);
    }

    #[test]
    fn rejects_invalid_k() {
        assert_eq!(
            EncodingPlan::generate(0).unwrap_err(),
            FountainError::EmptyRecord
        );
        assert!(matches!(
            EncodingPlan::cached(MAX_SOURCE_SYMBOLS + 1),
            Err(FountainError::RecordTooLarge { .. })
        ));
    }
}
