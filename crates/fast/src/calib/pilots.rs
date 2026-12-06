//! Variante a — étalonnage AVEUGLE sur les pilotes (ADR 0012 D3).
//!
//! N'utilise que les cellules dont la valeur est connue d'un récepteur réel par le format : les
//! pilotes du treillis au pas 8 (lab-frame v2 binaire : cellules `(cx, cy)` avec
//! `cx mod 8 = cy mod 8 = 4`, ≈ 1 cellule sur 64 répartie uniformément sur toute la zone de
//! données ; 17 500 par état en 2 px et 7 839 en 3 px sur l'écran 3200 × 2000 ; seuls ceux des
//! rangées propres sont observés), niveaux tirés du générateur public
//! ([`crate::labgen::pilot_levels`]). Aucun bit de donnée n'entre ici : la seule entrée est un
//! [`AssembledState`] (valeurs reçues, nombre d'observations, valeurs et niveaux des pilotes).
//!
//! Limite connue : l'égaliseur local est ajusté sur ces mêmes pilotes ; leurs valeurs souples
//! sont donc légèrement moins dispersées que celles des cellules de données (≈ 2 paramètres pour
//! ≈ 300 pilotes par voisinage de tuiles, CALCUL).
//!
//! Modèles :
//! - [`PilotModel::Hist`] : histogramme par niveau en `bins` cases sur `[−0,5 ; 1,5)`, lissé de
//!   ½, rendu monotone, entiers seulement ([`BinTable::from_counts`]) ;
//! - [`PilotModel::Gauss`] : une gaussienne par niveau (moyenne, variance des pilotes) ; LLR
//!   calculé par opérations de base `f64` et logarithme entier.
//!
//! En FF1 (lot L3), [`PilotCalibrator::calibrate_with_known`] ajoute aux pilotes les cellules de
//! données dont le bit est connu par le format (bits de bourrage, ADR 0012 D3) ; [`PilotCalibrator::calibrate`]
//! (pilotes seuls) est inchangé.
//!
//! Fenêtre : la table d'un état cumule ses pilotes et ceux des `window − 1` états précédents de
//! la même condition (causal) ; tables séparées par nombre d'observations (1, ≥ 2) et par zone
//! (`rx × ry`). Repli : zone vide → table de toute l'image de la même classe ; classe vide →
//! classe « 1 observation » ; sinon LLR 0 (effacement).

use std::collections::VecDeque;

use super::{log2_q16, nobs_class, region_of, sat_i8, BinTable, NOBS_CLASSES};
use crate::assemble::AssembledState;

/// Modèle de la variante a.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PilotModel {
    /// Histogramme en `bins` cases.
    Hist {
        /// Cases sur `[−0,5 ; 1,5)`.
        bins: usize,
    },
    /// Gaussienne par niveau.
    Gauss,
}

/// Réglages de la variante a.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PilotConfig {
    /// Modèle.
    pub model: PilotModel,
    /// Zones horizontales.
    pub rx: u32,
    /// Zones verticales.
    pub ry: u32,
    /// États cumulés (dont l'état courant), ≥ 1.
    pub window: usize,
}

const LO_MILLI: i32 = -500;
const HI_MILLI: i32 = 1500;

/// Statistiques des pilotes d'un état : par (classe, zone, niveau).
#[derive(Clone, Debug)]
struct PilotStats {
    cond: u16,
    /// Comptes par case `[classe][zone][niveau][case]` (histogramme).
    hist: Vec<u64>,
    /// `(n, Σy, Σy²)` par `[classe][zone][niveau]`.
    moments: Vec<(f64, f64, f64)>,
    /// Cellules de référence dont la décision dure (`y ≥ 0,5`) égale le niveau émis.
    agreeing: usize,
}

/// Étalonneur de la variante a (fenêtre glissante d'états).
#[derive(Clone, Debug)]
pub struct PilotCalibrator {
    cfg: PilotConfig,
    history: VecDeque<PilotStats>,
}

/// Cellule de données dont le bit émis est connu du récepteur par le format (bourrage FF1).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KnownCell {
    /// Rang de la cellule parmi les cellules de données (ordre ligne-major de la grille).
    pub cell: u32,
    /// Bit émis (1 = blanc).
    pub bit: u8,
}

/// Diagnostic d'un étalonnage.
#[derive(Clone, Copy, Debug, Default)]
pub struct PilotReport {
    /// Cellules de référence observées dans l'état courant (pilotes et cellules connues).
    pub pilots_state: usize,
    /// Parmi elles, celles dont la décision dure (`y ≥ 0,5` ↔ niveau 1) égale le niveau émis :
    /// ≈ la moitié seulement si l'état est observé sous une mauvaise identité (étiquette ou
    /// compteur faux), où les niveaux attendus ne sont pas ceux affichés.
    pub agreeing_state: usize,
    /// Pilotes cumulés dans la fenêtre.
    pub pilots_window: usize,
    /// Cellules dont la table vient d'un repli.
    pub fallback_cells: usize,
    /// Cellules laissées à LLR 0 faute de table.
    pub erased_cells: usize,
}

/// Cases au plus du modèle histogramme.
pub const MAX_BINS: usize = 4096;

/// États au plus dans la fenêtre.
pub const MAX_WINDOW: usize = 1024;

impl PilotConfig {
    /// Réglages utilisables : zones `1..=64` par axe ([`super::zones_valid`]), fenêtre
    /// `1..=`[`MAX_WINDOW`], histogramme de `2..=`[`MAX_BINS`] cases.
    pub fn is_valid(&self) -> bool {
        let bins_ok = match self.model {
            PilotModel::Hist { bins } => (2..=MAX_BINS).contains(&bins),
            PilotModel::Gauss => true,
        };
        bins_ok && super::zones_valid(self.rx, self.ry) && (1..=MAX_WINDOW).contains(&self.window)
    }
}

impl PilotCalibrator {
    /// Étalonneur aux réglages `cfg` ; `None` si les réglages sont invalides
    /// ([`PilotConfig::is_valid`]).
    pub fn new(cfg: PilotConfig) -> Option<PilotCalibrator> {
        cfg.is_valid().then(|| PilotCalibrator {
            cfg,
            history: VecDeque::new(),
        })
    }

    /// Retire de la fenêtre l'état le plus récent (celui du dernier étalonnage) : ses
    /// statistiques n'étalonneront pas les états suivants. Rend `false` si la fenêtre est vide.
    /// Sert à écarter un état observé sous une mauvaise identité (accord des références faible,
    /// [`PilotReport::agreeing_state`]).
    pub fn discard_last(&mut self) -> bool {
        self.history.pop_back().is_some()
    }

    /// États dans la fenêtre.
    pub fn window_len(&self) -> usize {
        self.history.len()
    }

    fn zones(&self) -> usize {
        (self.cfg.rx * self.cfg.ry) as usize
    }

    fn bins(&self) -> usize {
        match self.cfg.model {
            PilotModel::Hist { bins } => bins.max(2),
            PilotModel::Gauss => 1,
        }
    }

    fn stats(
        &self,
        st: &AssembledState,
        known: &[KnownCell],
        positions: &[(u32, u32)],
    ) -> PilotStats {
        let (z, nb) = (self.zones(), self.bins());
        let mut s = PilotStats {
            cond: st.cond,
            hist: vec![0; NOBS_CLASSES * z * 2 * nb],
            moments: vec![(0.0, 0.0, 0.0); NOBS_CLASSES * z * 2],
            agreeing: 0,
        };
        let probe = BinTable {
            lo_milli: LO_MILLI,
            hi_milli: HI_MILLI,
            table: vec![0; nb],
        };
        let mut add = |y: f32, nobs: u8, level: usize, cx: u32, cy: u32| {
            let zone = region_of(&st.grid, cx, cy, self.cfg.rx, self.cfg.ry);
            let k = (nobs_class(nobs) * z + zone) * 2 + level;
            s.agreeing += usize::from((y >= 0.5) == (level == 1));
            s.hist[k * nb + probe.bin(y)] += 1;
            let m = &mut s.moments[k];
            let v = f64::from(y);
            m.0 += 1.0;
            m.1 += v;
            m.2 += v * v;
        };
        for (i, &y) in st.pilot_soft.iter().enumerate() {
            if !y.is_finite() || st.pilot_nobs[i] == 0 {
                continue;
            }
            let (cx, cy) = st.grid.pilot_cell(i as u32);
            add(
                y,
                st.pilot_nobs[i],
                usize::from(st.pilot_level[i] & 1),
                cx,
                cy,
            );
        }
        for kc in known {
            let i = kc.cell as usize;
            let (Some(&y), Some(&n), Some(&(cx, cy))) =
                (st.soft.get(i), st.nobs.get(i), positions.get(i))
            else {
                continue;
            };
            if !y.is_finite() || n == 0 {
                continue;
            }
            add(y, n, usize::from(kc.bit & 1), cx, cy);
        }
        s
    }

    /// LLR `i8` de chaque cellule de données de `st` (0 pour une cellule jamais observée ;
    /// toutes à 0, effacées, si `st` est incohérent : voir [`AssembledState::is_consistent`]).
    pub fn calibrate(&mut self, st: &AssembledState) -> (Vec<i8>, PilotReport) {
        self.calibrate_with_known(st, &[])
    }

    /// Comme [`Self::calibrate`], la table étant apprise sur les pilotes ET sur les cellules de
    /// données `known` dont le bit émis est connu du récepteur par le format (bits de bourrage
    /// de FF1, ADR 0012 D3) ; une cellule connue hors de la grille ou non observée est ignorée.
    /// Les LLR des cellules connues sont rendus comme les autres (le décodeur ne les lit pas).
    pub fn calibrate_with_known(
        &mut self,
        st: &AssembledState,
        known: &[KnownCell],
    ) -> (Vec<i8>, PilotReport) {
        if !st.is_consistent() {
            let rep = PilotReport {
                erased_cells: st.soft.len(),
                ..Default::default()
            };
            return (vec![0; st.soft.len()], rep);
        }
        let positions = st.grid.data_cell_positions();
        self.calibrate_with_known_at(st, known, &positions)
    }

    /// [`Self::calibrate_with_known`] avec les positions des cellules de données déjà calculées
    /// (`positions` = `st.grid.data_cell_positions()`, gardées d'un état à l'autre par le
    /// décodeur : 1,1 M couples de moins à allouer par état). Résultat identique ; des
    /// positions d'une autre grille rendent l'état effacé.
    pub fn calibrate_with_known_at(
        &mut self,
        st: &AssembledState,
        known: &[KnownCell],
        positions: &[(u32, u32)],
    ) -> (Vec<i8>, PilotReport) {
        if !st.is_consistent() || positions.len() != st.soft.len() {
            let rep = PilotReport {
                erased_cells: st.soft.len(),
                ..Default::default()
            };
            return (vec![0; st.soft.len()], rep);
        }
        if self.history.front().is_some_and(|h| h.cond != st.cond) {
            self.history.clear();
        }
        let cur = self.stats(st, known, positions);
        let mut rep = PilotReport {
            pilots_state: cur.moments.iter().map(|m| m.0 as usize).sum(),
            agreeing_state: cur.agreeing,
            ..Default::default()
        };
        self.history.push_back(cur);
        while self.history.len() > self.cfg.window.max(1) {
            self.history.pop_front();
        }
        let (z, nb) = (self.zones(), self.bins());
        // Cumul de la fenêtre.
        let mut hist = vec![0u64; NOBS_CLASSES * z * 2 * nb];
        let mut mom = vec![(0f64, 0f64, 0f64); NOBS_CLASSES * z * 2];
        for h in &self.history {
            for (a, b) in hist.iter_mut().zip(&h.hist) {
                *a += b;
            }
            for (a, b) in mom.iter_mut().zip(&h.moments) {
                a.0 += b.0;
                a.1 += b.1;
                a.2 += b.2;
            }
        }
        rep.pilots_window = mom.iter().map(|m| m.0 as usize).sum();
        // Tables par (classe, zone) et repli par classe (toute l'image).
        let model = |class: usize, zones: &[usize]| -> Option<Model> {
            match self.cfg.model {
                PilotModel::Hist { .. } => {
                    let mut c = [vec![0u64; nb], vec![0u64; nb]];
                    for &zz in zones {
                        for (lvl, cl) in c.iter_mut().enumerate() {
                            let k = (class * z + zz) * 2 + lvl;
                            for (a, b) in cl.iter_mut().zip(&hist[k * nb..(k + 1) * nb]) {
                                *a += b;
                            }
                        }
                    }
                    BinTable::from_counts(LO_MILLI, HI_MILLI, &c[0], &c[1], true).map(Model::Table)
                }
                PilotModel::Gauss => {
                    let mut m = [(0f64, 0f64, 0f64); 2];
                    for &zz in zones {
                        for (lvl, ml) in m.iter_mut().enumerate() {
                            let a = mom[(class * z + zz) * 2 + lvl];
                            ml.0 += a.0;
                            ml.1 += a.1;
                            ml.2 += a.2;
                        }
                    }
                    Gauss::fit(&m).map(Model::Gauss)
                }
            }
        };
        let all: Vec<usize> = (0..z).collect();
        let mut per: Vec<Option<Model>> = Vec::with_capacity(NOBS_CLASSES * z);
        let mut whole: Vec<Option<Model>> = Vec::with_capacity(NOBS_CLASSES);
        for class in 0..NOBS_CLASSES {
            whole.push(model(class, &all));
            for zz in 0..z {
                per.push(model(class, &[zz]));
            }
        }
        // Zone de chaque cellule par tables (colonne, rangée) : `region_of(cx, cy)` =
        // `region_of(0, cy) + region_of(cx, 0)` (deux divisions entières par cellule évitées,
        // mêmes zones).
        let (rx, ry) = (self.cfg.rx, self.cfg.ry);
        let colz: Vec<usize> = (0..st.grid.cols)
            .map(|cx| region_of(&st.grid, cx, 0, rx, ry))
            .collect();
        let rowz: Vec<usize> = (0..st.grid.rows)
            .map(|cy| region_of(&st.grid, 0, cy, rx, ry))
            .collect();
        let mut out = vec![0i8; st.soft.len()];
        for (i, &y) in st.soft.iter().enumerate() {
            if !y.is_finite() || st.nobs[i] == 0 {
                continue;
            }
            let (cx, cy) = positions[i];
            let class = nobs_class(st.nobs[i]);
            let zone = rowz[cy as usize] + colz[cx as usize];
            let m = per[class * z + zone]
                .as_ref()
                .or_else(|| {
                    rep.fallback_cells += 1;
                    whole[class].as_ref()
                })
                .or(whole[0].as_ref());
            match m {
                Some(m) => out[i] = m.llr(y),
                None => rep.erased_cells += 1,
            }
        }
        (out, rep)
    }
}

/// Modèle appris d'une (classe, zone).
#[derive(Clone, Debug)]
enum Model {
    Table(BinTable),
    Gauss(Gauss),
}

impl Model {
    fn llr(&self, y: f32) -> i8 {
        match self {
            Model::Table(t) => t.llr(y),
            Model::Gauss(g) => g.llr(y),
        }
    }
}

/// Deux gaussiennes (niveau 0, niveau 1).
#[derive(Clone, Copy, Debug)]
struct Gauss {
    mu: [f64; 2],
    inv2: [f64; 2],
    /// `8 · ln(σ1 / σ0)` (logarithme entier).
    log_ratio8: f64,
}

impl Gauss {
    fn fit(m: &[(f64, f64, f64); 2]) -> Option<Gauss> {
        let mut mu = [0f64; 2];
        let mut var = [0f64; 2];
        for l in 0..2 {
            if m[l].0 < 2.0 {
                return None;
            }
            mu[l] = m[l].1 / m[l].0;
            var[l] = (m[l].2 / m[l].0 - mu[l] * mu[l]).max(1e-6);
        }
        // ln(σ1/σ0) = ½ ln(v1/v0), variances en Q40 entières.
        let q = |v: f64| ((v * (1u64 << 40) as f64) as u64).max(1);
        let d = log2_q16(q(var[1])) - log2_q16(q(var[0]));
        Some(Gauss {
            mu,
            inv2: [0.5 / var[0], 0.5 / var[1]],
            log_ratio8: 0.5 * super::llr8_from_log2_diff(d) as f64,
        })
    }

    fn llr(&self, y: f32) -> i8 {
        let y = f64::from(y);
        let d0 = y - self.mu[0];
        let d1 = y - self.mu[1];
        // λ = ln p(y|0) − ln p(y|1) = (y−μ1)²/(2v1) − (y−μ0)²/(2v0) + ln(σ1/σ0).
        let l8 = 8.0 * (d1 * d1 * self.inv2[1] - d0 * d0 * self.inv2[0]) + self.log_ratio8;
        sat_i8(l8.round() as i64)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::{CellGrid, Rect};

    fn state(noise: impl Fn(usize) -> f32) -> AssembledState {
        let grid = CellGrid::new(Rect::new(0, 0, 640, 320), 2, 8).unwrap();
        let nd = grid.data_cells();
        let np = grid.pilot_count();
        let level: Vec<u8> = (0..np).map(|i| (i % 2) as u8).collect();
        AssembledState {
            cond: 0,
            state: 0,
            pos: 0,
            combine: crate::assemble::Combine::Best,
            frames: vec![0],
            grid,
            soft: (0..nd).map(|i| (i % 2) as f32 + noise(i)).collect(),
            nobs: vec![1; nd],
            pilot_soft: (0..np).map(|i| level[i] as f32 + noise(i + 7)).collect(),
            pilot_nobs: vec![1; np],
            pilot_level: level,
        }
    }

    #[test]
    fn llr_sign_follows_the_level() {
        // Bruit déterministe ±0,2.
        let st = state(|i| ((i * 37 % 11) as f32 - 5.0) * 0.04);
        for model in [PilotModel::Hist { bins: 32 }, PilotModel::Gauss] {
            let mut c = PilotCalibrator::new(PilotConfig {
                model,
                rx: 1,
                ry: 1,
                window: 1,
            })
            .unwrap();
            let (llr, rep) = c.calibrate(&st);
            assert_eq!(rep.erased_cells, 0);
            for (i, &l) in llr.iter().enumerate() {
                if i % 2 == 0 {
                    assert!(l > 0, "{model:?} {i} {l}");
                } else {
                    assert!(l < 0, "{model:?} {i} {l}");
                }
            }
        }
    }

    /// Relecture L1b : `rx = 0` paniquait (« attempt to subtract with overflow »).
    #[test]
    fn invalid_settings_are_refused_and_inconsistent_states_erased() {
        let cfg = |model, rx, ry, window| PilotConfig {
            model,
            rx,
            ry,
            window,
        };
        let h = PilotModel::Hist { bins: 64 };
        for bad in [
            cfg(h, 0, 1, 8),
            cfg(h, 1, 0, 8),
            cfg(h, 65, 1, 8),
            cfg(h, 1, 1, 0),
            cfg(PilotModel::Hist { bins: 1 }, 1, 1, 1),
            cfg(PilotModel::Hist { bins: MAX_BINS + 1 }, 1, 1, 1),
        ] {
            assert!(PilotCalibrator::new(bad).is_none(), "{bad:?}");
        }
        assert!(PilotCalibrator::new(cfg(PilotModel::Gauss, 4, 4, 8)).is_some());
        // État incohérent (niveaux des pilotes tronqués) : tout effacé, pas de panique.
        let mut st = state(|_| 0.0);
        st.pilot_level.truncate(3);
        let mut c = PilotCalibrator::new(cfg(h, 2, 2, 1)).unwrap();
        let (llr, rep) = c.calibrate(&st);
        assert!(llr.iter().all(|&l| l == 0));
        assert_eq!(rep.erased_cells, st.soft.len());
    }
}
