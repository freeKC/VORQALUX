//! Commande `stages` : coût PAR ÉTAGE de la chaîne de réception FF1 sur les images d'un jeu
//! `vqlab-capture-1`, sur UN fil (épinglé sur Android et Linux, non épinglé sous Windows), pour
//! un ou deux RÉGLAGES DU FRONT mesurés côte à côte, en alternance à chaque répétition :
//!
//! - `complet` : détection complète des marqueurs à chaque image, recalage à chaque image
//!   (réglage par défaut du récepteur, celui de `vorqalux-lab fast-decode` hors ligne) ;
//! - `suivi_nN` : suivi des marqueurs par région et recalage amorti une image démodulée sur N
//!   (`FrontOptions { tracking: TrackingOptions::enabled(), register_every: N }`, lot L8a, réglage
//!   du pipeline temps réel ; N = `DEFAULT_REGISTER_EVERY` = 2 par défaut, `--register-every`).
//!
//! La chaîne mesurée est celle de `vorqalux-lab fast-decode` : `Ff1Receiver::push_frame` sur chaque
//! image (mêmes champs `index`, horodatage, images perdues), puis `flush` en fin de jeu. Tout le
//! parallélisme interne de `vq-fast` (règles, recalage, lots LDPC par `rayon`) est confiné dans
//! un pool `rayon` d'UN fil, lui-même épinglé : les temps sont ceux d'un cœur. Le chemin à
//! plusieurs fils du temps réel (`Ff1Realtime` : copie de l'image, files, mémoire LDPC gardée,
//! plafond d'itérations) est mesuré par la commande `realtime`.
//!
//! Étages (ms, horloge murale du fil) :
//! - par image, relevés par le front (`Ff1FrameOutput::times`) : marqueurs (détection complète
//!   ou suivi, et homographie ; l'image qui amorce et les tentatives de RÉAMORÇAGE, dont le coût
//!   d'amorçage tombe dans l'étage « marqueurs », sont publiées à part), bandeaux, règles,
//!   recalage, échantillonnage, égalisation ;
//! - par état, relevés par le décodeur (`StateReport`) : étalonnage, π⁻¹ et débrouillage, LDPC
//!   (mur, itérations réelles) ;
//! - assemblage, combinaison et divers : PAR DIFFÉRENCE (`push_frame` − étages du front −
//!   décodage des états clos par l'image) ; à lire comme un majorant de l'assemblage ;
//! - lecture du plan (hors chaîne : sur le téléphone, la caméra fournit l'image).
//!
//! Option `--neighbor-eq non|oui|les-deux` (EXPÉRIMENTAL, lot L8c) : chaque réglage du front
//! est mesuré sans (`non`, défaut), avec (`oui`, suffixe `_egal`) ou sans PUIS avec
//! (`les-deux`) l'égaliseur à voisinage aveugle avant l'étalonnage (`vq_fast::ff1::neighbor`) ;
//! étage par état « égaliseur à voisinage », COMPRIS dans « étalonnage »
//! (`StateReport::neighbor_ms`). Les empreintes d'un réglage `_egal` servent à l'identité PC /
//! téléphone de l'égaliseur.
//!
//! Option `--skip-policy non|oui|les-deux` (ACC-02) : chaque réglage est mesuré sans (`non`),
//! avec (`oui`, suffixe `_saut`) ou sans PUIS avec (`les-deux`) la politique de saut d'une
//! session mêlée (`Ff1ReceiverConfig::skip_policy`, active en temps réel, coupée hors ligne) ;
//! récepteur neuf à chaque répétition, la politique repart donc de zéro à chaque passage de
//! l'extrait. Option absente : réglages et sorties inchangés (politique coupée, comme
//! `fast-decode`). Option présente (même `non`) : chaque réglage publie en plus
//! `par_seconde_de_flux` (sommes MESURÉES des étages, ramenées à la durée de l'extrait selon
//! ses horodatages : valable avec et sans saut, contrairement à la charge CALCULÉE à 15 ou
//! 20 états/s sur les moyennes par état) et `par_type` (états décodés, sautés par la politique,
//! écartés, blocs, itérations LDPC, étalonnage et LDPC par type).
//!
//! Option `--detect-iso` : détection complète des marqueurs mesurée À PART sur chaque image
//! (`Locator::detect`), sans effet sur la réception (une fois par image, au premier réglage).
//!
//! Empreintes, par réglage (identité du calcul entre PC et téléphone) :
//! - `empreinte_decodage` : SHA-256 de (compteur, époque, blocs affichés, décodés, pertes par
//!   cause) de chaque état et de (rang, charge) de chaque bloc décodé, SANS les itérations :
//!   même décodage ;
//! - `empreinte_blocs` : SHA-256 de (compteur, époque, rang, itérations, charge) de chaque bloc
//!   décodé : identité au bit près (un écart d'un ulp dans une fonction de libm entre bionic et le
//!   CRT Windows peut changer une itération sans changer le décodage) ;
//! - `empreinte_etats` : SHA-256 des lignes « compteur,époque,blocs,décodés, non
//!   convergents,CRC faux,effacés,en-tête rejeté,itérations moyennes (2 décimales),
//!   itérations max » : recalculable depuis le `etats.csv` de `fast-decode` (commande `compare`).

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Barrier};
use std::time::Instant;

use serde_json::{json, Value};
use vq_fast::ff1::front::TypeDropCause;
use vq_fast::ff1::realtime::DEFAULT_REGISTER_EVERY;
use vq_fast::ff1::{
    Ff1CodeSet, Ff1Receiver, Ff1ReceiverConfig, Ff1Type, NeighborEqConfig, StateDecoded,
    TrackingOptions,
};
use vq_fast::front::{FrameInput, Locator, Sensor};

use crate::capture::{read_meta, read_records, Luma, Meta, Record};
use crate::sys::{self, Affinity, Topology};
use crate::util::{ms_since, Fingerprint, Range, Summary};

/// Détection des marqueurs utilisée par le récepteur.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MarkerMode {
    /// Détection complète à chaque image.
    Complet,
    /// Suivi par région (ADR 0012 D6, lot L8a).
    Suivi,
}

/// Réglage du front mesuré.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RxSetting {
    /// Nom (`complet`, `suivi_n2`…).
    pub name: String,
    /// Détection des marqueurs.
    pub markers: MarkerMode,
    /// Recalage une image démodulée sur N.
    pub register_every: u32,
    /// Égaliseur à voisinage avant l'étalonnage (EXPÉRIMENTAL, lot L8c) : `None` coupé.
    pub neighbor_eq: Option<NeighborEqConfig>,
    /// Politique de saut d'une session mêlée (ACC-02) : coupée par défaut, comme hors ligne.
    pub skip_policy: bool,
}

impl RxSetting {
    /// Réglages demandés par `--markers complet|suivi|les-deux` et `--register-every N` (N ne
    /// s'applique qu'au suivi ; `complet` garde le recalage à chaque image du mode hors ligne).
    pub fn parse(markers: &str, register_every: Option<u32>) -> Result<Vec<RxSetting>, String> {
        let n = register_every.unwrap_or(DEFAULT_REGISTER_EVERY).max(1);
        let complet = RxSetting {
            name: "complet".into(),
            markers: MarkerMode::Complet,
            register_every: 1,
            neighbor_eq: None,
            skip_policy: false,
        };
        let suivi = RxSetting {
            name: format!("suivi_n{n}"),
            markers: MarkerMode::Suivi,
            register_every: n,
            neighbor_eq: None,
            skip_policy: false,
        };
        match markers {
            "complet" => Ok(vec![complet]),
            "suivi" => Ok(vec![suivi]),
            "les-deux" => Ok(vec![complet, suivi]),
            o => Err(format!("--markers « {o} » : complet, suivi ou les-deux")),
        }
    }

    /// Réglages `v` déclinés selon `mode`, liste séparée par des virgules de : `non` (sans
    /// égaliseur à voisinage), `oui` (avec, réglages par défaut, suffixe `_egal`), `les-deux`
    /// (= `non,oui`), `oui:SPEC` (variante moins chère, `NeighborEqConfig::from_spec`, par
    /// exemple `oui:f32:k2`, suffixe `_egal_f32_k2`). Chaque réglage du front est suivi de ses
    /// déclinaisons, dans l'ordre de la liste.
    pub fn with_neighbor_eq(v: Vec<RxSetting>, mode: &str) -> Result<Vec<RxSetting>, String> {
        let mut eqs: Vec<(String, Option<NeighborEqConfig>)> = Vec::new();
        for item in mode.split(',') {
            match item {
                "non" => eqs.push((String::new(), None)),
                "oui" => eqs.push(("_egal".into(), Some(NeighborEqConfig::default()))),
                "les-deux" => {
                    eqs.push((String::new(), None));
                    eqs.push(("_egal".into(), Some(NeighborEqConfig::default())));
                }
                o => match o.strip_prefix("oui:") {
                    Some(spec) => {
                        let c = NeighborEqConfig::from_spec(spec)
                            .map_err(|e| format!("--neighbor-eq « {o} » : {e}"))?;
                        eqs.push((format!("_egal_{}", spec.replace(':', "_")), Some(c)));
                    }
                    None => {
                        return Err(format!(
                            "--neighbor-eq « {o} » : non, oui, les-deux ou oui:SPEC (zRXxRY, wN, kN, f32)"
                        ))
                    }
                },
            }
        }
        Ok(v.iter()
            .flat_map(|s| {
                eqs.iter().map(move |(suffix, c)| RxSetting {
                    name: format!("{}{suffix}", s.name),
                    neighbor_eq: *c,
                    ..s.clone()
                })
            })
            .collect())
    }

    /// Réglages `v` déclinés selon `mode` : `non` (inchangés), `oui` (politique de saut active,
    /// suffixe `_saut`), `les-deux` (chaque réglage suivi de sa déclinaison `_saut`).
    pub fn with_skip_policy(v: Vec<RxSetting>, mode: &str) -> Result<Vec<RxSetting>, String> {
        let variants: &[bool] = match mode {
            "non" => &[false],
            "oui" => &[true],
            "les-deux" => &[false, true],
            o => return Err(format!("--skip-policy « {o} » : non, oui ou les-deux")),
        };
        Ok(v.iter()
            .flat_map(|s| {
                variants.iter().map(move |&on| RxSetting {
                    name: if on {
                        format!("{}_saut", s.name)
                    } else {
                        s.name.clone()
                    },
                    skip_policy: on,
                    ..s.clone()
                })
            })
            .collect())
    }

    /// Réglages de l'égaliseur en clair (`null` s'il est coupé).
    fn neighbor_json(&self) -> Value {
        match self.neighbor_eq {
            None => Value::Null,
            Some(c) => json!({
                "zones": [c.rx, c.ry], "fenetre": c.window,
                "apprentissage_un_etat_sur": c.learn_every, "application_f32": c.apply_f32,
            }),
        }
    }

    fn markers_name(&self) -> &'static str {
        match self.markers {
            MarkerMode::Complet => "complet",
            MarkerMode::Suivi => "suivi",
        }
    }
}

/// Configuration du récepteur pour un réglage.
pub fn receiver_config(s: &RxSetting, codes: Ff1CodeSet) -> Ff1ReceiverConfig {
    let mut cfg = Ff1ReceiverConfig {
        codes,
        ..Ff1ReceiverConfig::default()
    };
    if s.markers == MarkerMode::Suivi {
        cfg.front.tracking = TrackingOptions::enabled();
    }
    cfg.front.register_every = s.register_every.max(1);
    cfg.neighbor_eq = s.neighbor_eq;
    cfg.skip_policy = s.skip_policy;
    cfg
}

/// Réglages de la commande.
#[derive(Clone, Debug)]
pub struct StagesOpts {
    /// Jeu de capture.
    pub capture: PathBuf,
    /// Plage d'images.
    pub frames: Option<Range>,
    /// Affinité.
    pub affinity: Affinity,
    /// Répétitions de toute la plage (récepteur neuf à chaque fois, réglages en alternance).
    pub repeat: usize,
    /// Copies simultanées (une par cœur de l'affinité) : coût sous contention.
    pub copies: usize,
    /// Réglages du front mesurés côte à côte.
    pub settings: Vec<RxSetting>,
    /// Détection complète isolée en plus.
    pub detect_iso: bool,
    /// Budget de temps (s) : plus de nouvelle répétition au-delà (au moins une).
    pub budget_s: f64,
    /// Codes expérimentaux admis.
    pub experimental: bool,
    /// Images chargées en mémoire avant la mesure (sinon relues à chaque répétition).
    pub preload: bool,
    /// Rapport par type et par seconde de flux (option `--skip-policy` donnée, ACC-02).
    pub type_report: bool,
}

/// Ligne par image.
#[derive(Clone, Debug, Default)]
struct FrameRow {
    rank: u64,
    repeat: usize,
    read_ms: f64,
    detect_iso_ms: Option<f64>,
    stages: [f64; 6],
    push_ms: f64,
    decode_ms: f64,
    rest_ms: f64,
    bootstrap: bool,
    rebootstrap: bool,
    tracked: bool,
    locked: bool,
    banners: usize,
    observed: usize,
    closed: usize,
    cpu: Option<usize>,
}

impl FrameRow {
    /// Image ordinaire (ni amorçage, ni tentative de réamorçage).
    fn normal(&self) -> bool {
        !self.bootstrap && !self.rebootstrap
    }
}

/// Ligne par état.
#[derive(Clone, Debug, Default)]
struct StateRow {
    repeat: usize,
    counter: u32,
    epoch: u32,
    frames: usize,
    blocks: usize,
    decoded: usize,
    iterations: u64,
    iterations_max: u32,
    calib_ms: f64,
    neighbor_ms: f64,
    deint_ms: f64,
    ldpc_ms: f64,
    at_flush: bool,
    /// Type de l'état (`c2:3`…), lu dans la session portée par l'état.
    kind: String,
}

/// État écarté avant démodulation en raison de son type (une ligne par image qui le montre).
#[derive(Clone, Debug)]
struct DropRow {
    repeat: usize,
    pos: u64,
    kind: String,
    skipped: bool,
}

/// Bilan de la politique de saut d'un type à la fin d'une répétition.
#[derive(Clone, Debug)]
struct PolicyRow {
    repeat: usize,
    kind: String,
    skipped: u64,
    level: u32,
}

/// Ligne d'état servant à l'empreinte `empreinte_etats` (même texte que celui recalculé
/// depuis `etats.csv` par `compare`).
#[allow(clippy::too_many_arguments)]
pub fn state_line(
    counter: &str,
    epoch: &str,
    blocks: &str,
    decoded: &str,
    nc: &str,
    crc: &str,
    erased: &str,
    rejected: &str,
    iter_mean: &str,
    iter_max: &str,
) -> String {
    format!("{counter},{epoch},{blocks},{decoded},{nc},{crc},{erased},{rejected},{iter_mean},{iter_max}\n")
}

/// Ligne d'état d'un état décodé.
pub fn state_line_of(st: &StateDecoded) -> String {
    let r = &st.report;
    let tried = r.blocks.saturating_sub(r.lost_erased).max(1);
    state_line(
        &r.counter.to_string(),
        &r.epoch.to_string(),
        &r.blocks.to_string(),
        &r.decoded.to_string(),
        &r.lost_not_converged.to_string(),
        &r.lost_crc.to_string(),
        &r.lost_erased.to_string(),
        &r.rejected_header.to_string(),
        &format!("{:.2}", r.iterations as f64 / tried as f64),
        &r.iterations_max.to_string(),
    )
}

/// Résultat d'une répétition d'un réglage.
#[derive(Clone, Debug, Default)]
struct RepeatOutcome {
    states: usize,
    blocks_shown: u64,
    blocks_decoded: u64,
    fp_blocks: String,
    fp_states: String,
    fp_decode: String,
    states_text: String,
    wall_ms: f64,
}

/// Mesures d'un réglage dans une copie.
#[derive(Clone, Debug, Default)]
struct SettingResult {
    frames: Vec<FrameRow>,
    states: Vec<StateRow>,
    repeats: Vec<RepeatOutcome>,
    /// États écartés en raison de leur type (rapport par type seulement).
    drops: Vec<DropRow>,
    /// Bilan de la politique de saut par type et par répétition (politique active seulement).
    policy: Vec<PolicyRow>,
}

/// Résultat d'une copie.
#[derive(Clone, Debug, Default)]
struct CopyResult {
    cpu: Option<usize>,
    pin: Option<Result<(), String>>,
    per_setting: Vec<SettingResult>,
    cpu_mismatch: u64,
}

enum Frames {
    Loaded(Vec<Vec<u8>>),
    Stream(PathBuf, Meta),
}

/// Empreintes en cours d'une répétition.
#[derive(Default)]
struct Prints {
    blocks: Fingerprint,
    decode: Fingerprint,
}

fn note_state(
    st: &StateDecoded,
    repeat: usize,
    at_flush: bool,
    fp: &mut Prints,
    out: &mut RepeatOutcome,
    rows: &mut Vec<StateRow>,
) {
    let r = &st.report;
    out.states += 1;
    out.blocks_shown += r.blocks as u64;
    out.blocks_decoded += st.blocks.len() as u64;
    for v in [
        u64::from(r.counter),
        u64::from(r.epoch),
        r.blocks as u64,
        r.decoded as u64,
        r.lost_not_converged as u64,
        r.lost_crc as u64,
        r.lost_erased as u64,
        r.rejected_header as u64,
    ] {
        fp.decode.add_u64(v);
    }
    for b in &st.blocks {
        fp.blocks.add_u64(u64::from(r.counter));
        fp.blocks.add_u64(u64::from(r.epoch));
        fp.blocks.add_u64(b.index as u64);
        fp.blocks.add_u64(u64::from(b.iterations));
        fp.blocks.add(&b.payload);
        fp.decode.add_u64(b.index as u64);
        fp.decode.add(&b.payload);
    }
    out.states_text.push_str(&state_line_of(st));
    rows.push(StateRow {
        repeat,
        counter: r.counter,
        epoch: r.epoch,
        frames: r.frames,
        blocks: r.blocks,
        decoded: r.decoded,
        iterations: r.iterations,
        iterations_max: r.iterations_max,
        calib_ms: r.calib_ms,
        neighbor_ms: r.neighbor_ms,
        deint_ms: r.deinterleave_ms,
        ldpc_ms: r.decode_ms,
        at_flush,
        kind: st.session.kind().to_string(),
    });
}

/// Ajoute `k` à `v` s'il n'y est pas (types vus pendant une répétition).
fn note_kind(v: &mut Vec<Ff1Type>, k: Ff1Type) {
    if !v.contains(&k) {
        v.push(k);
    }
}

#[allow(clippy::too_many_arguments)]
fn run_copy(
    copy: usize,
    o: &StagesOpts,
    cfgs: &[Ff1ReceiverConfig],
    meta: &Meta,
    recs: &[Record],
    frames: &Frames,
    barrier: &Barrier,
    t_start: Instant,
) -> Result<CopyResult, String> {
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(1)
        .thread_name(move |_| format!("vqbench-{copy}"))
        .build()
        .map_err(|e| format!("pool rayon : {e}"))?;
    let cpu = o.affinity.cpu_for(copy);
    let mut res = CopyResult {
        cpu,
        per_setting: vec![SettingResult::default(); cfgs.len()],
        ..CopyResult::default()
    };
    // Le pool n'a qu'un fil : l'épingler une fois suffit, tout le travail de `vq-fast` y passe.
    if let Some(c) = cpu {
        res.pin = Some(pool.install(|| sys::pin_current_thread(c)));
    }
    let mut luma = match frames {
        Frames::Stream(dir, m) => Some(Luma::open(dir, m)?),
        Frames::Loaded(_) => None,
    };
    let (w, h) = (meta.width, meta.height);
    let mut buf = Vec::new();
    barrier.wait();
    for rep in 0..o.repeat.max(1) {
        if rep > 0 && t_start.elapsed().as_secs_f64() > o.budget_s {
            break;
        }
        // Réglages en alternance à chaque répétition : même état thermique pour chacun.
        for (si, cfg) in cfgs.iter().enumerate() {
            let t_rep = Instant::now();
            let mut out = RepeatOutcome::default();
            let mut fp = Prints::default();
            let mut rx = Ff1Receiver::new(*cfg);
            let mut locator = Locator::default();
            let mut kinds: Vec<Ff1Type> = Vec::new();
            let sr = &mut res.per_setting[si];
            for (i, rec) in recs.iter().enumerate() {
                let tr = Instant::now();
                let plane: &[u8] = match (frames, luma.as_mut()) {
                    (Frames::Loaded(v), _) => &v[i],
                    (_, Some(l)) => {
                        l.read(rec, &mut buf)?;
                        &buf
                    }
                    _ => unreachable!("source d'images incohérente"),
                };
                let read_ms = ms_since(tr);
                let iso_here = o.detect_iso && si == 0;
                let (step, iso, push_ms) = pool.install(|| {
                    let iso = iso_here.then(|| {
                        let t = Instant::now();
                        if let Some(s) = Sensor::new(plane, w, h) {
                            std::hint::black_box(locator.detect(&s));
                        }
                        ms_since(t)
                    });
                    let input = FrameInput {
                        index: rec.index,
                        ts: rec.ts,
                        dropped_before: rec.dropped_before,
                        luma: plane,
                        width: w,
                        height: h,
                    };
                    let t = Instant::now();
                    let step = rx.push_frame(&input);
                    (step, iso, ms_since(t))
                });
                let now_cpu = pool.install(sys::current_cpu);
                if cpu.is_some() && now_cpu.is_some() && now_cpu != cpu {
                    res.cpu_mismatch += 1;
                }
                let t = &step.frame.times;
                let stages = [
                    t.locate_ms,
                    t.header_ms,
                    t.ruler_ms,
                    t.register_ms,
                    t.sample_ms,
                    t.equalize_ms,
                ];
                let dec: f64 = step
                    .states
                    .iter()
                    .map(|s| s.report.calib_ms + s.report.deinterleave_ms + s.report.decode_ms)
                    .sum::<f64>()
                    + 0.0; // somme vide : -0,0 ramené à 0
                let front: f64 = stages.iter().sum();
                for st in &step.states {
                    note_state(st, rep, false, &mut fp, &mut out, &mut sr.states);
                }
                if o.type_report {
                    for st in &step.states {
                        note_kind(&mut kinds, st.session.kind());
                    }
                    for d in &step.frame.type_drops {
                        note_kind(&mut kinds, d.kind);
                        sr.drops.push(DropRow {
                            repeat: rep,
                            pos: d.pos,
                            kind: d.kind.to_string(),
                            skipped: d.cause == TypeDropCause::Skipped,
                        });
                    }
                }
                let bootstrap = step.frame.bootstrap.is_some();
                sr.frames.push(FrameRow {
                    rank: rec.rank,
                    repeat: rep,
                    read_ms,
                    detect_iso_ms: iso,
                    stages,
                    push_ms,
                    decode_ms: dec,
                    rest_ms: (push_ms - front - dec).max(0.0),
                    bootstrap,
                    rebootstrap: step.frame.rebootstrap_attempt && !bootstrap,
                    tracked: !step.frame.locate_mode.is_full(),
                    locked: step.frame.locked,
                    banners: step.frame.headers.iter().flatten().count(),
                    observed: step.observed.len(),
                    closed: step.report.closed_states,
                    cpu: now_cpu,
                });
            }
            let rest = pool.install(|| rx.flush());
            for st in &rest {
                note_state(st, rep, true, &mut fp, &mut out, &mut sr.states);
            }
            if o.type_report {
                for st in &rest {
                    note_kind(&mut kinds, st.session.kind());
                }
                // Bilan de la politique (active seulement) : états sautés et niveau j par type.
                if let Some(p) = rx.front().skip_policy() {
                    let p = p.lock().unwrap_or_else(|e| e.into_inner());
                    for k in &kinds {
                        sr.policy.push(PolicyRow {
                            repeat: rep,
                            kind: k.to_string(),
                            skipped: p.skipped(*k),
                            level: p.level(*k),
                        });
                    }
                }
            }
            out.fp_blocks = fp.blocks.finish();
            out.fp_decode = fp.decode.finish();
            let mut fps = Fingerprint::default();
            fps.add(out.states_text.as_bytes());
            out.fp_states = fps.finish();
            out.wall_ms = ms_since(t_rep);
            sr.repeats.push(out);
        }
    }
    Ok(res)
}

/// Noms des six étages du front.
pub const FRONT_STAGES: [&str; 6] = [
    "marqueurs",
    "bandeaux",
    "regles",
    "recalage",
    "echantillonnage",
    "egalisation",
];

/// Exécute la commande ; rend (JSON, texte).
pub fn run(o: &StagesOpts, topo: &Topology) -> Result<(Value, String), String> {
    let codes = if o.experimental {
        Ff1CodeSet::WithExperimental
    } else {
        Ff1CodeSet::Decided
    };
    if o.settings.is_empty() {
        return Err("aucun réglage du front à mesurer".into());
    }
    let cfgs: Vec<Ff1ReceiverConfig> = o
        .settings
        .iter()
        .map(|s| receiver_config(s, codes))
        .collect();
    let meta = read_meta(&o.capture)?;
    let recs = read_records(&o.capture, &meta, o.frames)?;
    if recs.is_empty() {
        return Err("aucune image dans la plage demandée".into());
    }
    let t_load = Instant::now();
    let frames = if o.preload {
        let mut l = Luma::open(&o.capture, &meta)?;
        let mut v = Vec::with_capacity(recs.len());
        for r in &recs {
            let mut b = Vec::new();
            l.read(r, &mut b)?;
            v.push(b);
        }
        Frames::Loaded(v)
    } else {
        Frames::Stream(o.capture.clone(), meta.clone())
    };
    let load_ms = ms_since(t_load);
    let freq_before = sys::freq_snapshot(topo);
    let therm_before = sys::thermal_snapshot();
    let copies = o.copies.max(1);
    let barrier = Arc::new(Barrier::new(copies));
    let t_start = Instant::now();
    let results: Vec<Result<CopyResult, String>> = std::thread::scope(|s| {
        let hs: Vec<_> = (0..copies)
            .map(|k| {
                let (meta, recs, frames, barrier, cfgs) =
                    (&meta, &recs, &frames, Arc::clone(&barrier), &cfgs);
                s.spawn(move || run_copy(k, o, cfgs, meta, recs, frames, &barrier, t_start))
            })
            .collect();
        hs.into_iter()
            .map(|h| {
                h.join()
                    .unwrap_or_else(|_| Err("fil de mesure en panique".into()))
            })
            .collect()
    });
    let wall_s = t_start.elapsed().as_secs_f64();
    let results: Vec<CopyResult> = results.into_iter().collect::<Result<_, _>>()?;
    let flux_s = flux_seconds(&recs);
    let mut text = String::new();
    let mut per_setting = Vec::new();
    let mut side = Vec::new();
    let mut all_stable = true;
    for (si, s) in o.settings.iter().enumerate() {
        let rs: Vec<&SettingResult> = results.iter().map(|r| &r.per_setting[si]).collect();
        let (j, t, key, stable) = setting_report(o, s, &rs, flux_s);
        all_stable &= stable;
        text.push_str(&format!(
            "== Réglage {} (marqueurs {}, recalage une image sur {}) ==\n",
            s.name,
            s.markers_name(),
            s.register_every
        ));
        text.push_str(&t);
        per_setting.push(j);
        side.push((s.name.clone(), key));
    }
    text.push_str(&side_by_side(&side, o.type_report));
    let pins: Vec<Value> = results
        .iter()
        .map(|r| {
            json!({
                "coeur_vise": r.cpu,
                "epinglage": match &r.pin {
                    None => json!("aucun"),
                    Some(Ok(())) => json!("effectif"),
                    Some(Err(e)) => json!(format!("échec : {e}")),
                },
                "images_vues_sur_un_autre_coeur": r.cpu_mismatch,
            })
        })
        .collect();
    let pin_failures = results
        .iter()
        .filter(|r| matches!(r.pin, Some(Err(_))))
        .count();
    let migrations: u64 = results.iter().map(|r| r.cpu_mismatch).sum();
    let pin_ok = pin_failures == 0 && migrations == 0;
    text.push_str(&format!(
        "Épinglage : {} ; échecs {} ; images vues sur un autre cœur {} ; {}\n",
        if o.affinity.cpus.is_empty() {
            "non demandé (ou impossible sur cette plateforme)".to_string()
        } else {
            format!("cœurs {:?}", o.affinity.cpus)
        },
        pin_failures,
        migrations,
        if pin_ok {
            "effectif"
        } else {
            "NON EFFECTIF : chiffres non attribuables à la classe demandée"
        }
    ));
    let repeats_done = results
        .iter()
        .flat_map(|r| r.per_setting.iter().map(|s| s.repeats.len()))
        .min()
        .unwrap_or(0);
    let mut j = json!({
        "nature": "TEST de coût sur des images enregistrées (si le jeu vient de fast-synth : images SIMULÉES ; si c'est une rafale filmée : REJEU d'images réelles) ; pas une réception en temps réel, pas de caméra en marche",
        "parametres": {
            "plage": o.frames.map(|r| r.text()),
            "images": recs.len(),
            "premier_rang": recs.first().map(|r| r.rank),
            "dernier_rang": recs.last().map(|r| r.rank),
            "largeur": meta.width,
            "hauteur": meta.height,
            "repetitions_demandees": o.repeat,
            "repetitions_faites": repeats_done,
            "copies_simultanees": results.len(),
            "reglages": o.settings.iter().map(|s| json!({
                "nom": s.name, "marqueurs": s.markers_name(), "recalage_une_image_sur": s.register_every,
                "egaliseur_voisinage": s.neighbor_eq.is_some(),
                "egaliseur_reglages": s.neighbor_json(),
            })).collect::<Vec<_>>(),
            "detection_isolee": o.detect_iso,
            "budget_s": o.budget_s,
            "codes_experimentaux": o.experimental,
            "images_prechargees": o.preload,
            "pool_rayon_par_copie": 1,
        },
        "affinite": o.affinity.json(topo),
        "epinglage": pins,
        "epinglage_resume": {
            "demande": !o.affinity.cpus.is_empty(),
            "echecs": pin_failures,
            "images_vues_sur_un_autre_coeur": migrations,
            "ok": pin_ok,
        },
        "chargement_ms": (load_ms * 1000.0).round() / 1000.0,
        "duree_mesure_s": (wall_s * 1000.0).round() / 1000.0,
        "reglages": per_setting,
        "identiques_entre_repetitions_et_copies": all_stable,
        "frequences_avant": freq_before,
        "frequences_apres": sys::freq_snapshot(topo),
        "temperatures_avant": therm_before,
        "temperatures_apres": sys::thermal_snapshot(),
        "memoire": sys::memory_snapshot(),
    });
    // Champs nouveaux (ACC-02) : seulement si --skip-policy est donnée (sorties par défaut
    // inchangées).
    if o.type_report {
        j["parametres"]["duree_flux_s"] = json!((flux_s * 1e6).round() / 1e6);
        if let Some(v) = j["parametres"]["reglages"].as_array_mut() {
            for (r, s) in v.iter_mut().zip(&o.settings) {
                r["politique_de_saut"] = json!(s.skip_policy);
            }
        }
    }
    Ok((j, text))
}

/// Durée de flux de l'extrait (s) : écart des horodatages capteur de la première et de la
/// dernière image, plus une période (médiane des écarts positifs) ; sans horodatage, images ×
/// période de 1/30 s.
fn flux_seconds(recs: &[Record]) -> f64 {
    let mut d: Vec<i64> = recs
        .windows(2)
        .filter_map(|w| Some(w[1].ts? - w[0].ts?))
        .filter(|&d| d > 0)
        .collect();
    d.sort_unstable();
    let period = d.get(d.len() / 2).copied().unwrap_or(33_333_333) as f64 * 1e-9;
    match (
        recs.first().and_then(|r| r.ts),
        recs.last().and_then(|r| r.ts),
    ) {
        (Some(a), Some(b)) if b > a => (b - a) as f64 * 1e-9 + period,
        _ => recs.len() as f64 * period,
    }
}

/// Coût mesuré par seconde de flux (ms de calcul d'un fil par seconde de flux).
#[derive(Clone, Copy, Debug, Default)]
struct FluxCost {
    total: f64,
    front: f64,
    ldpc: f64,
    other: f64,
}

/// Chiffres clés d'un réglage (tableau côte à côte).
#[derive(Clone, Debug, Default)]
struct Key {
    stages: [Summary; 6],
    front: Summary,
    push: Summary,
    calib: Summary,
    neighbor: Summary,
    ldpc: Summary,
    cores15: f64,
    fp_decode: String,
    blocks: (u64, u64),
    /// Rapport par type (ACC-02) : coût par seconde de flux, états sautés (politique, premier
    /// passage), itérations LDPC du premier passage.
    flux: FluxCost,
    skipped: u64,
    iterations: u64,
}

/// Coût par seconde de flux et rapport par type d'un réglage (ACC-02) : (JSON du coût, JSON par
/// type, texte, coût résumé, états sautés et itérations du premier passage).
fn type_report(
    results: &[&SettingResult],
    flux_s: f64,
) -> (Value, Value, String, FluxCost, u64, u64) {
    let r3 = |x: f64| (x * 1000.0).round() / 1000.0;
    // Passages (copie × répétition) faits : les sommes leur sont ramenées.
    let runs = results
        .iter()
        .map(|r| r.repeats.len())
        .sum::<usize>()
        .max(1) as f64;
    let per_s = |sum: f64| sum / runs / flux_s.max(1e-9);
    let frames = || results.iter().flat_map(|r| r.frames.iter());
    let states = || results.iter().flat_map(|r| r.states.iter());
    let mut parts: Vec<(&str, f64)> = FRONT_STAGES
        .iter()
        .enumerate()
        .map(|(i, n)| (*n, per_s(frames().map(|f| f.stages[i]).sum())))
        .collect();
    parts.push((
        "assemblage_et_divers",
        per_s(frames().map(|f| f.rest_ms).sum()),
    ));
    parts.push((
        "etalonnage_llr",
        per_s(states().map(|s| s.calib_ms - s.neighbor_ms).sum()),
    ));
    parts.push((
        "egaliseur_voisinage",
        per_s(states().map(|s| s.neighbor_ms).sum()),
    ));
    parts.push(("pi_inverse", per_s(states().map(|s| s.deint_ms).sum())));
    parts.push(("ldpc", per_s(states().map(|s| s.ldpc_ms).sum())));
    let total: f64 = parts.iter().map(|p| p.1).sum();
    let front: f64 = parts[..FRONT_STAGES.len()].iter().map(|p| p.1).sum();
    let optical: f64 = parts
        .iter()
        .filter(|p| ["regles", "recalage", "echantillonnage", "egalisation"].contains(&p.0))
        .map(|p| p.1)
        .sum();
    let ldpc = parts.last().map_or(0.0, |p| p.1);
    let cost = FluxCost {
        total,
        front,
        ldpc,
        other: total - front - ldpc,
    };
    let share = |x: f64| if total > 0.0 { x / total } else { 0.0 };
    let mut detail = serde_json::Map::new();
    for (n, v) in &parts {
        detail.insert(
            (*n).into(),
            json!({"ms_par_s": r3(*v), "part": (share(*v) * 1e4).round() / 1e4}),
        );
    }
    let flux_json = json!({
        "nature": "MESURE : sommes des étages sur tous les passages (copies × répétitions), divisées par le nombre de passages et par la durée de flux de l'extrait ; ms de calcul d'un fil par seconde de flux ; images d'amorçage et de réamorçage comprises ; lecture du plan exclue",
        "duree_flux_s": r3(flux_s),
        "passages": runs,
        "total_ms_par_s": r3(total),
        "front_six_etages_ms_par_s": r3(front),
        "front_optique_ms_par_s": r3(optical),
        "ldpc_ms_par_s": r3(ldpc),
        "autres_ms_par_s": r3(cost.other),
        "part_front": (share(front) * 1e4).round() / 1e4,
        "part_front_optique": (share(optical) * 1e4).round() / 1e4,
        "part_ldpc": (share(ldpc) * 1e4).round() / 1e4,
        "part_autres": (share(cost.other) * 1e4).round() / 1e4,
        "detail": detail,
    });
    let mut text = format!(
        "Par seconde de flux (MESURE : sommes sur {} passage(s) de {:.2} s de flux, ms d'un fil) : total {:.1} ms/s ; front (six étages) {:.1} ({:.1} %, dont optique {:.1} %) ; LDPC {:.1} ({:.1} %) ; autres {:.1} ({:.1} %)\n",
        runs,
        flux_s,
        total,
        front,
        100.0 * share(front),
        100.0 * share(optical),
        ldpc,
        100.0 * share(ldpc),
        cost.other,
        100.0 * share(cost.other)
    );
    // Par type : comptes du PREMIER passage (copie 0, répétition 0 : le décodage est le même
    // à chaque passage), temps moyens par passage.
    #[derive(Default)]
    struct T {
        states: u64,
        blocks: u64,
        decoded: u64,
        iterations: u64,
        iterations_max: u32,
        calib_ms: f64,
        ldpc_ms: f64,
        skipped_frames: u64,
        skipped: BTreeSet<u64>,
        excluded_frames: u64,
        excluded: BTreeSet<u64>,
        policy: Option<(u64, u32)>,
    }
    let mut by: BTreeMap<String, T> = BTreeMap::new();
    let first = results.first();
    for r in results {
        for s in &r.states {
            let t = by.entry(s.kind.clone()).or_default();
            t.calib_ms += s.calib_ms / runs;
            t.ldpc_ms += s.ldpc_ms / runs;
        }
    }
    if let Some(r) = first {
        for s in r.states.iter().filter(|s| s.repeat == 0) {
            let t = by.entry(s.kind.clone()).or_default();
            t.states += 1;
            t.blocks += s.blocks as u64;
            t.decoded += s.decoded as u64;
            t.iterations += s.iterations;
            t.iterations_max = t.iterations_max.max(s.iterations_max);
        }
        for d in r.drops.iter().filter(|d| d.repeat == 0) {
            let t = by.entry(d.kind.clone()).or_default();
            if d.skipped {
                t.skipped_frames += 1;
                t.skipped.insert(d.pos);
            } else {
                t.excluded_frames += 1;
                t.excluded.insert(d.pos);
            }
        }
        for p in r.policy.iter().filter(|p| p.repeat == 0) {
            by.entry(p.kind.clone()).or_default().policy = Some((p.skipped, p.level));
        }
    }
    let mut types = serde_json::Map::new();
    let (mut skipped_all, mut iterations_all) = (0u64, 0u64);
    text.push_str(
        "Par type (comptes du premier passage ; ms : moyenne par passage, sommes sur l'extrait) :\n",
    );
    for (k, t) in &by {
        skipped_all += t.skipped.len() as u64;
        iterations_all += t.iterations;
        types.insert(
            k.clone(),
            json!({
                "etats_decodes": t.states,
                "etats_sautes": t.skipped.len(),
                "etats_sautes_selon_la_politique": t.policy.map(|p| p.0),
                "niveau_final_de_la_politique": t.policy.map(|p| p.1),
                "images_x_etats_sautes": t.skipped_frames,
                "etats_ecartes_filtre": t.excluded.len(),
                "blocs_affiches": t.blocks,
                "blocs_decodes": t.decoded,
                "iterations_ldpc": t.iterations,
                "iterations_max": t.iterations_max,
                "etalonnage_ms": r3(t.calib_ms),
                "ldpc_ms": r3(t.ldpc_ms),
                "ldpc_ms_par_s": r3(t.ldpc_ms / flux_s.max(1e-9)),
            }),
        );
        text.push_str(&format!(
            "  {:<6} {} états décodés, {} sautés{} ; blocs {} / {} ; itérations LDPC {} (max {}) ; étalonnage {:.1} ms ; LDPC {:.1} ms ({:.1} ms/s)\n",
            k,
            t.states,
            t.skipped.len(),
            t.policy.map_or(String::new(), |p| format!(" (politique : {}, niveau final {})", p.0, p.1)),
            t.decoded,
            t.blocks,
            t.iterations,
            t.iterations_max,
            t.calib_ms,
            t.ldpc_ms,
            t.ldpc_ms / flux_s.max(1e-9)
        ));
    }
    text.push_str(&format!(
        "  total : {skipped_all} états sautés, {iterations_all} itérations LDPC\n"
    ));
    (
        flux_json,
        Value::Object(types),
        text,
        cost,
        skipped_all,
        iterations_all,
    )
}

fn setting_report(
    o: &StagesOpts,
    s: &RxSetting,
    results: &[&SettingResult],
    flux_s: f64,
) -> (Value, String, Key, bool) {
    let frames: Vec<&FrameRow> = results.iter().flat_map(|r| r.frames.iter()).collect();
    let states: Vec<&StateRow> = results.iter().flat_map(|r| r.states.iter()).collect();
    let normal: Vec<&&FrameRow> = frames.iter().filter(|f| f.normal()).collect();
    let col = |f: &dyn Fn(&FrameRow) -> f64, only_normal: bool| -> Summary {
        let v: Vec<f64> = if only_normal {
            normal.iter().map(|x| f(x)).collect()
        } else {
            frames.iter().map(|x| f(x)).collect()
        };
        Summary::of(&v)
    };
    let mut per_frame = serde_json::Map::new();
    let mut text = String::new();
    fn label(s: &str) -> &str {
        match s {
            "marqueurs" => "marqueurs (détection/suivi + homographie)",
            "regles" => "règles",
            "echantillonnage" => "échantillonnage",
            "egalisation" => "égalisation",
            o => o,
        }
    }
    let boot_n = frames.iter().filter(|f| f.bootstrap).count();
    let reboot_n = frames.iter().filter(|f| f.rebootstrap).count();
    let tracked_n = normal.iter().filter(|f| f.tracked).count();
    text.push_str(&format!(
        "Par image (ms, hors amorçage et réamorçage ; {} images mesurées dont {} d'amorçage, {} de réamorçage ; {} suivies) :\n",
        frames.len(),
        boot_n,
        reboot_n,
        tracked_n
    ));
    let mut key = Key::default();
    for (i, name) in FRONT_STAGES.iter().enumerate() {
        let sm = col(&|f: &FrameRow| f.stages[i], true);
        key.stages[i] = sm;
        per_frame.insert((*name).into(), sm.json());
        text.push_str(&format!("  {:<42} {}\n", label(name), sm.line()));
    }
    let front = col(&|f: &FrameRow| f.stages.iter().sum(), true);
    let assembly = col(&|f: &FrameRow| f.rest_ms, true);
    let push = col(&|f: &FrameRow| f.push_ms, true);
    let push_all = col(&|f: &FrameRow| f.push_ms, false);
    let read = col(&|f: &FrameRow| f.read_ms, false);
    let pick = |p: &dyn Fn(&FrameRow) -> bool| -> Summary {
        Summary::of(
            &frames
                .iter()
                .filter(|f| p(f))
                .map(|f| f.stages[0])
                .collect::<Vec<_>>(),
        )
    };
    let boot = pick(&|f| f.bootstrap);
    let reboot = pick(&|f| f.rebootstrap);
    let iso = Summary::of(
        &frames
            .iter()
            .filter_map(|f| f.detect_iso_ms)
            .collect::<Vec<_>>(),
    );
    per_frame.insert("front_total".into(), front.json());
    // Le recalage, l'échantillonnage et l'égalisation sont faits une fois par ÉTAT observé dans
    // l'image (une image à cheval sur deux états en démodule deux) : front par nombre d'états.
    let mut by_obs = serde_json::Map::new();
    let max_obs = normal.iter().map(|f| f.observed).max().unwrap_or(0);
    for k in 0..=max_obs {
        let v: Vec<f64> = normal
            .iter()
            .filter(|f| f.observed == k)
            .map(|f| f.stages.iter().sum())
            .collect();
        if !v.is_empty() {
            let sm = Summary::of(&v);
            text.push_str(&format!(
                "  {:<42} {}\n",
                format!("front, images à {k} état(s) observé(s)"),
                sm.line()
            ));
            by_obs.insert(k.to_string(), sm.json());
        }
    }
    per_frame.insert(
        "front_total_par_etats_observes".into(),
        Value::Object(by_obs),
    );
    per_frame.insert(
        "assemblage_et_divers_par_difference".into(),
        assembly.json(),
    );
    per_frame.insert("push_frame".into(), push.json());
    per_frame.insert("push_frame_toutes_images".into(), push_all.json());
    per_frame.insert("amorcage_marqueurs".into(), boot.json());
    per_frame.insert("reamorcage_marqueurs".into(), reboot.json());
    per_frame.insert("detection_complete_isolee".into(), iso.json());
    per_frame.insert("lecture_du_plan_hors_chaine".into(), read.json());
    for (n, sm) in [
        ("front (somme des six)", &front),
        ("assemblage et divers (par différence)", &assembly),
        ("push_frame complet", &push),
        ("amorçage (image qui amorce)", &boot),
        ("réamorçage (tentatives)", &reboot),
    ] {
        text.push_str(&format!("  {:<42} {}\n", n, sm.line()));
    }
    if o.detect_iso && iso.n > 0 {
        text.push_str(&format!(
            "  {:<42} {}\n",
            "détection complète isolée",
            iso.line()
        ));
    }
    text.push_str(&format!(
        "  {:<42} {}\n",
        "lecture du plan (hors chaîne)",
        read.line()
    ));

    let st = |f: &dyn Fn(&StateRow) -> f64| -> Summary {
        Summary::of(&states.iter().map(|x| f(x)).collect::<Vec<_>>())
    };
    let calib = st(&|s| s.calib_ms);
    let neighbor = st(&|s| s.neighbor_ms);
    let deint = st(&|s| s.deint_ms);
    let ldpc = st(&|s| s.ldpc_ms);
    let iters = st(&|s| s.iterations as f64 / s.blocks.max(1) as f64);
    let itmax = st(&|s| f64::from(s.iterations_max));
    let obs = st(&|s| s.frames as f64);
    text.push_str(&format!("Par état ({} états décodés) :\n", states.len()));
    for (n, sm) in [
        ("étalonnage", &calib),
        ("dont égaliseur à voisinage", &neighbor),
        ("π⁻¹ et débrouillage", &deint),
        ("LDPC (lots de 16, un fil)", &ldpc),
        ("itérations moyennes par bloc", &iters),
        ("itérations max d'un bloc", &itmax),
        ("images par état", &obs),
    ] {
        text.push_str(&format!("  {:<42} {}\n", n, sm.line()));
    }

    // Charge d'un cœur de cette classe au rythme réel (CALCUL sur les moyennes mesurées).
    let need = |fps: f64, sps: f64| -> Value {
        let f = |x: f64| (x * 1000.0).round() / 1000.0;
        let front_c = fps * front.mean / 1000.0;
        let asm_c = fps * assembly.mean / 1000.0;
        let cal_c = sps * (calib.mean + deint.mean) / 1000.0;
        let ldpc_c = sps * ldpc.mean / 1000.0;
        json!({
            "images_par_s": fps,
            "etats_par_s": sps,
            "coeurs_front": f(front_c),
            "coeurs_assemblage": f(asm_c),
            "coeurs_etalonnage_et_pi": f(cal_c),
            "coeurs_ldpc": f(ldpc_c),
            "coeurs_total": f(front_c + asm_c + cal_c + ldpc_c),
        })
    };
    let need15 = need(30.0, 15.0);
    let need20 = need(30.0, 20.0);
    text.push_str(&format!(
        "Charge (CALCUL, moyennes de ce banc, cœurs de cette classe) à 30 images/s : 15 états/s → {} cœur(s) ; 20 états/s → {} cœur(s)\n",
        need15["coeurs_total"], need20["coeurs_total"]
    ));

    let first = results.first().and_then(|r| r.repeats.first());
    let mut all_same = first.is_some_and(|f| f.states > 0);
    let mut same_decode = all_same;
    for r in results {
        for rep in &r.repeats {
            if let Some(f) = first {
                all_same &= rep.fp_blocks == f.fp_blocks && rep.fp_states == f.fp_states;
                same_decode &= rep.fp_decode == f.fp_decode;
            }
        }
    }
    let repeats_done = results.iter().map(|r| r.repeats.len()).min().unwrap_or(0);
    if let Some(f) = first {
        text.push_str(&format!(
            "Décodage : {} états, {} / {} blocs ; empreinte_decodage {} ; empreinte_blocs {} ; empreinte_etats {} ; identiques sur {} répétition(s) × {} copie(s) : {}\n",
            f.states,
            f.blocks_decoded,
            f.blocks_shown,
            &f.fp_decode[..16],
            &f.fp_blocks[..16],
            &f.fp_states[..16],
            repeats_done,
            results.len(),
            if all_same { "oui" } else { "NON" }
        ));
        key.fp_decode = f.fp_decode[..16].to_string();
        key.blocks = (f.blocks_decoded, f.blocks_shown);
    }
    key.front = front;
    key.push = push;
    key.calib = calib;
    key.neighbor = neighbor;
    key.ldpc = ldpc;
    key.cores15 = need15["coeurs_total"].as_f64().unwrap_or(f64::NAN);
    let frame_rows: Vec<Value> = results
        .iter()
        .enumerate()
        .flat_map(|(k, r)| {
            r.frames.iter().map(move |f| {
                let rd = |x: f64| (x * 1000.0).round() / 1000.0;
                json!({
                    "copie": k, "repetition": f.repeat, "rang": f.rank,
                    "lecture_ms": rd(f.read_ms),
                    "detection_isolee_ms": f.detect_iso_ms.map(rd),
                    "marqueurs_ms": rd(f.stages[0]), "bandeaux_ms": rd(f.stages[1]),
                    "regles_ms": rd(f.stages[2]), "recalage_ms": rd(f.stages[3]),
                    "echantillonnage_ms": rd(f.stages[4]), "egalisation_ms": rd(f.stages[5]),
                    "decodage_etats_clos_ms": rd(f.decode_ms),
                    "assemblage_et_divers_ms": rd(f.rest_ms),
                    "push_ms": rd(f.push_ms), "amorcage": f.bootstrap, "reamorcage": f.rebootstrap,
                    "suivie": f.tracked, "verrouillee": f.locked,
                    "bandeaux_lus": f.banners, "etats_observes": f.observed, "etats_clos": f.closed, "coeur": f.cpu,
                })
            })
        })
        .collect();
    let state_rows: Vec<Value> = states
        .iter()
        .map(|s| {
            let rd = |x: f64| (x * 1000.0).round() / 1000.0;
            json!({
                "repetition": s.repeat, "compteur": s.counter, "epoque": s.epoch,
                "images": s.frames, "blocs": s.blocks, "decodes": s.decoded,
                "iterations": s.iterations, "iterations_max": s.iterations_max,
                "etalonnage_ms": rd(s.calib_ms), "egaliseur_ms": rd(s.neighbor_ms),
                "desentrelacement_ms": rd(s.deint_ms),
                "ldpc_ms": rd(s.ldpc_ms), "en_fin_de_jeu": s.at_flush,
            })
        })
        .collect();
    let mut j = json!({
        "nom": s.name,
        "marqueurs": s.markers_name(),
        "recalage_une_image_sur": s.register_every,
        "egaliseur_voisinage": s.neighbor_eq.is_some(),
        "egaliseur_reglages": s.neighbor_json(),
        "images_suivies": tracked_n,
        "par_image_ms": per_frame,
        "par_etat_ms": {
            "etalonnage": calib.json(),
            "egaliseur_voisinage_compris_dans_etalonnage": neighbor.json(),
            "desentrelacement_et_debrouillage": deint.json(),
            "ldpc": ldpc.json(),
            "iterations_moyennes_par_bloc": iters.json(),
            "iterations_max": itmax.json(),
            "images_par_etat": obs.json(),
        },
        "charge_calculee_30_images_15_etats": need15,
        "charge_calculee_30_images_20_etats": need20,
        "decodage": first.map(|f| json!({
            "etats": f.states,
            "blocs_affiches": f.blocks_shown,
            "blocs_decodes": f.blocks_decoded,
            "empreinte_decodage": f.fp_decode,
            "empreinte_blocs": f.fp_blocks,
            "empreinte_etats": f.fp_states,
            "identiques_entre_repetitions_et_copies": all_same,
            "meme_decodage_entre_repetitions_et_copies": same_decode,
        })),
        "etats_lignes": first.map(|f| f.states_text.clone()),
        "images": frame_rows,
        "etats": state_rows,
    });
    if o.type_report {
        let (flux, types, t, cost, skipped, iterations) = type_report(results, flux_s);
        j["politique_de_saut"] = json!(s.skip_policy);
        j["par_seconde_de_flux"] = flux;
        j["par_type"] = types;
        text.push_str(&t);
        key.flux = cost;
        key.skipped = skipped;
        key.iterations = iterations;
    }
    (j, text, key, all_same)
}

/// Tableau côte à côte des réglages (moyennes ; p50 entre parenthèses) ; `flux` : lignes du
/// rapport par type en plus (ACC-02).
fn side_by_side(side: &[(String, Key)], flux: bool) -> String {
    if side.len() < 2 {
        return String::new();
    }
    let mut t = String::from("== Côte à côte (ms : moyenne (p50)) ==\n");
    t.push_str(&format!("  {:<34}", ""));
    for (n, _) in side {
        t.push_str(&format!(" {n:>22}"));
    }
    t.push('\n');
    let cell = |s: &Summary| -> String {
        if s.n == 0 {
            "-".into()
        } else {
            format!("{:.2} ({:.2})", s.mean, s.p50)
        }
    };
    let mut row = |name: &str, f: &dyn Fn(&Key) -> String| {
        t.push_str(&format!("  {name:<34}"));
        for (_, k) in side {
            t.push_str(&format!(" {:>22}", f(k)));
        }
        t.push('\n');
    };
    for (i, n) in FRONT_STAGES.iter().enumerate() {
        row(n, &|k| cell(&k.stages[i]));
    }
    row("front (somme des six)", &|k| cell(&k.front));
    row("push_frame", &|k| cell(&k.push));
    row("étalonnage par état", &|k| cell(&k.calib));
    row("dont égaliseur à voisinage", &|k| cell(&k.neighbor));
    row("LDPC par état", &|k| cell(&k.ldpc));
    row("cœurs à 30 i/s, 15 états/s", &|k| {
        format!("{:.2}", k.cores15)
    });
    row("blocs décodés / affichés", &|k| {
        format!("{} / {}", k.blocks.0, k.blocks.1)
    });
    row("empreinte_decodage", &|k| k.fp_decode.clone());
    if flux {
        let pct = |x: f64, k: &Key| {
            if k.flux.total > 0.0 {
                format!("{:.1} %", 100.0 * x / k.flux.total)
            } else {
                "-".into()
            }
        };
        row("ms/s de flux (MESURE)", &|k| format!("{:.1}", k.flux.total));
        row("part front (six étages)", &|k| pct(k.flux.front, k));
        row("part LDPC", &|k| pct(k.flux.ldpc, k));
        row("part autres", &|k| pct(k.flux.other, k));
        row("états sautés", &|k| k.skipped.to_string());
        row("itérations LDPC", &|k| k.iterations.to_string());
    }
    t
}

/// Résolution du dossier d'un jeu (contrôle d'existence).
pub fn check_capture(p: &Path) -> Result<(), String> {
    if p.join("meta.json").is_file() && p.join("frames.jsonl").is_file() {
        Ok(())
    } else {
        Err(format!(
            "{} : jeu vqlab-capture-1 attendu (meta.json, frames.jsonl, luma.raw)",
            p.display()
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_side_by_side() {
        let v = RxSetting::parse("les-deux", None).unwrap();
        assert_eq!(v.len(), 2);
        assert_eq!(v[0].name, "complet");
        assert_eq!(v[0].register_every, 1);
        assert_eq!(v[1].name, format!("suivi_n{DEFAULT_REGISTER_EVERY}"));
        let c = receiver_config(&v[1], Ff1CodeSet::Decided);
        assert!(c.front.tracking.enabled);
        assert_eq!(c.front.register_every, DEFAULT_REGISTER_EVERY);
        let c = receiver_config(&v[0], Ff1CodeSet::Decided);
        assert_eq!(
            format!("{:?}", c),
            format!("{:?}", Ff1ReceiverConfig::default()),
            "réglage complet = réglage hors ligne de fast-decode"
        );
        assert_eq!(
            RxSetting::parse("suivi", Some(8)).unwrap()[0].name,
            "suivi_n8"
        );
        assert!(RxSetting::parse("autre", None).is_err());
    }

    #[test]
    fn neighbor_eq_settings() {
        let v = RxSetting::parse("les-deux", None).unwrap();
        let n = RxSetting::with_neighbor_eq(v.clone(), "non").unwrap();
        assert_eq!(n, v);
        let both = RxSetting::with_neighbor_eq(v.clone(), "les-deux").unwrap();
        let names: Vec<&str> = both.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(
            names,
            [
                "complet".to_string(),
                "complet_egal".into(),
                format!("suivi_n{DEFAULT_REGISTER_EVERY}"),
                format!("suivi_n{DEFAULT_REGISTER_EVERY}_egal"),
            ]
        );
        assert!(receiver_config(&both[0], Ff1CodeSet::Decided)
            .neighbor_eq
            .is_none());
        assert_eq!(
            receiver_config(&both[1], Ff1CodeSet::Decided).neighbor_eq,
            Some(NeighborEqConfig::default())
        );
        let on = RxSetting::with_neighbor_eq(v.clone(), "oui").unwrap();
        assert!(on
            .iter()
            .all(|s| s.neighbor_eq.is_some() && s.name.ends_with("_egal")));
        assert!(RxSetting::with_neighbor_eq(Vec::new(), "peut-être").is_err());
        // Variantes moins chères (correction après relecture du lot L8c).
        let var = RxSetting::with_neighbor_eq(v[1..].to_vec(), "non,oui,oui:f32:k2").unwrap();
        let names: Vec<&str> = var.iter().map(|s| s.name.as_str()).collect();
        let n = format!("suivi_n{DEFAULT_REGISTER_EVERY}");
        assert_eq!(
            names,
            [n.clone(), format!("{n}_egal"), format!("{n}_egal_f32_k2")]
        );
        let c = var[2].neighbor_eq.unwrap();
        assert!(c.apply_f32 && c.learn_every == 2);
        assert!(RxSetting::with_neighbor_eq(v, "oui:k0").is_err());
    }

    /// `--skip-policy` (ACC-02) : `non` laisse les réglages intacts (politique coupée, comme
    /// hors ligne) ; `oui` et `les-deux` déclinent chaque réglage en `_saut`, politique active.
    #[test]
    fn skip_policy_settings() {
        let v = RxSetting::parse("suivi", None).unwrap();
        let n = format!("suivi_n{DEFAULT_REGISTER_EVERY}");
        assert_eq!(RxSetting::with_skip_policy(v.clone(), "non").unwrap(), v);
        assert!(!receiver_config(&v[0], Ff1CodeSet::Decided).skip_policy);
        let both = RxSetting::with_skip_policy(v.clone(), "les-deux").unwrap();
        let names: Vec<&str> = both.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(names, [n.clone(), format!("{n}_saut")]);
        assert!(!receiver_config(&both[0], Ff1CodeSet::Decided).skip_policy);
        let on = receiver_config(&both[1], Ff1CodeSet::Decided);
        assert!(on.skip_policy && on.front.tracking.enabled);
        // Avec l'égaliseur : chaque déclinaison garde ses autres réglages.
        let eq = RxSetting::with_neighbor_eq(v.clone(), "les-deux").unwrap();
        let all = RxSetting::with_skip_policy(eq, "oui").unwrap();
        assert_eq!(all[1].name, format!("{n}_egal_saut"));
        assert!(all[1].neighbor_eq.is_some() && all[1].skip_policy);
        assert!(RxSetting::with_skip_policy(v, "on").is_err());
    }

    /// Durée de flux : horodatages (écart + une période), sinon images × 1/30 s.
    #[test]
    fn flux_duration() {
        let rec = |rank: u64, ts: Option<i64>| Record {
            rank,
            index: rank,
            ts,
            dropped_before: 0,
            offset: 0,
            line: Value::Null,
        };
        let v: Vec<Record> = (0..31)
            .map(|k| rec(k, Some(1_000 + k as i64 * 33_333_333)))
            .collect();
        assert!((flux_seconds(&v) - 31.0 * 0.033_333_333).abs() < 1e-6);
        let w: Vec<Record> = (0..30).map(|k| rec(k, None)).collect();
        assert!((flux_seconds(&w) - 1.0).abs() < 1e-6);
    }
}
