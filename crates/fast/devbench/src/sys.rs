//! Description de la machine sans identifiant : cœurs et classes de cœurs, fréquences, gouverneur,
//! températures lisibles, mémoire ; épinglage d'un fil sur un cœur.
//!
//! Android et Linux : lecture de `/sys/devices/system/cpu/cpu*/` (`cpu_capacity`,
//! `cpufreq/cpuinfo_max_freq`, `scaling_cur_freq`, `scaling_governor`), de `/proc/cpuinfo`
//! (« CPU part »), de `/sys/class/thermal/thermal_zone*/{type,temp}`, de
//! `/sys/class/power_supply/battery/temp`, de `/proc/meminfo` et de `/proc/self/{status,cpuset}`.
//! Toute lecture refusée (permissions de `adb shell`) est notée « non lisible », jamais inventée.
//! Épinglage par `sched_setaffinity(0, …)` (fil appelant), contrôle par `sched_getcpu`.
//!
//! Windows : nombre de fils logiques seulement ; AUCUN épinglage (le banc le dit dans chaque
//! sortie : `epinglage_effectif = false`).
//!
//! Aucun numéro de série, aucun identifiant d'appareil n'est lu : seules des propriétés de
//! modèle de SoC et de version d'Android (`getprop ro.soc.model`, `ro.soc.manufacturer`,
//! `ro.build.version.sdk`, `ro.build.version.release`) sont demandées, sur Android seulement.

use std::fs;
use std::path::Path;

use serde_json::{json, Value};

/// Un cœur logique.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cpu {
    /// Numéro du cœur.
    pub id: usize,
    /// Fréquence maximale (kHz).
    pub max_khz: Option<u64>,
    /// Capacité relative de l'ordonnanceur (`cpu_capacity`, 1024 = le plus grand).
    pub capacity: Option<u64>,
    /// « CPU part » de `/proc/cpuinfo` (ex. `0xd81`).
    pub part: Option<String>,
}

/// Classe de cœurs : même capacité (ou, à défaut, même fréquence maximale).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Class {
    /// Nom : `c0` (la plus lente) … `cN` (la plus rapide).
    pub name: String,
    /// Cœurs de la classe.
    pub cpus: Vec<usize>,
    /// Fréquence maximale (kHz) du premier cœur.
    pub max_khz: Option<u64>,
    /// Capacité du premier cœur.
    pub capacity: Option<u64>,
    /// « CPU part » du premier cœur.
    pub part: Option<String>,
}

/// Topologie lue.
#[derive(Clone, Debug, Default)]
pub struct Topology {
    /// Cœurs (triés).
    pub cpus: Vec<Cpu>,
    /// Classes, de la plus lente à la plus rapide.
    pub classes: Vec<Class>,
    /// Fils logiques vus par la bibliothèque standard.
    pub logical: usize,
    /// Épinglage possible sur cette plateforme.
    pub can_pin: bool,
    /// Cœurs en ligne (`/sys/devices/system/cpu/online`) ; `None` : non lisible.
    pub online: Option<Vec<usize>>,
    /// Cœurs permis au processus (masque hérité de `adb shell`, cpuset) ; `None` : inconnu.
    pub allowed: Option<Vec<usize>>,
}

/// Lit une liste de cœurs du noyau (`0-3,5,7-9`).
pub fn parse_cpu_list(s: &str) -> Option<Vec<usize>> {
    let mut v = Vec::new();
    for part in s.trim().split(',').filter(|p| !p.trim().is_empty()) {
        match part.trim().split_once('-') {
            Some((a, b)) => {
                let (a, b): (usize, usize) = (a.trim().parse().ok()?, b.trim().parse().ok()?);
                if b < a || b - a > 4096 {
                    return None;
                }
                v.extend(a..=b);
            }
            None => v.push(part.trim().parse().ok()?),
        }
    }
    Some(v)
}

fn read_trim(p: impl AsRef<Path>) -> Option<String> {
    fs::read_to_string(p).ok().map(|s| s.trim().to_string())
}

fn read_u64(p: impl AsRef<Path>) -> Option<u64> {
    read_trim(p).and_then(|s| s.parse().ok())
}

/// « CPU part » par cœur, d'après le texte de `/proc/cpuinfo`.
pub fn parse_cpuinfo_parts(text: &str) -> Vec<(usize, String)> {
    let mut out = Vec::new();
    let mut cur: Option<usize> = None;
    for line in text.lines() {
        let Some((k, v)) = line.split_once(':') else {
            continue;
        };
        let (k, v) = (k.trim(), v.trim());
        if k == "processor" {
            cur = v.parse().ok();
        } else if k == "CPU part" {
            if let Some(c) = cur {
                out.push((c, v.to_string()));
            }
        }
    }
    out
}

/// Regroupe les cœurs en classes : par capacité si tous l'annoncent, sinon par fréquence
/// maximale ; classes triées de la plus lente à la plus rapide ; sans aucune information, une
/// seule classe `c0`.
pub fn classes_of(cpus: &[Cpu]) -> Vec<Class> {
    let by_cap = !cpus.is_empty() && cpus.iter().all(|c| c.capacity.is_some());
    let key = |c: &Cpu| -> (u64, u64) {
        if by_cap {
            (c.capacity.unwrap_or(0), c.max_khz.unwrap_or(0))
        } else {
            (c.max_khz.unwrap_or(0), 0)
        }
    };
    let mut keys: Vec<(u64, u64)> = cpus.iter().map(key).collect();
    keys.sort_unstable();
    keys.dedup();
    keys.iter()
        .enumerate()
        .map(|(i, k)| {
            let members: Vec<&Cpu> = cpus.iter().filter(|c| key(c) == *k).collect();
            Class {
                name: format!("c{i}"),
                cpus: members.iter().map(|c| c.id).collect(),
                max_khz: members[0].max_khz,
                capacity: members[0].capacity,
                part: members[0].part.clone(),
            }
        })
        .collect()
}

/// Lit la topologie de la machine.
pub fn topology() -> Topology {
    let logical = std::thread::available_parallelism().map_or(1, |n| n.get());
    if !cfg!(any(target_os = "android", target_os = "linux")) {
        let cpus: Vec<Cpu> = (0..logical)
            .map(|id| Cpu {
                id,
                max_khz: None,
                capacity: None,
                part: None,
            })
            .collect();
        let classes = classes_of(&cpus);
        return Topology {
            cpus,
            classes,
            logical,
            can_pin: false,
            online: None,
            allowed: None,
        };
    }
    let parts = read_trim("/proc/cpuinfo")
        .map(|t| parse_cpuinfo_parts(&t))
        .unwrap_or_default();
    let mut cpus = Vec::new();
    if let Ok(rd) = fs::read_dir("/sys/devices/system/cpu") {
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            let Some(id) = name
                .strip_prefix("cpu")
                .and_then(|s| s.parse::<usize>().ok())
            else {
                continue;
            };
            let base = e.path();
            cpus.push(Cpu {
                id,
                max_khz: read_u64(base.join("cpufreq/cpuinfo_max_freq")),
                capacity: read_u64(base.join("cpu_capacity")),
                part: parts.iter().find(|(c, _)| *c == id).map(|(_, p)| p.clone()),
            });
        }
    }
    cpus.sort_by_key(|c| c.id);
    if cpus.is_empty() {
        cpus = (0..logical)
            .map(|id| Cpu {
                id,
                max_khz: None,
                capacity: None,
                part: None,
            })
            .collect();
    }
    let classes = classes_of(&cpus);
    Topology {
        cpus,
        classes,
        logical,
        can_pin: true,
        online: read_trim("/sys/devices/system/cpu/online").and_then(|s| parse_cpu_list(&s)),
        allowed: allowed_cpus(),
    }
}

/// Affinité demandée, résolue en liste de cœurs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Affinity {
    /// Texte demandé.
    pub spec: String,
    /// Classe visée (si la demande est une classe).
    pub class: Option<String>,
    /// Cœurs, dans l'ordre d'attribution aux fils (vide : aucun épinglage).
    pub cpus: Vec<usize>,
    /// Cœurs de la classe écartés : hors ligne ou hors des cœurs permis au processus.
    pub excluded: Vec<usize>,
}

impl Affinity {
    /// Aucun épinglage.
    pub fn none() -> Affinity {
        Affinity {
            spec: "aucune".into(),
            class: None,
            cpus: Vec::new(),
            excluded: Vec::new(),
        }
    }

    /// Cœur du fil `i` (les cœurs sont réutilisés en boucle si les fils sont plus nombreux).
    pub fn cpu_for(&self, i: usize) -> Option<usize> {
        (!self.cpus.is_empty()).then(|| self.cpus[i % self.cpus.len()])
    }

    /// Objet JSON.
    pub fn json(&self, topo: &Topology) -> Value {
        json!({
            "demande": self.spec,
            "classe": self.class,
            "coeurs": self.cpus,
            "coeurs_ecartes_hors_ligne_ou_non_permis": self.excluded,
            "epinglage_possible": topo.can_pin,
        })
    }
}

/// Cœur utilisable : en ligne et permis au processus (si ces listes sont lisibles).
fn usable(topo: &Topology, c: usize) -> bool {
    topo.online.as_ref().is_none_or(|v| v.contains(&c))
        && topo.allowed.as_ref().is_none_or(|v| v.contains(&c))
}

/// Résout `spec` : `aucune` ; `c0`…`cN`, `petit` (classe la plus lente), `grand` (la plus
/// rapide) ; liste de cœurs `4,5` ou `cpu:4,5`. Dans une classe, les cœurs sont pris du plus
/// grand numéro au plus petit (le cœur 0 reçoit souvent les interruptions). Les cœurs hors
/// ligne ou hors des cœurs permis au processus (cpuset de `adb shell`) sont écartés et notés ;
/// une demande sans aucun cœur utilisable est REFUSÉE (aucune mesure attribuée à tort).
pub fn resolve_affinity(spec: &str, topo: &Topology) -> Result<Affinity, String> {
    let s = spec.trim();
    if s.is_empty() || s == "aucune" || s == "none" {
        return Ok(Affinity::none());
    }
    let class = match s {
        "petit" => topo.classes.first(),
        "grand" => topo.classes.last(),
        _ => topo.classes.iter().find(|c| c.name == s),
    };
    if let Some(c) = class {
        let mut all = c.cpus.clone();
        all.reverse();
        let (cpus, excluded): (Vec<usize>, Vec<usize>) =
            all.into_iter().partition(|&x| usable(topo, x));
        if cpus.is_empty() {
            return Err(format!(
                "classe {} : aucun cœur utilisable (cœurs {:?} hors ligne ou non permis au \
                 processus ; en ligne {:?}, permis {:?})",
                c.name, c.cpus, topo.online, topo.allowed
            ));
        }
        return Ok(Affinity {
            spec: s.into(),
            class: Some(c.name.clone()),
            cpus,
            excluded,
        });
    }
    if s.starts_with('c') && !s.starts_with("cpu:") {
        return Err(format!(
            "classe « {s} » inconnue (classes : {})",
            topo.classes
                .iter()
                .map(|c| c.name.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }
    let list = s.strip_prefix("cpu:").unwrap_or(s);
    let cpus: Result<Vec<usize>, _> = list.split(',').map(|x| x.trim().parse()).collect();
    let cpus = cpus.map_err(|_| format!("affinité « {s} » illisible"))?;
    if let Some(bad) = cpus.iter().find(|c| !topo.cpus.iter().any(|x| x.id == **c)) {
        return Err(format!("cœur {bad} absent de la machine"));
    }
    if let Some(bad) = cpus.iter().find(|c| !usable(topo, **c)) {
        return Err(format!(
            "cœur {bad} hors ligne ou non permis au processus (en ligne {:?}, permis {:?})",
            topo.online, topo.allowed
        ));
    }
    Ok(Affinity {
        spec: s.into(),
        class: None,
        cpus,
        excluded: Vec::new(),
    })
}

/// Épingle le fil appelant sur le cœur `cpu`.
#[cfg(any(target_os = "android", target_os = "linux"))]
pub fn pin_current_thread(cpu: usize) -> Result<(), String> {
    // SAFETY : `set` est un cpu_set_t local entièrement initialisé par CPU_ZERO ; CPU_SET borne
    // l'indice à la taille du masque ; sched_setaffinity(0, …) ne vise que le fil appelant et
    // ne lit que `size_of::<cpu_set_t>()` octets de `set`.
    unsafe {
        let mut set: libc::cpu_set_t = std::mem::zeroed();
        libc::CPU_ZERO(&mut set);
        libc::CPU_SET(cpu, &mut set);
        let r = libc::sched_setaffinity(0, std::mem::size_of::<libc::cpu_set_t>(), &set);
        if r != 0 {
            return Err(format!(
                "sched_setaffinity(cœur {cpu}) refusé : {}",
                std::io::Error::last_os_error()
            ));
        }
    }
    std::thread::yield_now();
    match current_cpu() {
        Some(c) if c == cpu => Ok(()),
        Some(c) => Err(format!("fil épinglé sur {cpu} mais observé sur {c}")),
        None => Ok(()),
    }
}

/// Épingle le fil appelant sur le cœur `cpu` (indisponible sur cette plateforme).
#[cfg(not(any(target_os = "android", target_os = "linux")))]
pub fn pin_current_thread(cpu: usize) -> Result<(), String> {
    Err(format!(
        "épinglage sur le cœur {cpu} non disponible sur cette plateforme (Windows : aucun \
         épinglage, mesure sur le fil tel que l'ordonnanceur le place)"
    ))
}

/// Cœur courant du fil appelant.
#[cfg(any(target_os = "android", target_os = "linux"))]
pub fn current_cpu() -> Option<usize> {
    // SAFETY : sched_getcpu ne prend aucun argument et rend -1 en cas d'erreur.
    let c = unsafe { libc::sched_getcpu() };
    usize::try_from(c).ok()
}

/// Cœur courant du fil appelant (inconnu sur cette plateforme).
#[cfg(not(any(target_os = "android", target_os = "linux")))]
pub fn current_cpu() -> Option<usize> {
    None
}

/// Cœurs permis au processus au démarrage (masque hérité de `adb shell`, cpuset Android).
#[cfg(any(target_os = "android", target_os = "linux"))]
pub fn allowed_cpus() -> Option<Vec<usize>> {
    // SAFETY : `set` est initialisé ; sched_getaffinity(0, …) écrit au plus
    // `size_of::<cpu_set_t>()` octets dans `set` ; CPU_ISSET borne l'indice.
    unsafe {
        let mut set: libc::cpu_set_t = std::mem::zeroed();
        if libc::sched_getaffinity(0, std::mem::size_of::<libc::cpu_set_t>(), &mut set) != 0 {
            return None;
        }
        Some((0..1024).filter(|&c| libc::CPU_ISSET(c, &set)).collect())
    }
}

/// Cœurs permis au processus (inconnu sur cette plateforme).
#[cfg(not(any(target_os = "android", target_os = "linux")))]
pub fn allowed_cpus() -> Option<Vec<usize>> {
    None
}

/// Taille de page de la mémoire virtuelle (octets).
#[cfg(any(target_os = "android", target_os = "linux"))]
pub fn page_size() -> Option<i64> {
    // SAFETY : sysconf ne lit que son argument et rend -1 en cas d'erreur.
    let v = unsafe { libc::sysconf(libc::_SC_PAGESIZE) };
    #[allow(clippy::unnecessary_cast)]
    (v > 0).then_some(v as i64)
}

/// Taille de page (inconnue sur cette plateforme).
#[cfg(not(any(target_os = "android", target_os = "linux")))]
pub fn page_size() -> Option<i64> {
    None
}

/// Instantané des fréquences et du gouverneur par cœur (Android, Linux).
pub fn freq_snapshot(topo: &Topology) -> Value {
    if !topo.can_pin {
        return json!("non lisible sur cette plateforme");
    }
    let v: Vec<Value> = topo
        .cpus
        .iter()
        .map(|c| {
            let base = format!("/sys/devices/system/cpu/cpu{}/cpufreq", c.id);
            json!({
                "coeur": c.id,
                "khz": read_u64(format!("{base}/scaling_cur_freq")),
                "khz_max_permis": read_u64(format!("{base}/scaling_max_freq")),
                "gouverneur": read_trim(format!("{base}/scaling_governor")),
            })
        })
        .collect();
    json!(v)
}

/// Températures lisibles (°C) : zones thermiques et batterie ; zones refusées comptées.
pub fn thermal_snapshot() -> Value {
    if !cfg!(any(target_os = "android", target_os = "linux")) {
        return json!({"note": "non lisible sur cette plateforme"});
    }
    let mut zones = Vec::new();
    let mut refused = 0u32;
    if let Ok(rd) = fs::read_dir("/sys/class/thermal") {
        let mut paths: Vec<_> = rd
            .flatten()
            .map(|e| e.path())
            .filter(|p| {
                p.file_name()
                    .is_some_and(|n| n.to_string_lossy().starts_with("thermal_zone"))
            })
            .collect();
        paths.sort();
        for p in paths {
            let ty = read_trim(p.join("type"));
            match read_trim(p.join("temp")).and_then(|s| s.parse::<i64>().ok()) {
                Some(t) => zones.push(json!({
                    "zone": p.file_name().map(|n| n.to_string_lossy().to_string()),
                    "type": ty,
                    "celsius": milli_to_c(t),
                })),
                None => refused += 1,
            }
        }
    }
    let battery = read_trim("/sys/class/power_supply/battery/temp")
        .and_then(|s| s.parse::<f64>().ok())
        .map(|d| d / 10.0);
    json!({
        "zones": zones,
        "zones_non_lisibles": refused,
        "batterie_celsius": battery,
    })
}

fn milli_to_c(t: i64) -> f64 {
    // Les zones rendent des millidegrés ; quelques pilotes rendent des degrés.
    if t.abs() > 1000 {
        t as f64 / 1000.0
    } else {
        t as f64
    }
}

/// Température maximale lue (°C) parmi les zones dont le type évoque un processeur, sinon
/// toutes ; `None` si rien n'est lisible.
pub fn cpu_temp_max(snapshot: &Value) -> Option<f64> {
    let zones = snapshot.get("zones")?.as_array()?;
    let pick = |cpu_only: bool| {
        zones
            .iter()
            .filter(|z| {
                !cpu_only
                    || z.get("type").and_then(Value::as_str).is_some_and(|t| {
                        let t = t.to_ascii_lowercase();
                        t.contains("cpu")
                            || t.contains("big")
                            || t.contains("mid")
                            || t.contains("little")
                    })
            })
            .filter_map(|z| z.get("celsius").and_then(Value::as_f64))
            .fold(None, |a: Option<f64>, x| Some(a.map_or(x, |a| a.max(x))))
    };
    pick(true).or_else(|| pick(false))
}

/// Mémoire (Mio) : machine et processus.
pub fn memory_snapshot() -> Value {
    let field = |text: &str, k: &str| -> Option<u64> {
        text.lines()
            .find(|l| l.starts_with(k))
            .and_then(|l| l.split_whitespace().nth(1))
            .and_then(|v| v.parse::<u64>().ok())
            .map(|kib| kib / 1024)
    };
    let mi = read_trim("/proc/meminfo").unwrap_or_default();
    let st = read_trim("/proc/self/status").unwrap_or_default();
    json!({
        "machine_totale_mio": field(&mi, "MemTotal:"),
        "machine_disponible_mio": field(&mi, "MemAvailable:"),
        "processus_pic_mio": field(&st, "VmHWM:"),
        "processus_residente_mio": field(&st, "VmRSS:"),
    })
}

/// Propriétés de SoC et de version (Android seulement ; aucun identifiant d'appareil).
pub fn soc_properties() -> Value {
    if !cfg!(target_os = "android") {
        return Value::Null;
    }
    let get = |k: &str| -> Option<String> {
        std::process::Command::new("getprop")
            .arg(k)
            .output()
            .ok()
            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
            .filter(|s| !s.is_empty())
    };
    json!({
        "ro.soc.manufacturer": get("ro.soc.manufacturer"),
        "ro.soc.model": get("ro.soc.model"),
        "ro.build.version.sdk": get("ro.build.version.sdk"),
        "ro.build.version.release": get("ro.build.version.release"),
    })
}

/// Groupe de contrôle et cpuset du processus (Android : `adb shell` hérite d'un cpuset).
pub fn process_scheduling() -> Value {
    json!({
        "coeurs_permis": allowed_cpus(),
        "cpuset": read_trim("/proc/self/cpuset"),
        "cgroup": read_trim("/proc/self/cgroup").map(|s| s.lines().take(8).collect::<Vec<_>>().join(" | ")),
    })
}

/// Objet JSON de la topologie.
pub fn topology_json(t: &Topology) -> Value {
    json!({
        "fils_logiques": t.logical,
        "epinglage_possible": t.can_pin,
        "coeurs_en_ligne": t.online,
        "coeurs_permis": t.allowed,
        "coeurs": t.cpus.iter().map(|c| json!({
            "coeur": c.id, "khz_max": c.max_khz, "capacite": c.capacity, "cpu_part": c.part,
        })).collect::<Vec<_>>(),
        "classes": t.classes.iter().map(|c| json!({
            "classe": c.name, "coeurs": c.cpus, "khz_max": c.max_khz, "capacite": c.capacity,
            "cpu_part": c.part,
        })).collect::<Vec<_>>(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cpu(id: usize, khz: u64, cap: Option<u64>) -> Cpu {
        Cpu {
            id,
            max_khz: Some(khz),
            capacity: cap,
            part: None,
        }
    }

    #[test]
    fn classes_follow_capacity_then_frequency() {
        // Disposition du type Exynos 2400 (valeurs fictives) : 4 petits, 2 + 3 moyens à deux
        // fréquences, 1 grand.
        let mut v: Vec<Cpu> = (0..4).map(|i| cpu(i, 1_950_000, Some(250))).collect();
        v.extend((4..7).map(|i| cpu(i, 2_600_000, Some(620))));
        v.extend((7..9).map(|i| cpu(i, 2_900_000, Some(700))));
        v.push(cpu(9, 3_200_000, Some(1024)));
        let c = classes_of(&v);
        assert_eq!(c.len(), 4);
        assert_eq!(c[0].cpus, vec![0, 1, 2, 3]);
        assert_eq!(c[3].cpus, vec![9]);
        let mut topo = Topology {
            cpus: v,
            classes: c,
            logical: 10,
            can_pin: true,
            online: None,
            allowed: None,
        };
        let a = resolve_affinity("petit", &topo).unwrap();
        assert_eq!(a.cpus, vec![3, 2, 1, 0]);
        assert_eq!(resolve_affinity("grand", &topo).unwrap().cpus, vec![9]);
        assert_eq!(resolve_affinity("c2", &topo).unwrap().cpus, vec![8, 7]);
        assert_eq!(resolve_affinity("cpu:4,5", &topo).unwrap().cpus, vec![4, 5]);
        assert_eq!(
            resolve_affinity("aucune", &topo).unwrap().cpus,
            Vec::<usize>::new()
        );
        assert!(resolve_affinity("c9", &topo).is_err());
        assert!(resolve_affinity("12", &topo).is_err());
        assert_eq!(a.cpu_for(5), Some(2));
        // Cœurs hors ligne ou hors du cpuset : écartés ; classe sans cœur utilisable : refus.
        topo.online = parse_cpu_list("0-8");
        topo.allowed = parse_cpu_list("0-2,4-9");
        let a = resolve_affinity("petit", &topo).unwrap();
        assert_eq!(a.cpus, vec![2, 1, 0]);
        assert_eq!(a.excluded, vec![3]);
        assert!(resolve_affinity("grand", &topo).is_err());
        assert!(resolve_affinity("cpu:3", &topo).is_err());
        assert_eq!(
            parse_cpu_list("0-3,5, 7-8"),
            Some(vec![0, 1, 2, 3, 5, 7, 8])
        );
        assert_eq!(parse_cpu_list("3-1"), None);
    }

    #[test]
    fn cpuinfo_parts() {
        let t = "processor\t: 0\nCPU part\t: 0xd80\n\nprocessor\t: 9\nCPU part\t: 0xd82\n";
        assert_eq!(
            parse_cpuinfo_parts(t),
            vec![(0, "0xd80".to_string()), (9, "0xd82".to_string())]
        );
    }
}
