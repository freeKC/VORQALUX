//! Mesures du processus (RSS, temps CPU) pour les traces et l'instantané.
//!
//! Lecture seule de `/proc/self/status` (Linux/Android) et appel à
//! `clock_gettime(CLOCK_PROCESS_CPUTIME_ID)` (Unix). Ailleurs, ou en cas d'échec : `None`, jamais
//! une valeur fabriquée.

/// Mémoire résidente du processus (octets), lue dans `VmRSS` de `/proc/self/status`.
pub fn rss_bytes() -> Option<u64> {
    if !cfg!(any(target_os = "linux", target_os = "android")) {
        return None;
    }
    let s = std::fs::read_to_string("/proc/self/status").ok()?;
    let line = s.lines().find(|l| l.starts_with("VmRSS:"))?;
    let mut it = line.split_whitespace().skip(1);
    let value: u64 = it.next()?.parse().ok()?;
    match it.next()? {
        "kB" => value.checked_mul(1024),
        _ => None,
    }
}

/// Temps CPU consommé par le processus (ns), tous threads confondus.
#[cfg(unix)]
#[allow(unsafe_code)]
pub fn process_cpu_time_ns() -> Option<u64> {
    let mut ts = libc::timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    // SAFETY : `ts` est une structure locale valide et exclusive ; clock_gettime n'y écrit que
    // le temps demandé et ne retient pas le pointeur. Un code de retour non nul signale l'échec.
    let rc = unsafe { libc::clock_gettime(libc::CLOCK_PROCESS_CPUTIME_ID, &mut ts) };
    if rc != 0 {
        return None;
    }
    let secs = u64::try_from(ts.tv_sec).ok()?;
    let nanos = u64::try_from(ts.tv_nsec).ok()?;
    secs.checked_mul(1_000_000_000)?.checked_add(nanos)
}

/// Temps CPU du processus : non mesuré sur cette plateforme.
#[cfg(not(unix))]
pub fn process_cpu_time_ns() -> Option<u64> {
    None
}

#[cfg(test)]
mod tests {
    #[test]
    fn probes_do_not_panic_and_are_plausible() {
        if let Some(r) = super::rss_bytes() {
            assert!(r > 0);
        }
        if let Some(a) = super::process_cpu_time_ns() {
            let mut x = 0u64;
            for i in 0..2_000_000u64 {
                x = x.wrapping_add(i * i);
            }
            std::hint::black_box(x);
            let b = super::process_cpu_time_ns().unwrap();
            assert!(b >= a);
        }
    }
}
