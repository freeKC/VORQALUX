//! `ff1-labreplay ff1-cap` : MODÈLE DE CANAL MESURÉ d'une rafale FF1 à l'échelle de la cellule
//! (REJEU hors ligne, pas un transfert) : budget de capacité (`research/reports/CAPACITE_budget.md`).
//!
//! Même chaîne que `ff1-edge` ([`crate::ff1edge`]) : récepteur du PRODUIT (`Ff1Receiver`, réglages
//! de `vorqalux-lab fast-decode`, observations gardées), homographie recalculée comme le front du
//! produit (identité contrôlée), bits affichés régénérés par [`crate::ff1ref`]. Chaque observation
//! est rééchantillonnée comme le produit (centre de cellule + champ de décalages de l'observation,
//! homographie, interpolation bilinéaire), mais sur TOUTES les rangées de cellules (les rangées
//! mélangées servent à la mesure temporelle).
//!
//! Mesures, sur la valeur BRUTE (codes capteur interpolés) :
//! - par zone 8 × 5 et par bit affiché b ∈ {0, 1} (rangées cy − 2 … cy + 2 propres) : régression
//!   `v = β0 + βg·b_g + βd·b_d + βh·b_h + βb·b_b + βdiag·Σ diagonales + β2·Σ voisines à distance 2`
//!   (les deux bits séparément : la différence des coefficients entre b = 0 et b = 1 mesure la
//!   NON-LINÉARITÉ du mélange ; l'écart-type résiduel mesure le bruit APRÈS un égaliseur linéaire
//!   à voisinage connu, par niveau) ;
//! - par zone, bit et nombre n4 de voisines directes à 1 : histogramme de v (256 cases), donc
//!   moyenne et dispersion de 10 classes de luminance locale (niveaux intermédiaires créés par le
//!   flou) ;
//! - BRUIT TEMPOREL : pour un état vu dans deux images, différence `v1 − v2` de la même cellule
//!   (rangées propres et de pureté ≥ 0,995 dans les deux), par zone, bit et n4 : retire tout ce
//!   qui est déterministe (diaphonie, non-linéarité, défauts fixes) ; σ_t = écart-type(v1 − v2) / √2 ;
//! - TEMPS : pour chaque image (une fois), par bande de 10 rangées de cellules (toutes rangées,
//!   propres ou non), régression `v = a + α₋₁·b(c − 1) + α₀·b(c) + α₊₁·b(c + 1) + α₊₂·b(c + 2)` sur
//!   les cellules de données (c : état de l'observation) : poids de chaque état dans la pose,
//!   donc profil du mélange de l'obturateur déroulant, rangée par rangée.
//!
//! - CONTRÔLE DES PAIRES (`paires_controle.csv`) : différence (image la moins propre − l'autre),
//!   par bit central, selon que la cellule et ses quatre voisines directes valaient la même chose
//!   dans l'état précédent c − 1 (contamination par c − 1 presque sans effet) ou non ;
//! - TABLE DES MOTIFS (`motifs.csv`) : moyenne de v par zone et motif 3 × 3 + distance 2 ;
//! - VALIDATION CROISÉE d'une correction PAR CELLULE (`--table motifs.csv` d'une première passe ;
//!   `validation_croisee.csv`) : résidu r = v − table, décalage moyen par cellule et par bit
//!   appris sur les états de compteur pair, appliqué aux états impairs (et réciproquement) ; la
//!   baisse de variance du résidu sur les états de test est la part par cellule RÉCUPÉRABLE
//!   mesurée (pas seulement « fixe »).
//!
//! ```text
//! ff1-labreplay ff1-cap --capture <jeu> --file <fichier émis> --txlog <journal> --out <dossier>
//!     [--frames a..b] [--state-every K] [--table <motifs.csv d'une première passe>]
//! ```
//!
//! `--state-every K` : mesures spatiales sur un état sur K (toutes les images passent quand même
//! par le récepteur ; la mesure temporelle porte sur toutes les images). Garde-fous : une
//! observation dont l'image a quitté l'anneau ou dont l'homographie recalculée diffère de celle
//! du produit est comptée et ignorée ; un état absent de la référence est compté.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fmt::Write as _;
use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

use rayon::prelude::*;
use vq_fast::ff1::front::select_markers;
use vq_fast::ff1::{Ff1Geometry, Ff1Receiver, Ff1ReceiverConfig};
use vq_fast::front::{FrameGeometry, FrameInput, Locator, Sensor, StateObservation};
use vq_fast::CellGrid;

use crate::ff1ref::{read_journal, Reference, TxOverrides, TxSettings};
use crate::Res;

/// Images gardées (un état est clos au plus quelques images après sa dernière observation).
const RING: usize = 16;
/// Zones de la carte (comme le diagnostic `ff1-run`).
const ZX: u32 = 8;
const ZY: u32 = 5;
/// Cases de l'histogramme des valeurs brutes (codes 0 à 255).
const NBIN: usize = 256;
/// Classes de voisinage : nombre de voisines directes à 1 (0 à 4).
const N4: usize = 5;
/// Rangées de cellules par bande de la mesure temporelle.
const BAND_ROWS: u32 = 10;
/// Noms des coefficients de la régression spatiale.
const FEAT: [&str; 7] = [
    "niveau",
    "gauche",
    "droite",
    "haut",
    "bas",
    "diagonales",
    "distance2",
];

struct Opts {
    capture: PathBuf,
    file: PathBuf,
    txlog: PathBuf,
    out: PathBuf,
    frames: (u64, u64),
    state_every: u64,
    table: Option<PathBuf>,
}

fn parse(a: &[String]) -> Res<Opts> {
    let mut o = Opts {
        capture: PathBuf::new(),
        file: PathBuf::new(),
        txlog: PathBuf::new(),
        out: PathBuf::new(),
        frames: (0, u64::MAX),
        state_every: 1,
        table: None,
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
            "--state-every" => {
                o.state_every = v
                    .parse::<u64>()
                    .map_err(|e| format!("--state-every : {e}"))?
                    .max(1)
            }
            "--table" => o.table = Some(v.into()),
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
// Moindres carrés.

/// Équations normales de `y ~ x` (P coefficients).
#[derive(Clone, Copy)]
pub struct Ls<const P: usize> {
    xtx: [[f64; P]; P],
    xty: [f64; P],
    yy: f64,
    n: f64,
}

impl<const P: usize> Default for Ls<P> {
    fn default() -> Self {
        Ls {
            xtx: [[0.0; P]; P],
            xty: [0.0; P],
            yy: 0.0,
            n: 0.0,
        }
    }
}

impl<const P: usize> Ls<P> {
    #[inline]
    fn add(&mut self, x: &[f64; P], y: f64) {
        for p in 0..P {
            for q in p..P {
                self.xtx[p][q] += x[p] * x[q];
            }
            self.xty[p] += x[p] * y;
        }
        self.yy += y * y;
        self.n += 1.0;
    }

    fn merge(&mut self, o: &Ls<P>) {
        for p in 0..P {
            for q in p..P {
                self.xtx[p][q] += o.xtx[p][q];
            }
            self.xty[p] += o.xty[p];
        }
        self.yy += o.yy;
        self.n += o.n;
    }

    /// Coefficients et écart-type résiduel ; `None` si le système est mal posé.
    pub fn solve(&self) -> Option<([f64; P], f64)> {
        if self.n < (P as f64) + 20.0 {
            return None;
        }
        let mut m = vec![vec![0f64; P + 1]; P];
        for p in 0..P {
            for q in 0..P {
                m[p][q] = if q >= p {
                    self.xtx[p][q]
                } else {
                    self.xtx[q][p]
                };
            }
            m[p][P] = self.xty[p];
        }
        for c in 0..P {
            let piv = (c..P).max_by(|&a, &b| m[a][c].abs().total_cmp(&m[b][c].abs()))?;
            if m[piv][c].abs() < 1e-9 * self.n.max(1.0) {
                return None;
            }
            m.swap(c, piv);
            for r in 0..P {
                if r != c {
                    let f = m[r][c] / m[c][c];
                    for k in c..=P {
                        m[r][k] -= f * m[c][k];
                    }
                }
            }
        }
        let mut beta = [0f64; P];
        for (i, b) in beta.iter_mut().enumerate() {
            *b = m[i][P] / m[i][i];
        }
        let fit: f64 = (0..P).map(|i| beta[i] * self.xty[i]).sum();
        let var = (self.yy - fit) / (self.n - P as f64);
        Some((beta, var.max(0.0).sqrt()))
    }
}

/// Paires d'observations d'un même état : n, Σ moyenne, Σ d, Σ d².
#[derive(Clone, Copy, Default)]
struct Pair {
    n: f64,
    sm: f64,
    sd: f64,
    sd2: f64,
}

/// Motifs de voisinage : 3 × 3 bits (512) × nombre de voisines à distance 2 à 1 (0 à 4).
const PATTERNS: usize = 512 * 5;

/// Accumulateurs spatiaux (par zone 8 × 5, bit, n4 ; par zone et motif).
#[derive(Clone)]
struct Acc {
    reg: Vec<Ls<7>>,
    hist: Vec<u32>,
    pair: Vec<Pair>,
    /// Par zone et motif : (n, Σ v, Σ v²) ; table non linéaire exacte du voisinage.
    pat: Vec<[f64; 3]>,
}

impl Acc {
    fn new(nz: usize) -> Acc {
        Acc {
            reg: vec![Ls::default(); nz * 2],
            hist: vec![0; nz * 2 * N4 * NBIN],
            pair: vec![Pair::default(); nz * 2 * N4],
            pat: vec![[0.0; 3]; nz * PATTERNS],
        }
    }

    fn merge(&mut self, o: &Acc) {
        for (a, b) in self.reg.iter_mut().zip(&o.reg) {
            a.merge(b);
        }
        for (a, b) in self.hist.iter_mut().zip(&o.hist) {
            *a += b;
        }
        for (a, b) in self.pair.iter_mut().zip(&o.pair) {
            a.n += b.n;
            a.sm += b.sm;
            a.sd += b.sd;
            a.sd2 += b.sd2;
        }
        for (a, b) in self.pat.iter_mut().zip(&o.pat) {
            a[0] += b[0];
            a[1] += b[1];
            a[2] += b[2];
        }
    }
}

/// Une image de l'anneau.
struct Held {
    index: u64,
    ts: Option<i64>,
    luma: Vec<u8>,
    fg: Option<FrameGeometry>,
}

/// Grille, correspondances et zones.
struct Ctx {
    g: CellGrid,
    cols: usize,
    rows: usize,
    /// Cellule de la grille → rang de donnée, ou `u32::MAX` pour un pilote.
    data_of: Vec<u32>,
    /// Cellule de la grille → zone 8 × 5.
    zone_of: Vec<u8>,
}

impl Ctx {
    /// Bits de toutes les cellules (données : référence ; pilotes : niveau du format).
    fn bits(&self, truth: &[u64], pilot_level: &[u8]) -> Vec<u8> {
        (0..self.g.cells())
            .map(|k| {
                let d = self.data_of[k];
                if d == u32::MAX {
                    let (cx, cy) = ((k % self.cols) as u32, (k / self.cols) as u32);
                    pilot_level[self.g.pilot_at(cx, cy).unwrap_or(0) as usize] & 1
                } else {
                    bit(truth, d as usize)
                }
            })
            .collect()
    }
}

#[inline]
fn bit(bits: &[u64], i: usize) -> u8 {
    ((bits[i >> 6] >> (i & 63)) & 1) as u8
}

/// Valeurs brutes de toutes les cellules, TOUTES rangées (NaN hors image), comme le produit :
/// centre de cellule + champ de l'observation, homographie, interpolation bilinéaire.
fn sample_all(sensor: &Sensor<'_>, fg: &FrameGeometry, o: &StateObservation) -> Vec<f32> {
    let g = o.grid;
    let cols = g.cols as usize;
    let mut values = vec![f32::NAN; g.cells()];
    values
        .par_chunks_mut(cols)
        .enumerate()
        .for_each(|(cy, row)| {
            for (cx, v) in row.iter_mut().enumerate() {
                let (x, y) = g.cell_center(cx as u32, cy as u32);
                let (ox, oy) = o.offsets.at(x, y);
                if let Some(val) = fg.map(x + ox, y + oy).and_then(|(u, w)| sensor.y(u, w)) {
                    *v = val;
                }
            }
        });
    values
}

/// Mesures spatiales d'une observation (rangées cy − 2 … cy + 2 propres).
fn spatial(c: &Ctx, v: &[f32], bits: &[u8], clean: &[bool], acc: &mut Acc) {
    let (cols, rows) = (c.cols, c.rows);
    let chunk = 100usize;
    let nz = (ZX * ZY) as usize;
    let parts: Vec<Acc> = (0..rows.div_ceil(chunk))
        .into_par_iter()
        .map(|t| {
            let mut loc = Acc::new(nz);
            for cy in (t * chunk).max(2)..((t + 1) * chunk).min(rows.saturating_sub(2)) {
                if !(cy - 2..=cy + 2).all(|r| clean[r]) {
                    continue;
                }
                for cx in 2..cols - 2 {
                    let k = cy * cols + cx;
                    if c.data_of[k] == u32::MAX {
                        continue;
                    }
                    let y = v[k];
                    if !y.is_finite() {
                        continue;
                    }
                    let b = |dx: isize, dy: isize| -> f64 {
                        f64::from(
                            bits[(cy as isize + dy) as usize * cols + (cx as isize + dx) as usize],
                        )
                    };
                    let f = [
                        1.0,
                        b(-1, 0),
                        b(1, 0),
                        b(0, -1),
                        b(0, 1),
                        b(-1, -1) + b(1, -1) + b(-1, 1) + b(1, 1),
                        b(-2, 0) + b(2, 0) + b(0, -2) + b(0, 2),
                    ];
                    let n4 = (f[1] + f[2] + f[3] + f[4]) as usize;
                    let zb = usize::from(c.zone_of[k]) * 2 + usize::from(bits[k]);
                    loc.reg[zb].add(&f, f64::from(y));
                    let bin = (y.round().clamp(0.0, 255.0)) as usize;
                    loc.hist[(zb * N4 + n4) * NBIN + bin] += 1;
                    let mut idx = 0usize;
                    for dy in -1..=1isize {
                        for dx in -1..=1isize {
                            idx = 2 * idx + b(dx, dy) as usize;
                        }
                    }
                    let pi = usize::from(c.zone_of[k]) * PATTERNS + idx * 5 + f[6] as usize;
                    let a = &mut loc.pat[pi];
                    let yf = f64::from(y);
                    a[0] += 1.0;
                    a[1] += yf;
                    a[2] += yf * yf;
                }
            }
            loc
        })
        .collect();
    for p in &parts {
        acc.merge(p);
    }
}

/// Pureté minimale (fraction de la pose sur l'état, lue sur les règles par le produit) d'une
/// rangée retenue pour les paires : une rangée « propre » (≥ 0,95) peut encore porter jusqu'à
/// 5 % de l'état voisin, ce qui gonflerait la différence entre les deux images.
const PAIR_PURITY: f32 = 0.995;

/// Effectif minimal d'un motif de la table pour servir de référence à la validation croisée.
const MIN_PATTERN_N: f64 = 20.0;
/// Effectif minimal d'apprentissage d'un décalage par cellule (par parité et par bit).
const MIN_TRAIN_N: f64 = 5.0;

/// Paires : même état, deux images, rangées propres et pures (≥ [`PAIR_PURITY`]) dans les deux.
fn pairs(c: &Ctx, v: [&[f32]; 2], bits: &[u8], o: [&StateObservation; 2], acc: &mut Acc) {
    let (cols, rows) = (c.cols, c.rows);
    let (v1, v2) = (v[0], v[1]);
    let ok =
        |ob: &StateObservation, cy: usize| ob.row_clean[cy] && ob.row_purity[cy] >= PAIR_PURITY;
    for cy in 1..rows - 1 {
        if !(ok(o[0], cy) && ok(o[1], cy)) {
            continue;
        }
        for cx in 1..cols - 1 {
            let k = cy * cols + cx;
            if c.data_of[k] == u32::MAX {
                continue;
            }
            let (a, b) = (v1[k], v2[k]);
            if !(a.is_finite() && b.is_finite()) {
                continue;
            }
            let n4 = usize::from(bits[k - 1])
                + usize::from(bits[k + 1])
                + usize::from(bits[k - cols])
                + usize::from(bits[k + cols]);
            let zb = usize::from(c.zone_of[k]) * 2 + usize::from(bits[k]);
            let p = &mut acc.pair[zb * N4 + n4];
            let (a, b) = (f64::from(a), f64::from(b));
            let d = a - b;
            p.n += 1.0;
            p.sm += 0.5 * (a + b);
            p.sd += d;
            p.sd2 += d * d;
        }
    }
}

/// Index du motif (3 × 3 bits, rangée par rangée, puis nombre de voisines à distance 2 à 1) de
/// la cellule (cx, cy), comme dans [`spatial`] ; la cellule doit être à 2 rangées et 2 colonnes
/// au moins du bord de la grille.
fn pattern_index(bits: &[u8], cols: usize, cx: usize, cy: usize) -> usize {
    let b = |dx: isize, dy: isize| -> usize {
        usize::from(bits[(cy as isize + dy) as usize * cols + (cx as isize + dx) as usize])
    };
    let mut idx = 0usize;
    for dy in -1..=1isize {
        for dx in -1..=1isize {
            idx = 2 * idx + b(dx, dy);
        }
    }
    idx * 5 + b(-2, 0) + b(2, 0) + b(0, -2) + b(0, 2)
}

/// Accumulateurs par cellule de la validation croisée : pour la parité p du compteur (0, 1) et
/// le bit central b, `[n, Σ r, Σ r²]` en `6 p + 3 b`.
type CellAcc = [f64; 12];

/// Validation croisée : résidu r = v − table[zone, motif] (table d'une première passe), mêmes
/// rangées que [`spatial`] (cy − 2 … cy + 2 propres), accumulé par cellule, parité et bit.
fn percell(
    c: &Ctx,
    v: &[f32],
    bits: &[u8],
    clean: &[bool],
    table: &[f32],
    parity: usize,
    cells: &mut [CellAcc],
) {
    let (cols, rows) = (c.cols, c.rows);
    cells
        .par_chunks_mut(cols)
        .enumerate()
        .for_each(|(cy, row)| {
            if cy < 2 || cy + 2 >= rows || !(cy - 2..=cy + 2).all(|r| clean[r]) {
                return;
            }
            for (cx, a) in row.iter_mut().enumerate().take(cols - 2).skip(2) {
                let k = cy * cols + cx;
                if c.data_of[k] == u32::MAX {
                    continue;
                }
                let y = v[k];
                if !y.is_finite() {
                    continue;
                }
                let t =
                    table[usize::from(c.zone_of[k]) * PATTERNS + pattern_index(bits, cols, cx, cy)];
                if !t.is_finite() {
                    continue;
                }
                let r = f64::from(y) - f64::from(t);
                let s = parity * 6 + usize::from(bits[k]) * 3;
                a[s] += 1.0;
                a[s + 1] += r;
                a[s + 2] += r * r;
            }
        });
}

/// Contrôle des paires, ensemble de l'écran : d = v(image la moins propre) − v(l'autre), par
/// catégorie (0 : toutes ; 1 : cellule et quatre voisines directes identiques dans l'état
/// précédent c − 1 ; 2 : cellule différente en c − 1) et par bit central b, à l'index
/// `cat * 2 + b`. Mêmes rangées que [`pairs`].
fn pairs_ctl(
    c: &Ctx,
    v: [&[f32]; 2],
    bits: &[u8],
    prev: &[u8],
    o: [&StateObservation; 2],
    acc: &mut [Pair],
) {
    let (cols, rows) = (c.cols, c.rows);
    let ok =
        |ob: &StateObservation, cy: usize| ob.row_clean[cy] && ob.row_purity[cy] >= PAIR_PURITY;
    for cy in 1..rows - 1 {
        if !(ok(o[0], cy) && ok(o[1], cy)) {
            continue;
        }
        for cx in 1..cols - 1 {
            let k = cy * cols + cx;
            if c.data_of[k] == u32::MAX {
                continue;
            }
            let (a, b) = (v[0][k], v[1][k]);
            if !(a.is_finite() && b.is_finite()) {
                continue;
            }
            let same = [k, k - 1, k + 1, k - cols, k + cols]
                .iter()
                .all(|&j| bits[j] == prev[j]);
            let cat = if same {
                1
            } else if bits[k] != prev[k] {
                2
            } else {
                3
            };
            let d = f64::from(a) - f64::from(b);
            for cc in [0usize, cat] {
                if cc == 3 {
                    continue;
                }
                let p = &mut acc[cc * 2 + usize::from(bits[k])];
                p.n += 1.0;
                p.sm += 0.5 * (f64::from(a) + f64::from(b));
                p.sd += d;
                p.sd2 += d * d;
            }
        }
    }
}

/// Mesure temporelle d'une image : par bande de rangées, poids des états c − 1 … c + 2.
fn temporal(c: &Ctx, v: &[f32], truths: &[Arc<Vec<u64>>; 4]) -> Vec<Ls<5>> {
    let (cols, rows) = (c.cols, c.rows);
    let nb = rows.div_ceil(BAND_ROWS as usize);
    (0..nb)
        .into_par_iter()
        .map(|bi| {
            let mut ls = Ls::<5>::default();
            for cy in bi * BAND_ROWS as usize..((bi + 1) * BAND_ROWS as usize).min(rows) {
                for cx in 0..cols {
                    let k = cy * cols + cx;
                    let d = c.data_of[k];
                    if d == u32::MAX {
                        continue;
                    }
                    let y = v[k];
                    if !y.is_finite() {
                        continue;
                    }
                    let d = d as usize;
                    let x = [
                        1.0,
                        f64::from(bit(&truths[0], d)),
                        f64::from(bit(&truths[1], d)),
                        f64::from(bit(&truths[2], d)),
                        f64::from(bit(&truths[3], d)),
                    ];
                    ls.add(&x, f64::from(y));
                }
            }
            ls
        })
        .collect()
}

/// Bits affichés sous le compteur `counter` (régénérés au besoin, gardés).
fn truth_bits(
    reference: &mut Reference,
    cache: &mut BTreeMap<u32, Arc<Vec<u64>>>,
    counter: u32,
) -> Res<Option<Arc<Vec<u64>>>> {
    if let Some(b) = cache.get(&counter) {
        return Ok(Some(Arc::clone(b)));
    }
    let Some(st) = reference.state(counter)? else {
        return Ok(None);
    };
    if st.counter != counter {
        return Ok(None);
    }
    let b = Arc::new(st.bits.clone());
    cache.insert(counter, Arc::clone(&b));
    // Mémoire bornée : on ne garde que les états récents.
    while cache.len() > 64 {
        let first = *cache.keys().next().expect("non vide");
        cache.remove(&first);
    }
    Ok(Some(b))
}

fn mean_sd_hist(h: &[u32]) -> (f64, f64, f64, f64, f64, f64) {
    let n: f64 = h.iter().map(|&x| f64::from(x)).sum();
    if n < 2.0 {
        return (n, f64::NAN, f64::NAN, f64::NAN, f64::NAN, f64::NAN);
    }
    let m = h
        .iter()
        .enumerate()
        .map(|(i, &x)| i as f64 * f64::from(x))
        .sum::<f64>()
        / n;
    let var = h
        .iter()
        .enumerate()
        .map(|(i, &x)| (i as f64 - m).powi(2) * f64::from(x))
        .sum::<f64>()
        / (n - 1.0);
    let q = |p: f64| -> f64 {
        let target = p * n;
        let mut s = 0.0;
        for (i, &x) in h.iter().enumerate() {
            s += f64::from(x);
            if s >= target {
                return i as f64;
            }
        }
        (NBIN - 1) as f64
    };
    (n, m, var.sqrt(), q(0.01), q(0.5), q(0.99))
}

fn write(dir: &Path, name: &str, s: &str) -> Res<()> {
    std::fs::write(dir.join(name), s).map_err(|e| format!("{name} : {e}"))
}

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
    let geo: Arc<Ff1Geometry> = reference.geo.clone();
    let g = geo.grid;
    let cols = g.cols as usize;
    let rows = g.rows as usize;
    let pos = g.data_cell_positions();
    let mut data_of = vec![u32::MAX; g.cells()];
    for (i, &(cx, cy)) in pos.iter().enumerate() {
        data_of[cy as usize * cols + cx as usize] = i as u32;
    }
    let zone_of: Vec<u8> = (0..g.cells())
        .map(|k| {
            let (cx, cy) = ((k % cols) as u32, (k / cols) as u32);
            let zx = (cx * ZX / g.cols).min(ZX - 1);
            let zy = (cy * ZY / g.rows).min(ZY - 1);
            (zy * ZX + zx) as u8
        })
        .collect();
    let ctx = Ctx {
        g,
        cols,
        rows,
        data_of,
        zone_of,
    };
    let nz = (ZX * ZY) as usize;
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
    let mut locator = Locator::default();
    let mut ring: VecDeque<Held> = VecDeque::new();
    let mut acc = Acc::new(nz);
    // Table des motifs d'une première passe (validation croisée par cellule).
    let table: Option<Vec<f32>> = match &o.table {
        None => None,
        Some(p) => {
            let text = std::fs::read_to_string(p).map_err(|e| format!("{} : {e}", p.display()))?;
            let mut t = vec![f32::NAN; nz * PATTERNS];
            for l in text.lines().skip(1).filter(|l| !l.is_empty()) {
                let f: Vec<&str> = l.split(',').collect();
                if f.len() < 5 {
                    return Err(format!("{} : ligne {l}", p.display()));
                }
                let num = |s: &str| -> Res<f64> { s.parse().map_err(|e| format!("{s} : {e}")) };
                let (z, idx, d2, n, m) =
                    (num(f[0])?, num(f[1])?, num(f[2])?, num(f[3])?, num(f[4])?);
                let i = z as usize * PATTERNS + idx as usize * 5 + d2 as usize;
                if i < t.len() && n >= MIN_PATTERN_N {
                    t[i] = m as f32;
                }
            }
            Some(t)
        }
    };
    let mut cells: Vec<CellAcc> = if table.is_some() {
        vec![[0.0; 12]; ctx.g.cells()]
    } else {
        Vec::new()
    };
    let mut pair_ctl = vec![Pair::default(); 6];
    let mut cache: BTreeMap<u32, Arc<Vec<u64>>> = BTreeMap::new();
    let mut done_frames: BTreeSet<u64> = BTreeSet::new();
    // Champ de décalages de la dernière observation (presque) entièrement propre : le champ d'une
    // observation partielle n'est ajusté que sur ses rangées propres et ne vaut rien ailleurs ;
    // la mesure temporelle, qui lit TOUTES les rangées, emprunte donc celui-ci (téléphone fixe).
    let mut last_full: Option<vq_fast::front::OffsetField> = None;
    let (mut temporal_own, mut temporal_borrowed) = (0u64, 0u64);
    let mut temps_csv = String::from(
        "image,ts_ns,compteur,bande,rangee0,rangee1,cellules,a,alpha_m1,alpha_0,alpha_p1,alpha_p2,\
         ecart_residuel,purete_produit,rangees_propres_obs\n",
    );
    let mut obs_csv = String::from("compteur,image,rang_dans_etat,rangees_propres,spatial\n");
    let (mut n_frames, mut fg_same, mut fg_diff, mut fg_none) = (0u64, 0u64, 0u64, 0u64);
    let (mut states_seen, mut states_spatial, mut states_missing) = (0u64, 0u64, 0u64);
    let (mut obs_spatial, mut obs_missing, mut pair_states, mut frames_temporal) =
        (0u64, 0u64, 0u64, 0u64);
    let mut pair_ctl_states = 0u64;
    let mut buf = Vec::new();
    let mut process = |groups: Vec<Vec<StateObservation>>,
                       states: &[vq_fast::ff1::StateDecoded],
                       ring: &VecDeque<Held>,
                       reference: &mut Reference|
     -> Res<()> {
        if groups.len() != states.len() {
            return Err("observations gardées et états décodés désalignés".into());
        }
        for (group, dd) in groups.into_iter().zip(states) {
            let c = dd.report.counter;
            if dd.session.tag != tag {
                states_missing += 1;
                continue;
            }
            let Some(truth) = truth_bits(reference, &mut cache, c)? else {
                states_missing += 1;
                continue;
            };
            states_seen += 1;
            let do_spatial = (states_seen - 1) % o.state_every == 0;
            states_spatial += u64::from(do_spatial);
            let mut sampled: Vec<(Vec<f32>, &StateObservation)> = Vec::new();
            let mut order: Vec<u64> = group.iter().map(|x| x.frame).collect();
            order.sort_unstable();
            for ob in &group {
                let Some(held) = ring.iter().find(|x| x.index == ob.frame) else {
                    obs_missing += 1;
                    continue;
                };
                let Some(fg) = held.fg.as_ref() else {
                    obs_missing += 1;
                    continue;
                };
                let sensor = Sensor::new(&held.luma, w, h).ok_or("image")?;
                let v = sample_all(&sensor, fg, ob);
                let bits = ctx.bits(&truth, &ob.pilot_level);
                let clean = ob.row_clean.iter().filter(|&&x| x).count() as f64
                    / ob.row_clean.len().max(1) as f64;
                let rank = order.iter().position(|&f| f == ob.frame).unwrap_or(0);
                writeln!(
                    obs_csv,
                    "{c},{},{rank},{clean:.4},{}",
                    ob.frame,
                    u8::from(do_spatial)
                )
                .ok();
                if do_spatial {
                    spatial(&ctx, &v, &bits, &ob.row_clean, &mut acc);
                    if let Some(t) = &table {
                        percell(
                            &ctx,
                            &v,
                            &bits,
                            &ob.row_clean,
                            t,
                            (c % 2) as usize,
                            &mut cells,
                        );
                    }
                    obs_spatial += 1;
                }
                // Mesure temporelle : une fois par image.
                if clean >= 0.95 {
                    last_full = Some(ob.offsets.clone());
                }
                if done_frames.insert(ob.frame) {
                    let borrowed = match (&last_full, clean < 0.95) {
                        (Some(f), true) => {
                            let mut x = ob.clone();
                            x.offsets = f.clone();
                            Some(x)
                        }
                        _ => None,
                    };
                    let vt = match &borrowed {
                        Some(x) => {
                            temporal_borrowed += 1;
                            sample_all(&sensor, fg, x)
                        }
                        None => {
                            temporal_own += 1;
                            v.clone()
                        }
                    };
                    let mut ts: Vec<Arc<Vec<u64>>> = Vec::with_capacity(4);
                    for dc in [-1i64, 0, 1, 2] {
                        let cc = (i64::from(c) + dc) as u32;
                        if let Some(b) = truth_bits(reference, &mut cache, cc)? {
                            ts.push(b);
                        }
                    }
                    if let Ok(t4) = <[Arc<Vec<u64>>; 4]>::try_from(ts) {
                        frames_temporal += 1;
                        let bands = temporal(&ctx, &vt, &t4);
                        for (bi, ls) in bands.iter().enumerate() {
                            let r0 = bi * BAND_ROWS as usize;
                            let r1 = ((bi + 1) * BAND_ROWS as usize).min(rows);
                            let pur: Vec<f32> = ob.row_purity[r0..r1]
                                .iter()
                                .copied()
                                .filter(|x| x.is_finite())
                                .collect();
                            let pm = if pur.is_empty() {
                                f64::NAN
                            } else {
                                pur.iter().map(|&x| f64::from(x)).sum::<f64>() / pur.len() as f64
                            };
                            let cl = ob.row_clean[r0..r1].iter().filter(|&&x| x).count() as f64
                                / (r1 - r0) as f64;
                            let (beta, sd) = ls.solve().unwrap_or(([f64::NAN; 5], f64::NAN));
                            writeln!(
                                temps_csv,
                                "{},{},{c},{bi},{r0},{r1},{},{:.3},{:.3},{:.3},{:.3},{:.3},{sd:.3},{pm:.4},{cl:.3}",
                                ob.frame,
                                held.ts.map_or(String::new(), |t| t.to_string()),
                                ls.n,
                                beta[0],
                                beta[1],
                                beta[2],
                                beta[3],
                                beta[4]
                            )
                            .ok();
                        }
                    }
                }
                sampled.push((v, ob));
            }
            if do_spatial && sampled.len() >= 2 {
                let bits = ctx.bits(&truth, &sampled[0].1.pilot_level);
                pairs(
                    &ctx,
                    [&sampled[0].0, &sampled[1].0],
                    &bits,
                    [sampled[0].1, sampled[1].1],
                    &mut acc,
                );
                pair_states += 1;
                if let Some(pt) = truth_bits(reference, &mut cache, c.wrapping_sub(1))? {
                    let prev = ctx.bits(&pt, &sampled[0].1.pilot_level);
                    let cl = |ob: &StateObservation| ob.row_clean.iter().filter(|&&x| x).count();
                    // Image la moins propre (la partielle) en premier.
                    let (i, j) = if cl(sampled[0].1) <= cl(sampled[1].1) {
                        (0, 1)
                    } else {
                        (1, 0)
                    };
                    pairs_ctl(
                        &ctx,
                        [&sampled[i].0, &sampled[j].0],
                        &bits,
                        &prev,
                        [sampled[i].1, sampled[j].1],
                        &mut pair_ctl,
                    );
                    pair_ctl_states += 1;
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
        // Homographie recalculée comme le front du produit (détection complète), contrôlée.
        let sensor = Sensor::new(&buf, w, h).ok_or("image")?;
        locator.detect(&sensor);
        let best = select_markers(locator.candidates());
        let fg = step
            .frame
            .geometry
            .as_ref()
            .and_then(|gg| Locator::fit(&best, &gg.layout));
        let fg = match fg {
            Some(f)
                if step.frame.locked
                    && f.rms_px.to_bits() == step.frame.rms_px.to_bits()
                    && f.scale.to_bits() == step.frame.scale.to_bits() =>
            {
                fg_same += 1;
                Some(f)
            }
            Some(_) if step.frame.locked => {
                fg_diff += 1;
                None
            }
            _ => {
                fg_none += 1;
                None
            }
        };
        ring.push_back(Held {
            index: rec.index,
            ts: rec.ts,
            luma: buf.clone(),
            fg,
        });
        while ring.len() > RING {
            ring.pop_front();
        }
        let groups = rx.take_observations();
        process(groups, &step.states, &ring, &mut reference)?;
        if n_frames % 100 == 0 {
            eprintln!("images {n_frames} ; {:.0} s", t_all.elapsed().as_secs_f64());
        }
    }
    let flushed = rx.flush();
    let groups = rx.take_observations();
    process(groups, &flushed, &ring, &mut reference)?;
    drop(process);

    // ----------------------------------------------------------------- Sorties.
    let zname = |z: usize| -> (String, String) {
        if z == nz {
            ("tout".into(), "tout".into())
        } else {
            ((z as u32 % ZX).to_string(), (z as u32 / ZX).to_string())
        }
    };
    // Régressions par zone et bit, plus l'ensemble.
    let mut canal = String::from("zx,zy,bit,cellules");
    for f in FEAT {
        write!(canal, ",beta_{f}").ok();
    }
    canal.push_str(",ecart_residuel,ecart_motif_3x3_d2\n");
    for z in 0..=nz {
        for b in 0..2 {
            let ls = if z == nz {
                let mut t = Ls::<7>::default();
                for zz in 0..nz {
                    t.merge(&acc.reg[zz * 2 + b]);
                }
                t
            } else {
                acc.reg[z * 2 + b]
            };
            let (zx, zy) = zname(z);
            let (beta, sd) = ls.solve().unwrap_or(([f64::NAN; 7], f64::NAN));
            write!(canal, "{zx},{zy},{b},{}", ls.n).ok();
            for x in beta {
                write!(canal, ",{x:.4}").ok();
            }
            // Variance intra-motif mise en commun (motifs dont le bit central vaut b).
            let (mut ss, mut nn, mut np) = (0.0f64, 0.0f64, 0.0f64);
            for zz in 0..nz {
                if z != nz && zz != z {
                    continue;
                }
                for idx in 0..512usize {
                    if (idx >> 4) & 1 != b {
                        continue;
                    }
                    for d2 in 0..5 {
                        let a = acc.pat[zz * PATTERNS + idx * 5 + d2];
                        if a[0] >= 2.0 {
                            ss += a[2] - a[1] * a[1] / a[0];
                            nn += a[0];
                            np += 1.0;
                        }
                    }
                }
            }
            let sp = if nn > np {
                (ss / (nn - np)).max(0.0).sqrt()
            } else {
                f64::NAN
            };
            writeln!(canal, ",{sd:.4},{sp:.4}").ok();
        }
    }
    // Classes (zone, bit, n4) : histogramme et paires.
    let mut classes = String::from(
        "zx,zy,bit,n4,cellules,moyenne,ecart_type,p01,p50,p99,paires,paires_moyenne,paires_d_moyen,\
         paires_d_ecart_type,sigma_temporel\n",
    );
    let mut hist_csv = String::from("groupe,bit,n4");
    for i in 0..NBIN {
        write!(hist_csv, ",c{i}").ok();
    }
    hist_csv.push('\n');
    let group_of = |z: usize| -> Option<&'static str> {
        let zx = z as u32 % ZX;
        match zx {
            0 => Some("zx0"),
            3 | 4 => Some("centre"),
            7 => Some("zx7"),
            _ => None,
        }
    };
    let mut ghist: BTreeMap<(&'static str, usize, usize), Vec<u64>> = BTreeMap::new();
    for z in 0..=nz {
        for b in 0..2 {
            for n4 in 0..N4 {
                let (hh, pp): (Vec<u32>, Pair) = if z == nz {
                    let mut hh = vec![0u32; NBIN];
                    let mut pp = Pair::default();
                    for zz in 0..nz {
                        let i = (zz * 2 + b) * N4 + n4;
                        for (a, x) in hh.iter_mut().zip(&acc.hist[i * NBIN..(i + 1) * NBIN]) {
                            *a += x;
                        }
                        let q = acc.pair[i];
                        pp.n += q.n;
                        pp.sm += q.sm;
                        pp.sd += q.sd;
                        pp.sd2 += q.sd2;
                    }
                    (hh, pp)
                } else {
                    let i = (z * 2 + b) * N4 + n4;
                    (acc.hist[i * NBIN..(i + 1) * NBIN].to_vec(), acc.pair[i])
                };
                if z < nz {
                    for gname in [Some("tout"), group_of(z)].into_iter().flatten() {
                        let e = ghist.entry((gname, b, n4)).or_insert_with(|| vec![0; NBIN]);
                        for (a, &x) in e.iter_mut().zip(&hh) {
                            *a += u64::from(x);
                        }
                    }
                }
                let (n, m, sd, p01, p50, p99) = mean_sd_hist(&hh);
                let (pm, dm, dsd) = if pp.n >= 2.0 {
                    let dm = pp.sd / pp.n;
                    (
                        pp.sm / pp.n,
                        dm,
                        ((pp.sd2 / pp.n - dm * dm) * pp.n / (pp.n - 1.0))
                            .max(0.0)
                            .sqrt(),
                    )
                } else {
                    (f64::NAN, f64::NAN, f64::NAN)
                };
                let (zx, zy) = zname(z);
                writeln!(
                    classes,
                    "{zx},{zy},{b},{n4},{n},{m:.3},{sd:.3},{p01},{p50},{p99},{},{pm:.3},{dm:.4},{dsd:.4},{:.4}",
                    pp.n,
                    dsd / std::f64::consts::SQRT_2
                )
                .ok();
            }
        }
    }
    for ((gname, b, n4), hh) in &ghist {
        write!(hist_csv, "{gname},{b},{n4}").ok();
        for x in hh {
            write!(hist_csv, ",{x}").ok();
        }
        hist_csv.push('\n');
    }
    // Table des motifs (moyenne de v par zone et motif), pour une seconde passe `--table`.
    let mut motifs = String::from("zone,motif3x3,distance2,n,moyenne\n");
    for z in 0..nz {
        for idx in 0..512usize {
            for d2 in 0..5usize {
                let a = acc.pat[z * PATTERNS + idx * 5 + d2];
                if a[0] >= 1.0 {
                    writeln!(motifs, "{z},{idx},{d2},{},{:.4}", a[0], a[1] / a[0]).ok();
                }
            }
        }
    }
    // Contrôle des paires.
    let mut pctl =
        String::from("categorie,bit,paires,moyenne,d_moyen,d_ecart_type,sigma_temporel\n");
    for (i, p) in pair_ctl.iter().enumerate() {
        let name = ["toutes", "voisinage_c-1_identique", "centre_c-1_different"][i / 2];
        let (pm, dm, dsd) = if p.n >= 2.0 {
            let dm = p.sd / p.n;
            (
                p.sm / p.n,
                dm,
                ((p.sd2 / p.n - dm * dm) * p.n / (p.n - 1.0))
                    .max(0.0)
                    .sqrt(),
            )
        } else {
            (f64::NAN, f64::NAN, f64::NAN)
        };
        writeln!(
            pctl,
            "{name},{},{},{pm:.3},{dm:.4},{dsd:.4},{:.4}",
            i % 2,
            p.n,
            dsd / std::f64::consts::SQRT_2
        )
        .ok();
    }
    // Validation croisée par cellule (si --table).
    let mut cv_cells = 0u64;
    if table.is_some() {
        // Par zone (et ensemble) et bit : n_test, Σ r² (référence : table), Σ (r − â)²,
        // Σ n_test · (1 + 1/n_train), et Σ â² · n_test (dispersion des décalages appris).
        let mut z_acc = vec![[0f64; 5]; (nz + 1) * 2];
        for (k, a) in cells.iter().enumerate() {
            let z = usize::from(ctx.zone_of[k]);
            let mut used = false;
            for b in 0..2usize {
                for p in 0..2usize {
                    let (te, tr) = (p * 6 + b * 3, (1 - p) * 6 + b * 3);
                    let (nt, st, st2) = (a[te], a[te + 1], a[te + 2]);
                    let ntr = a[tr];
                    if nt < 1.0 || ntr < MIN_TRAIN_N {
                        continue;
                    }
                    used = true;
                    let ah = a[tr + 1] / ntr;
                    let cv = st2 - 2.0 * ah * st + nt * ah * ah;
                    for zz in [z, nz] {
                        let e = &mut z_acc[zz * 2 + b];
                        e[0] += nt;
                        e[1] += st2;
                        e[2] += cv;
                        e[3] += nt * (1.0 + 1.0 / ntr);
                        e[4] += nt * ah * ah;
                    }
                }
            }
            cv_cells += u64::from(used);
        }
        let mut vc = String::from(
            "zx,zy,bit,n_test,ecart_base,ecart_cv,ecart_cv_corrige,ecart_decalages_appris,\
             part_cellule_variance\n",
        );
        for z in 0..=nz {
            for b in 0..2usize {
                let e = z_acc[z * 2 + b];
                if e[0] < 2.0 {
                    continue;
                }
                let vb = e[1] / e[0];
                let vcv = e[2] / e[0];
                let vcc = e[2] / e[3];
                let (zx, zy) = zname(z);
                writeln!(
                    vc,
                    "{zx},{zy},{b},{},{:.4},{:.4},{:.4},{:.4},{:.4}",
                    e[0],
                    vb.sqrt(),
                    vcv.sqrt(),
                    vcc.sqrt(),
                    (e[4] / e[0]).sqrt(),
                    (vb - vcc) / vb
                )
                .ok();
            }
        }
        write(&o.out, "validation_croisee.csv", &vc)?;
    }
    let mut summary = String::new();
    writeln!(
        summary,
        "# ff1-labreplay ff1-cap : modèle de canal mesuré (REJEU hors ligne)\n\
         capture {w}×{h} ; images traitées {n_frames} (plage {:?}) ; homographie recalculée identique \
         à celle du produit {fg_same}, différente {fg_diff}, absente {fg_none}\n\
         grille {}×{} cellules de {} px ; zones {ZX}×{ZY}\n\
         états vus {states_seen} (mesures spatiales sur {states_spatial}, un sur {}), hors référence \
         ou autre session {states_missing} ; observations mesurées {obs_spatial}, image absente ou \
         homographie écartée {obs_missing} ; états à deux images (paires) {pair_states} ; images de \
         la mesure temporelle {frames_temporal} (champ de décalages propre {temporal_own}, \
         emprunté à la dernière observation propre {temporal_borrowed})",
        o.frames, g.cols, g.rows, g.cell_px, o.state_every
    )
    .ok();
    writeln!(
        summary,
        "paires de contrôle (état c − 1 connu) {pair_ctl_states} ; validation croisée par cellule : {}",
        if table.is_some() {
            format!(
                "table {} ; cellules évaluées {cv_cells}",
                o.table
                    .as_ref()
                    .and_then(|p| p.file_name())
                    .map_or(String::new(), |n| n.to_string_lossy().into_owned())
            )
        } else {
            "non demandée (--table)".into()
        }
    )
    .ok();
    write(&o.out, "canal.csv", &canal)?;
    write(&o.out, "motifs.csv", &motifs)?;
    write(&o.out, "paires_controle.csv", &pctl)?;
    write(&o.out, "classes.csv", &classes)?;
    write(&o.out, "histogrammes.csv", &hist_csv)?;
    write(&o.out, "temps_bandes.csv", &temps_csv)?;
    write(&o.out, "observations.csv", &obs_csv)?;
    write(&o.out, "summary.txt", &summary)?;
    print!("{summary}");
    Ok(())
}
