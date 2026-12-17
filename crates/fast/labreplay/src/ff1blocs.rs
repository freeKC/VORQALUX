//! `ff1-labreplay ff1-blocs` : MESURES PRÉLIMINAIRES PAR REJEU pour la piste (3) (densité +
//! arrangement) et les super-blocs, SANS RIEN FILMER (`research/reports/ARCHITECTURES_mesures_preliminaires.md`,
//! section 7.3 de `research/reports/ANTERIORITE_multipriorite.md`). REJEU hors ligne, pas un transfert.
//!
//! Principe : une rafale FF1 affiche des cellules binaires indépendantes et équiprobables. On
//! CONDITIONNE après coup sur le motif émis : parmi les blocs alignés n × n de la grille de
//! cellules (n = 2, 3, 4), ceux dont le poids émis (nombre de cellules blanches) appartient à un
//! alphabet W se comportent, au voisinage près, comme les mots d'une émission qui n'utiliserait
//! que W (piste (3) : W = {1, 3} en 2 × 2 ; super-blocs : W = {0, 4} ; etc.). Le voisinage des
//! blocs retenus N'EST PAS contraint comme dans une vraie émission de la piste (3) : il reste
//! binaire i.i.d. (une variante restreint les quatre blocs voisins à W).
//!
//! Chaîne : récepteur du PRODUIT (`Ff1Receiver`, réglages de `vorqalux-lab fast-decode`,
//! observations gardées), état assemblé par moyenne des observations (`combine`, comme
//! `ff1-edge`), bits affichés régénérés par [`crate::ff1ref`]. Observations d'un bloc :
//! - la MOYENNE m des valeurs souples du produit sur ses n² cellules (ce que lirait un récepteur
//!   qui intègre le bloc) : histogrammes par poids émis, information mutuelle entre la classe de
//!   poids et m (loi uniforme sur les mots de W), sans condition, par zone 8 × 5, à anneau de
//!   cellules voisines connu, et avec les quatre blocs voisins dans W ; marges de décision ;
//! - les n² LLR par cellule de deux étalonnages : celui du produit (aveugle, `a-hist64x2-w8`,
//!   cellules connues = pilotes et bourrage du code `--code`) et un étalonnage ORACLE par zones
//!   8 × 5 (table apprise sur toutes les cellules de l'état, borne de l'étalonnage). Avec la
//!   métrique produit des LLR (cellules supposées indépendantes, décodeur DÉSADAPTÉ : borne
//!   basse réalisable), information sur le mot, sur la classe et, par différence exacte, sur
//!   l'arrangement à classe connue ; information du binaire libre par cellule sur les MÊMES
//!   blocs (somme des GMI par cellule) ;
//! - en 2 × 2 seulement, un modèle gaussien par mot (16 mots, moyenne et covariance des quatre
//!   valeurs souples, par zone 8 × 5) appris de façon SÉQUENTIELLE (chaque état est évalué avec
//!   le modèle appris sur les états précédents, après [`WARMUP`] états d'apprentissage seul) :
//!   tient compte de la diaphonie interne au bloc ;
//! - en 2 × 2, les cellules minoritaires (une blanche dans un bloc de poids 1, une noire dans un
//!   bloc de poids 3), les cellules isolées au sens strict (huit voisines de l'autre couleur) et
//!   l'erreur de position de la minoritaire à classe connue (décision dure sur les valeurs
//!   souples).
//!
//! ```text
//! ff1-labreplay ff1-blocs --capture <jeu> --file <fichier émis> --txlog <journal> --out <dossier>
//!     [--frames a..b] [--code 3] [--sizes 2,3,4]
//! ```
//!
//! Garde-fous : un état dont l'erreur dure dépasse [`STATE_MAX_BER`] (état mal identifié) est
//! écarté et compté ; un bloc qui contient un pilote ou une cellule non observée est écarté et
//! compté.

use std::fmt::Write as _;
use std::fs::File;
use std::path::{Path, PathBuf};
use std::time::Instant;

use rayon::prelude::*;
use vq_fast::calib::pilots::{KnownCell, PilotCalibrator, PilotConfig, PilotModel};
use vq_fast::ff1::decode::{l1_pilot_config, MIN_REFERENCE_AGREEMENT};
use vq_fast::ff1::{Ff1CodeSet, Ff1Receiver, Ff1ReceiverConfig};
use vq_fast::front::{FrameInput, StateObservation};
use vq_fast::{combine, AssembledState, Combine};
use vq_softfec::LLR_SCALE;

use crate::eval::softplus;
use crate::ff1ref::{read_journal, Reference, TxOverrides, TxSettings};
use crate::Res;

/// Cases des histogrammes de la moyenne de bloc et des valeurs souples, sur [`M_LO`, `M_HI`).
const NBM: usize = 256;
const M_LO: f64 = -1.5;
const M_HI: f64 = 2.5;
/// Zones 8 × 5 (comme `ff1-run`, `ff1-cap`).
const ZX: usize = 8;
const ZY: usize = 5;
const NZ: usize = ZX * ZY;
/// Erreur dure au-delà de laquelle un état est écarté (état mal identifié : environ 0,5).
const STATE_MAX_BER: f64 = 0.45;
/// États d'apprentissage seul du modèle gaussien par mot.
const WARMUP: u64 = 8;
/// Effectif minimal par poids d'une clé (zone, anneau) pour entrer dans une information
/// conditionnelle.
const MIN_N_KEY: u64 = 50;
/// Un poids sous [`MIN_N_KEY`] est retiré de sa classe (lois renormalisées) si sa probabilité
/// d'entrée est inférieure à ce seuil ; sinon la clé entière est écartée.
const MAX_DROPPED_PROB: f64 = 0.01;
/// Effectif minimal d'un mot pour que son modèle gaussien serve (zone, sinon ensemble).
const MIN_G: f64 = 100.0;
/// Régularisation de la covariance du modèle gaussien.
const G_RIDGE: f64 = 1e-4;
/// Sources de LLR.
const SOURCES: [&str; 2] = ["produit", "oracle8x5"];
/// Sous-ensembles de blocs : tous, ou les quatre blocs voisins (bord commun) dans l'alphabet.
const SUBSETS: [&str; 2] = ["tous", "voisins_dans_W"];
/// Catégories de cellules de l'analyse des minoritaires (blocs 2 × 2).
const CATS: [&str; 9] = [
    "toutes",
    "minoritaire_blanche_w1",
    "minoritaire_noire_w3",
    "majoritaires_w1",
    "majoritaires_w3",
    "isolee_blanche_8v",
    "isolee_noire_8v",
    "bloc_w0",
    "bloc_w4",
];

struct Opts {
    capture: PathBuf,
    file: PathBuf,
    txlog: PathBuf,
    out: PathBuf,
    frames: (u64, u64),
    code: u8,
    sizes: Vec<usize>,
}

fn parse(a: &[String]) -> Res<Opts> {
    let mut o = Opts {
        capture: PathBuf::new(),
        file: PathBuf::new(),
        txlog: PathBuf::new(),
        out: PathBuf::new(),
        frames: (0, u64::MAX),
        code: 3,
        sizes: vec![2, 3, 4],
    };
    let mut i = 0;
    while i < a.len() {
        let flag = a[i].as_str();
        let v = a
            .get(i + 1)
            .cloned()
            .ok_or(format!("valeur manquante après {flag}"))?;
        match flag {
            "--capture" => o.capture = v.into(),
            "--file" => o.file = v.into(),
            "--txlog" => o.txlog = v.into(),
            "--out" => o.out = v.into(),
            "--frames" => {
                let (x, y) = v
                    .split_once("..")
                    .ok_or(format!("--frames {v} : forme a..b"))?;
                let int = |s: &str, d: u64| -> Res<u64> {
                    if s.is_empty() {
                        Ok(d)
                    } else {
                        s.parse().map_err(|e| format!("--frames : {e}"))
                    }
                };
                o.frames = (int(x, 0)?, int(y, u64::MAX)?);
            }
            "--code" => o.code = v.parse().map_err(|e| format!("--code : {e}"))?,
            "--sizes" => {
                o.sizes = v
                    .split(',')
                    .filter(|x| !x.is_empty())
                    .map(|x| x.parse::<usize>().map_err(|e| format!("--sizes : {e}")))
                    .collect::<Res<Vec<_>>>()?;
                if o.sizes.iter().any(|&s| !(2..=4).contains(&s)) {
                    return Err("--sizes : côtés 2, 3 ou 4".into());
                }
            }
            x => return Err(format!("option inconnue {x}")),
        }
        i += 2;
    }
    if o.capture.as_os_str().is_empty()
        || o.file.as_os_str().is_empty()
        || o.txlog.as_os_str().is_empty()
        || o.out.as_os_str().is_empty()
    {
        return Err("--capture, --file, --txlog et --out exigés".into());
    }
    Ok(o)
}

// ---------------------------------------------------------------------------------------------
// Alphabets de poids.

fn binom(n: usize, k: usize) -> f64 {
    if k > n {
        return 0.0;
    }
    (0..k).fold(1.0, |a, i| a * (n - i) as f64 / (i + 1) as f64)
}

/// Alphabet : classes de poids (la loi d'entrée est uniforme sur les MOTS dont le poids est dans
/// une des classes).
#[derive(Clone, Debug)]
struct SetDef {
    name: &'static str,
    classes: Vec<Vec<usize>>,
    /// Classe de chaque poids (−1 : hors de l'alphabet).
    class_of: Vec<i32>,
    /// log2 du nombre de mots de l'alphabet.
    log2_size: f64,
    /// P(classe) et P(poids) sous la loi uniforme sur les mots.
    class_prob: Vec<f64>,
    w_prob: Vec<f64>,
}

impl SetDef {
    fn new(name: &'static str, nn: usize, classes: Vec<Vec<usize>>) -> SetDef {
        let mut class_of = vec![-1i32; nn + 1];
        let mut size = 0.0;
        for (c, ws) in classes.iter().enumerate() {
            for &w in ws {
                class_of[w] = c as i32;
                size += binom(nn, w);
            }
        }
        let w_prob: Vec<f64> = (0..=nn)
            .map(|w| {
                if class_of[w] >= 0 {
                    binom(nn, w) / size
                } else {
                    0.0
                }
            })
            .collect();
        let class_prob = classes
            .iter()
            .map(|ws| ws.iter().map(|&w| w_prob[w]).sum())
            .collect();
        SetDef {
            name,
            classes,
            class_of,
            log2_size: size.log2(),
            class_prob,
            w_prob,
        }
    }

    /// Écriture compacte : poids d'une classe joints par « + » (intervalles « a-b »), classes
    /// séparées par « | ».
    fn spec(&self) -> String {
        self.classes
            .iter()
            .map(|ws| {
                let contiguous = ws.windows(2).all(|p| p[1] == p[0] + 1);
                if ws.len() > 2 && contiguous {
                    format!("{}-{}", ws[0], ws[ws.len() - 1])
                } else {
                    ws.iter()
                        .map(usize::to_string)
                        .collect::<Vec<_>>()
                        .join("+")
                }
            })
            .collect::<Vec<_>>()
            .join("|")
    }
}

fn sets_for(side: usize) -> Vec<SetDef> {
    let nn = side * side;
    let one = |w: usize| vec![w];
    let mut v = vec![SetDef::new("libre", nn, (0..=nn).map(one).collect())];
    match side {
        2 => {
            v.push(SetDef::new("piste3", nn, vec![one(1), one(3)]));
            v.push(SetDef::new("super", nn, vec![one(0), one(4)]));
            v.push(SetDef::new("parite", nn, vec![vec![0, 2, 4], vec![1, 3]]));
            v.push(SetDef::new("o3", nn, vec![vec![0, 1], vec![3, 4]]));
        }
        3 => {
            v.push(SetDef::new(
                "seuil",
                nn,
                vec![(0..=4).collect(), (5..=9).collect()],
            ));
            v.push(SetDef::new("w1_8", nn, vec![one(1), one(8)]));
            v.push(SetDef::new("w2_7", nn, vec![one(2), one(7)]));
            v.push(SetDef::new("w3_6", nn, vec![one(3), one(6)]));
            v.push(SetDef::new("super", nn, vec![one(0), one(9)]));
        }
        _ => {
            v.push(SetDef::new("w2_14", nn, vec![one(2), one(14)]));
            v.push(SetDef::new("w4_12", nn, vec![one(4), one(12)]));
            v.push(SetDef::new("w6_10", nn, vec![one(6), one(10)]));
            v.push(SetDef::new("w7_9", nn, vec![one(7), one(9)]));
            v.push(SetDef::new("super", nn, vec![one(0), one(16)]));
        }
    }
    v
}

// ---------------------------------------------------------------------------------------------
// Accumulateurs.

/// Somme d'information sur des blocs : effectif, Σ terme du mot, Σ terme de la classe (bits),
/// Σ GMI par cellule du binaire libre sur les cellules de ces blocs.
#[derive(Clone, Copy, Default)]
struct Info {
    n: f64,
    word: f64,
    class: f64,
    cell: f64,
}

impl Info {
    fn merge(&mut self, o: &Info) {
        self.n += o.n;
        self.word += o.word;
        self.class += o.class;
        self.cell += o.cell;
    }
}

/// Accumulateurs d'une taille de bloc.
#[derive(Clone)]
struct SizeAcc {
    nw: usize,
    nr: usize,
    hist_w: Vec<u64>,
    hist_zw: Vec<u64>,
    hist_rw: Vec<u64>,
    hist_sw: Vec<u64>,
    /// Par poids : n, Σ m, Σ m².
    mom: Vec<[f64; 3]>,
    llr: Vec<Info>,
    gauss: Vec<Info>,
    blocks: u64,
    invalid: u64,
    gauss_skipped: u64,
}

impl SizeAcc {
    fn new(side: usize, nsets: usize) -> SizeAcc {
        let nw = side * side + 1;
        let nr = 4 * side + 4 + 1;
        SizeAcc {
            nw,
            nr,
            hist_w: vec![0; nw * NBM],
            hist_zw: vec![0; NZ * nw * NBM],
            hist_rw: vec![0; nr * nw * NBM],
            hist_sw: vec![0; nsets * nw * NBM],
            mom: vec![[0.0; 3]; nw],
            llr: vec![Info::default(); SOURCES.len() * nsets * SUBSETS.len()],
            gauss: vec![Info::default(); nsets * SUBSETS.len()],
            blocks: 0,
            invalid: 0,
            gauss_skipped: 0,
        }
    }

    fn merge(&mut self, o: &SizeAcc) {
        for (a, b) in [
            (&mut self.hist_w, &o.hist_w),
            (&mut self.hist_zw, &o.hist_zw),
            (&mut self.hist_rw, &o.hist_rw),
            (&mut self.hist_sw, &o.hist_sw),
        ] {
            for (x, y) in a.iter_mut().zip(b) {
                *x += y;
            }
        }
        for (a, b) in self.mom.iter_mut().zip(&o.mom) {
            for k in 0..3 {
                a[k] += b[k];
            }
        }
        for (a, b) in self.llr.iter_mut().zip(&o.llr) {
            a.merge(b);
        }
        for (a, b) in self.gauss.iter_mut().zip(&o.gauss) {
            a.merge(b);
        }
        self.blocks += o.blocks;
        self.invalid += o.invalid;
        self.gauss_skipped += o.gauss_skipped;
    }
}

/// Catégorie de cellules (analyse des minoritaires).
#[derive(Clone)]
struct Cat {
    n: f64,
    err: f64,
    s: f64,
    s2: f64,
    /// Σ GMI par cellule (s = 1), LLR du produit et de l'oracle.
    gp: f64,
    go: f64,
    hist: Vec<u64>,
}

impl Default for Cat {
    fn default() -> Self {
        Cat {
            n: 0.0,
            err: 0.0,
            s: 0.0,
            s2: 0.0,
            gp: 0.0,
            go: 0.0,
            hist: vec![0; NBM],
        }
    }
}

#[derive(Clone)]
struct Minor {
    cats: Vec<Cat>,
    /// Position de la minoritaire à classe connue (décision dure sur les valeurs souples) :
    /// [poids 1, poids 3] × [blocs, erreurs].
    arr: [[f64; 2]; 2],
}

impl Minor {
    fn new() -> Minor {
        Minor {
            cats: vec![Cat::default(); CATS.len()],
            arr: [[0.0; 2]; 2],
        }
    }

    fn merge(&mut self, o: &Minor) {
        for (a, b) in self.cats.iter_mut().zip(&o.cats) {
            a.n += b.n;
            a.err += b.err;
            a.s += b.s;
            a.s2 += b.s2;
            a.gp += b.gp;
            a.go += b.go;
            for (x, y) in a.hist.iter_mut().zip(&b.hist) {
                *x += y;
            }
        }
        for i in 0..2 {
            for j in 0..2 {
                self.arr[i][j] += o.arr[i][j];
            }
        }
    }
}

/// Statistiques suffisantes d'un mot 2 × 2 : n, Σ y (4), Σ y yᵀ (10, triangle supérieur).
type GStat = [f64; 15];
/// Index du triangle supérieur 4 × 4.
const TRI: [[usize; 4]; 4] = [[0, 1, 2, 3], [1, 4, 5, 6], [2, 5, 7, 8], [3, 6, 8, 9]];

/// Paramètres d'un mot : moyenne, inverse de la covariance, ½ log det.
#[derive(Clone, Copy)]
struct GParam {
    mu: [f64; 4],
    inv: [f64; 16],
    half_logdet: f64,
}

fn inv4(a: &[f64; 16]) -> Option<([f64; 16], f64)> {
    let mut m = *a;
    let mut inv = [0f64; 16];
    for i in 0..4 {
        inv[i * 4 + i] = 1.0;
    }
    let mut logdet = 0.0;
    for c in 0..4 {
        let piv = (c..4).max_by(|&x, &y| m[x * 4 + c].abs().total_cmp(&m[y * 4 + c].abs()))?;
        let p = m[piv * 4 + c];
        if p.abs() < 1e-12 {
            return None;
        }
        if piv != c {
            for k in 0..4 {
                m.swap(piv * 4 + k, c * 4 + k);
                inv.swap(piv * 4 + k, c * 4 + k);
            }
        }
        logdet += p.abs().ln();
        for k in 0..4 {
            m[c * 4 + k] /= p;
            inv[c * 4 + k] /= p;
        }
        for r in 0..4 {
            if r != c {
                let f = m[r * 4 + c];
                if f != 0.0 {
                    for k in 0..4 {
                        m[r * 4 + k] -= f * m[c * 4 + k];
                        inv[r * 4 + k] -= f * inv[c * 4 + k];
                    }
                }
            }
        }
    }
    Some((inv, logdet))
}

fn gparam(s: &GStat) -> Option<GParam> {
    if s[0] < MIN_G {
        return None;
    }
    let n = s[0];
    let mu = [s[1] / n, s[2] / n, s[3] / n, s[4] / n];
    let mut cov = [0f64; 16];
    for i in 0..4 {
        for j in 0..4 {
            cov[i * 4 + j] = s[5 + TRI[i][j]] / n - mu[i] * mu[j];
        }
        cov[i * 4 + i] += G_RIDGE;
    }
    let (inv, logdet) = inv4(&cov)?;
    Some(GParam {
        mu,
        inv,
        half_logdet: 0.5 * logdet,
    })
}

fn lq(p: &GParam, y: &[f64; 4]) -> f64 {
    let d = [
        y[0] - p.mu[0],
        y[1] - p.mu[1],
        y[2] - p.mu[2],
        y[3] - p.mu[3],
    ];
    let mut q = 0.0;
    for i in 0..4 {
        for j in 0..4 {
            q += d[i] * p.inv[i * 4 + j] * d[j];
        }
    }
    -0.5 * q - p.half_logdet
}

fn lse(v: impl Iterator<Item = f64>) -> f64 {
    let v: Vec<f64> = v.collect();
    let mx = v.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    if !mx.is_finite() {
        return mx;
    }
    mx + v.iter().map(|x| (x - mx).exp()).sum::<f64>().ln()
}

#[inline]
fn mbin(m: f64) -> usize {
    let t = (m - M_LO) / (M_HI - M_LO) * NBM as f64;
    (t.floor().max(0.0) as usize).min(NBM - 1)
}

/// Termes d'information d'un bloc pour un alphabet, métrique produit des LLR : rend (mot,
/// classe) en bits. `coef[w]` = Σ des vraisemblances des mots de poids w ; `ln_l` = ln de la
/// vraisemblance du mot émis.
fn llr_terms(set: &SetDef, coef: &[f64], ln_l: f64, w: usize) -> (f64, f64) {
    let tot: f64 = (0..coef.len())
        .filter(|&k| set.class_of[k] >= 0)
        .map(|k| coef[k])
        .sum();
    let c = set.class_of[w] as usize;
    let cls: f64 = set.classes[c].iter().map(|&k| coef[k]).sum();
    let word = set.log2_size + ln_l / std::f64::consts::LN_2 - tot.log2();
    let class = (cls / tot).log2() - set.class_prob[c].log2();
    (word, class)
}

/// Grille de l'état (ordre ligne-major de la grille de cellules).
struct Grid {
    bits: Vec<u8>,
    soft: Vec<f32>,
    lp: Vec<f32>,
    lo: Vec<f32>,
}

struct Ctx {
    cols: usize,
    rows: usize,
    data_of: Vec<u32>,
    zone_of: Vec<u8>,
}

struct Local {
    acc: SizeAcc,
    minor: Minor,
    gs: Vec<GStat>,
}

/// Une taille de bloc sur un état.
fn size_pass(
    c: &Ctx,
    gr: &Grid,
    side: usize,
    sets: &[SetDef],
    gp: Option<&[Option<GParam>]>,
) -> Local {
    let (cols, rows) = (c.cols, c.rows);
    let nn = side * side;
    let (bcols, brows) = (cols / side, rows / side);
    // Poids émis de chaque bloc (pilotes compris : pour les voisins).
    let bw: Vec<u8> = (0..bcols * brows)
        .into_par_iter()
        .map(|b| {
            let (bx, by) = (b % bcols, b / bcols);
            let mut w = 0u8;
            for dy in 0..side {
                for dx in 0..side {
                    w += gr.bits[(by * side + dy) * cols + bx * side + dx];
                }
            }
            w
        })
        .collect();
    let new_local = || Local {
        acc: SizeAcc::new(side, sets.len()),
        minor: Minor::new(),
        gs: if side == 2 {
            vec![[0.0; 15]; (NZ + 1) * 16]
        } else {
            Vec::new()
        },
    };
    (0..brows)
        .into_par_iter()
        .fold(new_local, |mut l, by| {
            let mut cells = [0usize; 16];
            let mut coef = [0f64; 17];
            for bx in 0..bcols {
                let (x0, y0) = (bx * side, by * side);
                let mut ok = true;
                let mut w = 0usize;
                let mut msum = 0f64;
                for dy in 0..side {
                    for dx in 0..side {
                        let k = (y0 + dy) * cols + x0 + dx;
                        cells[dy * side + dx] = k;
                        if c.data_of[k] == u32::MAX
                            || !gr.soft[k].is_finite()
                            || !gr.lp[k].is_finite()
                            || !gr.lo[k].is_finite()
                        {
                            ok = false;
                        }
                        w += usize::from(gr.bits[k]);
                        msum += f64::from(gr.soft[k]);
                    }
                }
                if !ok {
                    l.acc.invalid += 1;
                    continue;
                }
                let a = &mut l.acc;
                a.blocks += 1;
                let nw = a.nw;
                let m = msum / nn as f64;
                let bin = mbin(m);
                let z = usize::from(c.zone_of[cells[0]]);
                a.hist_w[w * NBM + bin] += 1;
                a.hist_zw[(z * nw + w) * NBM + bin] += 1;
                let mo = &mut a.mom[w];
                mo[0] += 1.0;
                mo[1] += m;
                mo[2] += m * m;
                // Anneau des cellules qui touchent le bloc (côtés et coins).
                if x0 >= 1 && y0 >= 1 && x0 + side < cols && y0 + side < rows {
                    let mut r = 0usize;
                    for y in y0 - 1..=y0 + side {
                        for x in x0 - 1..=x0 + side {
                            let inside =
                                (x0..x0 + side).contains(&x) && (y0..y0 + side).contains(&y);
                            if !inside {
                                r += usize::from(gr.bits[y * cols + x]);
                            }
                        }
                    }
                    a.hist_rw[(r * nw + w) * NBM + bin] += 1;
                }
                // Quatre blocs voisins (bord commun).
                let nb: Option<[u8; 4]> = (bx >= 1 && by >= 1 && bx + 1 < bcols && by + 1 < brows)
                    .then(|| {
                        [
                            bw[by * bcols + bx - 1],
                            bw[by * bcols + bx + 1],
                            bw[(by - 1) * bcols + bx],
                            bw[(by + 1) * bcols + bx],
                        ]
                    });
                let flags: Vec<bool> = sets
                    .iter()
                    .map(|s| {
                        s.class_of[w] >= 0
                            && nb
                                .is_some_and(|v| v.iter().all(|&x| s.class_of[usize::from(x)] >= 0))
                    })
                    .collect();
                for (si, &f) in flags.iter().enumerate() {
                    if f {
                        a.hist_sw[(si * nw + w) * NBM + bin] += 1;
                    }
                }
                // LLR : polynôme des poids (cellules supposées indépendantes).
                for src in 0..SOURCES.len() {
                    let lam = if src == 0 { &gr.lp } else { &gr.lo };
                    coef[..=nn].fill(0.0);
                    coef[0] = 1.0;
                    let (mut ln_l, mut cell) = (0f64, 0f64);
                    for (i, &k) in cells[..nn].iter().enumerate() {
                        let l = f64::from(lam[k]);
                        // P(bit = 1) ; LLR > 0 : bit 0.
                        let q1 = if l > 0.0 {
                            let e = (-l).exp();
                            e / (1.0 + e)
                        } else {
                            1.0 / (1.0 + l.exp())
                        };
                        for j in (0..=i).rev() {
                            coef[j + 1] += coef[j] * q1;
                            coef[j] *= 1.0 - q1;
                        }
                        let s = if gr.bits[k] == 1 { -l } else { l };
                        let sp = softplus(-s);
                        ln_l -= sp;
                        cell += 1.0 - sp / std::f64::consts::LN_2;
                    }
                    for (si, set) in sets.iter().enumerate() {
                        if set.class_of[w] < 0 {
                            continue;
                        }
                        let (wt, ct) = llr_terms(set, &coef[..=nn], ln_l, w);
                        for sub in 0..SUBSETS.len() {
                            if sub == 1 && !flags[si] {
                                continue;
                            }
                            let x = &mut a.llr[(src * sets.len() + si) * SUBSETS.len() + sub];
                            x.n += 1.0;
                            x.word += wt;
                            x.class += ct;
                            x.cell += cell;
                        }
                    }
                }
                if side != 2 {
                    continue;
                }
                // Modèle gaussien par mot (2 × 2).
                let y = [
                    f64::from(gr.soft[cells[0]]),
                    f64::from(gr.soft[cells[1]]),
                    f64::from(gr.soft[cells[2]]),
                    f64::from(gr.soft[cells[3]]),
                ];
                let x = (0..4).fold(0usize, |acc, i| acc | (usize::from(gr.bits[cells[i]]) << i));
                if let Some(gp) = gp {
                    let mut lqs = [f64::NAN; 16];
                    let mut good = true;
                    for (xi, v) in lqs.iter_mut().enumerate() {
                        match gp[z * 16 + xi].or(gp[NZ * 16 + xi]) {
                            Some(p) => *v = lq(&p, &y),
                            None => good = false,
                        }
                    }
                    if good {
                        for (si, set) in sets.iter().enumerate() {
                            if set.class_of[w] < 0 {
                                continue;
                            }
                            let in_s = |xi: &usize| set.class_of[xi.count_ones() as usize] >= 0;
                            let tot = lse((0..16).filter(in_s).map(|xi| lqs[xi]));
                            let ci = set.class_of[w];
                            let cl = lse((0..16)
                                .filter(|xi: &usize| set.class_of[xi.count_ones() as usize] == ci)
                                .map(|xi| lqs[xi]));
                            let ln2 = std::f64::consts::LN_2;
                            let wt = set.log2_size + (lqs[x] - tot) / ln2;
                            let ct = (cl - tot) / ln2 - set.class_prob[ci as usize].log2();
                            for sub in 0..SUBSETS.len() {
                                if sub == 1 && !flags[si] {
                                    continue;
                                }
                                let g = &mut a.gauss[si * SUBSETS.len() + sub];
                                g.n += 1.0;
                                g.word += wt;
                                g.class += ct;
                            }
                        }
                    } else {
                        a.gauss_skipped += 1;
                    }
                }
                for zi in [z, NZ] {
                    let s = &mut l.gs[zi * 16 + x];
                    s[0] += 1.0;
                    for i in 0..4 {
                        s[1 + i] += y[i];
                        for j in i..4 {
                            s[5 + TRI[i][j]] += y[i] * y[j];
                        }
                    }
                }
                // Minoritaires, isolées, position de la minoritaire.
                let mn = &mut l.minor;
                for &k in &cells[..4] {
                    let b = gr.bits[k];
                    let yv = f64::from(gr.soft[k]);
                    let mut cats: [usize; 3] = [0, usize::MAX, usize::MAX];
                    cats[1] = match (w, b) {
                        (1, 1) => 1,
                        (3, 0) => 2,
                        (1, 0) => 3,
                        (3, 1) => 4,
                        (0, _) => 7,
                        (4, _) => 8,
                        _ => usize::MAX,
                    };
                    let (cx, cy) = (k % cols, k / cols);
                    if cx >= 1 && cy >= 1 && cx + 1 < cols && cy + 1 < rows {
                        let mut iso = true;
                        for dy in 0..3 {
                            for dx in 0..3 {
                                if (dx, dy) != (1, 1)
                                    && gr.bits[(cy + dy - 1) * cols + cx + dx - 1] == b
                                {
                                    iso = false;
                                }
                            }
                        }
                        if iso {
                            cats[2] = if b == 1 { 5 } else { 6 };
                        }
                    }
                    let sp = |l: f32| {
                        let l = f64::from(l);
                        let s = if b == 1 { -l } else { l };
                        1.0 - softplus(-s) / std::f64::consts::LN_2
                    };
                    let (gpv, gov) = (sp(gr.lp[k]), sp(gr.lo[k]));
                    let err = f64::from(u8::from((yv >= 0.5) != (b == 1)));
                    for &ci in cats.iter().filter(|&&x| x != usize::MAX) {
                        let ct = &mut mn.cats[ci];
                        ct.n += 1.0;
                        ct.err += err;
                        ct.s += yv;
                        ct.s2 += yv * yv;
                        ct.gp += gpv;
                        ct.go += gov;
                        ct.hist[mbin(yv)] += 1;
                    }
                }
                if w == 1 || w == 3 {
                    let target = if w == 1 { 1u8 } else { 0u8 };
                    let truth = (0..4)
                        .position(|i| gr.bits[cells[i]] == target)
                        .unwrap_or(0);
                    let pick = (0..4)
                        .max_by(|&p, &q| {
                            let (a1, b1) = (gr.soft[cells[p]], gr.soft[cells[q]]);
                            if w == 1 {
                                a1.total_cmp(&b1)
                            } else {
                                b1.total_cmp(&a1)
                            }
                        })
                        .unwrap_or(0);
                    let r = &mut mn.arr[usize::from(w == 3)];
                    r[0] += 1.0;
                    r[1] += f64::from(u8::from(pick != truth));
                }
            }
            l
        })
        .reduce(new_local, |mut a, b| {
            a.acc.merge(&b.acc);
            a.minor.merge(&b.minor);
            for (x, y) in a.gs.iter_mut().zip(&b.gs) {
                for k in 0..15 {
                    x[k] += y[k];
                }
            }
            a
        })
}

// ---------------------------------------------------------------------------------------------
// Information à partir des histogrammes.

/// Densité (par case) de la moyenne de bloc sachant la classe `c`, loi uniforme sur les mots.
/// Un poids trop peu représenté mais improbable ([`MAX_DROPPED_PROB`]) est retiré et la classe
/// renormalisée ; `None` si un poids probable manque ou si la classe est vide.
fn class_dens(set: &SetDef, h: &[u64], c: usize) -> Option<Vec<f64>> {
    let mut kept: Vec<(usize, u64)> = Vec::new();
    for &w in &set.classes[c] {
        let n: u64 = h[w * NBM..(w + 1) * NBM].iter().sum();
        if n >= MIN_N_KEY {
            kept.push((w, n));
        } else if set.w_prob[w] >= MAX_DROPPED_PROB {
            return None;
        }
    }
    let pc: f64 = kept.iter().map(|&(w, _)| set.w_prob[w]).sum();
    if kept.is_empty() || pc <= 0.0 {
        return None;
    }
    let mut d = vec![0f64; NBM];
    for (w, n) in kept {
        let f = set.w_prob[w] / pc / n as f64;
        for (x, &y) in d.iter_mut().zip(&h[w * NBM..(w + 1) * NBM]) {
            *x += f * y as f64;
        }
    }
    Some(d)
}

/// I(classe ; moyenne de bloc) en bits, à partir des histogrammes par poids (une clé).
/// Une classe entière trop peu représentée mais improbable ([`MAX_DROPPED_PROB`]) est retirée et
/// les probabilités des autres classes renormalisées.
fn mi_hist(set: &SetDef, h: &[u64]) -> Option<f64> {
    let mut dens: Vec<(Vec<f64>, f64)> = Vec::new();
    for c in 0..set.classes.len() {
        match class_dens(set, h, c) {
            Some(d) => dens.push((d, set.class_prob[c])),
            None if set.class_prob[c] < MAX_DROPPED_PROB => {}
            None => return None,
        }
    }
    let tot: f64 = dens.iter().map(|x| x.1).sum();
    if dens.len() < 2 || tot <= 0.0 {
        return None;
    }
    let mut i = 0.0;
    for b in 0..NBM {
        let pm: f64 = dens.iter().map(|(d, p)| p / tot * d[b]).sum();
        for (d, p) in &dens {
            if d[b] > 0.0 {
                i += p / tot * d[b] * (d[b] / pm).log2();
            }
        }
    }
    Some(i)
}

/// I(classe ; moyenne | clé) : moyenne des informations par clé, pondérée par l'effectif de
/// blocs (tous poids) de la clé ; rend (information, part de l'effectif couverte).
fn mi_cond(set: &SetDef, h: &[u64], keys: usize, nw: usize) -> (f64, f64) {
    let (mut num, mut cov, mut tot) = (0.0, 0.0, 0.0);
    for k in 0..keys {
        let hk = &h[k * nw * NBM..(k + 1) * nw * NBM];
        let n: f64 = hk.iter().map(|&x| x as f64).sum();
        tot += n;
        if let Some(i) = mi_hist(set, hk) {
            num += n * i;
            cov += n;
        }
    }
    if cov > 0.0 {
        (num / cov, cov / tot)
    } else {
        (f64::NAN, 0.0)
    }
}

/// Paire de densités comparées par une marge : nom, densités a et b, probabilités a et b.
type Pair = (String, Vec<f64>, Vec<f64>, f64, f64);

/// Moments d'une densité par case.
fn dens_moments(d: &[f64]) -> (f64, f64) {
    let w = (M_HI - M_LO) / NBM as f64;
    let c = |b: usize| M_LO + (b as f64 + 0.5) * w;
    let m: f64 = d.iter().enumerate().map(|(b, &p)| p * c(b)).sum();
    let v: f64 = d
        .iter()
        .enumerate()
        .map(|(b, &p)| p * (c(b) - m).powi(2))
        .sum();
    (m, v.sqrt())
}

/// Erreur minimale au meilleur seuil entre deux densités de priors `pa`, `pb` (a sous b).
fn best_threshold(da: &[f64], db: &[f64], pa: f64, pb: f64) -> (f64, f64) {
    let (mut best, mut at) = (f64::INFINITY, 0usize);
    for t in 0..=NBM {
        let e = pa * da[t..].iter().sum::<f64>() + pb * db[..t].iter().sum::<f64>();
        if e < best {
            best = e;
            at = t;
        }
    }
    (best, M_LO + at as f64 * (M_HI - M_LO) / NBM as f64)
}

fn write(dir: &Path, name: &str, s: &str) -> Res<()> {
    std::fs::write(dir.join(name), s).map_err(|e| format!("{name} : {e}"))
}

fn f6(x: f64) -> String {
    if x.is_finite() {
        format!("{x:.6}")
    } else {
        String::new()
    }
}

// ---------------------------------------------------------------------------------------------

pub fn run(args: &[String]) -> Res<()> {
    let t_all = Instant::now();
    let o = parse(args)?;
    std::fs::create_dir_all(&o.out).map_err(|e| format!("{} : {e}", o.out.display()))?;
    let journal = read_journal(&o.txlog)?;
    let settings = TxSettings::resolve(Some(&journal), &TxOverrides::default())?;
    let max_seq = journal.states.values().map(|s| s.seq).max();
    let mut reference = Reference::open(&o.file, settings.clone(), max_seq)?;
    if journal.start.file_sha256 != reference.identity.file_sha256 {
        return Err("fichier différent de celui du journal (SHA-256)".into());
    }
    let tag = reference.identity.tag;
    let geo = reference.geo.clone();
    let g = geo.grid;
    let (cols, rows) = (g.cols as usize, g.rows as usize);
    let d = geo.capacity.data_cells;
    let pos = g.data_cell_positions();
    let mut data_of = vec![u32::MAX; g.cells()];
    for (i, &(cx, cy)) in pos.iter().enumerate() {
        data_of[cy as usize * cols + cx as usize] = i as u32;
    }
    let zone_of: Vec<u8> = (0..g.cells())
        .map(|k| {
            let (cx, cy) = (k % cols, k / cols);
            let zx = (cx * ZX / cols).min(ZX - 1);
            let zy = (cy * ZY / rows).min(ZY - 1);
            (zy * ZX + zx) as u8
        })
        .collect();
    let ctx = Ctx {
        cols,
        rows,
        data_of,
        zone_of,
    };
    // Cellules connues du produit : bourrage du code `--code` (les pilotes entrent d'office).
    let (n_code, _, _) = Ff1CodeSet::WithExperimental
        .params(o.code)
        .ok_or(format!("code {} inconnu", o.code))?;
    let used = (d / n_code) * n_code;
    let perm = geo.perm().to_vec();
    let frames = crate::read_frames(&o.capture)?;
    let meta: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(o.capture.join("meta.json"))
            .map_err(|e| format!("meta.json : {e}"))?,
    )
    .map_err(|e| e.to_string())?;
    let (w, h) = (
        meta["width"].as_u64().ok_or("width")? as usize,
        meta["height"].as_u64().ok_or("height")? as usize,
    );
    let mut luma = crate::LumaReader {
        f: File::open(o.capture.join("luma.raw")).map_err(|e| format!("luma.raw : {e}"))?,
        plane: w * h,
    };
    let mut rx = Ff1Receiver::new(Ff1ReceiverConfig {
        codes: settings.codes,
        ..Ff1ReceiverConfig::default()
    });
    rx.keep_observations(true);
    let cfg_o = PilotConfig {
        model: PilotModel::Hist { bins: 64 },
        rx: 8,
        ry: 5,
        window: 1,
    };
    let mut cal_p = PilotCalibrator::new(l1_pilot_config()).ok_or("étalonnage du produit")?;
    let mut cal_o = PilotCalibrator::new(cfg_o).ok_or("étalonnage oracle")?;
    let all_sets: Vec<Vec<SetDef>> = o.sizes.iter().map(|&s| sets_for(s)).collect();
    let mut accs: Vec<SizeAcc> = o
        .sizes
        .iter()
        .zip(&all_sets)
        .map(|(&s, st)| SizeAcc::new(s, st.len()))
        .collect();
    let mut minor = Minor::new();
    let mut gstats: Vec<GStat> = vec![[0.0; 15]; (NZ + 1) * 16];
    let (mut n_frames, mut states_eval, mut states_skipped, mut states_bad) =
        (0u64, 0u64, 0u64, 0u64);
    let (mut cal_discard_p, mut sum_ber, mut cells_eval) = (0u64, 0f64, 0u64);
    let mut last_epoch: Option<u32> = None;
    let mut per_state = String::from("compteur,observations,cellules,erreur_dure,ecarte\n");
    let mut buf = Vec::new();
    let mut process = |groups: Vec<Vec<StateObservation>>,
                       states: &[vq_fast::ff1::StateDecoded],
                       reference: &mut Reference|
     -> Res<()> {
        if groups.len() != states.len() {
            return Err("observations gardées et états décodés désalignés".into());
        }
        for (group, dd) in groups.into_iter().zip(states) {
            let r = &dd.report;
            let c = r.counter;
            if dd.session.tag != tag {
                states_skipped += 1;
                last_epoch = None;
                continue;
            }
            if last_epoch != Some(r.epoch) {
                cal_p = PilotCalibrator::new(l1_pilot_config()).ok_or("étalonnage du produit")?;
                cal_o = PilotCalibrator::new(cfg_o).ok_or("étalonnage oracle")?;
            }
            last_epoch = Some(r.epoch);
            let Some(truth) = reference.state(c)?.cloned() else {
                states_skipped += 1;
                continue;
            };
            let refs: Vec<&StateObservation> = group.iter().collect();
            let Some(st): Option<AssembledState> = combine(&refs, Combine::Mean) else {
                states_skipped += 1;
                continue;
            };
            let (mut n, mut e) = (0u64, 0u64);
            for (i, (&y, &nobs)) in st.soft.iter().zip(&st.nobs).enumerate() {
                if nobs == 0 || !y.is_finite() {
                    continue;
                }
                n += 1;
                e += u64::from(u8::from(y >= 0.5) != truth.bit(i));
            }
            let ber = e as f64 / n.max(1) as f64;
            let bad = n < 1000 || ber > STATE_MAX_BER;
            writeln!(
                per_state,
                "{c},{},{n},{ber:.6},{}",
                group.len(),
                u8::from(bad)
            )
            .ok();
            if bad {
                states_bad += 1;
                continue;
            }
            // LLR : produit (pilotes + bourrage) et oracle (toutes les cellules).
            let tail: Vec<KnownCell> = perm[used..]
                .iter()
                .map(|&cell| KnownCell {
                    cell,
                    bit: truth.bit(cell as usize),
                })
                .collect();
            let (lp, rep) = cal_p.calibrate_with_known(&st, &tail);
            if (rep.agreeing_state as f64) < MIN_REFERENCE_AGREEMENT * rep.pilots_state as f64 {
                cal_p.discard_last();
                cal_discard_p += 1;
            }
            let all: Vec<KnownCell> = (0..d as u32)
                .map(|cell| KnownCell {
                    cell,
                    bit: truth.bit(cell as usize),
                })
                .collect();
            let (lo, _) = cal_o.calibrate_with_known(&st, &all);
            // Grille.
            let mut gr = Grid {
                bits: vec![0; cols * rows],
                soft: vec![f32::NAN; cols * rows],
                lp: vec![f32::NAN; cols * rows],
                lo: vec![f32::NAN; cols * rows],
            };
            for k in 0..cols * rows {
                let di = ctx.data_of[k];
                if di == u32::MAX {
                    let (cx, cy) = ((k % cols) as u32, (k / cols) as u32);
                    let pi = g.pilot_at(cx, cy).unwrap_or(0) as usize;
                    gr.bits[k] = st.pilot_level.get(pi).copied().unwrap_or(0) & 1;
                } else {
                    let i = di as usize;
                    gr.bits[k] = truth.bit(i);
                    if st.nobs[i] > 0 && st.soft[i].is_finite() {
                        gr.soft[k] = st.soft[i];
                        gr.lp[k] = f32::from(lp[i]) / LLR_SCALE;
                        gr.lo[k] = f32::from(lo[i]) / LLR_SCALE;
                    }
                }
            }
            states_eval += 1;
            sum_ber += e as f64;
            cells_eval += n;
            let gp: Option<Vec<Option<GParam>>> =
                (states_eval > WARMUP).then(|| gstats.iter().map(gparam).collect());
            for ((&side, sets), acc) in o.sizes.iter().zip(&all_sets).zip(accs.iter_mut()) {
                let l = size_pass(&ctx, &gr, side, sets, gp.as_deref());
                acc.merge(&l.acc);
                if side == 2 {
                    minor.merge(&l.minor);
                    for (x, y) in gstats.iter_mut().zip(&l.gs) {
                        for k in 0..15 {
                            x[k] += y[k];
                        }
                    }
                }
            }
        }
        Ok(())
    };
    for (rank, rec) in frames.iter().enumerate() {
        let rank = rank as u64;
        if rank < o.frames.0 || rank >= o.frames.1 {
            continue;
        }
        luma.read(rec, &mut buf)?;
        let input = FrameInput {
            index: rec.index,
            ts: rec.ts,
            dropped_before: rec.dropped.unwrap_or(0),
            luma: &buf,
            width: w,
            height: h,
        };
        let step = rx.push_frame(&input);
        n_frames += 1;
        let groups = rx.take_observations();
        process(groups, &step.states, &mut reference)?;
        if n_frames % 50 == 0 {
            eprintln!("images {n_frames} ; {:.0} s", t_all.elapsed().as_secs_f64());
        }
    }
    let flushed = rx.flush();
    let groups = rx.take_observations();
    process(groups, &flushed, &mut reference)?;
    drop(process);

    // ----------------------------------------------------------------- Sorties.
    let mut summary = String::new();
    writeln!(
        summary,
        "# ff1-labreplay ff1-blocs : blocs conditionnés sur le motif émis (REJEU hors ligne)\n\
         capture {w}×{h} ; images traitées {n_frames} (plage {:?}) ; grille {cols}×{rows} cellules \
         de {} px, {d} cellules de données ; code des cellules connues {} (bourrage {} cellules)\n\
         états évalués {states_eval}, écartés (étiquette ou référence absente) {states_skipped}, \
         écartés (erreur dure > {STATE_MAX_BER} ou < 1000 cellules) {states_bad} ; erreur dure \
         moyenne des états évalués {:.5} ; étalonnage du produit rejeté (accord des pilotes) \
         {cal_discard_p} fois",
        o.frames,
        g.cell_px,
        o.code,
        d - used,
        sum_ber / cells_eval.max(1) as f64
    )
    .ok();
    let mut hist_csv = String::from("taille,poids,case,centre,blocs\n");
    let mut mom_csv = String::from("taille,poids,blocs,moyenne,ecart_type\n");
    let mut mi_csv = String::from(
        "taille,ensemble,classes,variante,blocs,bits_par_bloc,bits_par_cellule,couverture,max_bits_par_bloc\n",
    );
    let mut marge_csv = String::from(
        "taille,ensemble,classes,paire,moyenne_a,ecart_a,moyenne_b,ecart_b,dprime,erreur_meilleur_seuil,seuil\n",
    );
    let mut llr_csv = String::from(
        "taille,modele,ensemble,classes,sous_ensemble,blocs,mot_bits_par_bloc,classe_bits_par_bloc,\
         arrangement_bits_par_bloc,mot_par_cellule,classe_par_cellule,arrangement_par_cellule,\
         binaire_libre_par_cellule,max_mot_par_cellule\n",
    );
    let centre = |b: usize| M_LO + (b as f64 + 0.5) * (M_HI - M_LO) / NBM as f64;
    for ((&side, sets), a) in o.sizes.iter().zip(&all_sets).zip(&accs) {
        let nn = side * side;
        let nw = a.nw;
        writeln!(
            summary,
            "blocs {side}×{side} : {} valides, {} écartés (pilote ou cellule non observée) ; \
             modèle gaussien non évalué {} blocs",
            a.blocks, a.invalid, a.gauss_skipped
        )
        .ok();
        for wgt in 0..nw {
            for b in 0..NBM {
                let v = a.hist_w[wgt * NBM + b];
                if v > 0 {
                    writeln!(hist_csv, "{side},{wgt},{b},{:.5},{v}", centre(b)).ok();
                }
            }
            let mo = a.mom[wgt];
            let (m, sd) = if mo[0] > 1.0 {
                let m = mo[1] / mo[0];
                (
                    m,
                    ((mo[2] / mo[0] - m * m).max(0.0) * mo[0] / (mo[0] - 1.0)).sqrt(),
                )
            } else {
                (f64::NAN, f64::NAN)
            };
            writeln!(mom_csv, "{side},{wgt},{},{},{}", mo[0], f6(m), f6(sd)).ok();
        }
        for (si, set) in sets.iter().enumerate() {
            let blocks_in: u64 = (0..nw)
                .filter(|&k| set.class_of[k] >= 0)
                .map(|k| a.hist_w[k * NBM..(k + 1) * NBM].iter().sum::<u64>())
                .sum();
            let hmax: f64 = -set
                .class_prob
                .iter()
                .map(|&p| if p > 0.0 { p * p.log2() } else { 0.0 })
                .sum::<f64>();
            let sw = &a.hist_sw[si * nw * NBM..(si + 1) * nw * NBM];
            let sw_n: u64 = sw.iter().sum();
            let rows4: [(&str, (f64, f64), u64); 4] = [
                (
                    "global",
                    (mi_hist(set, &a.hist_w).unwrap_or(f64::NAN), 1.0),
                    blocks_in,
                ),
                ("zone8x5", mi_cond(set, &a.hist_zw, NZ, nw), blocks_in),
                (
                    "anneau_connu",
                    mi_cond(set, &a.hist_rw, a.nr, nw),
                    blocks_in,
                ),
                (
                    "voisins_dans_W",
                    (mi_hist(set, sw).unwrap_or(f64::NAN), 1.0),
                    sw_n,
                ),
            ];
            for (variant, (i, cov), nb) in rows4 {
                writeln!(
                    mi_csv,
                    "{side},{},{},{variant},{nb},{},{},{},{}",
                    set.name,
                    set.spec(),
                    f6(i),
                    f6(i / nn as f64),
                    f6(cov),
                    f6(hmax)
                )
                .ok();
            }
            // Marges : deux classes, ou poids adjacents pour l'alphabet libre.
            let pairs: Vec<Pair> = if set.classes.len() == 2 {
                match (class_dens(set, &a.hist_w, 0), class_dens(set, &a.hist_w, 1)) {
                    (Some(x), Some(y)) => vec![(
                        "classes".to_string(),
                        x,
                        y,
                        set.class_prob[0],
                        set.class_prob[1],
                    )],
                    _ => Vec::new(),
                }
            } else {
                (0..nn)
                    .filter_map(|k| {
                        let one = |q: usize| -> Option<Vec<f64>> {
                            let hw = &a.hist_w[q * NBM..(q + 1) * NBM];
                            let n: u64 = hw.iter().sum();
                            (n >= MIN_N_KEY)
                                .then(|| hw.iter().map(|&x| x as f64 / n as f64).collect())
                        };
                        Some((format!("{k}-{}", k + 1), one(k)?, one(k + 1)?, 0.5, 0.5))
                    })
                    .collect()
            };
            for (name, da, db, pa, pb) in pairs {
                let (ma, sa) = dens_moments(&da);
                let (mb, sb) = dens_moments(&db);
                let dp = (mb - ma) / (0.5 * (sa * sa + sb * sb)).sqrt();
                let (pe, t) = if ma <= mb {
                    best_threshold(&da, &db, pa, pb)
                } else {
                    best_threshold(&db, &da, pb, pa)
                };
                writeln!(
                    marge_csv,
                    "{side},{},{},{name},{},{},{},{},{},{},{}",
                    set.name,
                    set.spec(),
                    f6(ma),
                    f6(sa),
                    f6(mb),
                    f6(sb),
                    f6(dp),
                    f6(pe),
                    f6(t)
                )
                .ok();
            }
            // Information des LLR et du modèle gaussien.
            let mut models: Vec<(String, Info)> = Vec::new();
            for (src, sname) in SOURCES.iter().enumerate() {
                for (sub, subn) in SUBSETS.iter().enumerate() {
                    models.push((
                        format!("llr_{sname}|{subn}"),
                        a.llr[(src * sets.len() + si) * SUBSETS.len() + sub],
                    ));
                }
            }
            if side == 2 {
                for (sub, subn) in SUBSETS.iter().enumerate() {
                    models.push((
                        format!("gauss_mot|{subn}"),
                        a.gauss[si * SUBSETS.len() + sub],
                    ));
                }
            }
            for (name, x) in models {
                let (model, sub) = name.split_once('|').unwrap_or((&name, ""));
                let nb = x.n.max(1.0);
                let (wd, cl) = (x.word / nb, x.class / nb);
                let free = if model.starts_with("gauss") {
                    f64::NAN
                } else {
                    x.cell / nb / nn as f64
                };
                writeln!(
                    llr_csv,
                    "{side},{model},{},{},{sub},{},{},{},{},{},{},{},{},{}",
                    set.name,
                    set.spec(),
                    x.n,
                    f6(wd),
                    f6(cl),
                    f6(wd - cl),
                    f6(wd / nn as f64),
                    f6(cl / nn as f64),
                    f6((wd - cl) / nn as f64),
                    f6(free),
                    f6(set.log2_size / nn as f64)
                )
                .ok();
            }
        }
    }
    let mut minor_csv = String::from(
        "categorie,cellules,erreur_dure,moyenne_souple,ecart_type_souple,gmi_produit,gmi_oracle8x5\n",
    );
    let mut minor_hist = String::from("categorie,case,centre,cellules\n");
    for (ci, cat) in CATS.iter().enumerate() {
        let c = &minor.cats[ci];
        let n = c.n.max(1.0);
        let m = c.s / n;
        let sd = (c.s2 / n - m * m).max(0.0).sqrt();
        writeln!(
            minor_csv,
            "{cat},{},{},{},{},{},{}",
            c.n,
            f6(c.err / n),
            f6(m),
            f6(sd),
            f6(c.gp / n),
            f6(c.go / n)
        )
        .ok();
        for (b, &v) in c.hist.iter().enumerate() {
            if v > 0 {
                writeln!(minor_hist, "{cat},{b},{:.5},{v}", centre(b)).ok();
            }
        }
    }
    for (i, wn) in ["poids1", "poids3"].iter().enumerate() {
        writeln!(
            minor_csv,
            "position_minoritaire_{wn},{},{},,,,",
            minor.arr[i][0],
            f6(minor.arr[i][1] / minor.arr[i][0].max(1.0))
        )
        .ok();
    }
    writeln!(
        summary,
        "durée {:.0} s (indicative, machine partagée ; pas un résultat)",
        t_all.elapsed().as_secs_f64()
    )
    .ok();
    write(&o.out, "summary.txt", &summary)?;
    write(&o.out, "etats.csv", &per_state)?;
    write(&o.out, "hist_moyenne.csv", &hist_csv)?;
    write(&o.out, "moyennes_poids.csv", &mom_csv)?;
    write(&o.out, "info_moyenne.csv", &mi_csv)?;
    write(&o.out, "marges.csv", &marge_csv)?;
    write(&o.out, "info_llr.csv", &llr_csv)?;
    write(&o.out, "minoritaires.csv", &minor_csv)?;
    write(&o.out, "hist_minoritaires.csv", &minor_hist)?;
    print!("{summary}");
    Ok(())
}
