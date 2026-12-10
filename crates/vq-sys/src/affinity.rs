//! Affinité des fils du pipeline FF1 (épinglage sur des cœurs) et relevé du cœur courant, en
//! code SÛR.
//!
//! Les deux appels système (`sched_setaffinity`, `sched_getcpu`, sans enveloppe sûre dans `std`)
//! sont dans le module privé `crate::raw` (fonctions `sys_pin_current_thread` et
//! `sys_current_cpu`, avec leur justification ; avant l'étape MIG-6 bis, en fin de
//! `vq_ffi::jni_api`) ; ce module construit et vérifie le masque, choisit la plateforme et met en
//! forme les erreurs. Ils sont appelés par les fils de calcul créés par `vq-fast` (crochet
//! `RealtimeConfig::on_thread_start` et sonde `RealtimeConfig::cpu_probe`) ; toute la logique
//! (quel fil sur quels cœurs, attente des crochets, bilan) est dans
//! `vq_ffi::session::fast::pinning`, qui appelle ce module par le réexport `vq_ffi::affinity`.
//!
//! Android et Linux 64 bits seulement ; ailleurs (PC Windows des tests), l'épinglage rend une
//! erreur explicite et le relevé du cœur rend `None` : jamais une valeur inventée.

/// Cœurs adressables par le masque (`cpu_set_t` de bionic en 64 bits : 16 mots de 64 bits).
pub const MAX_CPUS: usize = 1024;

/// Masque de `cpus` (ensemble non vide de cœurs logiques, chacun < [`MAX_CPUS`]).
fn mask(cpus: &[usize]) -> Result<crate::raw::CpuMask, String> {
    if cpus.is_empty() {
        return Err("liste de cœurs vide".into());
    }
    let mut set: crate::raw::CpuMask = [0u64; MAX_CPUS / 64];
    for &c in cpus {
        if c >= MAX_CPUS {
            return Err(format!("cœur {c} hors du masque ({MAX_CPUS} cœurs)"));
        }
        set[c / 64] |= 1 << (c % 64);
    }
    Ok(set)
}

/// Épingle le fil appelant sur `cpus` (ensemble non vide de cœurs logiques).
#[cfg(all(
    any(target_os = "android", target_os = "linux"),
    target_pointer_width = "64"
))]
pub fn pin_current_thread(cpus: &[usize]) -> Result<(), String> {
    let set = mask(cpus)?;
    crate::raw::sys_pin_current_thread(&set)
        .map_err(|e| format!("sched_setaffinity({cpus:?}) refusé : {e}"))
}

/// Épinglage : non pris en charge sur cette plateforme.
#[cfg(not(all(
    any(target_os = "android", target_os = "linux"),
    target_pointer_width = "64"
)))]
pub fn pin_current_thread(cpus: &[usize]) -> Result<(), String> {
    mask(cpus)?;
    Err(format!(
        "épinglage sur {cpus:?} non pris en charge sur cette plateforme (Android 64 bits seulement)"
    ))
}

/// Cœur logique sur lequel tourne le fil appelant (`sched_getcpu`), `None` en cas d'échec.
#[cfg(any(target_os = "android", target_os = "linux"))]
pub fn current_cpu() -> Option<usize> {
    crate::raw::sys_current_cpu()
}

/// Cœur courant : non relevé sur cette plateforme.
#[cfg(not(any(target_os = "android", target_os = "linux")))]
pub fn current_cpu() -> Option<usize> {
    None
}

/// Vrai si cette plateforme sait épingler un fil et relever son cœur.
pub fn supported() -> bool {
    cfg!(all(
        any(target_os = "android", target_os = "linux"),
        target_pointer_width = "64"
    ))
}

#[cfg(test)]
mod tests {
    #[test]
    fn calls_are_harmless_and_consistent_with_support() {
        let cpu = super::current_cpu();
        if super::supported() {
            assert!(cpu.is_some());
        } else {
            assert!(cpu.is_none());
            assert!(super::pin_current_thread(&[0]).is_err());
        }
        assert!(super::pin_current_thread(&[super::MAX_CPUS]).is_err());
        assert!(super::pin_current_thread(&[]).is_err());
    }

    #[test]
    fn mask_sets_one_bit_per_core() {
        let m = super::mask(&[0, 3, 64, 1023]).unwrap();
        assert_eq!(m[0], 0b1001);
        assert_eq!(m[1], 1);
        assert_eq!(m[15], 1 << 63);
        assert!(super::mask(&[1024]).is_err());
    }
}
