//! Lectures du système pour l'instantané rapide, en code sûr (fichiers de `/proc` et de
//! `/sys`, Android et Linux) : mémoire et fils du processus, topologie et fréquences des cœurs.
//! Ailleurs, ou si une lecture est refusée (SELinux), la grandeur vaut `None` : jamais une
//! valeur fabriquée.

use serde::Serialize;

/// Mémoire et fils du processus, lus dans `/proc/self/status` (kio exacts ; `/proc/self/statm`
/// compte en pages, dont la taille — 4 ou 16 Kio selon l'appareil — demanderait un appel
/// système de plus).
#[derive(Clone, Copy, Debug, Default, Serialize, PartialEq, Eq)]
pub struct ProcStatus {
    /// Mémoire résidente (`VmRSS`, octets).
    pub rss_bytes: Option<u64>,
    /// Pic de mémoire résidente (`VmHWM`, octets).
    pub rss_peak_bytes: Option<u64>,
    /// Fils du processus (`Threads`).
    pub threads: Option<u64>,
}

/// Analyse le texte de `/proc/self/status`.
pub fn parse_status(s: &str) -> ProcStatus {
    let kib = |key: &str| -> Option<u64> {
        let line = s.lines().find(|l| l.starts_with(key))?;
        let mut it = line[key.len()..].split_whitespace();
        let v: u64 = it.next()?.parse().ok()?;
        (it.next()? == "kB").then(|| v.checked_mul(1024)).flatten()
    };
    let plain = |key: &str| -> Option<u64> {
        let line = s.lines().find(|l| l.starts_with(key))?;
        line[key.len()..].trim().parse().ok()
    };
    ProcStatus {
        rss_bytes: kib("VmRSS:"),
        rss_peak_bytes: kib("VmHWM:"),
        threads: plain("Threads:"),
    }
}

/// Mémoire et fils du processus (Android et Linux).
pub fn proc_status() -> ProcStatus {
    if !cfg!(any(target_os = "linux", target_os = "android")) {
        return ProcStatus::default();
    }
    std::fs::read_to_string("/proc/self/status")
        .map(|s| parse_status(&s))
        .unwrap_or_default()
}

/// Un cœur logique (lu une fois à la création de la session).
#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq)]
pub struct CpuInfo {
    /// Numéro du cœur.
    pub cpu: usize,
    /// Capacité relative (`cpu_capacity`, 1024 = le plus rapide).
    pub capacity: Option<u64>,
    /// Fréquence maximale (kHz, `cpuinfo_max_freq`).
    pub max_khz: Option<u64>,
}

/// Analyse une liste de cœurs (`0-3,5,7-8`).
pub fn parse_cpu_list(s: &str) -> Option<Vec<usize>> {
    let mut out = Vec::new();
    for part in s.trim().split(',').filter(|p| !p.trim().is_empty()) {
        let part = part.trim();
        match part.split_once('-') {
            Some((a, b)) => {
                let (a, b): (usize, usize) = (a.trim().parse().ok()?, b.trim().parse().ok()?);
                if b < a || b - a > 4096 {
                    return None;
                }
                out.extend(a..=b);
            }
            None => out.push(part.parse().ok()?),
        }
    }
    Some(out)
}

fn read_u64(p: &str) -> Option<u64> {
    std::fs::read_to_string(p).ok()?.trim().parse().ok()
}

/// Cœurs possibles (`/sys/devices/system/cpu/possible`), avec capacité et fréquence maximale.
pub fn topology() -> Vec<CpuInfo> {
    if !cfg!(any(target_os = "linux", target_os = "android")) {
        return Vec::new();
    }
    let Some(cpus) = std::fs::read_to_string("/sys/devices/system/cpu/possible")
        .ok()
        .and_then(|s| parse_cpu_list(&s))
    else {
        return Vec::new();
    };
    cpus.into_iter()
        .take(crate::affinity::MAX_CPUS)
        .map(|cpu| {
            let b = format!("/sys/devices/system/cpu/cpu{cpu}");
            CpuInfo {
                cpu,
                capacity: read_u64(&format!("{b}/cpu_capacity")),
                max_khz: read_u64(&format!("{b}/cpufreq/cpuinfo_max_freq")),
            }
        })
        .collect()
}

/// Fréquence courante de chaque cœur de `topo` (kHz, `scaling_cur_freq`) : `None` si illisible
/// (cœur éteint, accès refusé).
pub fn cur_freqs_khz(topo: &[CpuInfo]) -> Vec<Option<u64>> {
    topo.iter()
        .map(|c| {
            read_u64(&format!(
                "/sys/devices/system/cpu/cpu{}/cpufreq/scaling_cur_freq",
                c.cpu
            ))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn status_and_cpu_lists_are_parsed_strictly() {
        let s = "Name:\tx\nVmHWM:\t  2048 kB\nVmRSS:\t  1024 kB\nThreads:\t17\n";
        assert_eq!(
            parse_status(s),
            ProcStatus {
                rss_bytes: Some(1024 * 1024),
                rss_peak_bytes: Some(2048 * 1024),
                threads: Some(17),
            }
        );
        assert_eq!(parse_status("VmRSS: 12 MB\n").rss_bytes, None);
        assert_eq!(parse_status(""), ProcStatus::default());
        assert_eq!(
            parse_cpu_list("0-3,5,7-8\n"),
            Some(vec![0, 1, 2, 3, 5, 7, 8])
        );
        assert_eq!(parse_cpu_list("0"), Some(vec![0]));
        assert_eq!(parse_cpu_list("3-1"), None);
        assert_eq!(parse_cpu_list("a"), None);
        // Sur ce PC (Windows), aucune lecture : rien d'inventé.
        if !cfg!(any(target_os = "linux", target_os = "android")) {
            assert!(topology().is_empty());
            assert_eq!(proc_status(), ProcStatus::default());
        }
    }
}
