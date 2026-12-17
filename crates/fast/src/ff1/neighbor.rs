//! Égaliseur à voisinage AVEUGLE (lot L8c, EXPÉRIMENTAL, désactivé par défaut) : corrige
//! l'interférence entre cellules voisines (flou anisotrope variable dans le champ, mesuré sur la
//! séance B : `research/reports/FF1_bord_gauche.md` § 0 à § 4 et § 10) AVANT l'étalonnage du produit
//! (a-hist64x2-w8, inchangé).
//!
//! Portage dans le produit de la variante `isi-aveugle+` de l'outil de labo
//! (`crates/fast/labreplay/src/ff1edge.rs` : `isi_add`, `isi_solve`, `GridRef::isi_zone`,
//! `process_track`, `ISI_WINDOW`), validée au rejeu des quatre rafales de la séance B. Pour
//! chaque cellule (données et pilotes) de l'état assemblé, de valeur souple `s` :
//!
//! ```text
//! b̂ = w0 + w1·s + w2·(s_gauche + s_droite) + w3·(s_haut + s_bas)
//! ```
//!
//! où une voisine hors grille ou jamais observée vaut [`ABSENT`] (0,5). Les poids `w` sont
//! propres à chaque zone (`rx × ry`, 8 × 5 par défaut, découpage de [`crate::calib::region_of`]) et
//! ajustés par moindres carrés sur les SEULES cellules dont le récepteur connaît le bit : pilotes
//! (niveau tiré de l'étiquette et du compteur) et bourrage du format ([`KnownCell`]), cumulés sur
//! une fenêtre causale des `window` derniers états (8, dont l'état courant). Une zone dont la
//! fenêtre compte moins de [`MIN_CELLS`] cellules connues, ou dont le système est mal posé, ou
//! dont le poids de la cellule elle-même `w1` n'est pas positif, garde l'identité
//! (`b̂ = s`). `b̂` remplace la valeur souple de TOUTES les cellules observées (données, pilotes,
//! bourrage) ; une cellule jamais observée le reste (NaN, `nobs = 0`).
//!
//! Écarts au prototype (justifiés dans `research/reports/FF1_L8c_egaliseur.md`) :
//! - fenêtre remise à zéro avec l'étalonnage : décodeur neuf à chaque époque (comme le
//!   prototype) ET changement de condition (`cond`, comme [`crate::calib::pilots::PilotCalibrator`]) ;
//! - un état écarté de la fenêtre d'étalonnage (accord des références sous
//!   [`super::decode::MIN_REFERENCE_AGREEMENT`] : état lu sous une mauvaise identité) est aussi
//!   retiré de la fenêtre de l'égaliseur ([`NeighborEqualizer::discard_last`]) ; le prototype
//!   (rejeu à identité connue) ne le faisait pas ;
//! - sans allocation par état en régime établi (tampons gardés d'un état à l'autre), sans
//!   parallélisme.
//!
//! Variantes moins chères, pour la mesure seulement (correction après relecture du lot L8c ;
//! coupées par défaut, sans effet sur les sorties quand elles le sont) :
//! [`NeighborEqConfig::learn_every`] (apprentissage un état sur N) et
//! [`NeighborEqConfig::apply_f32`] (application en `f32`).
//!
//! Tout le reste est repris À L'IDENTIQUE, y compris l'ordre des opérations : mêmes sommes `f64`
//! dans le même ordre (pilotes par indice croissant, puis cellules connues dans l'ordre donné,
//! états de la fenêtre du plus ancien au plus récent), même résolution (élimination de
//! Gauss-Jordan à pivot partiel, régularisation `1e-6·n`), mêmes conversions `f32` ↔ `f64`. Les
//! valeurs rendues sont donc identiques AU BIT PRÈS à celles du prototype pour les mêmes entrées
//! (contrôlé au rejeu de F-r3 par `ff1-labreplay ff1-edge`, variante `isi-produit+`).
//!
//! # Déterminisme (PC et arm64)
//!
//! Flottants plutôt qu'entiers : le front rend des valeurs souples `f32` et le gain mesuré est
//! celui du prototype en `f64` ; une version en virgule fixe changerait les résultats sans rien
//! apporter au déterminisme, car seules les quatre opérations de base, `abs`, les comparaisons
//! (`total_cmp`) et les conversions `f32` ↔ `f64` sont employées : IEEE 754 les définit au bit près
//! (arrondi au plus proche), Rust ne fusionne jamais une multiplication et une addition en FMA
//! sans `mul_add` explicite, aucune fonction de `libm` n'intervient, et toutes les sommes sont
//! faites sur un seul fil dans un ordre fixe. Les mêmes entrées donnent donc les mêmes sorties au
//! bit près sur x86-64 et sur aarch64, quel que soit le nombre de fils du processus (vecteur figé :
//! `crates/fast/tests/ff1_neighbor.rs`).

use std::collections::VecDeque;

use crate::assemble::AssembledState;
use crate::calib::pilots::KnownCell;
use crate::calib::{region_of, zones_valid};
use crate::layout::CellGrid;

/// Valeur d'une voisine hors de la grille ou jamais observée (prototype : 0,5).
pub const ABSENT: f32 = 0.5;

/// Cellules connues au moins, dans la fenêtre d'une zone, pour résoudre ses poids (prototype :
/// 200) ; en deçà, la zone garde l'identité.
pub const MIN_CELLS: f64 = 200.0;

/// États au plus dans la fenêtre de l'égaliseur.
pub const MAX_WINDOW: usize = 64;

/// Coefficients des moindres carrés d'une zone : matrice normale 4 × 4 (`Σ x·xᵀ`, rangée par
/// rangée) puis second membre (`Σ x·b`), `x = [1, s, s_g + s_d, s_h + s_b]` (16 + 4 sommes).
pub type ZoneSums = [f64; 20];

/// Poids d'une zone : `b̂ = w[0] + w[1]·s + w[2]·(s_g + s_d) + w[3]·(s_h + s_b)`.
pub type Weights = [f64; 4];

/// Poids de l'identité (`b̂ = s`).
pub const IDENTITY: Weights = [0.0, 1.0, 0.0, 0.0];

/// Apprentissage au plus rare : un état sur [`MAX_LEARN_EVERY`].
pub const MAX_LEARN_EVERY: u32 = 64;

/// Réglages de l'égaliseur à voisinage.
///
/// Les réglages par défaut sont ceux du prototype validé ; `learn_every` et `apply_f32` ne
/// servent qu'à mesurer des variantes moins chères (banc `vq_fast_bench stages`, rejeu
/// `ff1-labreplay ff1-edge`, correction après relecture du lot L8c) : avec leurs valeurs par
/// défaut (1, faux), les sorties sont celles du prototype au bit près.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NeighborEqConfig {
    /// Zones horizontales (poids propres à chaque zone).
    pub rx: u32,
    /// Zones verticales.
    pub ry: u32,
    /// États appris cumulés (dont l'état courant s'il est appris), `1..=`[`MAX_WINDOW`].
    pub window: usize,
    /// Apprentissage un état sur `learn_every` (`1..=`[`MAX_LEARN_EVERY`], défaut 1 : chaque
    /// état) ; les autres états sont corrigés avec les poids du dernier état appris et
    /// n'entrent pas dans la fenêtre (la fenêtre compte des états APPRIS).
    pub learn_every: u32,
    /// Application des poids en `f32` (poids arrondis en `f32`, somme en `f32`) au lieu de
    /// `f64` (défaut : faux, comme le prototype).
    pub apply_f32: bool,
}

impl Default for NeighborEqConfig {
    /// Réglages du prototype validé sur les quatre rafales de la séance B : zones 8 × 5,
    /// fenêtre de 8 états, apprentissage à chaque état, application en `f64`.
    fn default() -> Self {
        NeighborEqConfig {
            rx: 8,
            ry: 5,
            window: 8,
            learn_every: 1,
            apply_f32: false,
        }
    }
}

impl NeighborEqConfig {
    /// Réglages utilisables : zones `1..=64` par axe, fenêtre `1..=`[`MAX_WINDOW`],
    /// apprentissage `1..=`[`MAX_LEARN_EVERY`].
    pub fn is_valid(&self) -> bool {
        zones_valid(self.rx, self.ry)
            && (1..=MAX_WINDOW).contains(&self.window)
            && (1..=MAX_LEARN_EVERY).contains(&self.learn_every)
    }

    /// Nombre de zones.
    pub fn zones(&self) -> usize {
        (self.rx * self.ry) as usize
    }

    /// Réglages par défaut modifiés par `spec`, suite d'éléments séparés par `:` (outils de
    /// labo et banc) : `zRXxRY` (zones), `wN` (fenêtre), `kN` (apprentissage un état sur N),
    /// `f32` (application en `f32`). Chaîne vide : réglages par défaut. Erreur si un élément est
    /// inconnu ou si les réglages obtenus sont invalides.
    pub fn from_spec(spec: &str) -> Result<NeighborEqConfig, String> {
        let mut c = NeighborEqConfig::default();
        let num = |s: &str, what: &str| -> Result<u32, String> {
            s.parse::<u32>()
                .map_err(|e| format!("égaliseur à voisinage « {spec} » : {what} : {e}"))
        };
        for item in spec.split(':').filter(|s| !s.is_empty()) {
            if item == "f32" {
                c.apply_f32 = true;
            } else if let Some(z) = item.strip_prefix('z') {
                let (a, b) = z
                    .split_once('x')
                    .ok_or_else(|| format!("égaliseur à voisinage « {spec} » : zRXxRY attendu"))?;
                c.rx = num(a, "zones")?;
                c.ry = num(b, "zones")?;
            } else if let Some(w) = item.strip_prefix('w') {
                c.window = num(w, "fenêtre")? as usize;
            } else if let Some(k) = item.strip_prefix('k') {
                c.learn_every = num(k, "apprentissage")?;
            } else {
                return Err(format!(
                    "égaliseur à voisinage « {spec} » : élément « {item} » inconnu (zRXxRY, wN, \
                     kN, f32)"
                ));
            }
        }
        if c.is_valid() {
            Ok(c)
        } else {
            Err(format!(
                "égaliseur à voisinage « {spec} » : réglages invalides"
            ))
        }
    }
}

/// Diagnostic d'un passage.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct NeighborReport {
    /// Cellules connues (pilotes et bourrage) observées dans l'état courant, entrées dans
    /// l'apprentissage.
    pub learned_cells: usize,
    /// États dans la fenêtre (dont l'état courant).
    pub window: usize,
    /// Zones laissées à l'identité (trop peu de cellules connues, système mal posé, ou poids de
    /// la cellule non positif).
    pub identity_zones: usize,
}

/// Ajoute une cellule (caractéristiques `f = [s, s_g + s_d, s_h + s_b]`, bit `b`) aux moindres
/// carrés `a` : reprise exacte de `isi_add` du prototype (même ordre des opérations).
#[inline]
pub fn accumulate(a: &mut ZoneSums, f: &[f32; 3], b: u8) {
    if !f[0].is_finite() {
        return;
    }
    let x = [1.0, f64::from(f[0]), f64::from(f[1]), f64::from(f[2])];
    let bit = f64::from(b);
    for (p, &xp) in x.iter().enumerate() {
        for (q, &xq) in x.iter().enumerate() {
            a[p * 4 + q] += xp * xq;
        }
        a[16 + p] += xp * bit;
    }
}

/// Poids des moindres carrés `a` ; [`IDENTITY`] si `a` compte moins de [`MIN_CELLS`] cellules,
/// si le système est mal posé ou si `w[1] ≤ 0` : reprise exacte de `isi_solve` du prototype
/// (régularisation `1e-6·n` sur la diagonale, Gauss-Jordan à pivot partiel).
pub fn solve(a: &ZoneSums) -> Weights {
    if a[0] < MIN_CELLS {
        return IDENTITY;
    }
    let mut m = [[0f64; 5]; 4];
    for (i, row) in m.iter_mut().enumerate() {
        for (j, v) in row.iter_mut().take(4).enumerate() {
            *v = a[i * 4 + j] + if i == j { 1e-6 * a[0] } else { 0.0 };
        }
        row[4] = a[16 + i];
    }
    for c in 0..4 {
        // Pivot : plus grande valeur absolue de la colonne (la dernière à égalité, comme
        // `Iterator::max_by` dans le prototype).
        let mut p = c;
        for r in c + 1..4 {
            if m[r][c].abs().total_cmp(&m[p][c].abs()).is_ge() {
                p = r;
            }
        }
        if m[p][c].abs() < 1e-12 {
            return IDENTITY;
        }
        m.swap(c, p);
        for r in 0..4 {
            if r != c {
                let f = m[r][c] / m[c][c];
                for k in c..5 {
                    m[r][k] -= f * m[c][k];
                }
            }
        }
    }
    let w = [
        m[0][4] / m[0][0],
        m[1][4] / m[1][1],
        m[2][4] / m[2][2],
        m[3][4] / m[3][3],
    ];
    if w.iter().all(|x| x.is_finite()) && w[1] > 0.0 {
        w
    } else {
        IDENTITY
    }
}

/// Application des poids : `w0 + w1·s + w2·h + w3·v` en `f64` (de gauche à droite), arrondi en
/// `f32` (reprise exacte du prototype).
#[inline]
pub fn apply(w: &Weights, s: f32, h: f32, v: f32) -> f32 {
    (w[0] + w[1] * f64::from(s) + w[2] * f64::from(h) + w[3] * f64::from(v)) as f32
}

/// Variante moins chère de [`apply`] ([`NeighborEqConfig::apply_f32`]) : poids arrondis en
/// `f32` (une fois par zone), même somme de gauche à droite en `f32`.
#[inline]
pub fn apply_f32(w: &[f32; 4], s: f32, h: f32, v: f32) -> f32 {
    w[0] + w[1] * s + w[2] * h + w[3] * v
}

/// Géométrie d'une grille, calculée une fois.
#[derive(Clone, Debug)]
struct Layout {
    grid: CellGrid,
    /// Zone de chaque rangée (`region_of(0, cy)`, multiple de `rx`).
    row_zone: Vec<usize>,
    /// Zone de chaque colonne (`region_of(cx, 0)`) : `region_of(cx, cy)` = somme des deux.
    col_zone: Vec<usize>,
    /// Segments de colonnes de même zone : (première colonne, fin exclue, zone `region_of(cx, 0)`).
    segments: Vec<(usize, usize, usize)>,
}

impl Layout {
    fn new(grid: CellGrid, rx: u32, ry: u32) -> Layout {
        let row_zone = (0..grid.rows)
            .map(|cy| region_of(&grid, 0, cy, rx, ry))
            .collect();
        let col_zone: Vec<usize> = (0..grid.cols)
            .map(|cx| region_of(&grid, cx, 0, rx, ry))
            .collect();
        let mut segments: Vec<(usize, usize, usize)> = Vec::new();
        for (cx, &z) in col_zone.iter().enumerate() {
            match segments.last_mut() {
                Some(s) if s.2 == z => s.1 = cx + 1,
                _ => segments.push((cx, cx + 1, z)),
            }
        }
        Layout {
            grid,
            row_zone,
            col_zone,
            segments,
        }
    }

    /// Largeur de la grille bordée (une cellule [`ABSENT`] de chaque côté).
    fn stride(&self) -> usize {
        self.grid.cols as usize + 2
    }

    /// Zone de la cellule `(cx, cy)` (= `region_of(cx, cy)`, sans division).
    #[inline]
    fn zone(&self, cx: u32, cy: u32) -> usize {
        self.row_zone[cy as usize] + self.col_zone[cx as usize]
    }
}

/// Égaliseur à voisinage aveugle d'une session (fenêtre glissante d'états ; à recréer à chaque
/// époque, comme l'étalonnage).
#[derive(Clone, Debug)]
pub struct NeighborEqualizer {
    cfg: NeighborEqConfig,
    layout: Option<Layout>,
    cond: Option<u16>,
    /// Sommes des états de la fenêtre, du plus ancien au plus récent.
    history: VecDeque<Vec<ZoneSums>>,
    /// Tampon libéré (sortie de fenêtre ou état écarté), réutilisé au prochain état.
    spare: Option<Vec<ZoneSums>>,
    /// Poids du dernier passage, par zone.
    weights: Vec<Weights>,
    /// États égalisés depuis la dernière remise à zéro (rythme de `learn_every`).
    seen: u64,
    /// Le dernier passage a appris (son état est le plus récent de la fenêtre).
    last_learned: bool,
    /// Réapprendre au prochain passage (état appris retiré de la fenêtre).
    relearn: bool,
    /// Valeurs souples de la grille bordée (`(cols + 2) × (rows + 2)`, [`ABSENT`] hors grille et
    /// pour une cellule jamais observée).
    padded: Vec<f32>,
    /// Rangée égalisée (toutes les cellules de la rangée, ordre des colonnes).
    row: Vec<f32>,
    /// État égalisé rendu par [`Self::equalize`] (tampons gardés).
    out: Option<AssembledState>,
}

impl NeighborEqualizer {
    /// Égaliseur aux réglages `cfg` ; `None` si les réglages sont invalides.
    pub fn new(cfg: NeighborEqConfig) -> Option<NeighborEqualizer> {
        cfg.is_valid().then(|| NeighborEqualizer {
            cfg,
            layout: None,
            cond: None,
            history: VecDeque::new(),
            spare: None,
            weights: vec![IDENTITY; cfg.zones()],
            seen: 0,
            last_learned: false,
            relearn: false,
            padded: Vec::new(),
            row: Vec::new(),
            out: None,
        })
    }

    /// Réglages.
    pub fn config(&self) -> &NeighborEqConfig {
        &self.cfg
    }

    /// États dans la fenêtre.
    pub fn window_len(&self) -> usize {
        self.history.len()
    }

    /// Poids du dernier passage, par zone (rangée de zones par rangée de zones).
    pub fn weights(&self) -> &[Weights] {
        &self.weights
    }

    /// Retire de la fenêtre l'état du dernier passage : il n'entrera pas dans les poids des
    /// états suivants (réappris dès le passage suivant si `learn_every > 1`). Rend `false` si
    /// le dernier passage n'a pas appris (fenêtre inchangée). Appelé par le décodeur quand
    /// l'étalonnage écarte l'état (mauvaise identité).
    pub fn discard_last(&mut self) -> bool {
        if !std::mem::take(&mut self.last_learned) {
            return false;
        }
        match self.history.pop_back() {
            Some(v) => {
                self.spare = Some(v);
                self.relearn = true;
                true
            }
            None => false,
        }
    }

    /// Remise à zéro de la fenêtre (nouvelle grille ou nouvelle condition).
    fn reset_window(&mut self) {
        while let Some(v) = self.history.pop_front() {
            self.spare = Some(v);
        }
        self.seen = 0;
        self.relearn = false;
    }

    /// Égalise l'état `st` : apprend les poids sur ses cellules connues (pilotes, et `known` :
    /// rangs de cellules de données et bits émis) cumulées sur la fenêtre, puis rend l'état
    /// corrigé (tampon interne réutilisé ; mêmes champs que `st` hors `soft` et `pilot_soft`).
    /// `positions` = `st.grid.data_cell_positions()`. Un état incohérent (longueurs, positions
    /// d'une autre grille) est rendu tel quel, sans apprentissage.
    pub fn equalize<'a>(
        &'a mut self,
        st: &'a AssembledState,
        known: &[KnownCell],
        positions: &[(u32, u32)],
    ) -> (&'a AssembledState, NeighborReport) {
        let mut rep = NeighborReport::default();
        self.last_learned = false;
        let out = self.out.get_or_insert_with(|| st.clone());
        copy_meta(out, st);
        if !st.is_consistent() || positions.len() != st.soft.len() {
            out.soft.clone_from(&st.soft);
            out.pilot_soft.clone_from(&st.pilot_soft);
            rep.window = self.history.len();
            return (self.out.as_ref().unwrap_or(st), rep);
        }
        if self.layout.as_ref().is_none_or(|l| l.grid != st.grid) {
            self.layout = Some(Layout::new(st.grid, self.cfg.rx, self.cfg.ry));
            self.reset_window();
            // Grille bordée reposée en entier (bordure à ABSENT) : une grille de mêmes
            // dimensions bordées mais d'autre forme garderait sinon l'ancienne bordure.
            self.padded.clear();
        }
        if self.cond.is_some_and(|c| c != st.cond) {
            self.reset_window();
        }
        self.cond = Some(st.cond);
        let Some(lay) = self.layout.as_ref() else {
            return (self.out.as_ref().unwrap_or(st), rep);
        };
        fill_padded(&mut self.padded, lay, st);
        let learn = self.relearn || self.seen % u64::from(self.cfg.learn_every) == 0;
        self.seen += 1;
        if !learn {
            // Poids du dernier état appris ; la fenêtre ne change pas.
            rep.window = self.history.len();
            rep.identity_zones = self.weights.iter().filter(|w| **w == IDENTITY).count();
            let out = self.out.get_or_insert_with(|| st.clone());
            equalize_rows(
                out,
                st,
                lay,
                &self.weights,
                self.cfg.apply_f32,
                &self.padded,
                &mut self.row,
            );
            return (self.out.as_ref().unwrap_or(st), rep);
        }
        self.relearn = false;
        self.last_learned = true;
        // Apprentissage : sommes de l'état courant.
        let nz = self.cfg.zones();
        let mut cur = self.spare.take().unwrap_or_default();
        cur.clear();
        cur.resize(nz, [0.0; 20]);
        let stride = lay.stride();
        let pad = &self.padded;
        let feat = |cx: u32, cy: u32| -> [f32; 3] {
            let k = (cy as usize + 1) * stride + cx as usize + 1;
            [
                pad[k],
                pad[k - 1] + pad[k + 1],
                pad[k - stride] + pad[k + stride],
            ]
        };
        // Pilotes par indice croissant (rangée de pilotes par rangée de pilotes, comme
        // `CellGrid::pilot_cell`), sans division par cellule.
        let g = &lay.grid;
        let p = g.pilot_spacing;
        let mut idx = 0usize;
        for pr in 0..g.pilot_rows() {
            let py = pr * p + p / 2;
            for pcol in 0..g.pilot_cols() {
                let px = pcol * p + p / 2;
                let (y, n) = (st.pilot_soft[idx], st.pilot_nobs[idx]);
                if n > 0 && y.is_finite() {
                    accumulate(
                        &mut cur[lay.zone(px, py)],
                        &feat(px, py),
                        st.pilot_level[idx] & 1,
                    );
                    rep.learned_cells += 1;
                }
                idx += 1;
            }
        }
        for kc in known {
            let i = kc.cell as usize;
            let (Some(&y), Some(&n), Some(&(cx, cy))) =
                (st.soft.get(i), st.nobs.get(i), positions.get(i))
            else {
                continue;
            };
            if n == 0 || !y.is_finite() {
                continue;
            }
            accumulate(&mut cur[lay.zone(cx, cy)], &feat(cx, cy), kc.bit & 1);
            rep.learned_cells += 1;
        }
        self.history.push_back(cur);
        while self.history.len() > self.cfg.window {
            self.spare = self.history.pop_front();
        }
        rep.window = self.history.len();
        // Poids par zone sur la fenêtre (du plus ancien état au plus récent).
        for (z, w) in self.weights.iter_mut().enumerate() {
            let mut a = [0f64; 20];
            for h in &self.history {
                for (s, v) in a.iter_mut().zip(&h[z]) {
                    *s += v;
                }
            }
            *w = solve(&a);
            rep.identity_zones += usize::from(*w == IDENTITY);
        }
        // Application, rangée par rangée.
        let out = self.out.get_or_insert_with(|| st.clone());
        equalize_rows(
            out,
            st,
            lay,
            &self.weights,
            self.cfg.apply_f32,
            &self.padded,
            &mut self.row,
        );
        (self.out.as_ref().unwrap_or(st), rep)
    }
}

/// Recopie dans `out` les champs de `st` que l'égaliseur ne change pas (sans réallouer).
fn copy_meta(out: &mut AssembledState, st: &AssembledState) {
    out.cond = st.cond;
    out.state = st.state;
    out.pos = st.pos;
    out.combine = st.combine;
    out.frames.clone_from(&st.frames);
    out.grid = st.grid;
    out.nobs.clone_from(&st.nobs);
    out.pilot_nobs.clone_from(&st.pilot_nobs);
    out.pilot_level.clone_from(&st.pilot_level);
}

/// Grille bordée des valeurs souples de `st` : valeur observée finie, sinon [`ABSENT`].
fn fill_padded(padded: &mut Vec<f32>, lay: &Layout, st: &AssembledState) {
    let g = &lay.grid;
    let stride = lay.stride();
    // Bordure à ABSENT posée une fois (taille de la grille) ; l'intérieur est réécrit en
    // entier à chaque état.
    let len = stride * (g.rows as usize + 2);
    if padded.len() != len {
        padded.clear();
        padded.resize(len, ABSENT);
    }
    // `&` sans court-circuit : sélection sans branchement (même résultat que `&&`).
    let val = |y: f32, n: u8| if (n > 0) & y.is_finite() { y } else { ABSENT };
    let p = g.pilot_spacing;
    for cy in 0..g.rows {
        let start = g.data_row_start(cy);
        let len = g.data_row_len(cy);
        let dst = &mut padded[(cy as usize + 1) * stride + 1..][..g.cols as usize];
        let soft = &st.soft[start..start + len];
        let nobs = &st.nobs[start..start + len];
        if !g.row_has_pilots(cy) {
            for ((d, &y), &n) in dst.iter_mut().zip(soft).zip(nobs) {
                *d = val(y, n);
            }
            continue;
        }
        let base = (cy / p) as usize * g.pilot_cols() as usize;
        let mut k = 0usize;
        for (cx, d) in dst.iter_mut().enumerate() {
            let cx = cx as u32;
            if cx % p == p / 2 {
                let idx = base + (cx / p) as usize;
                *d = val(st.pilot_soft[idx], st.pilot_nobs[idx]);
            } else {
                *d = val(soft[k], nobs[k]);
                k += 1;
            }
        }
    }
}

/// Égalise toutes les cellules, rangée par rangée, et range le résultat dans `out` (cellules
/// jamais observées : NaN, comme dans `st`).
fn equalize_rows(
    out: &mut AssembledState,
    st: &AssembledState,
    lay: &Layout,
    weights: &[Weights],
    f32_apply: bool,
    padded: &[f32],
    row: &mut Vec<f32>,
) {
    let g = &lay.grid;
    let cols = g.cols as usize;
    let stride = lay.stride();
    // Chaque cellule de données et chaque pilote est réécrit ci-dessous (rangées complètes).
    row.resize(cols, 0.0);
    out.soft.resize(st.soft.len(), f32::NAN);
    out.pilot_soft.resize(st.pilot_soft.len(), f32::NAN);
    let p = g.pilot_spacing;
    for cy in 0..g.rows {
        let k0 = (cy as usize + 1) * stride + 1;
        let mid = &padded[k0 - 1..k0 + cols + 1];
        let up = &padded[k0 - stride..k0 - stride + cols];
        let dn = &padded[k0 + stride..k0 + stride + cols];
        let zrow = lay.row_zone[cy as usize];
        for &(a, b, zc) in &lay.segments {
            let w = &weights[zrow + zc];
            let cells = row[a..b]
                .iter_mut()
                .zip(&mid[a + 1..b + 1])
                .zip(&mid[a..b])
                .zip(&mid[a + 2..b + 2])
                .zip(&up[a..b])
                .zip(&dn[a..b]);
            if f32_apply {
                let w = w.map(|x| x as f32);
                for (((((o, &s), &l), &r), &u), &d) in cells {
                    *o = apply_f32(&w, s, l + r, u + d);
                }
            } else {
                for (((((o, &s), &l), &r), &u), &d) in cells {
                    *o = apply(w, s, l + r, u + d);
                }
            }
        }
        let start = g.data_row_start(cy);
        let len = g.data_row_len(cy);
        let nobs = &st.nobs[start..start + len];
        let soft = &st.soft[start..start + len];
        let dst = &mut out.soft[start..start + len];
        let seen = |y: f32, n: u8| (n > 0) & y.is_finite();
        if !g.row_has_pilots(cy) {
            for (((d, &v), &y), &n) in dst.iter_mut().zip(row.iter()).zip(soft).zip(nobs) {
                *d = if seen(y, n) { v } else { f32::NAN };
            }
            continue;
        }
        let base = (cy / p) as usize * g.pilot_cols() as usize;
        let mut k = 0usize;
        for (cx, &v) in row.iter().enumerate() {
            let cxu = cx as u32;
            if cxu % p == p / 2 {
                let idx = base + (cxu / p) as usize;
                out.pilot_soft[idx] = if seen(st.pilot_soft[idx], st.pilot_nobs[idx]) {
                    v
                } else {
                    f32::NAN
                };
            } else {
                dst[k] = if seen(soft[k], nobs[k]) { v } else { f32::NAN };
                k += 1;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn solve_finds_exact_weights_and_refuses_ill_posed_systems() {
        // b = 0,1 + 0,8·s − 0,2·h + 0,05·v exactement sur une grille de points.
        let truth = [0.1, 0.8, -0.2, 0.05];
        let mut a = [0f64; 20];
        let mut n = 0;
        for i in 0..20 {
            for j in 0..20 {
                let f = [
                    i as f32 / 19.0,
                    ((i * 7 + j * 3) % 23) as f32 / 11.0,
                    ((i * 5 + j * 11) % 19) as f32 / 9.0,
                ];
                let x = [1.0, f64::from(f[0]), f64::from(f[1]), f64::from(f[2])];
                let b: f64 = (0..4).map(|k| truth[k] * x[k]).sum();
                for p in 0..4 {
                    for q in 0..4 {
                        a[p * 4 + q] += x[p] * x[q];
                    }
                    a[16 + p] += x[p] * b;
                }
                n += 1;
            }
        }
        assert_eq!(n, 400);
        let w = solve(&a);
        for k in 0..4 {
            assert!((w[k] - truth[k]).abs() < 1e-4, "{w:?}");
        }
        // Trop peu de cellules, système singulier, poids négatif : identité.
        let mut few = a;
        few[0] = 199.0;
        assert_eq!(solve(&few), IDENTITY);
        assert_eq!(solve(&[0.0; 20]), IDENTITY);
        let mut sing = [0f64; 20];
        sing[0] = 300.0;
        assert_eq!(solve(&sing), IDENTITY);
        let mut nan = a;
        nan[5] = f64::NAN;
        assert_eq!(solve(&nan), IDENTITY);
    }

    #[test]
    fn invalid_settings_are_refused() {
        for bad in [
            NeighborEqConfig {
                rx: 0,
                ..NeighborEqConfig::default()
            },
            NeighborEqConfig {
                ry: 65,
                ..NeighborEqConfig::default()
            },
            NeighborEqConfig {
                window: 0,
                ..NeighborEqConfig::default()
            },
            NeighborEqConfig {
                window: MAX_WINDOW + 1,
                ..NeighborEqConfig::default()
            },
        ] {
            assert!(NeighborEqualizer::new(bad).is_none(), "{bad:?}");
        }
        assert!(NeighborEqualizer::new(NeighborEqConfig::default()).is_some());
    }
}
