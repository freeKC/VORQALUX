//! Épinglage des fils du pipeline FF1 par étage (code sûr ; masque dans [`vq_sys::affinity`], les
//! deux appels système dans le module privé `raw` de `vq-sys`).
//!
//! Le crochet `RealtimeConfig::on_thread_start` de `vq-fast` est un simple `fn(&str)` (aucun
//! état capturé) : le plan est posé dans un état global le temps du démarrage du pipeline. Pour
//! que deux sessions créées en même temps ne se mélangent pas, la création est sérialisée par
//! [`START`] et attend que TOUS les fils du pipeline aient exécuté le crochet (ou 5 s au plus)
//! avant de retirer le plan et de rendre le bilan, fil par fil.

use std::sync::{Condvar, Mutex};
use std::time::{Duration, Instant};

use serde::Serialize;

use super::config::{FastConfig, PinMode};
use crate::runtime::util::lock;

/// Cœurs par étage.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct PinPlan {
    /// Fils de front.
    pub front: Option<Vec<usize>>,
    /// Fil d'étalonnage.
    pub calib: Option<Vec<usize>>,
    /// Fils LDPC.
    pub ldpc: Option<Vec<usize>>,
    /// Un cœur par fil (`per_thread`) ou tout l'ensemble (`set`).
    pub mode: Option<PinMode>,
}

impl PinPlan {
    /// Plan de la configuration.
    pub fn of(cfg: &FastConfig) -> PinPlan {
        PinPlan {
            front: cfg.pin_front.clone(),
            calib: cfg.pin_calib.clone(),
            ldpc: cfg.pin_ldpc.clone(),
            mode: Some(cfg.pin_mode),
        }
    }

    /// Cœurs du fil `name` (`vq-ff1-front-K`, `vq-ff1-etalonnage`, `vq-ff1-ldpc-K`) ; vide :
    /// fil laissé au système.
    pub fn cpus_for(&self, name: &str) -> Vec<usize> {
        let (list, k) = if let Some(k) = name.strip_prefix("vq-ff1-front-") {
            (&self.front, k.parse::<usize>().ok())
        } else if let Some(k) = name.strip_prefix("vq-ff1-ldpc-") {
            (&self.ldpc, k.parse::<usize>().ok())
        } else if name == "vq-ff1-etalonnage" {
            (&self.calib, Some(0))
        } else {
            return Vec::new();
        };
        let (Some(list), Some(k)) = (list, k) else {
            return Vec::new();
        };
        if list.is_empty() {
            return Vec::new();
        }
        match self.mode.unwrap_or(PinMode::PerThread) {
            PinMode::PerThread => vec![list[k % list.len()]],
            PinMode::Set => list.clone(),
        }
    }
}

/// Bilan de l'épinglage d'un fil.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ThreadPin {
    /// Nom du fil.
    pub name: String,
    /// Cœurs demandés (vide : aucun épinglage demandé pour ce fil).
    pub cpus: Vec<usize>,
    /// Refus du système (ou plateforme non prise en charge).
    pub error: Option<String>,
    /// Cœur observé juste après l'épinglage (`None` : non relevé).
    pub observed_cpu: Option<usize>,
}

#[derive(Default)]
struct HookState {
    plan: Option<PinPlan>,
    results: Vec<ThreadPin>,
}

static HOOK: Mutex<HookState> = Mutex::new(HookState {
    plan: None,
    results: Vec::new(),
});
static HOOK_CV: Condvar = Condvar::new();
/// Une seule création de pipeline épinglé à la fois.
static START: Mutex<()> = Mutex::new(());

/// Crochet `on_thread_start` : épingle le fil appelant selon le plan posé.
pub fn hook(name: &str) {
    let plan = lock(&HOOK).plan.clone();
    let cpus = plan.map(|p| p.cpus_for(name)).unwrap_or_default();
    let error = if cpus.is_empty() {
        None
    } else {
        vq_sys::affinity::pin_current_thread(&cpus).err()
    };
    std::thread::yield_now();
    let r = ThreadPin {
        name: name.to_string(),
        cpus,
        error,
        observed_cpu: vq_sys::affinity::current_cpu(),
    };
    lock(&HOOK).results.push(r);
    HOOK_CV.notify_all();
}

/// Démarre `start` avec le plan `plan` posé pour ses `threads` fils, attend leurs crochets
/// (5 s au plus) et rend le résultat de `start` avec le bilan des fils (triés par nom).
pub fn with_plan<T, E>(
    plan: PinPlan,
    threads: usize,
    start: impl FnOnce() -> Result<T, E>,
) -> (Result<T, E>, Vec<ThreadPin>) {
    let _serial = lock(&START);
    {
        let mut h = lock(&HOOK);
        h.plan = Some(plan);
        h.results.clear();
    }
    let r = start();
    let deadline = Instant::now() + Duration::from_secs(5);
    let mut h = lock(&HOOK);
    if r.is_ok() {
        while h.results.len() < threads {
            let now = Instant::now();
            if now >= deadline {
                break;
            }
            h = HOOK_CV
                .wait_timeout(h, deadline - now)
                .unwrap_or_else(|e| e.into_inner())
                .0;
        }
    }
    h.plan = None;
    let mut results = std::mem::take(&mut h.results);
    drop(h);
    results.sort_by(|a, b| a.name.cmp(&b.name));
    (r, results)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plan_maps_thread_names_to_cores() {
        let p = PinPlan {
            front: Some(vec![4, 5, 6]),
            calib: Some(vec![7]),
            ldpc: None,
            mode: Some(PinMode::PerThread),
        };
        assert_eq!(p.cpus_for("vq-ff1-front-0"), vec![4]);
        assert_eq!(p.cpus_for("vq-ff1-front-2"), vec![6]);
        assert_eq!(p.cpus_for("vq-ff1-front-4"), vec![5]);
        assert_eq!(p.cpus_for("vq-ff1-etalonnage"), vec![7]);
        assert!(p.cpus_for("vq-ff1-ldpc-0").is_empty());
        assert!(p.cpus_for("vq-ff1-front-x").is_empty());
        assert!(p.cpus_for("autre").is_empty());
        let s = PinPlan {
            mode: Some(PinMode::Set),
            ..p
        };
        assert_eq!(s.cpus_for("vq-ff1-front-1"), vec![4, 5, 6]);
    }

    #[test]
    fn with_plan_waits_for_every_hook_and_reports_each_thread() {
        let plan = PinPlan {
            front: Some(vec![0]),
            ..PinPlan::default()
        };
        let (r, pins) = with_plan(plan, 3, || -> Result<Vec<_>, ()> {
            Ok((0..3)
                .map(|k| {
                    std::thread::Builder::new()
                        .name(format!("vq-ff1-front-{k}"))
                        .spawn(move || hook(&format!("vq-ff1-front-{k}")))
                        .unwrap()
                })
                .collect())
        });
        for h in r.unwrap() {
            h.join().unwrap();
        }
        assert_eq!(pins.len(), 3);
        for p in &pins {
            assert_eq!(p.cpus, vec![0]);
            assert_eq!(p.error.is_none(), vq_sys::affinity::supported(), "{p:?}");
        }
        // Plan retiré : un crochet tardif n'épingle plus rien.
        assert!(lock(&HOOK).plan.is_none());
    }
}
