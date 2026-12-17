//! Variante o : étalonnage ORACLE, recopie de la méthode du labo (`research/lab/docs/CODES.md` §2.3 ;
//! `research/lab/crates/vq-lab-core/src/llr.rs`, `softcode.rs::class_llrs`) pour le binaire.
//!
//! **Reçoit les bits émis** : il ne sert qu'à contrôler le portage du front (mêmes LLR que le
//! labo sur les mêmes valeurs) et de référence aux variantes aveugles. Il vit donc dans l'outil de
//! rejeu, PAS dans la crate produit `vq-fast` (qui ne contient aucun chemin vers la vérité
//! terrain ; lot L1b, après relecture). Partage du labo : les
//! états pairs sont décodés avec le modèle estimé sur les états impairs et inversement (si une
//! seule parité est observée : cellules d'indice pair / impair).
//!
//! Modèles : `gauss` (une gaussienne par bit émis, écart-type plancher 10⁻⁴ de la plage) et
//! `hist` (128 cases sur `[−0,5 ; 1,5]`, lissage ½) ; LLR `f32` bornés à ± 40, comme le labo.

/// LLR maximal du labo (népers).
pub const LLR_MAX: f32 = 40.0;
/// Cases du modèle `hist` pour un alphabet binaire (`clamp(32·2, 128, 512)`).
pub const HIST_BINS: usize = 128;
/// Plage souple du binaire (`soft_range` du labo).
pub const RANGE: (f32, f32) = (-0.5, 1.5);

/// Modèle du labo.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OracleKind {
    /// Gaussienne par bit émis.
    Gauss,
    /// Histogramme par bit émis.
    Hist,
}

/// Accumulateur d'un pli (statistiques par bit émis).
#[derive(Clone, Debug)]
struct Fit {
    n: [f64; 2],
    sum: [f64; 2],
    sum2: [f64; 2],
    hist: Vec<u32>,
}

impl Fit {
    fn new() -> Fit {
        Fit {
            n: [0.0; 2],
            sum: [0.0; 2],
            sum2: [0.0; 2],
            hist: vec![0; 2 * HIST_BINS],
        }
    }

    fn bin(y: f32) -> usize {
        let t = (y - RANGE.0) / (RANGE.1 - RANGE.0) * HIST_BINS as f32;
        (t.max(0.0) as usize).min(HIST_BINS - 1)
    }

    fn add(&mut self, y: f32, x: u8) {
        let x = usize::from(x & 1);
        let v = f64::from(y);
        self.n[x] += 1.0;
        self.sum[x] += v;
        self.sum2[x] += v * v;
        self.hist[x * HIST_BINS + Fit::bin(y)] += 1;
    }

    fn model(&self) -> Option<Model> {
        if self.n.iter().any(|&c| c < 2.0) {
            return None;
        }
        let span = f64::from(RANGE.1 - RANGE.0);
        let mut mu = [0.0; 2];
        let mut inv2 = [0.0; 2];
        let mut logs = [0.0; 2];
        for x in 0..2 {
            let m = self.sum[x] / self.n[x];
            let var = (self.sum2[x] / self.n[x] - m * m).max(0.0);
            let s = var.sqrt().max(1e-4 * span);
            mu[x] = m;
            inv2[x] = 0.5 / (s * s);
            logs[x] = s.ln();
        }
        let mut table = vec![0f32; HIST_BINS];
        for (b, t) in table.iter_mut().enumerate() {
            let ll = |x: usize| {
                let c = f64::from(self.hist[x * HIST_BINS + b]) + 0.5;
                (c / (self.n[x] + 0.5 * HIST_BINS as f64)).ln()
            };
            *t = clamp_llr(ll(0) - ll(1));
        }
        Some(Model {
            mu,
            inv2,
            logs,
            table,
        })
    }
}

fn clamp_llr(v: f64) -> f32 {
    if v.is_finite() {
        (v as f32).clamp(-LLR_MAX, LLR_MAX)
    } else if v > 0.0 {
        LLR_MAX
    } else if v < 0.0 {
        -LLR_MAX
    } else {
        0.0
    }
}

#[derive(Clone, Debug)]
struct Model {
    mu: [f64; 2],
    inv2: [f64; 2],
    logs: [f64; 2],
    table: Vec<f32>,
}

impl Model {
    fn llr(&self, kind: OracleKind, y: f32) -> f32 {
        match kind {
            OracleKind::Hist => self.table[Fit::bin(y)],
            OracleKind::Gauss => {
                let y = f64::from(y);
                let ll = |x: usize| {
                    let d = y - self.mu[x];
                    -d * d * self.inv2[x] - self.logs[x]
                };
                clamp_llr(ll(0) - ll(1))
            }
        }
    }
}

/// Données d'un état pour l'oracle : valeurs souples, bits émis, classe de chaque cellule
/// (nombre d'observations, voir `vq_fast::calib::nobs_class` ; 0 partout pour la règle du labo).
pub struct OracleState<'a> {
    /// État (parité).
    pub state: u32,
    /// Valeur souple par cellule (NaN : non observée).
    pub soft: &'a [f32],
    /// Bit émis par cellule.
    pub bits: &'a [u8],
    /// Classe par cellule.
    pub class: &'a [u8],
}

/// Modèles ajustés : `[classe][pli]`, le pli `f` étant estimé sur l'autre parité.
pub struct OracleModels {
    by_state: bool,
    models: Vec<[Option<Model>; 2]>,
}

impl OracleModels {
    /// Ajuste les modèles sur `states` (toutes les observations d'une condition).
    pub fn fit(states: &[OracleState<'_>]) -> OracleModels {
        let parities: std::collections::BTreeSet<u32> =
            states.iter().map(|s| s.state % 2).collect();
        let by_state = parities.len() == 2;
        let classes = states
            .iter()
            .flat_map(|s| s.class.iter())
            .map(|&c| usize::from(c) + 1)
            .max()
            .unwrap_or(1);
        let mut fits: Vec<[Fit; 2]> = (0..classes).map(|_| [Fit::new(), Fit::new()]).collect();
        for s in states {
            for (i, &y) in s.soft.iter().enumerate() {
                if y.is_finite() {
                    let f = fold(by_state, s.state, i);
                    fits[usize::from(s.class[i])][f].add(y, s.bits[i]);
                }
            }
        }
        OracleModels {
            by_state,
            models: fits.iter().map(|f| [f[1].model(), f[0].model()]).collect(),
        }
    }

    /// LLR `f32` de chaque cellule de `s` (0 : non observée ou modèle absent).
    pub fn llrs(&self, kind: OracleKind, s: &OracleState<'_>) -> Vec<f32> {
        s.soft
            .iter()
            .enumerate()
            .map(|(i, &y)| {
                if !y.is_finite() {
                    return 0.0;
                }
                let f = fold(self.by_state, s.state, i);
                self.models
                    .get(usize::from(s.class[i]))
                    .and_then(|m| m[f].as_ref())
                    .map_or(0.0, |m| m.llr(kind, y))
            })
            .collect()
    }
}

#[inline]
fn fold(by_state: bool, state: u32, i: usize) -> usize {
    if by_state {
        (state % 2) as usize
    } else {
        i % 2
    }
}
