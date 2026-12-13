//! Épinglage et priorité des fils du pipeline temps réel FF1 (lot L8b), pour
//! `fast-decode --realtime` : appels système DÉCLARÉS À LA MAIN (aucune dépendance), seul
//! module de la bibliothèque `vorqalux_cli` où `unsafe` est permis (comme `apps/desktop/src/win32.rs`
//! pour l'émetteur).
//!
//! Chaque fonction exposée est **sûre** : elle encapsule un appel documenté, vérifie son résultat
//! et ne laisse sortir aucun pointeur. Appels couverts :
//!
//! * Windows (`kernel32`) : `GetLogicalProcessorInformationEx` (classe d'efficacité de chaque
//!   cœur : cœurs P et E des processeurs hybrides ; fils logiques numérotés `64 × groupe + bit`),
//!   `SetThreadGroupAffinity` (tous les cœurs demandés pour un fil doivent être dans le même
//!   groupe de processeurs, sinon refus signalé), `GetCurrentProcessorNumberEx` (numéro rendu
//!   dans la même numérotation `64 × groupe + numéro`), `SetThreadPriority`,
//!   `SetThreadInformation(ThreadPowerThrottling)` et `SetProcessInformation(ProcessPowerThrottling)`
//!   (qualité de service « haute » demandée explicitement : sans fenêtre au premier plan, Windows
//!   peut classer un processus en qualité de service basse et le placer sur les cœurs E) ;
//! * Linux et Android (bibliothèque C) : `sched_setaffinity`, `sched_getaffinity`,
//!   `sched_getcpu` ; topologie lue dans `/sys/devices/system/cpu` : classe par `cpu_capacity`
//!   (sinon `cpufreq/cpuinfo_max_freq`), frères SMT par `topology/core_cpus_list` (sinon
//!   `topology/thread_siblings_list`), jamais par le couple (`physical_package_id`, `core_id`)
//!   (il se répète d'une grappe à l'autre sur arm64) ; restreinte aux fils logiques de
//!   `/sys/devices/system/cpu/online` ET de l'affinité du processus (`sched_getaffinity`). La
//!   priorité et la qualité de service n'y sont pas réglées (privilèges) : refus signalé, jamais
//!   simulé. Cette branche est compilée pour `aarch64-linux-android` mais n'a JAMAIS été
//!   exécutée (lot L8b : aucun essai sur le téléphone).
//!
//! Le reste (lecture des listes de cœurs, politiques, attribution des cœurs aux fils) est du code
//! sans `unsafe` testé sur des topologies fictives (`tests` en bas de fichier).
//!
//! Le crochet [`hook`] se branche sur `RealtimeConfig::on_thread_start` (un pointeur de
//! fonction, sans capture) : le plan est donc posé avant le démarrage du pipeline par
//! [`install`] dans un état global du processus, et les résultats sont relus par [`results`].
#![allow(unsafe_code)]

use std::sync::Mutex;

use serde::Serialize;

/// Un fil logique.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct LogicalCpu {
    /// Numéro : `64 × groupe + bit` sous Windows (`SetThreadGroupAffinity`), numéro du noyau
    /// sous Linux et Android (`sched_setaffinity`).
    pub id: usize,
    /// Classe de performance : plus grand = plus rapide (Windows : `EfficiencyClass` ; Linux :
    /// rang de `cpu_capacity` ou de la fréquence maximale).
    pub class: u32,
    /// Cœur physique (identifiant propre à cette description).
    pub core: usize,
    /// Rang du fil logique dans son cœur physique (0 : premier ; > 0 : fil SMT frère).
    pub smt_rank: usize,
}

/// Lit une liste de cœurs `0,2,4-7` (ordre conservé, doublons refusés).
pub fn parse_cpu_list(s: &str) -> Result<Vec<usize>, String> {
    let mut v: Vec<usize> = Vec::new();
    for part in s.split(',').map(str::trim) {
        if part.is_empty() {
            return Err(format!("liste de cœurs « {s} » : élément vide"));
        }
        let range = match part.split_once('-') {
            Some((a, b)) => {
                let a: usize = a
                    .trim()
                    .parse()
                    .map_err(|_| format!("cœur « {a} » illisible"))?;
                let b: usize = b
                    .trim()
                    .parse()
                    .map_err(|_| format!("cœur « {b} » illisible"))?;
                if b < a || b - a > 1023 {
                    return Err(format!("plage « {part} » invalide"));
                }
                a..=b
            }
            None => {
                let a: usize = part
                    .parse()
                    .map_err(|_| format!("cœur « {part} » illisible"))?;
                a..=a
            }
        };
        for c in range {
            if v.contains(&c) {
                return Err(format!("cœur {c} répété dans « {s} »"));
            }
            v.push(c);
        }
    }
    Ok(v)
}

/// Politique d'épinglage.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum Policy {
    /// Aucun épinglage (l'ordonnanceur place les fils).
    None,
    /// Un cœur physique de la classe la plus rapide par fil (premier fil logique de chaque cœur,
    /// sans frère SMT partagé tant qu'il y a assez de cœurs).
    PCores,
    /// Chaque fil peut tourner sur TOUS les fils logiques de la classe la plus rapide.
    PCoresSet,
    /// Un cœur de la classe la plus lente par fil (comparaison).
    ECores,
    /// Un cœur PHYSIQUE distinct par fil, les plus rapides d'abord toutes classes confondues
    /// (classe décroissante, puis numéro), les frères SMT seulement ensuite : sur un téléphone à
    /// un seul cœur « prime », [`Policy::PCores`] mettrait tous les fils sur ce cœur ; celle-ci
    /// prend ensuite les cœurs de la classe suivante. Identique à [`Policy::PCores`] sur ce PC
    /// tant qu'il y a assez de cœurs P (8) pour tous les fils.
    Fastest,
}

impl Policy {
    /// Lit `none`, `p-cores`, `p-cores-set`, `e-cores`, `fastest`.
    pub fn parse(s: &str) -> Result<Policy, String> {
        match s.trim() {
            "none" | "aucune" => Ok(Policy::None),
            "p-cores" | "fast" => Ok(Policy::PCores),
            "p-cores-set" => Ok(Policy::PCoresSet),
            "e-cores" => Ok(Policy::ECores),
            "fastest" => Ok(Policy::Fastest),
            o => Err(format!(
                "politique d'épinglage « {o} » inconnue \
                 (none, p-cores, p-cores-set, e-cores, fastest)"
            )),
        }
    }
}

/// Priorité demandée pour les fils du pipeline.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum Priority {
    /// Inchangée.
    Normal,
    /// Au-dessus de la normale (Windows `THREAD_PRIORITY_ABOVE_NORMAL`).
    Above,
    /// La plus haute hors temps réel (Windows `THREAD_PRIORITY_HIGHEST`).
    Highest,
}

impl Priority {
    /// Lit `normal`, `above`, `highest`.
    pub fn parse(s: &str) -> Result<Priority, String> {
        match s.trim() {
            "normal" => Ok(Priority::Normal),
            "above" => Ok(Priority::Above),
            "highest" => Ok(Priority::Highest),
            o => Err(format!(
                "priorité « {o} » inconnue (normal, above, highest)"
            )),
        }
    }
}

/// Plan d'épinglage par étage : cœurs de chaque fil.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct StagePins {
    /// Fils de front : liste de cœurs ; le fil K prend l'élément K (modulo), ou toute la liste
    /// si `whole_set`.
    pub front: Vec<usize>,
    /// Fil d'étalonnage.
    pub calib: Vec<usize>,
    /// Fils LDPC.
    pub ldpc: Vec<usize>,
    /// Chaque fil reçoit toute la liste de son étage (sinon un seul cœur par fil).
    pub whole_set: bool,
}

impl StagePins {
    /// Aucun cœur imposé.
    pub fn is_empty(&self) -> bool {
        self.front.is_empty() && self.calib.is_empty() && self.ldpc.is_empty()
    }

    /// Cœurs du fil du pipeline nommé `name` (`vq-ff1-front-K`, `vq-ff1-etalonnage`,
    /// `vq-ff1-ldpc-K`) ; vide : pas d'épinglage pour ce fil.
    pub fn cpus_for(&self, name: &str) -> Vec<usize> {
        let (list, k) = if let Some(k) = name.strip_prefix("vq-ff1-front-") {
            (&self.front, k.parse::<usize>().unwrap_or(0))
        } else if let Some(k) = name.strip_prefix("vq-ff1-ldpc-") {
            (&self.ldpc, k.parse::<usize>().unwrap_or(0))
        } else if name == "vq-ff1-etalonnage" {
            (&self.calib, 0)
        } else {
            return Vec::new();
        };
        if list.is_empty() {
            Vec::new()
        } else if self.whole_set {
            list.clone()
        } else {
            vec![list[k % list.len()]]
        }
    }
}

/// Fils logiques de la classe la plus rapide (ou la plus lente), un par cœur physique d'abord
/// (premiers fils logiques), puis les frères SMT ; dans chaque groupe, par numéro croissant.
fn class_cpus(topo: &[LogicalCpu], fastest: bool) -> Vec<usize> {
    let Some(class) = (if fastest {
        topo.iter().map(|c| c.class).max()
    } else {
        topo.iter().map(|c| c.class).min()
    }) else {
        return Vec::new();
    };
    let mut v: Vec<&LogicalCpu> = topo.iter().filter(|c| c.class == class).collect();
    v.sort_by_key(|c| (c.smt_rank, c.id));
    v.into_iter().map(|c| c.id).collect()
}

/// Fils logiques de toutes les classes, la plus rapide d'abord : premiers fils logiques de chaque
/// cœur physique par classe décroissante puis numéro croissant, puis les frères SMT dans le même
/// ordre.
fn fastest_cpus(topo: &[LogicalCpu]) -> Vec<usize> {
    let mut v: Vec<&LogicalCpu> = topo.iter().collect();
    v.sort_by_key(|c| (c.smt_rank, std::cmp::Reverse(c.class), c.id));
    v.into_iter().map(|c| c.id).collect()
}

/// Plan d'une politique pour F fils de front, 1 d'étalonnage, L LDPC. [`Policy::PCores`] et
/// [`Policy::ECores`] : un fil logique distinct par fil du pipeline, pris dans l'ordre de
/// [`class_cpus`] (cœurs physiques distincts d'abord), front puis étalonnage puis LDPC ; s'il
/// n'y en a pas assez, la liste est reprise depuis le début (fils partagés, signalé par
/// [`plan_shares_cpus`]).
pub fn plan_policy(policy: Policy, topo: &[LogicalCpu], front: usize, ldpc: usize) -> StagePins {
    let cpus = match policy {
        Policy::None => return StagePins::default(),
        Policy::PCores | Policy::PCoresSet => class_cpus(topo, true),
        Policy::ECores => class_cpus(topo, false),
        Policy::Fastest => fastest_cpus(topo),
    };
    if cpus.is_empty() {
        return StagePins::default();
    }
    if policy == Policy::PCoresSet {
        let mut all = cpus;
        all.sort_unstable();
        return StagePins {
            front: all.clone(),
            calib: all.clone(),
            ldpc: all,
            whole_set: true,
        };
    }
    let mut it = cpus.iter().copied().cycle();
    let mut take = |n: usize| -> Vec<usize> { (0..n).filter_map(|_| it.next()).collect() };
    let f = take(front);
    let c = take(1);
    let l = take(ldpc);
    StagePins {
        front: f,
        calib: c,
        ldpc: l,
        whole_set: false,
    }
}

/// Deux fils du pipeline partagent un même cœur dans un plan « un cœur par fil ».
pub fn plan_shares_cpus(p: &StagePins) -> bool {
    if p.whole_set {
        return false;
    }
    let mut all: Vec<usize> = p
        .front
        .iter()
        .chain(&p.calib)
        .chain(&p.ldpc)
        .copied()
        .collect();
    let n = all.len();
    all.sort_unstable();
    all.dedup();
    all.len() < n
}

/// Topologie de cette machine ; `None` : illisible ou plateforme non prise en charge.
pub fn topology() -> Option<Vec<LogicalCpu>> {
    sys::topology()
}

/// Épingle le fil appelant sur `cpus` (non vide).
pub fn pin_current_thread(cpus: &[usize]) -> Result<(), String> {
    if cpus.is_empty() {
        return Err("aucun cœur".into());
    }
    sys::pin(cpus)
}

/// Cœur sur lequel tourne le fil appelant (instantané) ; `None` : non lisible.
pub fn current_cpu() -> Option<usize> {
    sys::current_cpu()
}

/// Règle la priorité du fil appelant.
pub fn set_priority(p: Priority) -> Result<(), String> {
    if p == Priority::Normal {
        return Ok(());
    }
    sys::set_priority(p)
}

/// Demande la qualité de service « haute » (aucune limitation d'exécution) pour le fil appelant.
pub fn set_high_qos_thread() -> Result<(), String> {
    sys::high_qos_thread()
}

/// Demande la qualité de service « haute » pour tout le processus.
pub fn set_high_qos_process() -> Result<(), String> {
    sys::high_qos_process()
}

/// Réglages des fils du pipeline.
#[derive(Clone, Debug, Serialize)]
pub struct ThreadPlan {
    /// Cœurs par étage.
    pub pins: StagePins,
    /// Priorité.
    pub priority: Priority,
    /// Qualité de service haute demandée.
    pub high_qos: bool,
}

/// Ce qui a été fait au démarrage d'un fil.
#[derive(Clone, Debug, Serialize)]
pub struct ThreadResult {
    /// Nom du fil.
    pub name: String,
    /// Cœurs demandés (vide : aucun épinglage).
    pub cpus: Vec<usize>,
    /// Erreurs (épinglage, priorité, qualité de service) ; vide : tout a réussi.
    pub errors: Vec<String>,
    /// Cœur observé juste après le réglage.
    pub observed_cpu: Option<usize>,
}

static PLAN: Mutex<Option<ThreadPlan>> = Mutex::new(None);
static RESULTS: Mutex<Vec<ThreadResult>> = Mutex::new(Vec::new());

/// Pose le plan appliqué par [`hook`] (et efface les résultats précédents).
pub fn install(plan: Option<ThreadPlan>) {
    *PLAN.lock().unwrap_or_else(|e| e.into_inner()) = plan;
    RESULTS.lock().unwrap_or_else(|e| e.into_inner()).clear();
}

/// Garde d'un plan posé par [`install_scoped`] : retire le plan (`install(None)`) à sa
/// destruction, y compris sur un chemin d'erreur (opérateur `?`) ou une panique.
#[derive(Debug)]
#[must_use = "le plan est retiré dès la destruction de la garde"]
pub struct PlanGuard(());

impl Drop for PlanGuard {
    fn drop(&mut self) {
        install(None);
    }
}

/// Pose `plan` comme [`install`] et rend une garde qui le retire à sa destruction. Lire
/// [`results`] AVANT de détruire la garde (le retrait efface aussi les résultats).
pub fn install_scoped(plan: ThreadPlan) -> PlanGuard {
    install(Some(plan));
    PlanGuard(())
}

/// Résultats des fils démarrés depuis [`install`].
pub fn results() -> Vec<ThreadResult> {
    RESULTS.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

/// Crochet `RealtimeConfig::on_thread_start` : applique le plan au fil appelant.
pub fn hook(name: &str) {
    let plan = PLAN.lock().unwrap_or_else(|e| e.into_inner()).clone();
    let Some(plan) = plan else {
        return;
    };
    let cpus = plan.pins.cpus_for(name);
    let mut errors = Vec::new();
    if !cpus.is_empty() {
        if let Err(e) = pin_current_thread(&cpus) {
            errors.push(e);
        }
    }
    if let Err(e) = set_priority(plan.priority) {
        errors.push(e);
    }
    if plan.high_qos {
        if let Err(e) = set_high_qos_thread() {
            errors.push(e);
        }
    }
    std::thread::yield_now();
    let r = ThreadResult {
        name: name.to_string(),
        cpus,
        errors,
        observed_cpu: current_cpu(),
    };
    RESULTS.lock().unwrap_or_else(|e| e.into_inner()).push(r);
}

/// Enregistrements `RelationProcessorCore` d'un tampon rendu par
/// `GetLogicalProcessorInformationEx` (lecture sans `unsafe`, testée sur un tampon fictif) :
/// classe d'efficacité et masques de groupe ; fils logiques numérotés `64 × groupe + bit`
/// (`usize_bytes` : taille d'un `KAFFINITY`, 8 en 64 bits).
pub fn parse_processor_cores(buf: &[u8], usize_bytes: usize) -> Vec<LogicalCpu> {
    let rd_u32 = |o: usize| -> Option<u32> {
        buf.get(o..o + 4)
            .map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    };
    let rd_u16 =
        |o: usize| -> Option<u16> { buf.get(o..o + 2).map(|b| u16::from_le_bytes([b[0], b[1]])) };
    let ga_size = usize_bytes + 8;
    let mut out = Vec::new();
    let mut off = 0usize;
    let mut core = 0usize;
    while let (Some(rel), Some(size)) = (rd_u32(off), rd_u32(off + 4)) {
        let size = size as usize;
        if size < 8 || off + size > buf.len() {
            break;
        }
        if rel == 0 {
            let class = u32::from(buf.get(off + 9).copied().unwrap_or(0));
            let groups = rd_u16(off + 30).unwrap_or(0) as usize;
            let mut rank = 0usize;
            for g in 0..groups {
                let base = off + 32 + g * ga_size;
                let Some(m) = buf.get(base..base + usize_bytes) else {
                    break;
                };
                let mut mask = 0u64;
                for (i, b) in m.iter().enumerate() {
                    mask |= u64::from(*b) << (8 * i);
                }
                let group = rd_u16(base + usize_bytes).unwrap_or(0) as usize;
                for bit in 0..64 {
                    if mask >> bit & 1 == 1 {
                        out.push(LogicalCpu {
                            id: group * 64 + bit,
                            class,
                            core,
                            smt_rank: rank,
                        });
                        rank += 1;
                    }
                }
            }
            core += 1;
        }
        off += size;
    }
    out.sort_by_key(|c| c.id);
    out
}

/// Valeurs lues dans `/sys/devices/system/cpu/cpuN` pour un fil logique.
#[derive(Clone, Debug, Default)]
pub struct SysfsCpu {
    /// Numéro N.
    pub id: usize,
    /// `cpu_capacity`.
    pub capacity: Option<u64>,
    /// `cpufreq/cpuinfo_max_freq` (kHz).
    pub max_khz: Option<u64>,
    /// Fils logiques du même cœur physique, N compris (`topology/core_cpus_list`, sinon
    /// `topology/thread_siblings_list`) ; `None` : illisible (le fil est alors son propre cœur).
    pub siblings: Option<Vec<usize>>,
}

/// Garde les fils logiques présents dans `online` (`/sys/devices/system/cpu/online`) ET dans
/// `allowed` (affinité du processus) ; une liste `None` (illisible) ne filtre pas. Un cœur hors
/// ligne ou hors du cpuset du processus ferait échouer l'épinglage (EINVAL) : il ne doit pas
/// entrer dans un plan.
pub fn restrict_sysfs(
    rows: Vec<SysfsCpu>,
    online: Option<&[usize]>,
    allowed: Option<&[usize]>,
) -> Vec<SysfsCpu> {
    rows.into_iter()
        .filter(|r| online.is_none_or(|o| o.contains(&r.id)))
        .filter(|r| allowed.is_none_or(|a| a.contains(&r.id)))
        .collect()
}

/// Topologie Linux / Android à partir des valeurs lues par fil logique. Classe : rang de la
/// capacité si tous l'annoncent, sinon de la fréquence maximale. Cœur physique : la liste des
/// frères SMT (`core_cpus_list`), identifiée par son plus petit élément ; rang SMT : ordre des
/// fils présents dans ce cœur. Le couple (`physical_package_id`, `core_id`) n'est PAS utilisé :
/// sur arm64 (Linux ≥ 6.0), le paquet vaut 0 partout et `core_id` repart de 0 dans chaque
/// grappe, ce qui confondrait des cœurs de grappes différentes en frères SMT.
pub fn topology_from_sysfs(rows: &[SysfsCpu]) -> Vec<LogicalCpu> {
    let by_cap = !rows.is_empty() && rows.iter().all(|r| r.capacity.is_some());
    let key = |r: &SysfsCpu| {
        if by_cap {
            r.capacity.unwrap_or(0)
        } else {
            r.max_khz.unwrap_or(0)
        }
    };
    let mut keys: Vec<u64> = rows.iter().map(key).collect();
    keys.sort_unstable();
    keys.dedup();
    let mut sorted: Vec<&SysfsCpu> = rows.iter().collect();
    sorted.sort_by_key(|r| r.id);
    // Identifiant du cœur physique : plus petit fil logique de la liste des frères (qui doit
    // contenir le fil lui-même ; sinon la liste est jugée incohérente et ignorée).
    let phys_of = |r: &SysfsCpu| -> usize {
        match &r.siblings {
            Some(s) if s.contains(&r.id) => s.iter().copied().min().unwrap_or(r.id),
            _ => r.id,
        }
    };
    let mut cores: Vec<usize> = Vec::new();
    let mut ranks: Vec<usize> = Vec::new();
    let mut out = Vec::new();
    for r in sorted {
        let phys = phys_of(r);
        let core = match cores.iter().position(|c| *c == phys) {
            Some(k) => k,
            None => {
                cores.push(phys);
                ranks.push(0);
                cores.len() - 1
            }
        };
        let rank = ranks[core];
        ranks[core] += 1;
        out.push(LogicalCpu {
            id: r.id,
            class: keys.iter().position(|k| *k == key(r)).unwrap_or(0) as u32,
            core,
            smt_rank: rank,
        });
    }
    out
}

#[cfg(windows)]
mod sys {
    use super::{parse_processor_cores, LogicalCpu, Priority};
    use std::ffi::c_void;

    type Handle = *mut c_void;

    #[repr(C)]
    struct PowerThrottlingState {
        version: u32,
        control_mask: u32,
        state_mask: u32,
    }

    /// `PROCESSOR_NUMBER`.
    #[repr(C)]
    #[derive(Default)]
    struct ProcessorNumber {
        group: u16,
        number: u8,
        reserved: u8,
    }

    /// `GROUP_AFFINITY`.
    #[repr(C)]
    struct GroupAffinity {
        mask: usize,
        group: u16,
        reserved: [u16; 3],
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn GetCurrentThread() -> Handle;
        fn GetCurrentProcess() -> Handle;
        fn SetThreadGroupAffinity(
            thread: Handle,
            affinity: *const GroupAffinity,
            previous: *mut GroupAffinity,
        ) -> i32;
        fn GetCurrentProcessorNumberEx(number: *mut ProcessorNumber);
        fn SetThreadPriority(thread: Handle, priority: i32) -> i32;
        fn SetThreadInformation(thread: Handle, class: i32, info: *const c_void, size: u32) -> i32;
        fn SetProcessInformation(
            process: Handle,
            class: i32,
            info: *const c_void,
            size: u32,
        ) -> i32;
        fn GetLogicalProcessorInformationEx(relation: i32, buf: *mut u8, len: *mut u32) -> i32;
        fn GetLastError() -> u32;
    }

    const THREAD_POWER_THROTTLING: i32 = 3;
    const PROCESS_POWER_THROTTLING: i32 = 4;
    const EXECUTION_SPEED: u32 = 1;

    pub fn topology() -> Option<Vec<LogicalCpu>> {
        let mut len = 0u32;
        // SAFETY : premier appel avec un tampon nul et une longueur 0 : la fonction n'écrit que
        // la longueur nécessaire dans `len` (variable locale) et rend FALSE.
        unsafe {
            GetLogicalProcessorInformationEx(0, std::ptr::null_mut(), &mut len);
        }
        if len == 0 || len > 1 << 24 {
            return None;
        }
        let mut buf = vec![0u8; len as usize];
        // SAFETY : `buf` compte `len` octets inscriptibles ; la fonction écrit au plus `len`
        // octets et met à jour `len` (variable locale).
        let ok = unsafe { GetLogicalProcessorInformationEx(0, buf.as_mut_ptr(), &mut len) };
        if ok == 0 {
            return None;
        }
        buf.truncate(len as usize);
        let v = parse_processor_cores(&buf, std::mem::size_of::<usize>());
        (!v.is_empty()).then_some(v)
    }

    /// Groupe de processeurs et masque d'une liste de fils logiques numérotés `64 × groupe +
    /// bit` (numérotation de [`parse_processor_cores`]) ; refus si la liste couvre plusieurs
    /// groupes (un fil Windows n'a d'affinité que dans un seul groupe).
    pub(super) fn group_mask(cpus: &[usize]) -> Result<(u16, usize), String> {
        let bits = 8 * std::mem::size_of::<usize>();
        let group = cpus.first().map_or(0, |c| c / 64);
        let mut mask = 0usize;
        for &c in cpus {
            if c / 64 != group {
                return Err(format!(
                    "cœurs {cpus:?} répartis sur plusieurs groupes de processeurs : non pris en charge"
                ));
            }
            let bit = c % 64;
            if bit >= bits {
                return Err(format!("cœur {c} hors du masque d'affinité ({bits} bits)"));
            }
            mask |= 1 << bit;
        }
        let group = u16::try_from(group).map_err(|_| format!("groupe de processeurs {group}"))?;
        Ok((group, mask))
    }

    pub fn pin(cpus: &[usize]) -> Result<(), String> {
        let (group, mask) = group_mask(cpus)?;
        let ga = GroupAffinity {
            mask,
            group,
            reserved: [0; 3],
        };
        // SAFETY : GetCurrentThread rend un pseudo-descripteur du fil appelant (sans fermeture) ;
        // `ga` est une structure locale `repr(C)` lue seulement ; l'affinité précédente n'est pas
        // demandée (pointeur nul, paramètre facultatif documenté).
        let ok = unsafe { SetThreadGroupAffinity(GetCurrentThread(), &ga, std::ptr::null_mut()) };
        if ok == 0 {
            // SAFETY : lecture du code d'erreur du fil appelant.
            let e = unsafe { GetLastError() };
            return Err(format!(
                "SetThreadGroupAffinity(groupe {group}, {mask:#x}) refusé (erreur {e})"
            ));
        }
        Ok(())
    }

    pub fn current_cpu() -> Option<usize> {
        let mut n = ProcessorNumber::default();
        // SAFETY : `n` est une structure locale `repr(C)` inscriptible de la taille attendue.
        unsafe { GetCurrentProcessorNumberEx(&mut n) };
        Some(64 * usize::from(n.group) + usize::from(n.number))
    }

    pub fn set_priority(p: Priority) -> Result<(), String> {
        let v = match p {
            Priority::Normal => 0,
            Priority::Above => 1,
            Priority::Highest => 2,
        };
        // SAFETY : pseudo-descripteur du fil appelant ; valeur de priorité documentée.
        let ok = unsafe { SetThreadPriority(GetCurrentThread(), v) };
        if ok == 0 {
            // SAFETY : lecture du code d'erreur du fil appelant.
            let e = unsafe { GetLastError() };
            return Err(format!("SetThreadPriority({v}) refusé (erreur {e})"));
        }
        Ok(())
    }

    fn high_qos_state() -> PowerThrottlingState {
        // Contrôle de la limitation d'exécution pris en main (ControlMask) et désactivé
        // (StateMask = 0) : qualité de service haute.
        PowerThrottlingState {
            version: 1,
            control_mask: EXECUTION_SPEED,
            state_mask: 0,
        }
    }

    pub fn high_qos_thread() -> Result<(), String> {
        let s = high_qos_state();
        // SAFETY : `s` est une structure locale `repr(C)` de la taille annoncée, lue seulement ;
        // pseudo-descripteur du fil appelant.
        let ok = unsafe {
            SetThreadInformation(
                GetCurrentThread(),
                THREAD_POWER_THROTTLING,
                std::ptr::from_ref(&s).cast(),
                std::mem::size_of::<PowerThrottlingState>() as u32,
            )
        };
        if ok == 0 {
            // SAFETY : lecture du code d'erreur du fil appelant.
            let e = unsafe { GetLastError() };
            return Err(format!(
                "SetThreadInformation(ThreadPowerThrottling) refusé (erreur {e})"
            ));
        }
        Ok(())
    }

    pub fn high_qos_process() -> Result<(), String> {
        let s = high_qos_state();
        // SAFETY : comme `high_qos_thread`, pour le pseudo-descripteur du processus courant.
        let ok = unsafe {
            SetProcessInformation(
                GetCurrentProcess(),
                PROCESS_POWER_THROTTLING,
                std::ptr::from_ref(&s).cast(),
                std::mem::size_of::<PowerThrottlingState>() as u32,
            )
        };
        if ok == 0 {
            // SAFETY : lecture du code d'erreur du fil appelant.
            let e = unsafe { GetLastError() };
            return Err(format!(
                "SetProcessInformation(ProcessPowerThrottling) refusé (erreur {e})"
            ));
        }
        Ok(())
    }
}

#[cfg(any(target_os = "linux", target_os = "android"))]
mod sys {
    use super::{
        parse_cpu_list, restrict_sysfs, topology_from_sysfs, LogicalCpu, Priority, SysfsCpu,
    };

    /// `cpu_set_t` de 1024 fils logiques (glibc, bionic 64 bits ; le noyau accepte toute taille
    /// suffisante).
    const WORDS: usize = 16;

    extern "C" {
        fn sched_setaffinity(pid: i32, size: usize, mask: *const u64) -> i32;
        fn sched_getaffinity(pid: i32, size: usize, mask: *mut u64) -> i32;
        fn sched_getcpu() -> i32;
    }

    fn read_u64(p: &str) -> Option<u64> {
        std::fs::read_to_string(p).ok()?.trim().parse().ok()
    }

    fn read_list(p: &str) -> Option<Vec<usize>> {
        parse_cpu_list(std::fs::read_to_string(p).ok()?.trim()).ok()
    }

    /// Fils logiques de l'affinité du processus (`sched_getaffinity(0)`) ; `None` : refus.
    fn allowed_cpus() -> Option<Vec<usize>> {
        let mut set = [0u64; WORDS];
        // SAFETY : `set` est un tableau local inscriptible de la taille annoncée ; pid 0 : le fil
        // appelant (qui hérite de l'affinité du processus tant qu'il n'est pas épinglé).
        let r = unsafe { sched_getaffinity(0, std::mem::size_of_val(&set), set.as_mut_ptr()) };
        if r != 0 {
            return None;
        }
        let v: Vec<usize> = (0..64 * WORDS)
            .filter(|&c| set[c / 64] >> (c % 64) & 1 == 1)
            .collect();
        (!v.is_empty()).then_some(v)
    }

    pub fn topology() -> Option<Vec<LogicalCpu>> {
        let mut rows = Vec::new();
        for e in std::fs::read_dir("/sys/devices/system/cpu").ok()?.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            let Some(id) = name
                .strip_prefix("cpu")
                .and_then(|s| s.parse::<usize>().ok())
            else {
                continue;
            };
            let b = format!("/sys/devices/system/cpu/cpu{id}");
            rows.push(SysfsCpu {
                id,
                capacity: read_u64(&format!("{b}/cpu_capacity")),
                max_khz: read_u64(&format!("{b}/cpufreq/cpuinfo_max_freq")),
                siblings: read_list(&format!("{b}/topology/core_cpus_list"))
                    .or_else(|| read_list(&format!("{b}/topology/thread_siblings_list"))),
            });
        }
        let online = read_list("/sys/devices/system/cpu/online");
        let allowed = allowed_cpus();
        let rows = restrict_sysfs(rows, online.as_deref(), allowed.as_deref());
        (!rows.is_empty()).then(|| topology_from_sysfs(&rows))
    }

    pub fn pin(cpus: &[usize]) -> Result<(), String> {
        let mut set = [0u64; WORDS];
        for &c in cpus {
            if c >= 64 * WORDS {
                return Err(format!("cœur {c} hors du masque ({} fils)", 64 * WORDS));
            }
            set[c / 64] |= 1 << (c % 64);
        }
        // SAFETY : `set` est un tableau local de `WORDS` mots entièrement initialisé ;
        // sched_setaffinity(0, …) ne vise que le fil appelant et ne lit que la taille annoncée.
        let r = unsafe { sched_setaffinity(0, std::mem::size_of_val(&set), set.as_ptr()) };
        if r != 0 {
            return Err(format!(
                "sched_setaffinity({cpus:?}) refusé : {}",
                std::io::Error::last_os_error()
            ));
        }
        Ok(())
    }

    pub fn current_cpu() -> Option<usize> {
        // SAFETY : aucun argument ; rend -1 en cas d'erreur.
        let c = unsafe { sched_getcpu() };
        usize::try_from(c).ok()
    }

    pub fn set_priority(p: Priority) -> Result<(), String> {
        Err(format!(
            "priorité {p:?} non réglée sur cette plateforme (privilèges requis) : fil inchangé"
        ))
    }

    pub fn high_qos_thread() -> Result<(), String> {
        Err("qualité de service : sans objet sur cette plateforme".into())
    }

    pub fn high_qos_process() -> Result<(), String> {
        high_qos_thread()
    }
}

#[cfg(not(any(windows, target_os = "linux", target_os = "android")))]
mod sys {
    use super::{LogicalCpu, Priority};

    pub fn topology() -> Option<Vec<LogicalCpu>> {
        None
    }

    pub fn pin(cpus: &[usize]) -> Result<(), String> {
        Err(format!(
            "épinglage sur {cpus:?} non disponible sur cette plateforme"
        ))
    }

    pub fn current_cpu() -> Option<usize> {
        None
    }

    pub fn set_priority(p: Priority) -> Result<(), String> {
        Err(format!(
            "priorité {p:?} non disponible sur cette plateforme"
        ))
    }

    pub fn high_qos_thread() -> Result<(), String> {
        Err("qualité de service : non disponible sur cette plateforme".into())
    }

    pub fn high_qos_process() -> Result<(), String> {
        high_qos_thread()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Machine fictive : `p` cœurs P à deux fils SMT (classe 1), `e` cœurs E (classe 0), numérotés
    /// comme Windows sur un processeur hybride Intel (P d'abord, frères SMT voisins).
    fn hybrid(p: usize, e: usize) -> Vec<LogicalCpu> {
        let mut v = Vec::new();
        for k in 0..p {
            for r in 0..2 {
                v.push(LogicalCpu {
                    id: 2 * k + r,
                    class: 1,
                    core: k,
                    smt_rank: r,
                });
            }
        }
        for k in 0..e {
            v.push(LogicalCpu {
                id: 2 * p + k,
                class: 0,
                core: p + k,
                smt_rank: 0,
            });
        }
        v
    }

    #[test]
    fn cpu_lists_parse_and_reject() {
        assert_eq!(parse_cpu_list("0,2,4-6").unwrap(), vec![0, 2, 4, 5, 6]);
        assert_eq!(parse_cpu_list(" 7 ").unwrap(), vec![7]);
        assert!(parse_cpu_list("1,,2").is_err());
        assert!(parse_cpu_list("3-1").is_err());
        assert!(parse_cpu_list("a").is_err());
        assert!(parse_cpu_list("1,1").is_err());
        assert_eq!(Policy::parse("p-cores").unwrap(), Policy::PCores);
        assert!(Policy::parse("tous").is_err());
        assert_eq!(Priority::parse("above").unwrap(), Priority::Above);
    }

    #[test]
    fn p_cores_policy_gives_one_physical_core_per_thread() {
        // 8 P (fils 0..15) + 16 E (16..31) : 2 fronts, 1 étalonnage, 2 LDPC sur 5 cœurs P
        // distincts, jamais un frère SMT.
        let t = hybrid(8, 16);
        let p = plan_policy(Policy::PCores, &t, 2, 2);
        assert_eq!(p.front, vec![0, 2]);
        assert_eq!(p.calib, vec![4]);
        assert_eq!(p.ldpc, vec![6, 8]);
        assert!(!plan_shares_cpus(&p));
        assert_eq!(p.cpus_for("vq-ff1-front-1"), vec![2]);
        assert_eq!(p.cpus_for("vq-ff1-etalonnage"), vec![4]);
        assert_eq!(p.cpus_for("vq-ff1-ldpc-0"), vec![6]);
        assert!(p.cpus_for("autre").is_empty());
        // Peu de cœurs P : les frères SMT viennent ensuite, puis la liste est reprise.
        let t = hybrid(2, 4);
        let p = plan_policy(Policy::PCores, &t, 3, 2);
        assert_eq!(p.front, vec![0, 2, 1]);
        assert_eq!(p.calib, vec![3]);
        assert_eq!(p.ldpc, vec![0, 2]);
        assert!(plan_shares_cpus(&p));
        // E : la classe la plus lente.
        let p = plan_policy(Policy::ECores, &hybrid(2, 4), 2, 1);
        assert_eq!(p.front, vec![4, 5]);
        // Ensemble : chaque fil reçoit tous les fils logiques P.
        // Les plus rapides toutes classes confondues : cœurs P physiques, puis cœurs E, puis
        // frères SMT ; identique à `p-cores` tant que les cœurs P suffisent.
        let p = plan_policy(Policy::Fastest, &hybrid(2, 4), 2, 2);
        assert_eq!(
            (p.front, p.calib, p.ldpc),
            (vec![0, 2], vec![4], vec![5, 6])
        );
        assert_eq!(
            plan_policy(Policy::Fastest, &hybrid(8, 16), 2, 2),
            plan_policy(Policy::PCores, &hybrid(8, 16), 2, 2)
        );
        assert_eq!(Policy::parse("fastest").unwrap(), Policy::Fastest);
        let p = plan_policy(Policy::PCoresSet, &hybrid(2, 4), 2, 2);
        assert_eq!(p.cpus_for("vq-ff1-ldpc-1"), vec![0, 1, 2, 3]);
        // Machine homogène sans SMT : tous les cœurs sont « P ».
        let homo: Vec<LogicalCpu> = (0..4)
            .map(|i| LogicalCpu {
                id: i,
                class: 0,
                core: i,
                smt_rank: 0,
            })
            .collect();
        assert_eq!(plan_policy(Policy::PCores, &homo, 2, 1).front, vec![0, 1]);
        assert_eq!(plan_policy(Policy::None, &homo, 2, 1), StagePins::default());
        assert_eq!(plan_policy(Policy::PCores, &[], 2, 1), StagePins::default());
    }

    #[test]
    fn processor_core_records_are_parsed() {
        // Deux enregistrements RelationProcessorCore (64 bits) : cœur SMT de classe 1 (fils 0 et
        // 1), cœur de classe 0 (fil 2) ; un enregistrement d'une autre relation est sauté.
        let rec = |class: u8, mask: u64| -> Vec<u8> {
            let mut b = vec![0u8; 48];
            b[0..4].copy_from_slice(&0u32.to_le_bytes());
            b[4..8].copy_from_slice(&48u32.to_le_bytes());
            b[8] = u8::from(mask.count_ones() > 1);
            b[9] = class;
            b[30..32].copy_from_slice(&1u16.to_le_bytes());
            b[32..40].copy_from_slice(&mask.to_le_bytes());
            b
        };
        let mut buf = rec(1, 0b11);
        let mut other = vec![0u8; 24];
        other[0..4].copy_from_slice(&2u32.to_le_bytes());
        other[4..8].copy_from_slice(&24u32.to_le_bytes());
        buf.extend(other);
        buf.extend(rec(0, 0b100));
        let v = parse_processor_cores(&buf, 8);
        assert_eq!(v.len(), 3);
        assert_eq!(
            (v[0].id, v[0].class, v[0].core, v[0].smt_rank),
            (0, 1, 0, 0)
        );
        assert_eq!((v[1].id, v[1].smt_rank), (1, 1));
        assert_eq!((v[2].id, v[2].class, v[2].core), (2, 0, 1));
        // Tampon tronqué : rien d'inventé.
        assert!(parse_processor_cores(&buf[..20], 8).is_empty());
    }

    #[test]
    fn sysfs_rows_give_classes_and_smt_ranks() {
        // Disposition de type téléphone (sans SMT) : 4 petits, 3 moyens, 1 grand ; chaque fil
        // logique est seul dans son cœur (`core_cpus_list` = lui-même).
        let row = |id: usize, capacity: Option<u64>, khz: u64, siblings: Vec<usize>| SysfsCpu {
            id,
            capacity,
            max_khz: Some(khz),
            siblings: Some(siblings),
        };
        let rows: Vec<SysfsCpu> = (0..8usize)
            .map(|i| {
                let cap = match i {
                    0..=3 => 250,
                    4..=6 => 620,
                    _ => 1024,
                };
                row(i, Some(cap), 2_000_000, vec![i])
            })
            .collect();
        let t = topology_from_sysfs(&rows);
        assert_eq!(t[0].class, 0);
        assert_eq!(t[5].class, 1);
        assert_eq!(t[7].class, 2);
        assert!(t.iter().all(|c| c.smt_rank == 0));
        assert_eq!(plan_policy(Policy::PCores, &t, 1, 1).front, vec![7]);
        // Un seul cœur « prime » : `p-cores` partage ce cœur entre les fils, `fastest` prend
        // ensuite les cœurs moyens puis les petits.
        let p = plan_policy(Policy::PCores, &t, 2, 2);
        assert!(plan_shares_cpus(&p));
        let p = plan_policy(Policy::Fastest, &t, 2, 2);
        assert_eq!(
            (&p.front, &p.calib, &p.ldpc),
            (&vec![7, 4], &vec![5], &vec![6, 0])
        );
        assert!(!plan_shares_cpus(&p));
        // SMT : deux fils logiques du même cœur physique (liste des frères « 0-1 »).
        let rows = vec![
            row(0, None, 5_000_000, vec![0, 1]),
            row(1, None, 5_000_000, vec![0, 1]),
            row(2, None, 3_000_000, vec![2]),
        ];
        let t = topology_from_sysfs(&rows);
        assert_eq!((t[1].core, t[1].smt_rank, t[1].class), (0, 1, 1));
        assert_eq!((t[2].core, t[2].smt_rank, t[2].class), (1, 0, 0));
        // Liste illisible ou incohérente (ne contient pas le fil) : le fil est son propre cœur.
        let rows = vec![
            SysfsCpu {
                siblings: None,
                ..row(0, None, 1, vec![])
            },
            row(1, None, 1, vec![0]),
        ];
        let t = topology_from_sysfs(&rows);
        assert_eq!((t[0].smt_rank, t[1].smt_rank), (0, 0));
        assert_ne!(t[0].core, t[1].core);
    }

    #[test]
    fn arm64_clusters_with_repeated_core_ids_are_not_smt_siblings() {
        // Grappes de type Exynos 2400 : 4 petits (0-3), 5 moyens (4-8), 1 « prime » (9). Sur
        // arm64 (Linux >= 6.0), `core_id` repart de 0 dans chaque grappe et le paquet vaut 0 :
        // seule `core_cpus_list` (un fil par cœur) dit qu'il n'y a pas de SMT. L'ancienne
        // lecture par (paquet, core_id) faisait des fils 4-8 et 9 des « frères SMT » de 0-3 et
        // mettait les petits cœurs avant le cœur « prime » dans `fastest`.
        let rows: Vec<SysfsCpu> = (0..10usize)
            .map(|i| SysfsCpu {
                id: i,
                capacity: Some(match i {
                    0..=3 => 280,
                    4..=8 => 750,
                    _ => 1024,
                }),
                max_khz: None,
                siblings: Some(vec![i]),
            })
            .collect();
        let t = topology_from_sysfs(&rows);
        assert!(t.iter().all(|c| c.smt_rank == 0), "{t:?}");
        let mut cores: Vec<usize> = t.iter().map(|c| c.core).collect();
        cores.dedup();
        assert_eq!(cores.len(), 10);
        let p = plan_policy(Policy::Fastest, &t, 3, 2);
        assert_eq!(
            (&p.front, &p.calib, &p.ldpc),
            (&vec![9, 4, 5], &vec![6], &vec![7, 8])
        );
        assert!(!plan_shares_cpus(&p));
        // Cœur 9 hors de l'affinité du processus, cœur 5 hors ligne : ni l'un ni l'autre dans
        // le plan (l'épinglage échouerait avec EINVAL).
        let online: Vec<usize> = (0..10).filter(|&c| c != 5).collect();
        let allowed: Vec<usize> = (0..9).collect();
        let kept = restrict_sysfs(rows.clone(), Some(&online), Some(&allowed));
        assert_eq!(
            kept.iter().map(|r| r.id).collect::<Vec<_>>(),
            vec![0, 1, 2, 3, 4, 6, 7, 8]
        );
        let p = plan_policy(Policy::Fastest, &topology_from_sysfs(&kept), 2, 1);
        assert_eq!(
            (&p.front, &p.calib, &p.ldpc),
            (&vec![4, 6], &vec![7], &vec![8])
        );
        // Listes illisibles : aucun filtre.
        assert_eq!(restrict_sysfs(rows, None, None).len(), 10);
    }

    #[cfg(windows)]
    #[test]
    fn windows_group_masks_stay_in_one_group() {
        assert_eq!(sys::group_mask(&[0, 2]).unwrap(), (0, 0b101));
        assert_eq!(sys::group_mask(&[64, 65]).unwrap(), (1, 0b11));
        assert!(sys::group_mask(&[3, 64]).is_err());
    }

    #[test]
    fn pinning_on_the_current_core_is_honoured_and_reported() {
        // Ne dépend pas du nombre de cœurs : on épingle un fil neuf sur le cœur où il tourne.
        // Sur une plateforme sans épinglage, l'échec doit être signalé (jamais simulé).
        std::thread::spawn(|| {
            let Some(c) = current_cpu() else {
                // Plateforme sans lecture du cœur courant : rien à contrôler.
                return;
            };
            pin_current_thread(&[c]).unwrap();
            for _ in 0..50 {
                std::thread::yield_now();
                assert_eq!(current_cpu(), Some(c));
            }
            assert!(pin_current_thread(&[]).is_err());
        })
        .join()
        .unwrap();
        // Le crochet applique le plan au fil nommé et rend compte.
        let c0 = std::thread::spawn(current_cpu).join().unwrap();
        if let Some(c) = c0 {
            install(Some(ThreadPlan {
                pins: StagePins {
                    front: vec![c],
                    ..StagePins::default()
                },
                priority: Priority::Normal,
                high_qos: false,
            }));
            std::thread::Builder::new()
                .name("vq-ff1-front-0".into())
                .spawn(|| hook("vq-ff1-front-0"))
                .unwrap()
                .join()
                .unwrap();
            let r = results();
            install(None);
            assert_eq!(r.len(), 1);
            assert_eq!(r[0].cpus, vec![c]);
            assert!(r[0].errors.is_empty(), "{:?}", r[0].errors);
            assert_eq!(r[0].observed_cpu, Some(c));
        }
    }
}
