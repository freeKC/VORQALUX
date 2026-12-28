//! `ff1-labreplay`, rejeu du lot L1 (ADR 0012) : front produit `vq-fast` sur la rafale réelle
//! A-d1, comparaison au labo, étalonnages oracle / aveugles, décodage LDPC `vq-softfec` en coset.
//!
//! **REJEU hors ligne d'images réellement filmées, pas un transfert.** `vq-lab-core` ne sert
//! qu'à la vérité terrain (bits affichés, recalculés par la campagne) et à la comparaison (front
//! du labo exécuté sur les mêmes images, vecteurs de rendu). Rien n'est écrit hors de `--out`.
//! La vérité terrain n'entre QUE dans cet outil : l'étalonnage oracle ([`oracle`]) et la mesure
//! (GMI, intervalles par états : [`eval`]) sont ici, pas dans la crate produit `vq-fast`.
//!
//! ```text
//! ff1-labreplay vectors <répertoire tests/vectors>
//! ff1-labreplay run --capture <jeu vqlab-capture-1> --campaign <campagne.json>
//!                   --lab <étape A-d1 : analyse/ et codes/> --out <répertoire>
//!                   [--conds 2,15,16] [--no-lab-compare] [--no-float]
//!                   [--calibs a-hist64x2-w8,o-hist] [--combines moyenne]
//!                   [--decoders entier_lot16,flottant] [--split-visits]
//! ff1-labreplay ff1-run --capture <jeu> --file <fichier émis> --txlog <journal> --out <rép.>
//!                   (diagnostic RÉFÉRENCÉ d'une rafale FF1 du PRODUIT : bits affichés
//!                   régénérés, mesure du canal, rejeu en coset de tous les codes, comparaison
//!                   au décodage du produit ; voir src/ff1run.rs)
//! ff1-labreplay render-check <répertoire>     (lot L3 : rendu FF1 contre rendu du labo)
//! ff1-labreplay sim --out <répertoire> [--frames 60] [--channel typical]
//!                                             (lot L3 : canal vq-sim, SIMULATION)
//! ```
//!
//! Lot L3 : `run` écrit en plus `ff1_blocks.csv`, la chaîne de décodage PRODUIT de FF1 (π FF1,
//! `BlockCodec` par lots de 16, CRC32C, brouillage) sur les états réels assemblés par moyenne,
//! en coset (module [`ff1`]).
//!
//! Lot « hauts rendements » (`research/reports/FF1_hauts_rendements.md`) :
//! - codes évalués en plus : codes FF1 alignés 3 à 6 (2/3, 3/4, 4/5, 5/6) et LDPC(16128, ·) aux
//!   rendements 3/4 et 5/6 (lignes ajoutées à `blocks.csv`, `block_pattern.csv` et
//!   `ff1_blocks.csv` ; les lignes des codes déjà évalués ne changent pas) ;
//! - restrictions (absentes : comportement et lignes existantes inchangés) : `--calibs`
//!   (étalonnages par nom, liste de [`calibs`]), `--combines` (`meilleure`, `union`, `moyenne`),
//!   `--decoders` (`entier_lot16`, `flottant`, `flottant_sur_i8`, `entier_lot16_echelle4` ;
//!   donnée, cette liste s'applique à TOUS les codes, le flottant compris, sur la permutation
//!   « etat-labo » ; les deux derniers seulement avec un étalonnage oracle) ;
//! - `--split-visits` : un état affiché deux fois dans la rafale (deux passages du cycle) est
//!   évalué comme deux états (une visite = un groupe d'observations clos par l'assembleur) au
//!   lieu d'être réuni en un seul ; sans l'option, réunion comme avant ;
//! - sorties nouvelles : `state_obs.csv` (par état et visite : images, observations, rangées
//!   propres par observation, cellules observées, erreur dure de la moyenne) et
//!   `state_codes.csv` (par état, visite, étalonnage, règle, décodeur et code : blocs, blocs
//!   corrects, mots faux, itérations) ; sans `--calibs`, `state_codes.csv` omet les variantes
//!   de balayage.
//!
//! # Vecteurs figés de `crates/fast/tests/vectors/`
//!
//! Les deux fichiers de `tests/vectors/` sont PRODUITS PAR LE CODE DU LABO au moyen de l'outil
//! hors workspace `crates/fast/labreplay` (comme `crates/softfec/labref`) :
//! `lab_frame_vectors.txt` (empreintes du rendu d'une trame réduite, niveaux des pilotes,
//! permutation « etat ») et `lab_front_vectors.txt` (sorties du front du labo sur les captures
//! synthétiques dégradées de `tests/common/synth.rs`, fichier que l'outil inclut aussi). Si
//! `synth.rs` change, les régénérer. Régénération (aucune modification de `research/lab/`) :
//!
//! ```text
//! source tools/env.sh
//! cd crates/fast/labreplay
//! cp ../../../research/lab/Cargo.lock .        # mêmes versions que le labo, résolution hors ligne
//! CARGO_TARGET_DIR=../../../target/ff1-labreplay \
//!     cargo run --release --offline -- vectors ../tests/vectors
//! rm Cargo.lock                       # non versionné
//! git diff --stat ../tests/vectors    # vide tant que ni le labo ni le format n'ont changé
//! ```
//!
//! Le rejeu de la rafale réelle A-d1 (`labreplay run`) est décrit dans
//! `research/reports/FF1_L1_rejeu.md`.

mod eval;
mod ff1;
mod ff1blocs;
mod ff1cap;
mod ff1edge;
mod ff1ref;
mod ff1run;
/// Charges FF1 et caméra synthétique générique, partagées avec les tests de `vq-fast`.
#[path = "../../tests/common/ff1sim.rs"]
mod ff1sim;
mod oracle;
/// Trame réduite et caméra synthétique, partagées avec les tests de `vq-fast`.
#[path = "../../tests/common/synth.rs"]
mod synth;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::fs::File;
use std::io::{BufReader, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use eval::{states_wilson95, Gmi};
use rayon::prelude::*;
use vq_fast::assemble::{combine, AssembledState, Combine, StateAssembler};
use vq_fast::calib::{mixture, nobs_class, pilots};
use vq_fast::front::{
    CondFormat, FrameGeometry, FrameInput, FrontEnd, FrontOptions, LabFrameFormat, StateObservation,
};
use vq_fast::{interleave, CycleSchedule, FrameLayout};
use vq_lab_core as lab;
use vq_softfec::{
    quantize_llr, BatchScratch, FloatMinSum, FloatScratch, IntMinSum, LdpcCode, BATCH, LLR_SCALE,
};

type Res<T> = Result<T, String>;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let r = match args.first().map(String::as_str) {
        Some("vectors") => match args.get(1) {
            Some(p) => vectors(Path::new(p)),
            None => Err("usage : vectors <répertoire>".into()),
        },
        Some("run") => run(&args[1..]),
        Some("render-check") => match args.get(1) {
            Some(p) => ff1::render_check(Path::new(p)),
            None => Err("usage : render-check <répertoire de sortie>".into()),
        },
        Some("sim") => ff1::sim(&args[1..]),
        // Diagnostic référencé d'une rafale FF1 du produit (src/ff1run.rs) : code de retour propre.
        Some("ff1-run") => match ff1run::run(&args[1..]) {
            Ok(code) => std::process::exit(code),
            Err(e) => Err(e),
        },
        // Analyse spatiale référencée (bord gauche, src/ff1edge.rs) et bords des captures de
        // cadrage de la trame du labo.
        Some("ff1-edge") => ff1edge::run(&args[1..]),
        Some("ff1-edge-lab") => ff1edge::run_lab(&args[1..]),
        // Modèle de canal mesuré (budget de capacité, src/ff1cap.rs).
        Some("ff1-cap") => ff1cap::run(&args[1..]),
        // Blocs conditionnés sur le motif émis (piste (3), super-blocs ; src/ff1blocs.rs).
        Some("ff1-blocs") => ff1blocs::run(&args[1..]),
        _ => Err(
            "usage : ff1-labreplay vectors <fichier> | run --capture … | ff1-run --capture … --file … --txlog … --out … | ff1-edge (mêmes options) | ff1-edge-lab --capture … --out … | render-check <rép.> | sim --out <rép.> (voir src/main.rs et src/ff1run.rs)".into(),
        ),
    };
    if let Err(e) = r {
        eprintln!("erreur : {e}");
        std::process::exit(1);
    }
}

// ---------------------------------------------------------------------------------------------
// Vecteurs figés (produits par le CODE DU LABO).

const VEC_CAMPAIGN: &str = r#"{"format":"vqlab-campaign-1","name":"ff1-l1-vecteurs","seed":2026120399,"conditions":[{"label":"bin-c2","modulation":"binary","cell_px":2,"hold":2,"duration_s":0.1},{"label":"bin-c3","modulation":"binary","cell_px":3,"hold":2,"duration_s":0.1}]}"#;

fn vectors(dir: &Path) -> Res<()> {
    let out = dir.join("lab_frame_vectors.txt");
    let out = out.as_path();
    let c = lab::Campaign::from_json(VEC_CAMPAIGN).map_err(|e| e.to_string())?;
    let reg = lab::ModulationRegistry::default();
    let r = lab::FrameRenderer::new(&c, &reg, 1280, 800, 60.0).map_err(|e| e.to_string())?;
    let mut s = String::new();
    writeln!(
        s,
        "# Vecteurs figés de vq-fast, PRODUITS PAR LE CODE DU LABO (vq-lab-core) :"
    )
    .ok();
    writeln!(
        s,
        "# ff1-labreplay vectors (crates/fast/labreplay). Campagne : {VEC_CAMPAIGN}"
    )
    .ok();
    writeln!(s, "# Écran 1280 × 800 à 60 Hz. Ne pas modifier à la main.").ok();
    writeln!(s, "campaign_tag {:08X}", c.tag()).ok();
    writeln!(s, "seed {}", c.seed).ok();
    writeln!(s, "screen 1280 800 60").ok();
    writeln!(s, "schedule_total {}", r.schedule.total).ok();
    for (i, p) in r.plans.iter().enumerate() {
        let g = p.grid;
        writeln!(
            s,
            "grid {i} {} {} {} {} {} {}",
            g.cols,
            g.rows,
            g.x0,
            g.y0,
            g.pilot_count(),
            g.data_cells()
        )
        .ok();
    }
    for cond in 0..2u16 {
        for state in 0..3u32 {
            let img = r.render_gray(cond, state).map_err(|e| e.to_string())?;
            writeln!(s, "render {cond} {state} {:08X}", vq_wire::crc32c(&img)).ok();
            let lv: Vec<String> = (0..24)
                .map(|i| r.pilot_level(cond, state, i, 0).to_string())
                .collect();
            writeln!(s, "pilots {cond} {state} {}", lv.join(",")).ok();
        }
    }
    let seed = lab::softcode::CodesOptions::default().seed;
    writeln!(s, "etat_seed {seed:016X}").ok();
    for n in [100usize, 489_450, 1_102_500] {
        let p = lab::ldpc::permutation(n, lab::prng::mix64(seed ^ n as u64));
        let head: Vec<String> = p.iter().take(12).map(|x| x.to_string()).collect();
        let mut h = 0u64;
        for &x in &p {
            h = lab::prng::mix64(h ^ u64::from(x));
        }
        writeln!(s, "perm_etat {n} {:016X} {}", h, head.join(",")).ok();
    }
    std::fs::write(out, s).map_err(|e| e.to_string())?;
    println!("vecteurs écrits : {}", out.display());
    lab_front_vectors(&c, &reg, &dir.join("lab_front_vectors.txt"))
}

/// Valeurs attendues du FRONT DU LABO (`vq_lab_core::Analyzer`) sur les captures synthétiques
/// dégradées de `tests/common/synth.rs` (flou, bruit, vignetage, déformation locale, obturateur
/// déroulant, marqueur effacé) : `tests/front_robustness.rs` exige les mêmes du front produit.
fn lab_front_vectors(c: &lab::Campaign, reg: &lab::ModulationRegistry, out: &Path) -> Res<()> {
    let fmt = synth::format(c.seed, c.tag());
    let mut s = String::new();
    writeln!(
        s,
        "# Valeurs attendues du FRONT DU LABO (vq_lab_core::Analyzer) sur les captures synthétiques"
    )
    .ok();
    writeln!(
        s,
        "# de tests/common/synth.rs ; produit par `ff1-labreplay vectors` (crates/fast/labreplay)."
    )
    .ok();
    writeln!(
        s,
        "# frame <scénario> <image> <verrouillée> <marqueurs> <bandeau haut> <bandeau bas> <fraction propre>"
    )
    .ok();
    writeln!(
        s,
        "# obs <cond> <état> <cellules valides> <CRC32C des f32 (NaN canonique)> <somme des valides>"
    )
    .ok();
    writeln!(
        s,
        "# samples <indice>=<valeur souple> (256 cellules à pas régulier). Ne pas modifier à la main."
    )
    .ok();
    let hdr = |h: Option<(u16, u32)>| h.map_or("-".to_string(), |(c, s)| format!("{c}:{s}"));
    for (name, frames) in synth::SCENARIOS {
        type Sink = Arc<Mutex<Vec<(u64, u16, u32, Vec<f32>)>>>;
        let sink: Sink = Arc::default();
        let s2 = sink.clone();
        let mut an = lab::Analyzer::new(
            c,
            reg,
            lab::AnalyzeOptions {
                screen: Some((synth::W, synth::H)),
                refresh_hz: Some(60.0),
                ..Default::default()
            },
        )
        .map_err(|e| e.to_string())?;
        an.set_soft_sink(Box::new(move |ob: &lab::analyze::SoftObservation<'_>| {
            let soft = ob
                .decisions
                .iter()
                .map(|d| if d.valid { d.soft } else { f32::NAN })
                .collect();
            s2.lock()
                .expect("verrou")
                .push((ob.frame, ob.cond, ob.state, soft));
        }));
        for frame in 0..frames {
            let (cam, shot, _) = synth::scenario(&fmt, name, frame);
            let rec = lab::FrameRecord {
                index: frame,
                sensor_timestamp_ns: Some(frame as i64 * 33_333_333),
                exposure_ns: None,
                iso: None,
                frame_duration_ns: None,
                rolling_shutter_skew_ns: None,
                focus_distance: None,
                luma_offset: None,
                chroma_offset: None,
                dropped_before: None,
            };
            an.process(&rec, &shot, cam.sw, cam.sh, None)
                .map_err(|e| e.to_string())?;
        }
        let report = an.finish();
        let mut obs = std::mem::take(&mut *sink.lock().expect("verrou"));
        obs.sort_by_key(|o| (o.0, o.1, o.2));
        for fr in &report.frames {
            writeln!(
                s,
                "frame {name} {} {} {} {} {} {:.9}",
                fr.index,
                u8::from(fr.locked),
                fr.markers,
                hdr(fr.header_top),
                hdr(fr.header_bottom),
                fr.clean_row_fraction
            )
            .ok();
            for (_, cond, state, soft) in obs.iter().filter(|o| o.0 == fr.index) {
                let mut bytes = Vec::with_capacity(soft.len() * 4);
                for &v in soft {
                    bytes.extend_from_slice(&synth::soft_bits(v).to_le_bytes());
                }
                let valid = soft.iter().filter(|v| v.is_finite()).count();
                let sum: f64 = soft
                    .iter()
                    .filter(|v| v.is_finite())
                    .map(|&v| f64::from(v))
                    .sum();
                writeln!(
                    s,
                    "obs {cond} {state} {valid} {:08X} {sum:.6}",
                    vq_wire::crc32c(&bytes)
                )
                .ok();
                let samples: Vec<String> = synth::sample_indices(soft.len())
                    .into_iter()
                    .map(|i| {
                        if soft[i].is_finite() {
                            format!("{i}={:.7}", soft[i])
                        } else {
                            format!("{i}=nan")
                        }
                    })
                    .collect();
                writeln!(s, "samples {}", samples.join(" ")).ok();
            }
        }
    }
    std::fs::write(out, s).map_err(|e| e.to_string())?;
    println!("vecteurs écrits : {}", out.display());
    Ok(())
}

// ---------------------------------------------------------------------------------------------
// Lecture du jeu, de la campagne et des CSV du labo.

#[derive(Clone, Debug)]
struct FrameRec {
    index: u64,
    ts: Option<i64>,
    exposure: Option<i64>,
    iso: Option<i64>,
    frame_duration: Option<i64>,
    skew: Option<i64>,
    focus: Option<f64>,
    luma_offset: Option<u64>,
    dropped: Option<u64>,
}

impl FrameRec {
    fn lab(&self) -> lab::FrameRecord {
        lab::FrameRecord {
            index: self.index,
            sensor_timestamp_ns: self.ts,
            exposure_ns: self.exposure,
            iso: self.iso,
            frame_duration_ns: self.frame_duration,
            rolling_shutter_skew_ns: self.skew,
            focus_distance: self.focus,
            luma_offset: self.luma_offset,
            chroma_offset: None,
            dropped_before: self.dropped,
        }
    }
}

/// Lecture du jeu par les briques de la crate d'outil `vq-replay` (MIG-9f), politique BRUTE de
/// l'outil de recherche, gardée telle quelle : lignes comme `BufRead::lines` (UTF-8 invalide =
/// erreur), JSON analysé sur la ligne NON trimée, toute ligne illisible arrête l'outil (messages
/// `e.to_string()` et « index »), aucun contrôle de `meta.json` ici (largeur et hauteur lues par
/// chaque site d'appel avec ses messages).
fn read_frames(dir: &Path) -> Res<Vec<FrameRec>> {
    let f = File::open(dir.join("frames.jsonl")).map_err(|e| e.to_string())?;
    let mut v = Vec::new();
    let mut lines = vq_replay::Utf8Lines::new(BufReader::new(f));
    while let Some((rank, line)) = lines.next_line().map_err(|e| e.to_string())? {
        let j: serde_json::Value = serde_json::from_str(line).map_err(|e| e.to_string())?;
        let r = vq_replay::FrameRecord::from_json(rank, &j).ok_or("index")?;
        v.push(FrameRec {
            index: r.index,
            ts: r.sensor_timestamp_ns,
            exposure: r.exposure_ns,
            iso: r.iso,
            frame_duration: r.frame_duration_ns,
            skew: r.rolling_shutter_skew_ns,
            focus: r.focus_distance,
            luma_offset: r.luma_offset,
            dropped: r.dropped_before,
        });
    }
    Ok(v)
}

struct LumaReader {
    f: File,
    plane: usize,
}

impl LumaReader {
    /// Politique brute : `luma_offset`, sinon `index × plan` en arithmétique native, aucun
    /// contrôle de bornes ; l'erreur est celle de la lecture (`vq_replay::read_plane_at`).
    fn read(&mut self, r: &FrameRec, buf: &mut Vec<u8>) -> Res<()> {
        let off = r.luma_offset.unwrap_or(r.index * self.plane as u64);
        vq_replay::read_plane_at(&mut self.f, off, self.plane, buf).map_err(|e| e.to_string())
    }
}

/// Champs CSV (guillemets doubles gérés).
fn csv_fields(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut q = false;
    for ch in line.chars() {
        match ch {
            '"' => q = !q,
            ',' if !q => out.push(std::mem::take(&mut cur)),
            c => cur.push(c),
        }
    }
    out.push(cur);
    out
}

fn read_csv(path: &Path) -> Res<Vec<BTreeMap<String, String>>> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{} : {e}", path.display()))?;
    let mut lines = text.lines();
    let head = csv_fields(lines.next().ok_or("CSV vide")?);
    Ok(lines
        .filter(|l| !l.trim().is_empty())
        .map(|l| head.iter().cloned().zip(csv_fields(l)).collect())
        .collect())
}

/// Format de la trame décrit par la campagne (connaissance publique du récepteur), construit
/// SANS le code du labo, puis contrôlé contre lui.
fn build_format(text: &str, refresh: f64, tag: u32) -> Res<(LabFrameFormat, Vec<String>)> {
    let j: serde_json::Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
    let seed = j["seed"].as_u64().ok_or("seed")?;
    let display = &j["display"];
    let (w, h) = (
        display["width"].as_u64().ok_or("display.width")? as u32,
        display["height"].as_u64().ok_or("display.height")? as u32,
    );
    let layout = FrameLayout::lab_v2(w, h).ok_or("écran")?;
    let mut sched = Vec::new();
    let mut conds = Vec::new();
    let mut labels = Vec::new();
    for c in j["conditions"].as_array().ok_or("conditions")? {
        let get_u = |k: &str, d: u64| c.get(k).and_then(|x| x.as_u64()).unwrap_or(d);
        let modulation = c["modulation"].as_str().unwrap_or("");
        let channels = c.get("channels").and_then(|x| x.as_str()).unwrap_or("luma");
        let levels = get_u("levels", 2);
        let space = c
            .get("level_space")
            .and_then(|x| x.as_str())
            .unwrap_or("srgb");
        let range = c
            .get("level_range")
            .and_then(|x| x.as_array())
            .map(|a| {
                [
                    a[0].as_u64().unwrap_or(0) as u8,
                    a[1].as_u64().unwrap_or(255) as u8,
                ]
            })
            .unwrap_or([0, 255]);
        let binary = modulation == "binary" && channels == "luma" && levels == 2 && space == "srgb";
        sched.push((
            c["duration_s"].as_f64().ok_or("duration_s")?,
            get_u("hold", 1) as u32,
        ));
        conds.push(CondFormat {
            binary,
            cell_px: get_u("cell_px", 1) as u32,
            pilot_spacing: get_u("pilot_spacing", 8) as u32,
            level_codes: vec![range[0], range[1]],
            ramp: if binary {
                vec![
                    (0, None),
                    (range[0], Some(0)),
                    (range[1], Some(1)),
                    (255, None),
                ]
            } else {
                Vec::new()
            },
        });
        labels.push(c["label"].as_str().unwrap_or("").to_string());
    }
    Ok((
        LabFrameFormat {
            layout,
            schedule: CycleSchedule::from_durations(&sched, refresh),
            seed,
            campaign_tag: tag,
            conds,
        },
        labels,
    ))
}

/// Contrôle du format construit contre le rendu du labo (comparaison seulement).
fn check_format(fmt: &LabFrameFormat, r: &lab::FrameRenderer) -> Res<String> {
    let mut msg = String::new();
    let s = &r.schedule;
    if s.total != fmt.schedule.total || s.offsets != fmt.schedule.offsets {
        return Err("cycle d'états différent du labo".into());
    }
    let mut n = 0;
    for (i, c) in fmt.conds.iter().enumerate() {
        if !c.binary {
            continue;
        }
        let g = fmt.grid(i as u16).ok_or("grille")?;
        let p = &r.plans[i];
        let lg = p.grid;
        if (g.cols, g.rows, g.x0, g.y0, g.pilot_count(), g.data_cells())
            != (
                lg.cols,
                lg.rows,
                lg.x0,
                lg.y0,
                lg.pilot_count(),
                lg.data_cells(),
            )
            || p.levels.codes != c.level_codes
            || p.ramp.len() != c.ramp.len()
            || p.ramp
                .iter()
                .zip(&c.ramp)
                .any(|(a, b)| a.rgb[0] != b.0 || a.level != b.1)
        {
            return Err(format!(
                "condition {i} : géométrie ou niveaux différents du labo"
            ));
        }
        n += 1;
    }
    writeln!(
        msg,
        "format contrôlé contre le labo : {n} conditions binaires, cycle de {} états",
        s.total
    )
    .ok();
    Ok(msg)
}

// ---------------------------------------------------------------------------------------------
// Rejeu.

struct Opts {
    capture: PathBuf,
    campaign: PathBuf,
    lab: PathBuf,
    out: PathBuf,
    conds: Vec<u16>,
    lab_compare: bool,
    float: bool,
    /// Étalonnages retenus (`None` : tous).
    calibs: Option<Vec<String>>,
    /// Règles de combinaison retenues (`None` : toutes).
    combines: Option<Vec<String>>,
    /// Décodeurs retenus, appliqués à tous les codes (`None` : choix par défaut par code).
    decoders: Option<Vec<String>>,
    /// Visites d'un même état évaluées séparément.
    split_visits: bool,
}

/// Décodeurs connus de `--decoders`.
const DECODERS: [&str; 4] = [
    "entier_lot16",
    "flottant",
    "flottant_sur_i8",
    "entier_lot16_echelle4",
];

fn list(v: &str) -> Vec<String> {
    v.split(',')
        .filter(|x| !x.is_empty())
        .map(str::to_string)
        .collect()
}

fn parse_opts(a: &[String]) -> Res<Opts> {
    let mut o = Opts {
        capture: PathBuf::new(),
        campaign: PathBuf::new(),
        lab: PathBuf::new(),
        out: PathBuf::new(),
        conds: vec![2, 15, 16],
        lab_compare: true,
        float: true,
        calibs: None,
        combines: None,
        decoders: None,
        split_visits: false,
    };
    let mut i = 0;
    while i < a.len() {
        let v = || {
            a.get(i + 1)
                .cloned()
                .ok_or(format!("valeur manquante après {}", a[i]))
        };
        match a[i].as_str() {
            "--capture" => o.capture = v()?.into(),
            "--campaign" => o.campaign = v()?.into(),
            "--lab" => o.lab = v()?.into(),
            "--out" => o.out = v()?.into(),
            "--conds" => {
                o.conds = v()?
                    .split(',')
                    .map(|x| x.parse::<u16>().map_err(|e| e.to_string()))
                    .collect::<Res<_>>()?
            }
            "--no-lab-compare" => {
                o.lab_compare = false;
                i -= 1;
            }
            "--no-float" => {
                o.float = false;
                i -= 1;
            }
            "--calibs" => o.calibs = Some(list(&v()?)),
            "--combines" => o.combines = Some(list(&v()?)),
            "--decoders" => o.decoders = Some(list(&v()?)),
            "--split-visits" => {
                o.split_visits = true;
                i -= 1;
            }
            x => return Err(format!("option inconnue {x}")),
        }
        i += 2;
    }
    if o.out.as_os_str().is_empty() || o.capture.as_os_str().is_empty() {
        return Err("--capture et --out exigés".into());
    }
    // Noms contrôlés : une faute de frappe ne doit pas donner un rejeu vide en silence.
    if let Some(l) = &o.calibs {
        let known: Vec<&str> = calibs().iter().map(|c| c.0).collect();
        if let Some(x) = l.iter().find(|x| !known.contains(&x.as_str())) {
            let known = known.join(",");
            return Err(format!("étalonnage inconnu {x} (connus : {known})"));
        }
    }
    if let Some(l) = &o.combines {
        let known = [Combine::Best, Combine::Union, Combine::Mean].map(Combine::name);
        if let Some(x) = l.iter().find(|x| !known.contains(&x.as_str())) {
            let known = known.join(",");
            return Err(format!("règle inconnue {x} (connues : {known})"));
        }
    }
    if let Some(l) = &o.decoders {
        if let Some(x) = l.iter().find(|x| !DECODERS.contains(&x.as_str())) {
            let known = DECODERS.join(",");
            return Err(format!("décodeur inconnu {x} (connus : {known})"));
        }
    }
    Ok(o)
}

/// Avertissements : restrictions valides qui laissent des sorties vides ou partielles (écrits sur
/// la sortie d'erreur et dans `summary.txt`).
fn restriction_warnings(o: &Opts) -> Vec<String> {
    let mut w = Vec::new();
    if o.combines
        .as_ref()
        .is_some_and(|l| !l.iter().any(|x| x == Combine::Mean.name()))
    {
        w.push(
            "AVERTISSEMENT : « moyenne » absente de --combines : ff1_blocks.csv et state_obs.csv              ne contiendront que leur en-tête (remplis par la seule règle moyenne)"
                .to_string(),
        );
    }
    if let Some(d) = &o.decoders {
        if !d.iter().any(|x| x == "entier_lot16") {
            w.push(
                "AVERTISSEMENT : « entier_lot16 » absent de --decoders : block_pattern.csv vide,                  et aucune ligne pour les permutations autres que « etat-labo »"
                    .to_string(),
            );
        }
        let diag = d
            .iter()
            .any(|x| x == "flottant_sur_i8" || x == "entier_lot16_echelle4");
        let any_oracle = calibs().iter().any(|(name, c, _)| {
            matches!(c, Calib::Oracle(_))
                && o.calibs
                    .as_ref()
                    .is_none_or(|l| l.iter().any(|x| x == name))
        });
        if diag && !any_oracle {
            w.push(
                "AVERTISSEMENT : « flottant_sur_i8 » et « entier_lot16_echelle4 » ne tournent                  qu'avec un étalonnage oracle ; aucun n'est retenu par --calibs : aucune ligne"
                    .to_string(),
            );
        }
    }
    w
}

/// Décodeurs appliqués à un code : choix par défaut (inchangé : flottant seulement pour les
/// codes marqués, et diagnostics de l'oracle), ou liste `--decoders` appliquée à tous les codes
/// (flottant et diagnostics seulement sur la permutation « etat-labo », diagnostics seulement
/// avec un étalonnage oracle).
fn decoders_for(
    requested: Option<&[String]>,
    code_float: bool,
    pname: &str,
    is_oracle: bool,
) -> Vec<&'static str> {
    match requested {
        None => {
            if code_float && pname == "etat-labo" {
                if is_oracle {
                    // Diagnostics : flottant sur les MÊMES LLR quantifiés que l'entier ; entier
                    // à l'échelle 4 (saturation à ± 31,75 Np).
                    vec![
                        "entier_lot16",
                        "flottant",
                        "flottant_sur_i8",
                        "entier_lot16_echelle4",
                    ]
                } else {
                    vec!["entier_lot16", "flottant"]
                }
            } else {
                vec!["entier_lot16"]
            }
        }
        Some(l) => DECODERS
            .iter()
            .copied()
            .filter(|d| l.iter().any(|x| x == d))
            .filter(|&d| match d {
                "entier_lot16" => true,
                "flottant" => pname == "etat-labo",
                _ => pname == "etat-labo" && is_oracle,
            })
            .collect(),
    }
}

/// Durées par étape.
#[derive(Default)]
struct Timings(BTreeMap<String, Vec<f64>>);

impl Timings {
    fn add(&mut self, k: &str, ms: f64) {
        self.0.entry(k.to_string()).or_default().push(ms);
    }
    fn csv(&self) -> String {
        let mut s = String::from("stage,n,mean_ms,median_ms,p95_ms,max_ms,total_ms\n");
        for (k, v) in &self.0 {
            let mut w = v.clone();
            w.sort_by(|a, b| a.total_cmp(b));
            let n = w.len();
            let tot: f64 = w.iter().sum();
            let q = |f: f64| w[((n as f64 - 1.0) * f).round() as usize];
            writeln!(
                s,
                "{k},{n},{:.3},{:.3},{:.3},{:.3},{:.1}",
                tot / n as f64,
                q(0.5),
                q(0.95),
                w[n - 1],
                tot
            )
            .ok();
        }
        s
    }
}

fn ms(t: Instant) -> f64 {
    t.elapsed().as_secs_f64() * 1e3
}

fn fmt_hdr(h: Option<(u16, u32)>) -> String {
    h.map_or(String::new(), |(c, s)| format!("{c}:{s}"))
}

/// Calibrations comparées.
#[derive(Clone, Copy, Debug)]
enum Calib {
    Oracle(oracle::OracleKind),
    Pilots(pilots::PilotConfig),
    Mixture(mixture::MixtureConfig),
}

/// Calibrations comparées : (nom, réglage, balayage de sensibilité). Les variantes de balayage
/// (relecture L1b : nombre de cases et fenêtre de la variante a) sont décodées comme les autres
/// mais leurs motifs de succès ne sont pas écrits (`block_pattern.csv` reste < 1 Mo).
fn calibs() -> Vec<(&'static str, Calib, bool)> {
    use pilots::{PilotConfig, PilotModel};
    let p = |model, r: u32, window| {
        Calib::Pilots(PilotConfig {
            model,
            rx: r,
            ry: r,
            window,
        })
    };
    let h = |bins| PilotModel::Hist { bins };
    let m = |r: u32| {
        Calib::Mixture(mixture::MixtureConfig {
            rx: r,
            ry: r,
            ..Default::default()
        })
    };
    vec![
        ("o-gauss", Calib::Oracle(oracle::OracleKind::Gauss), false),
        ("o-hist", Calib::Oracle(oracle::OracleKind::Hist), false),
        ("a-hist64-w1", p(h(64), 1, 1), false),
        ("a-hist64-w8", p(h(64), 1, 8), false),
        ("a-hist64x2-w8", p(h(64), 2, 8), false),
        ("a-hist64x4-w8", p(h(64), 4, 8), false),
        ("a-gauss-w1", p(PilotModel::Gauss, 1, 1), false),
        ("a-gauss-w8", p(PilotModel::Gauss, 1, 8), false),
        ("a-gauss4x4-w8", p(PilotModel::Gauss, 4, 8), false),
        ("b-mix1x1", m(1), false),
        ("b-mix4x4", m(4), false),
        // Balayage de sensibilité de la variante a.
        ("a-hist16-w1", p(h(16), 1, 1), true),
        ("a-hist32-w1", p(h(32), 1, 1), true),
        ("a-hist128-w1", p(h(128), 1, 1), true),
        ("a-hist256-w1", p(h(256), 1, 1), true),
        ("a-hist16-w8", p(h(16), 1, 8), true),
        ("a-hist32-w8", p(h(32), 1, 8), true),
        ("a-hist128-w8", p(h(128), 1, 8), true),
        ("a-hist256-w8", p(h(256), 1, 8), true),
        ("a-hist64-w2", p(h(64), 1, 2), true),
        ("a-hist64x2-w1", p(h(64), 2, 1), true),
        ("a-hist64x3-w8", p(h(64), 3, 8), true),
        ("a-hist32x2-w8", p(h(32), 2, 8), true),
    ]
}

/// Codes : (n, num, den, décodé aussi en flottant par défaut). Les six premiers sont ceux des
/// lots L1 et L3 ; les suivants (lot « hauts rendements ») : codes FF1 alignés 3 à 6 puis
/// LDPC(16128, ·) aux rendements 3/4 et 5/6.
const CODES: [(usize, u32, u32, bool); 12] = [
    (16128, 1, 3, true),
    (16128, 1, 2, true),
    (18720, 1, 3, false),
    (16576, 1, 2, false),
    (18088, 4, 7, false),
    (16128, 2, 3, false),
    (18576, 2, 3, false),
    (16512, 3, 4, false),
    (18040, 4, 5, false),
    (19776, 5, 6, false),
    (16128, 3, 4, false),
    (16128, 5, 6, false),
];

/// Issue d'un bloc : (correct, faux non détecté, itérations).
type BlockOut = (bool, bool, u32);

fn decode_int(code: &LdpcCode, blocks: &[&[i8]]) -> Vec<BlockOut> {
    let dec = IntMinSum::default();
    let parts: Vec<Vec<BlockOut>> = blocks
        .par_chunks(BATCH)
        .map_init(
            || BatchScratch::<BATCH>::for_code(code),
            |s, ch| {
                let out = dec.decode_batch(code, ch, s).expect("longueurs vérifiées");
                (0..ch.len())
                    .map(|l| {
                        let zero = s.hard(l).iter().all(|&h| h == 0);
                        let o = out[l];
                        (o.converged && zero, o.converged && !zero, o.iterations)
                    })
                    .collect()
            },
        )
        .collect();
    parts.concat()
}

fn decode_float(code: &LdpcCode, blocks: &[&[f32]]) -> Vec<BlockOut> {
    let dec = FloatMinSum::default();
    blocks
        .par_iter()
        .map_init(
            || FloatScratch::for_code(code),
            |s, b| {
                let o = dec.decode(code, b, s).expect("longueurs vérifiées");
                let zero = s.hard.iter().all(|&h| h == 0);
                (o.converged && zero, o.converged && !zero, o.iterations)
            },
        )
        .collect()
}

/// Observation du labo (comparaison du portage).
struct LabObs {
    frame: u64,
    cond: u16,
    state: u32,
    soft: Vec<f32>,
}

fn run(args: &[String]) -> Res<()> {
    let o = parse_opts(args)?;
    std::fs::create_dir_all(&o.out).map_err(|e| e.to_string())?;
    let t_all = Instant::now();
    let mut summary = String::new();
    let mut timings = Timings::default();
    let targets: BTreeSet<u16> = o.conds.iter().copied().collect();

    // Campagne, format, vérité (labo).
    let text = std::fs::read_to_string(&o.campaign).map_err(|e| e.to_string())?;
    let lab_c = lab::Campaign::from_json(&text).map_err(|e| e.to_string())?;
    let refresh = lab_c.display.as_ref().map_or(120.0, |d| d.refresh_hz);
    let (fmt, labels) = build_format(&text, refresh, lab_c.tag())?;
    let reg = lab::ModulationRegistry::default();
    let renderer =
        lab::FrameRenderer::new(&lab_c, &reg, fmt.layout.width, fmt.layout.height, refresh)
            .map_err(|e| e.to_string())?;
    summary.push_str(&check_format(&fmt, &renderer)?);
    writeln!(summary, "étiquette de campagne {:08X}", lab_c.tag()).ok();
    for &c in &targets {
        if !fmt.conds[usize::from(c)].binary {
            return Err(format!("condition {c} non binaire"));
        }
    }
    let frames = read_frames(&o.capture)?;
    let meta: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(o.capture.join("meta.json")).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    let (w, h) = (
        meta["width"].as_u64().ok_or("width")? as usize,
        meta["height"].as_u64().ok_or("height")? as usize,
    );
    let mut luma = LumaReader {
        f: File::open(o.capture.join("luma.raw")).map_err(|e| e.to_string())?,
        plane: w * h,
    };
    let lab_frames = read_csv(&o.lab.join("analyse/frames.csv"))?;
    let lab_gmi = read_csv(&o.lab.join("codes/gmi.csv"))?;
    let lab_codes = read_csv(&o.lab.join("codes/codes.csv"))?;

    // ---- Passe A : toutes les images, dans l'ordre, front produit (identification de toutes,
    // démodulation des seules conditions visées), assemblage avec clôture D2.
    let mut fe = FrontEnd::new(fmt.clone(), FrontOptions::default());
    let mut asm = StateAssembler::new(fmt.schedule.total);
    let mut closed: Vec<Vec<StateObservation>> = Vec::new();
    let mut closures_online = 0usize;
    let mut buf = Vec::new();
    let mut fcsv = String::from(
        "index,sensor_timestamp_ns,locked,markers,rms_px,scale,header_top,header_bottom,\
         foreign_headers,ruler_rows,clean_row_fraction,identified_by_previous,groups,\
         lab_locked,lab_header_top,lab_header_bottom,lab_clean_row_fraction,lab_groups,\
         same_lock,same_headers,same_clean_fraction,same_groups,read_ms,locate_ms,header_ms,\
         ruler_ms,register_ms,sample_ms,equalize_ms\n",
    );
    let mut agree = [0usize; 5];
    let mut geos: Vec<(u64, Option<FrameGeometry>, Option<u16>)> = Vec::new();
    let mut target_frames: BTreeSet<u64> = BTreeSet::new();
    let lab_by_index: BTreeMap<u64, &BTreeMap<String, String>> = lab_frames
        .iter()
        .filter_map(|r| Some((r.get("index")?.parse().ok()?, r)))
        .collect();
    for rec in &frames {
        let t = Instant::now();
        luma.read(rec, &mut buf)?;
        let read_ms = ms(t);
        timings.add("lecture_image", read_ms);
        let input = FrameInput {
            index: rec.index,
            ts: rec.ts,
            dropped_before: rec.dropped.unwrap_or(0),
            luma: &buf,
            width: w,
            height: h,
        };
        let t = Instant::now();
        let mut out = fe.process(&input, &|c| targets.contains(&c));
        timings.add("front_image_total", ms(t));
        let tm = out.times;
        if out.locked {
            timings.add("front_marqueurs_homographie", tm.locate_ms);
            timings.add("front_bandeaux", tm.header_ms);
            timings.add("front_regles", tm.ruler_ms);
        }
        if !out.observations.is_empty() {
            timings.add("front_recalage", tm.register_ms);
            timings.add("front_echantillonnage", tm.sample_ms);
            timings.add("front_egalisation", tm.equalize_ms);
            target_frames.insert(rec.index);
        }
        let groups: Vec<String> = out
            .groups
            .iter()
            .map(|g| {
                if targets.contains(&g.cond) {
                    format!("{}:{}:{}", g.cond, g.state, g.valid)
                } else {
                    format!("{}:{}:~", g.cond, g.state)
                }
            })
            .collect();
        let lr = lab_by_index.get(&rec.index);
        let lget = |k: &str| lr.and_then(|r| r.get(k)).cloned().unwrap_or_default();
        let same_lock = lget("locked") == u8::from(out.locked).to_string();
        let same_hdr = lget("header_top") == fmt_hdr(out.headers[0])
            && lget("header_bottom") == fmt_hdr(out.headers[1]);
        let lab_clean: f64 = lget("clean_row_fraction").parse().unwrap_or(f64::NAN);
        let same_clean = (lab_clean - out.clean_row_fraction).abs() < 5e-7;
        // Groupes : (condition, état) identiques ; cellules valides comparées pour les
        // conditions démodulées.
        let lab_groups: Vec<(String, String, String)> = lget("groups")
            .split(';')
            .filter(|x| !x.is_empty())
            .map(|x| {
                let p: Vec<&str> = x.split(':').collect();
                (
                    p.first().unwrap_or(&"").to_string(),
                    p.get(1).unwrap_or(&"").to_string(),
                    p.get(2).unwrap_or(&"").to_string(),
                )
            })
            .collect();
        let mine: Vec<(String, String, String)> = out
            .groups
            .iter()
            .filter(|g| g.valid > 0)
            .map(|g| {
                (
                    g.cond.to_string(),
                    g.state.to_string(),
                    if targets.contains(&g.cond) {
                        g.valid.to_string()
                    } else {
                        String::new()
                    },
                )
            })
            .collect();
        let lab_groups_cmp: Vec<(String, String, String)> = lab_groups
            .iter()
            .filter(|g| g.2 != "0")
            .map(|g| {
                let t = g.0.parse::<u16>().is_ok_and(|c| targets.contains(&c));
                (
                    g.0.clone(),
                    g.1.clone(),
                    if t { g.2.clone() } else { String::new() },
                )
            })
            .collect();
        let same_groups = mine == lab_groups_cmp;
        for (k, b) in [same_lock, same_hdr, same_clean, same_groups, lr.is_some()]
            .iter()
            .enumerate()
        {
            agree[k] += usize::from(*b);
        }
        writeln!(
            fcsv,
            "{},{},{},{},{:.6},{:.6},{},{},{},{},{:.6},{},{},{},{},{},{},{},{},{},{},{},{:.2},{:.2},{:.2},{:.2},{:.2},{:.2},{:.2}",
            rec.index,
            rec.ts.map_or(String::new(), |x| x.to_string()),
            u8::from(out.locked),
            out.markers,
            out.rms_px,
            out.scale,
            fmt_hdr(out.headers[0]),
            fmt_hdr(out.headers[1]),
            out.foreign_headers,
            out.ruler_rows,
            out.clean_row_fraction,
            u8::from(out.identified_by_previous),
            groups.join(";"),
            lget("locked"),
            lget("header_top"),
            lget("header_bottom"),
            lget("clean_row_fraction"),
            lget("groups"),
            u8::from(same_lock),
            u8::from(same_hdr),
            u8::from(same_clean),
            u8::from(same_groups),
            read_ms,
            tm.locate_ms,
            tm.header_ms,
            tm.ruler_ms,
            tm.register_ms,
            tm.sample_ms,
            tm.equalize_ms
        )
        .ok();
        let dom = out.groups.iter().max_by_key(|g| g.valid).map(|g| g.cond);
        geos.push((rec.index, out.geometry, dom));
        let seen: Vec<u64> = out.groups.iter().map(|g| g.pos).collect();
        let obs = std::mem::take(&mut out.observations);
        let t = Instant::now();
        let c = asm.push_frame(&seen, rec.ts, obs);
        timings.add("assemblage_push", ms(t));
        closures_online += c.len();
        closed.extend(c);
    }
    let flushed = asm.flush();
    let closures_flush = flushed.len();
    closed.extend(flushed);
    std::fs::write(o.out.join("frames.csv"), fcsv).map_err(|e| e.to_string())?;
    writeln!(
        summary,
        "passe A : {} images lues ; accord avec analyse/frames.csv du labo : verrouillage {}/{}, \
         bandeaux {}/{}, fraction de rangées propres (±5e-7) {}/{}, groupes (cond:état, cellules \
         des conditions visées) {}/{}",
        frames.len(),
        agree[0],
        agree[4],
        agree[1],
        agree[4],
        agree[2],
        agree[4],
        agree[3],
        agree[4]
    )
    .ok();
    writeln!(
        summary,
        "images démodulées (conditions {:?}) : {:?}",
        targets,
        ranges(&target_frames)
    )
    .ok();
    writeln!(
        summary,
        "assemblage : {} états clos en ligne (règle D2), {} à la fin du flux",
        closures_online, closures_flush
    )
    .ok();

    // Dérive : homographie (coins de la zone de données) et champ de recalage, entre images
    // consécutives montrant la même condition.
    let mut drift = String::from(
        "frame_a,frame_b,cond,homography_max_px,offset_median_delta_screen_px,offset_max_delta_screen_px\n",
    );
    let mut obs_by_frame: BTreeMap<u64, Vec<&StateObservation>> = BTreeMap::new();
    for g in &closed {
        for ob in g {
            obs_by_frame.entry(ob.frame).or_default().push(ob);
        }
    }
    let mut hom_d = Vec::new();
    let mut off_d = Vec::new();
    let d = fmt.layout.data;
    let corners = [
        (f64::from(d.x0), f64::from(d.y0)),
        (f64::from(d.x1), f64::from(d.y0)),
        (f64::from(d.x1), f64::from(d.y1)),
        (f64::from(d.x0), f64::from(d.y1)),
        (f64::from(d.x0 + d.x1) / 2.0, f64::from(d.y0 + d.y1) / 2.0),
    ];
    for win in geos.windows(2) {
        let ((ia, Some(ga), ca), (ib, Some(gb), cb)) = (win[0], win[1]) else {
            continue;
        };
        let (Some(ca), Some(cb)) = (ca, cb) else {
            continue;
        };
        if ca != cb || !targets.contains(&ca) {
            continue;
        }
        let mut hm = 0f64;
        for &(x, y) in &corners {
            if let (Some(a), Some(b)) = (ga.map(x, y), gb.map(x, y)) {
                hm = hm.max((a.0 - b.0).hypot(a.1 - b.1));
            }
        }
        let (mut med, mut mx) = (f64::NAN, f64::NAN);
        if let (Some(oa), Some(ob)) = (obs_by_frame.get(&ia), obs_by_frame.get(&ib)) {
            if let (Some(a), Some(b)) = (oa.first(), ob.first()) {
                if a.offsets.d.len() == b.offsets.d.len() && a.offsets.d.len() > 1 {
                    let mut dd: Vec<f64> = a
                        .offsets
                        .d
                        .iter()
                        .zip(&b.offsets.d)
                        .map(|(p, q)| f64::from(p.0 - q.0).hypot(f64::from(p.1 - q.1)))
                        .collect();
                    dd.sort_by(|x, y| x.total_cmp(y));
                    med = dd[dd.len() / 2];
                    mx = dd[dd.len() - 1];
                    off_d.push((med, mx));
                }
            }
        }
        hom_d.push(hm);
        writeln!(drift, "{ia},{ib},{ca},{hm:.4},{med:.4},{mx:.4}").ok();
    }
    std::fs::write(o.out.join("drift.csv"), drift).map_err(|e| e.to_string())?;
    if !hom_d.is_empty() {
        hom_d.sort_by(|a, b| a.total_cmp(b));
        let mut om: Vec<f64> = off_d.iter().map(|x| x.0).collect();
        om.sort_by(|a, b| a.total_cmp(b));
        let omax = off_d.iter().map(|x| x.1).fold(0f64, f64::max);
        writeln!(
            summary,
            "dérive entre images consécutives de même condition ({} paires) : homographie \
             médiane {:.3} px capteur, max {:.3} ; champ de recalage : écart médian des médianes \
             {:.4} px écran, max {:.4}",
            hom_d.len(),
            hom_d[hom_d.len() / 2],
            hom_d[hom_d.len() - 1],
            om.get(om.len() / 2).copied().unwrap_or(f64::NAN),
            omax
        )
        .ok();
    }

    // ---- Passe B : comparaison au front du labo, cellule par cellule, sur les mêmes images
    // (fronts neufs des deux côtés, plages contiguës d'images démodulées).
    // Clé (condition, état, visite) ; visite toujours 0 sans `--split-visits` (réunion des
    // passages, comportement d'origine).
    let mut by_state: BTreeMap<(u16, u32, u32), Vec<StateObservation>> = BTreeMap::new();
    let mut visits: BTreeMap<(u16, u32), u32> = BTreeMap::new();
    for g in closed {
        let Some(first) = g.first() else { continue };
        let v = if o.split_visits {
            let e = visits.entry((first.cond, first.state)).or_insert(0);
            *e += 1;
            *e - 1
        } else {
            0
        };
        for ob in g {
            by_state.entry((ob.cond, ob.state, v)).or_default().push(ob);
        }
    }
    if o.split_visits {
        let twice = visits.values().filter(|&&v| v >= 2).count();
        writeln!(
            summary,
            "visites séparées (--split-visits) : {} états distincts, {} vus en plus d'une visite",
            visits.len(),
            twice
        )
        .ok();
    }
    if o.lab_compare {
        let mut pcsv = String::from(
            "range,frame,cond,state,lab_valid,vqfast_valid,both_valid,identical,max_abs_diff,\
             valid_mismatch,vqfast_passA_identical\n",
        );
        let (mut tot_both, mut tot_ident, mut tot_mis, mut maxd) = (0u64, 0u64, 0u64, 0f32);
        let mut n_obs = (0usize, 0usize);
        for (ri, rg) in ranges(&target_frames).iter().enumerate() {
            let sink: Arc<Mutex<Vec<LabObs>>> = Arc::default();
            let s2 = sink.clone();
            let tg = targets.clone();
            let mut an = lab::Analyzer::new(
                &lab_c,
                &reg,
                lab::AnalyzeOptions {
                    screen: Some((fmt.layout.width, fmt.layout.height)),
                    refresh_hz: Some(refresh),
                    ..Default::default()
                },
            )
            .map_err(|e| e.to_string())?;
            an.set_soft_sink(Box::new(move |ob: &lab::analyze::SoftObservation<'_>| {
                if tg.contains(&ob.cond) {
                    let soft = ob
                        .decisions
                        .iter()
                        .map(|d| if d.valid { d.soft } else { f32::NAN })
                        .collect();
                    s2.lock().expect("verrou").push(LabObs {
                        frame: ob.frame,
                        cond: ob.cond,
                        state: ob.state,
                        soft,
                    });
                }
            }));
            let mut fb = FrontEnd::new(fmt.clone(), FrontOptions::default());
            let mut mine: Vec<StateObservation> = Vec::new();
            for idx in rg.0..=rg.1 {
                let rec = &frames[idx as usize];
                luma.read(rec, &mut buf)?;
                let t = Instant::now();
                an.process(&rec.lab(), &buf, w, h, None)
                    .map_err(|e| e.to_string())?;
                timings.add("labo_front_image_total", ms(t));
                let input = FrameInput {
                    index: rec.index,
                    ts: rec.ts,
                    dropped_before: rec.dropped.unwrap_or(0),
                    luma: &buf,
                    width: w,
                    height: h,
                };
                let t = Instant::now();
                let mut out = fb.process(&input, &|c| targets.contains(&c));
                timings.add("vqfast_front_image_total_passeB", ms(t));
                mine.append(&mut out.observations);
            }
            let labv = std::mem::take(&mut *sink.lock().expect("verrou"));
            n_obs.0 += labv.len();
            n_obs.1 += mine.len();
            for lo in &labv {
                let Some(m) = mine
                    .iter()
                    .find(|m| m.frame == lo.frame && m.cond == lo.cond && m.state == lo.state)
                else {
                    writeln!(
                        pcsv,
                        "{ri},{},{},{},,absent,,,,,",
                        lo.frame, lo.cond, lo.state
                    )
                    .ok();
                    continue;
                };
                let (mut both, mut ident, mut mis, mut md) = (0u64, 0u64, 0u64, 0f32);
                for (a, b) in lo.soft.iter().zip(&m.soft) {
                    match (a.is_finite(), b.is_finite()) {
                        (true, true) => {
                            both += 1;
                            if a.to_bits() == b.to_bits() {
                                ident += 1;
                            }
                            md = md.max((a - b).abs());
                        }
                        (false, false) => {}
                        _ => mis += 1,
                    }
                }
                let pa = by_state
                    .range((m.cond, m.state, 0)..=(m.cond, m.state, u32::MAX))
                    .flat_map(|(_, v)| v.iter())
                    .find(|x| x.frame == m.frame)
                    .map(|x| {
                        x.soft
                            .iter()
                            .zip(&m.soft)
                            .filter(|(p, q)| p.to_bits() == q.to_bits())
                            .count()
                    });
                let lab_valid = lo.soft.iter().filter(|v| v.is_finite()).count();
                writeln!(
                    pcsv,
                    "{ri},{},{},{},{},{},{},{},{:e},{},{}",
                    lo.frame,
                    lo.cond,
                    lo.state,
                    lab_valid,
                    m.data_valid,
                    both,
                    ident,
                    md,
                    mis,
                    pa.map_or(String::from("absent"), |x| (x == m.soft.len()).to_string())
                )
                .ok();
                tot_both += both;
                tot_ident += ident;
                tot_mis += mis;
                maxd = maxd.max(md);
            }
        }
        std::fs::write(o.out.join("port_cells.csv"), pcsv).map_err(|e| e.to_string())?;
        writeln!(
            summary,
            "passe B (front du labo et front produit, mêmes images, fronts neufs) : \
             observations labo {} / produit {} ; cellules valides des deux côtés {} dont \
             identiques bit à bit {} ; valides d'un seul côté {} ; écart max {:e}",
            n_obs.0, n_obs.1, tot_both, tot_ident, tot_mis, maxd
        )
        .ok();
    }

    // ---- Évaluation : assemblage, étalonnage, π, décodage.
    let codes: Vec<(LdpcCode, bool)> = CODES
        .iter()
        .map(|&(n, a, b, fl)| {
            LdpcCode::standard(n, a, b)
                .map(|c| (c, fl && o.float))
                .map_err(|e| e.to_string())
        })
        .collect::<Res<_>>()?;
    let mut gcsv = String::from(
        "cond,label,combine,calib,sweep,states,cells_observed,cells_displayed,gmi_bits,s_opt,\
         gmi_opt_bits,gmi_i8_bits,s_opt_i8,lab_gmi_gauss,lab_gmi_hist,lab_cells_observed,\
         ratio_to_oracle_hist_i8\n",
    );
    // Débits : T = durée de la visite au rythme NOMINAL du format (états × tenue / cadence,
    // connus du récepteur) ; la durée corrigée par le journal de l'émetteur (`codes/gmi.csv` du
    // labo, information du côté émetteur) n'est gardée qu'en comparaison (`*_tx`).
    let mut bcsv = String::from(
        "cond,label,combine,calib,sweep,perm,code,n,k,decoder,states,blocks_displayed,\
         blocks_evaluated,blocks_ok,undetected,iter_mean,bler,utile_kio_s,utile_lo_states_kio_s,\
         utile_hi_states_kio_s,m_eff,duration_format_s,duration_tx_s,utile_tx_kio_s,\
         utile_lo_states_tx_kio_s,decode_ms,lab_blocks_ok_gauss_etat\n",
    );
    let mut patcsv = String::from("cond,label,combine,calib,perm,code,decoder,state,pattern\n");
    let mut ff1csv = String::from(
        "cond,label,code_id,code,states,blocks_evaluated,blocks_ok,wrong_payload,not_converged,crc_mismatch,erased,mean_iterations,total_ms,decode_ms\n",
    );
    let mut scsv = String::from(
        "cond,label,state,combine,frames,observations,cells_observed,cells_displayed,\
         cells_2plus_obs,pilots_observed,pilots_displayed,bit_errors,ber_hard,clean_rows_union\n",
    );
    // Lot « hauts rendements » : par état et visite (moyenne des observations), puis par état,
    // visite, étalonnage, règle, permutation, décodeur et code.
    let mut socsv = String::from(
        "cond,label,state,visit,first_frame,last_frame,frames,observations,obs_clean_row_fraction,\
         obs_complete95,rows,clean_rows_union,cells_observed,cells_displayed,cells_2plus_obs,\
         pilots_observed,pilots_displayed,bit_errors,ber_hard\n",
    );
    let mut sccsv = String::from(
        "cond,label,state,visit,first_frame,combine,calib,sweep,perm,decoder,code,n,k,blocks,\
         blocks_ok,undetected,iter_sum,iter_max\n",
    );
    if o.calibs.is_some() || o.combines.is_some() || o.decoders.is_some() || o.split_visits {
        writeln!(
            summary,
            "restrictions : étalonnages {} ; règles {} ; décodeurs {} ; visites {}",
            o.calibs.as_ref().map_or("tous".into(), |l| l.join(",")),
            o.combines.as_ref().map_or("toutes".into(), |l| l.join(",")),
            o.decoders
                .as_ref()
                .map_or("par défaut".into(), |l| l.join(",")),
            if o.split_visits {
                "séparées"
            } else {
                "réunies"
            }
        )
        .ok();
    }
    for w in restriction_warnings(&o) {
        eprintln!("{w}");
        writeln!(summary, "{w}").ok();
    }
    for &cond in &targets {
        let label = labels[usize::from(cond)].clone();
        let lab_g = lab_gmi.iter().find(|r| {
            r.get("label") == Some(&label) && r.get("class").map(String::as_str) == Some("*")
        });
        let sched = &fmt.schedule;
        let duration = f64::from(sched.states[usize::from(cond)]) / sched.states_per_s(cond);
        let duration_tx: f64 = lab_g
            .and_then(|r| r.get("duration_s"))
            .and_then(|x| x.parse().ok())
            .unwrap_or(f64::NAN);
        let lab_obs: String = lab_g
            .and_then(|r| r.get("symbols_observed"))
            .cloned()
            .unwrap_or_default();
        // (état, visite) ; ordre des états (fenêtre causale des étalonnages) : numéro d'état comme
        // avant, ou, visites séparées, ordre chronologique (première image de la visite).
        let firsts: BTreeMap<(u32, u32), u64> = by_state
            .iter()
            .filter(|(k, _)| k.0 == cond)
            .map(|(k, v)| {
                (
                    (k.1, k.2),
                    v.iter().map(|ob| ob.frame).min().unwrap_or(u64::MAX),
                )
            })
            .collect();
        let first_frame = |k: &(u32, u32)| -> u64 { firsts.get(k).copied().unwrap_or(u64::MAX) };
        let mut states: Vec<(u32, u32)> = firsts.keys().copied().collect();
        if o.split_visits {
            states.sort_by_key(|k| (first_frame(k), *k));
        }
        if states.is_empty() {
            writeln!(summary, "{label} : aucun état observé").ok();
            continue;
        }
        let truth: BTreeMap<u32, Vec<u8>> = states
            .iter()
            .map(|&(s, _)| {
                (
                    s,
                    renderer
                        .symbols(cond, s)
                        .iter()
                        .map(|&x| (x & 1) as u8)
                        .collect(),
                )
            })
            .collect();
        let ncell = fmt.grid(cond).ok_or("grille")?.data_cells();
        let perm_lab = interleave::lab_state(ncell);
        let perm_ff1 = interleave::ff1(ncell);
        let combines: Vec<Combine> = [Combine::Best, Combine::Union, Combine::Mean]
            .into_iter()
            .filter(|c| {
                o.combines
                    .as_ref()
                    .is_none_or(|l| l.iter().any(|x| x == c.name()))
            })
            .collect();
        let ncomb = combines.len();
        for (ci, how) in combines.into_iter().enumerate() {
            let t = Instant::now();
            let mut asm_keys: Vec<(u32, u32)> = Vec::with_capacity(states.len());
            let asm_states: Vec<AssembledState> = states
                .iter()
                .filter_map(|k| {
                    let v: Vec<&StateObservation> = by_state[&(cond, k.0, k.1)].iter().collect();
                    let st = combine(&v, how)?;
                    asm_keys.push(*k);
                    Some(st)
                })
                .collect();
            timings.add(
                &format!("combine_{}", how.name()),
                ms(t) / asm_states.len() as f64,
            );
            let asm_first: Vec<u64> = asm_keys.iter().map(first_frame).collect();
            if how == Combine::Mean {
                // Lot L3 : chaîne de décodage produit de FF1 (BlockCodec, π FF1) en coset.
                ff1csv.push_str(&ff1::coset_chain(
                    cond,
                    &label,
                    &asm_states,
                    &truth,
                    fmt.campaign_tag,
                ));
            }
            for (ks, st) in asm_keys.iter().zip(&asm_states) {
                let bits = &truth[&st.state];
                let (mut obs, mut err, mut two) = (0u64, 0u64, 0u64);
                for (i, &y) in st.soft.iter().enumerate() {
                    if st.nobs[i] > 0 && y.is_finite() {
                        obs += 1;
                        two += u64::from(st.nobs[i] >= 2);
                        err += u64::from(u8::from(y >= 0.5) != bits[i]);
                    }
                }
                let pil = st.pilot_nobs.iter().filter(|&&n| n > 0).count();
                let group = &by_state[&(cond, ks.0, ks.1)];
                if how == Combine::Mean {
                    // Par état et visite : observations et leurs rangées propres (une
                    // observation « complète » a ≥ 95 % de rangées propres), couverture.
                    let rows = st.grid.rows as usize;
                    let fr: Vec<f64> = group
                        .iter()
                        .map(|ob| {
                            ob.row_clean.iter().filter(|&&c| c).count() as f64 / rows.max(1) as f64
                        })
                        .collect();
                    let union = group.iter().fold(vec![false; rows], |mut acc, ob| {
                        for (a, &c) in acc.iter_mut().zip(&ob.row_clean) {
                            *a |= c;
                        }
                        acc
                    });
                    let frames: Vec<u64> = group.iter().map(|ob| ob.frame).collect();
                    writeln!(
                        socsv,
                        "{cond},{label},{},{},{},{},{},{},{},{},{rows},{},{obs},{},{two},{pil},{},{err},{:.6e}",
                        st.state,
                        ks.1,
                        frames.iter().min().copied().unwrap_or(0),
                        frames.iter().max().copied().unwrap_or(0),
                        frames.iter().map(u64::to_string).collect::<Vec<_>>().join(";"),
                        group.len(),
                        fr.iter().map(|x| format!("{x:.4}")).collect::<Vec<_>>().join(";"),
                        fr.iter().filter(|&&x| x >= 0.95).count(),
                        union.iter().filter(|&&x| x).count(),
                        st.soft.len(),
                        st.pilot_soft.len(),
                        err as f64 / obs.max(1) as f64,
                    )
                    .ok();
                }
                let rows_union =
                    group
                        .iter()
                        .fold(vec![false; st.grid.rows as usize], |mut acc, ob| {
                            for (a, &c) in acc.iter_mut().zip(&ob.row_clean) {
                                *a |= c;
                            }
                            acc
                        });
                writeln!(
                    scsv,
                    "{cond},{label},{},{},{},{},{obs},{},{two},{pil},{},{err},{:.6e},{}",
                    st.state,
                    how.name(),
                    st.frames
                        .iter()
                        .map(|f| f.to_string())
                        .collect::<Vec<_>>()
                        .join(";"),
                    group.len(),
                    st.soft.len(),
                    st.pilot_soft.len(),
                    err as f64 / obs.max(1) as f64,
                    rows_union.iter().filter(|&&x| x).count()
                )
                .ok();
            }
            if ci + 1 == ncomb {
                // Observations de la condition devenues inutiles après la dernière règle :
                // mémoire rendue avant les décodages (≈ 4,4 Mo par observation en 2 px).
                by_state.retain(|k, _| k.0 != cond);
            }
            let mut oracle_hist_gmi_i8 = f64::NAN;
            let chosen = calibs()
                .into_iter()
                .filter(|c| o.calibs.as_ref().is_none_or(|l| l.iter().any(|x| x == c.0)));
            for (cname, calib, sweep) in chosen {
                // LLR par état (i8 ; f32 pour l'oracle).
                let t = Instant::now();
                let mut state_ms: Vec<f64> = Vec::new();
                let mut llr_i8: Vec<Vec<i8>> = Vec::new();
                let mut llr_f32: Vec<Option<Vec<f32>>> = Vec::new();
                match calib {
                    Calib::Oracle(kind) => {
                        let classes: Vec<Vec<u8>> = asm_states
                            .iter()
                            .map(|s| {
                                s.nobs
                                    .iter()
                                    .map(|&n| {
                                        if how == Combine::Mean {
                                            nobs_class(n) as u8
                                        } else {
                                            0
                                        }
                                    })
                                    .collect()
                            })
                            .collect();
                        let ost: Vec<oracle::OracleState<'_>> = asm_states
                            .iter()
                            .zip(&classes)
                            .map(|(s, c)| oracle::OracleState {
                                state: s.state,
                                soft: &s.soft,
                                bits: &truth[&s.state],
                                class: c,
                            })
                            .collect();
                        let models = oracle::OracleModels::fit(&ost);
                        for os in &ost {
                            let l = models.llrs(kind, os);
                            llr_i8.push(l.iter().map(|&x| quantize_llr(x, LLR_SCALE)).collect());
                            llr_f32.push(Some(l));
                        }
                    }
                    Calib::Pilots(cfg) => {
                        let mut pc = pilots::PilotCalibrator::new(cfg)
                            .ok_or(format!("réglages invalides {cname}"))?;
                        for s in &asm_states {
                            let t1 = Instant::now();
                            llr_i8.push(pc.calibrate(s).0);
                            state_ms.push(ms(t1));
                            llr_f32.push(None);
                        }
                    }
                    Calib::Mixture(cfg) => {
                        for s in &asm_states {
                            let t1 = Instant::now();
                            let (l, _) = mixture::calibrate(s, &cfg)
                                .ok_or(format!("réglages ou état invalides {cname}"))?;
                            state_ms.push(ms(t1));
                            llr_i8.push(l);
                            llr_f32.push(None);
                        }
                    }
                }
                // Variantes aveugles : une durée PAR ÉTAT (n = 18 par règle) ; oracle : ajustement
                // commun aux états d'une condition, durée moyenne par état (n = 3 par règle).
                if state_ms.is_empty() {
                    timings.add(
                        &format!("calib_{cname}_{}_moyenne_par_etat_de_condition", how.name()),
                        ms(t) / asm_states.len() as f64,
                    );
                } else {
                    for &x in &state_ms {
                        timings.add(&format!("calib_{cname}_{}_par_etat", how.name()), x);
                    }
                }
                // GMI (évaluation : signée par les bits émis).
                let mut g32 = Gmi::default();
                let mut g8 = Gmi::default();
                for (k, s) in asm_states.iter().enumerate() {
                    let bits = &truth[&s.state];
                    for i in 0..s.soft.len() {
                        if s.nobs[i] == 0 || !s.soft[i].is_finite() {
                            continue;
                        }
                        let sg = if bits[i] == 1 { -1.0 } else { 1.0 };
                        g8.add(sg * f32::from(llr_i8[k][i]) / LLR_SCALE);
                        if let Some(l) = &llr_f32[k] {
                            g32.add(sg * l[i]);
                        }
                    }
                }
                let r8 = g8.result();
                let r32 = g32.result();
                if cname == "o-hist" {
                    oracle_hist_gmi_i8 = r8.gmi;
                }
                writeln!(
                    gcsv,
                    "{cond},{label},{},{cname},{},{},{},{},{},{},{},{:.6},{:.4},{},{},{},{:.4}",
                    how.name(),
                    u8::from(sweep),
                    asm_states.len(),
                    g8.n,
                    asm_states.len() * ncell,
                    if g32.n > 0 {
                        format!("{:.6}", r32.gmi)
                    } else {
                        String::new()
                    },
                    if g32.n > 0 {
                        format!("{:.4}", r32.s_opt)
                    } else {
                        String::new()
                    },
                    if g32.n > 0 {
                        format!("{:.6}", r32.gmi_opt)
                    } else {
                        String::new()
                    },
                    r8.gmi,
                    r8.s_opt,
                    lab_g
                        .and_then(|r| r.get("gmi_gauss_bits"))
                        .cloned()
                        .unwrap_or_default(),
                    lab_g
                        .and_then(|r| r.get("gmi_hist_bits"))
                        .cloned()
                        .unwrap_or_default(),
                    lab_obs,
                    r8.gmi / oracle_hist_gmi_i8
                )
                .ok();
                // Signes (mot nul) et permutations.
                let perms: Vec<(&str, &Vec<u32>)> = if how == Combine::Best {
                    vec![("etat-labo", &perm_lab), ("ff1", &perm_ff1)]
                } else {
                    vec![("etat-labo", &perm_lab)]
                };
                for (pname, perm) in perms {
                    let t = Instant::now();
                    let streams8: Vec<Vec<i8>> = asm_states
                        .iter()
                        .zip(&llr_i8)
                        .map(|(s, l)| {
                            let bits = &truth[&s.state];
                            perm.iter()
                                .map(|&p| {
                                    let p = p as usize;
                                    if bits[p] == 1 {
                                        -l[p]
                                    } else {
                                        l[p]
                                    }
                                })
                                .collect()
                        })
                        .collect();
                    timings.add("signes_permutation_etat", ms(t) / asm_states.len() as f64);
                    let is_oracle = matches!(calib, Calib::Oracle(_));
                    // Flux flottants construits seulement si un décodeur autre que l'entier à
                    // l'échelle 8 les lit (mémoire : 4 octets par cellule et par état).
                    let need32 = codes.iter().any(|(_, fl)| {
                        decoders_for(o.decoders.as_deref(), *fl, pname, is_oracle)
                            .iter()
                            .any(|d| *d != "entier_lot16")
                    });
                    let streams32: Vec<Option<Vec<f32>>> = asm_states
                        .iter()
                        .zip(&llr_f32)
                        .zip(&llr_i8)
                        .map(|((s, l32), l8)| {
                            let bits = &truth[&s.state];
                            need32.then(|| {
                                perm.iter()
                                    .map(|&p| {
                                        let p = p as usize;
                                        let v = match l32 {
                                            Some(l) => l[p],
                                            None => f32::from(l8[p]) / LLR_SCALE,
                                        };
                                        if bits[p] == 1 {
                                            -v
                                        } else {
                                            v
                                        }
                                    })
                                    .collect()
                            })
                        })
                        .collect();
                    for (code, float) in &codes {
                        let n = code.n();
                        let per_state = ncell / n;
                        let cname_code = format!("LDPC({},{})", n, code.k());
                        let lab_ref = lab_codes
                            .iter()
                            .find(|r| {
                                r.get("label") == Some(&label)
                                    && r.get("class").map(String::as_str) == Some("*")
                                    && r.get("interleave").map(String::as_str) == Some("etat")
                                    && r.get("code") == Some(&cname_code)
                            })
                            .and_then(|r| r.get("ok_decoded").cloned())
                            .unwrap_or_default();
                        let decoders =
                            decoders_for(o.decoders.as_deref(), *float, pname, is_oracle);
                        for dname in decoders {
                            let t = Instant::now();
                            let res: Vec<BlockOut> = if dname == "flottant_sur_i8" {
                                let q: Vec<Vec<f32>> = streams8
                                    .iter()
                                    .map(|s| s.iter().map(|&x| f32::from(x) / LLR_SCALE).collect())
                                    .collect();
                                let blocks: Vec<&[f32]> = q
                                    .iter()
                                    .flat_map(|s| {
                                        (0..per_state).map(move |j| &s[j * n..(j + 1) * n])
                                    })
                                    .collect();
                                decode_float(code, &blocks)
                            } else if dname == "entier_lot16_echelle4" {
                                let q: Vec<Vec<i8>> = streams32
                                    .iter()
                                    .map(|s| {
                                        s.as_ref()
                                            .expect("flux")
                                            .iter()
                                            .map(|&x| quantize_llr(x, 4.0))
                                            .collect()
                                    })
                                    .collect();
                                let blocks: Vec<&[i8]> = q
                                    .iter()
                                    .flat_map(|s| {
                                        (0..per_state).map(move |j| &s[j * n..(j + 1) * n])
                                    })
                                    .collect();
                                decode_int(code, &blocks)
                            } else if dname == "flottant" {
                                let blocks: Vec<&[f32]> = streams32
                                    .iter()
                                    .flat_map(|s| {
                                        let s = s.as_ref().expect("flux");
                                        (0..per_state).map(move |j| &s[j * n..(j + 1) * n])
                                    })
                                    .collect();
                                decode_float(code, &blocks)
                            } else {
                                let blocks: Vec<&[i8]> = streams8
                                    .iter()
                                    .flat_map(|s| {
                                        (0..per_state).map(move |j| &s[j * n..(j + 1) * n])
                                    })
                                    .collect();
                                decode_int(code, &blocks)
                            };
                            let dms = ms(t);
                            timings.add(
                                &format!("decodage_{dname}_ms_par_bloc_n{n}"),
                                dms / res.len().max(1) as f64,
                            );
                            let mut clusters = Vec::new();
                            for (k, s) in asm_states.iter().enumerate() {
                                let r = &res[k * per_state..(k + 1) * per_state];
                                let ok = r.iter().filter(|x| x.0).count() as u64;
                                clusters.push((ok, per_state as u64));
                                if o.calibs.is_some() || !sweep {
                                    writeln!(
                                        sccsv,
                                        "{cond},{label},{},{},{},{},{cname},{},{pname},{dname},\"{cname_code}\",{n},{},{per_state},{ok},{},{},{}",
                                        s.state,
                                        asm_keys[k].1,
                                        asm_first[k],
                                        how.name(),
                                        u8::from(sweep),
                                        code.k(),
                                        r.iter().filter(|x| x.1).count(),
                                        r.iter().map(|x| u64::from(x.2)).sum::<u64>(),
                                        r.iter().map(|x| x.2).max().unwrap_or(0)
                                    )
                                    .ok();
                                }
                                if dname == "entier_lot16" && !sweep {
                                    let pat: String =
                                        r.iter().map(|x| if x.0 { '1' } else { '0' }).collect();
                                    writeln!(
                                        patcsv,
                                        "{cond},{label},{},{cname},{pname},\"{cname_code}\",{dname},{},{pat}",
                                        how.name(),
                                        s.state
                                    )
                                    .ok();
                                }
                            }
                            let ok: u64 = clusters.iter().map(|c| c.0).sum();
                            let disp = (asm_states.len() * per_state) as u64;
                            let und = res.iter().filter(|x| x.1).count();
                            let it: u64 = res.iter().map(|x| u64::from(x.2)).sum();
                            let (lo, hi, m_eff) = states_wilson95(&clusters);
                            let kb = code.k() as f64;
                            let kio_t =
                                |frac: f64, t: f64| frac * disp as f64 * kb / 8.0 / t / 1024.0;
                            let kio = |frac: f64| kio_t(frac, duration);
                            let frac_ok = ok as f64 / disp.max(1) as f64;
                            writeln!(
                                bcsv,
                                "{cond},{label},{},{cname},{},{pname},\"{cname_code}\",{n},{},{dname},{},{disp},{},{ok},{und},{:.3},{:.6},{:.2},{:.2},{:.2},{:.2},{:.6},{:.6},{:.2},{:.2},{:.1},{}",
                                how.name(),
                                u8::from(sweep),
                                code.k(),
                                asm_states.len(),
                                res.len(),
                                it as f64 / res.len().max(1) as f64,
                                1.0 - frac_ok,
                                kio(frac_ok),
                                kio(lo),
                                kio(hi),
                                m_eff,
                                duration,
                                duration_tx,
                                kio_t(frac_ok, duration_tx),
                                kio_t(lo, duration_tx),
                                dms,
                                lab_ref
                            )
                            .ok();
                        }
                    }
                }
                eprintln!("{label} {} {cname} : fait", how.name());
            }
        }
    }
    std::fs::write(o.out.join("gmi.csv"), gcsv).map_err(|e| e.to_string())?;
    std::fs::write(o.out.join("blocks.csv"), bcsv).map_err(|e| e.to_string())?;
    std::fs::write(o.out.join("block_pattern.csv"), patcsv).map_err(|e| e.to_string())?;
    std::fs::write(o.out.join("ff1_blocks.csv"), ff1csv).map_err(|e| e.to_string())?;
    std::fs::write(o.out.join("states.csv"), scsv).map_err(|e| e.to_string())?;
    std::fs::write(o.out.join("state_obs.csv"), socsv).map_err(|e| e.to_string())?;
    std::fs::write(o.out.join("state_codes.csv"), sccsv).map_err(|e| e.to_string())?;
    std::fs::write(o.out.join("timings.csv"), timings.csv()).map_err(|e| e.to_string())?;
    writeln!(
        summary,
        "durée totale {:.1} s ; fils rayon {}",
        t_all.elapsed().as_secs_f64(),
        rayon::current_num_threads()
    )
    .ok();
    std::fs::write(o.out.join("summary.txt"), &summary).map_err(|e| e.to_string())?;
    let mut so = std::io::stdout();
    so.write_all(summary.as_bytes()).ok();
    Ok(())
}

/// Plages contiguës (écart ≤ 3 images) d'indices.
fn ranges(s: &BTreeSet<u64>) -> Vec<(u64, u64)> {
    let mut v: Vec<(u64, u64)> = Vec::new();
    for &i in s {
        match v.last_mut() {
            Some(r) if i <= r.1 + 3 => r.1 = i,
            _ => v.push((i, i)),
        }
    }
    v
}
