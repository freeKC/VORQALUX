//! Appels système non sûrs de l'épinglage des fils : `sched_setaffinity` et `sched_getcpu`,
//! sans enveloppe sûre dans `std`.
//!
//! Bloc déplacé à l'identique de la fin de `vq_ffi::jni_api` (étape MIG-6 bis de
//! `docs/product/SDK_ARCHITECTURE.md` § 17). Module privé : seul [`crate::affinity`], qui
//! construit et vérifie le masque en code sûr, l'appelle.

#![allow(unsafe_code)]

/// Masque d'affinité de `sched_setaffinity` : 1024 cœurs (`cpu_set_t` de bionic et de glibc en
/// 64 bits : 16 mots de 64 bits).
pub(crate) type CpuMask = [u64; 16];

/// Épingle le fil appelant sur les cœurs du masque `set` (appelé seulement par
/// [`crate::affinity::pin_current_thread`], qui construit et vérifie le masque en code sûr).
#[cfg(all(
    any(target_os = "android", target_os = "linux"),
    target_pointer_width = "64"
))]
pub(crate) fn sys_pin_current_thread(set: &CpuMask) -> std::io::Result<()> {
    // SAFETY : `set` est un tableau de 16 mots de 64 bits entièrement initialisé, de même taille
    // et d'alignement au moins égal à celui de `cpu_set_t` en 64 bits (bionic et glibc : 1024
    // bits, mots `unsigned long`) ; il est emprunté pendant tout l'appel ; pid 0 vise le seul fil
    // appelant ; le noyau ne lit que la taille annoncée et ne retient pas le pointeur. Un code
    // non nul signale le refus (errno relu aussitôt).
    let r = unsafe {
        libc::sched_setaffinity(
            0,
            std::mem::size_of_val(set),
            set.as_ptr().cast::<libc::cpu_set_t>(),
        )
    };
    if r == 0 {
        Ok(())
    } else {
        Err(std::io::Error::last_os_error())
    }
}

/// Cœur logique sur lequel tourne le fil appelant (`sched_getcpu`), `None` en cas d'échec.
#[cfg(any(target_os = "android", target_os = "linux"))]
pub(crate) fn sys_current_cpu() -> Option<usize> {
    // SAFETY : appel sans argument ni pointeur ; rend -1 en cas d'erreur.
    let c = unsafe { libc::sched_getcpu() };
    usize::try_from(c).ok()
}
