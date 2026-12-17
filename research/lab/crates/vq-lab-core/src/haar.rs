//! Modulations Haar à moyenne préservée (DOSSIER §4.2, extension P1 et §4.5) branchées dans le
//! labo derrière la même interface, le même front-end, les mêmes pilotes et les mêmes métriques
//! que le binaire dense et le PAM (`research/lab/docs/MODULATIONS.md`).
//!
//! # Macro-cellule et pyramide
//!
//! Une macro-cellule de profondeur `D` couvre `g × g` cellules (`g = 2^D`) ; c'est le granule de
//! la grille (les pilotes occupent un granule entier, à un niveau uniforme). Sa luminance
//! linéaire au pixel `(i, j)` (cellule `i` de gauche à droite, `j` de haut en bas) vaut
//!
//! ```text
//! L(i, j) = B + Σ_{s=1..D} a_s · (σh·H_s + σv·V_s + σh·σv·D_s)
//! ```
//!
//! où, à l'étage `s` (1 = le plus grossier), le nœud `(i >> (D−s+1), j >> (D−s+1))` est partagé
//! en quatre quadrants de `2^(D−s)` cellules de côté, `σh = +1` dans les quadrants de gauche et
//! `−1` à droite, `σv = +1` en haut et `−1` en bas, et `H_s, V_s, D_s ∈ {−1, +1}` sont les bits
//! du nœud (bit 1 → +1). C'est exactement la synthèse de `vq_phy::haar::synth` appliquée
//! récursivement (`p00 = B + h + v + d`, `p01 = B − h + v − d`, `p10 = B + h − v − d`,
//! `p11 = B − h − v + d`) : chaque groupe 2 × 2 conserve la moyenne de son parent, et un récepteur
//! qui moyenne un bloc de l'étage `s` ne voit aucun détail plus fin. `B ∈ {b0, b1}` porte un bit.
//! Avec les valeurs par défaut (`b = 0,30 / 0,70`, `a = 0,055` puis `0,025`), la profondeur 1 est
//! P0 (DOSSIER §4.2) et la profondeur 2 est P1-Turbo (§4.5) : le test
//! `tests::matches_vq_phy_p0_and_p1` vérifie l'égalité exacte avec `vq_phy::haar` sur les 65 536
//! combinaisons d'une macro-cellule de profondeur 2.
//!
//! # Symboles (1 bit chacun), ordre « étage majeur »
//!
//! `M` macro-cellules de données (granules non pilotes, ligne-major). Symboles :
//! `[0, M)` = bits `B` ; étage `s` : `[M·4^(s−1), M·4^s)`, le symbole de la macro `m`, nœud
//! `n` (ligne-major dans l'étage, `2^(s−1)` nœuds de côté) et orientation `o` (0 = H, 1 = V,
//! 2 = D) ayant le rang `M·4^(s−1) + m·3·4^(s−1) + 3n + o`. Il y a donc exactement un bit par
//! cellule (`4^D` par macro), comme le binaire dense de même taille de cellule. L'ordre étage
//! majeur range les blocs du mode codé par étage : un récepteur qui ne lit que les étages
//! grossiers décode les blocs de ces étages.
//!
//! # Démodulation (étage par étage)
//!
//! 1. Linéarisation locale : la valeur caméra de chaque cellule est convertie en code émis par
//!    interpolation entre les centroïdes LOCAUX des niveaux de pilotes (`Equalizer::centroids`)
//!    et les codes de ces niveaux ([`to_code`]), puis en luminance linéaire par la courbe sRGB
//!    nominale (celle de la synthèse). Les pilotes doivent donc couvrir la plage (au moins 4
//!    niveaux, 8 recommandés).
//! 2. Analyse de Haar récursive (moyennes de quadrants), du plus fin vers le plus grossier ; un
//!    coefficient n'est valide que si toutes les cellules de son support le sont.
//! 3. Décisions dures : `B` par seuil à deux classes (k-moyennes 1D sur les `B` de l'état,
//!    aveugle ; repli au milieu nominal si le contraste est trop faible) ; détails par le signe.
//! 4. Sorties souples par coefficient, en luminance linéaire : `B − seuil` et le coefficient de
//!    détail lui-même. Leur moyenne signée par étage (calculée par l'analyse avec la vérité
//!    terrain) est l'amplitude reçue de l'étage, leur écart-type le bruit : rapport
//!    amplitude reçue / émise = transfert de contraste à l'échelle de l'étage.
//!
//! Les décodeurs `…_sK` sont la même modulation décodée jusqu'à l'étage `K` seulement (étages
//! plus fins déclarés non observés) : récepteur à résolution réduite, ou rejeu « étages grossiers
//! seulement » d'un même jeu de captures.

use rayon::prelude::*;
use serde::Deserialize;

use crate::campaign::{Channels, Condition};
use crate::equalize::Equalizer;
use crate::error::{LabError, LabResult};
use crate::frontend::two_means;
use crate::layout::CellGrid;
use crate::levels::{linear_to_code, srgb_to_linear};
use crate::modulation::{
    CellObs, CellPlane, DataModulation, Decision, ModContext, ModulationRegistry, SymbolClass,
    SymbolLayout,
};

/// Profondeur maximale de la pyramide (granule de 16 × 16 cellules).
pub const MAX_DEPTH: u32 = 4;
/// Niveaux `B` par défaut (luminance linéaire), DOSSIER §4.2.
pub const DEFAULT_B_LEVELS: [f64; 2] = [0.30, 0.70];
/// Amplitudes par défaut des étages 1 à 4 : 0,055 (P0), 0,025 (P1-Turbo), puis moitiés
/// successives arrondies. Somme ≤ 0,0985 : aucun écrêtage avec `B` = 0,30 / 0,70.
pub const DEFAULT_AMPLITUDES: [f64; 4] = [0.055, 0.025, 0.0125, 0.006];
/// Nombre minimal de niveaux de pilotes (linéarisation par morceaux).
pub const MIN_PILOT_LEVELS: u32 = 4;

/// Famille de modulation Haar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HaarFamily {
    /// Un étage (P0 transposé à densité paramétrable).
    P0,
    /// Pyramide récursive de profondeur 1 à [`MAX_DEPTH`] (P1).
    P1,
}

/// Paramètres effectifs d'une condition Haar (champ `params` de la condition).
#[derive(Clone, Debug, PartialEq)]
pub struct HaarParams {
    /// Profondeur `D` (étages de détail).
    pub depth: u32,
    /// Luminances linéaires de `B` pour les bits 0 et 1.
    pub b_levels: [f64; 2],
    /// Amplitude `a_s` de chaque étage, du plus grossier au plus fin (`depth` valeurs).
    pub amplitudes: Vec<f64>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawParams {
    #[serde(default)]
    depth: Option<u32>,
    #[serde(default)]
    b_levels: Option<[f64; 2]>,
    #[serde(default)]
    amplitudes: Option<Vec<f64>>,
}

impl HaarParams {
    /// Paramètres par défaut d'une profondeur.
    pub fn defaults(depth: u32) -> HaarParams {
        let d = depth.clamp(1, MAX_DEPTH) as usize;
        HaarParams {
            depth: d as u32,
            b_levels: DEFAULT_B_LEVELS,
            amplitudes: DEFAULT_AMPLITUDES[..d].to_vec(),
        }
    }

    /// Lit et valide les paramètres d'une condition.
    pub fn from_condition(cond: &Condition, family: HaarFamily) -> LabResult<HaarParams> {
        let err = |m: String| LabError::Modulation(format!("{} : {m}", cond.label));
        let raw: RawParams = if cond.params.is_null() {
            RawParams {
                depth: None,
                b_levels: None,
                amplitudes: None,
            }
        } else {
            serde_json::from_value(cond.params.clone())
                .map_err(|e| err(format!("params Haar : {e}")))?
        };
        let default_depth = match family {
            HaarFamily::P0 => 1,
            HaarFamily::P1 => 2,
        };
        let depth = raw.depth.unwrap_or(default_depth);
        if family == HaarFamily::P0 && depth != 1 {
            return Err(err(format!("haar_p0 a un seul étage (depth = {depth})")));
        }
        if !(1..=MAX_DEPTH).contains(&depth) {
            return Err(err(format!("depth = {depth} hors de 1..={MAX_DEPTH}")));
        }
        let mut p = HaarParams::defaults(depth);
        if let Some(b) = raw.b_levels {
            p.b_levels = b;
        }
        if let Some(a) = raw.amplitudes {
            p.amplitudes = a;
        }
        p.validate().map_err(err)?;
        Ok(p)
    }

    /// Vérifie l'absence d'écrêtage : `b0 − 3 Σ a ≥ 0` et `b1 + 3 Σ a ≤ 1`.
    pub fn validate(&self) -> Result<(), String> {
        if self.amplitudes.len() != self.depth as usize {
            return Err(format!(
                "{} amplitudes pour {} étages",
                self.amplitudes.len(),
                self.depth
            ));
        }
        if self.amplitudes.iter().any(|a| !(a.is_finite() && *a > 0.0)) {
            return Err(format!(
                "amplitudes {:?} non strictement positives",
                self.amplitudes
            ));
        }
        let [b0, b1] = self.b_levels;
        if !(b0.is_finite() && b1.is_finite() && 0.0 <= b0 && b0 < b1 && b1 <= 1.0) {
            return Err(format!(
                "b_levels {:?} : exigé 0 ≤ b0 < b1 ≤ 1",
                self.b_levels
            ));
        }
        let swing = 3.0 * self.amplitudes.iter().sum::<f64>();
        if b0 - swing < -1e-9 || b1 + swing > 1.0 + 1e-9 {
            return Err(format!(
                "écrêtage : B ∈ [{b0}, {b1}] ± 3·Σa = ±{swing:.4} sort de [0, 1]"
            ));
        }
        Ok(())
    }

    /// Résolution 8 bits (relecture) : aller-retour SANS BRUIT synthèse → codes sRGB 8 bits →
    /// luminance → analyse de Haar, exhaustif pour `D ≤ 2` (2^(4^D) macro-cellules), sur 4 096
    /// macro-cellules pseudo-aléatoires au-delà. Exige 0 erreur (B au seuil nominal, détails au
    /// signe) et une marge `|coefficient| ≥ ½ pas de code linéaire local` (pas sRGB autour du
    /// code moyen de la macro-cellule). Sinon des erreurs intrinsèques, sans aucun canal, seraient
    /// comptées comme des pertes du canal. Retourne la pire marge relative (≥ 1 exigé).
    pub fn check_quantization(&self) -> Result<f64, String> {
        let d = self.depth;
        let per = self.symbols_per_macro();
        let g = self.granule();
        let lut = self.code_lut();
        let mid = (self.b_levels[0] + self.b_levels[1]) / 2.0;
        let exhaustive = d <= 2;
        let total: u64 = if exhaustive { 1u64 << per } else { 4096 };
        let mut worst = f64::INFINITY;
        let mut bits = vec![0u8; per];
        let mut cells = vec![0f32; (g * g) as usize];
        let mut coef = vec![0f32; per];
        for k in 0..total {
            for (j, b) in bits.iter_mut().enumerate() {
                *b = if exhaustive {
                    ((k >> j) & 1) as u8
                } else {
                    let w = crate::prng::mix64(
                        k.wrapping_mul(0x9E37_79B9_7F4A_7C15)
                            .wrapping_add(j as u64 / 64),
                    );
                    ((w >> (j % 64)) & 1) as u8
                };
            }
            let mut sum_code = 0f64;
            for j in 0..g {
                for i in 0..g {
                    let c = lut[self.lut_index(&bits, i, j)];
                    sum_code += f64::from(c);
                    cells[(j * g + i) as usize] = code_to_linear_f32(f32::from(c));
                }
            }
            analyze_macro(d, &cells, &mut coef);
            let mean_code = (sum_code / f64::from(g * g)).round().clamp(0.0, 254.0);
            let step =
                srgb_to_linear((mean_code + 1.0) / 255.0) - srgb_to_linear(mean_code / 255.0);
            let half = 0.5 * step;
            let b = f64::from(coef[0]) - mid;
            let want_b = if bits[0] == 1 { 1.0 } else { -1.0 };
            if b * want_b <= 0.0 {
                return Err(format!(
                    "non résolu en 8 bits : B mal décidé sans bruit (macro-cellule {k})"
                ));
            }
            for j in 1..per {
                let want = if bits[j] == 1 { 1.0 } else { -1.0 };
                let v = f64::from(coef[j]) * want;
                if v <= 0.0 {
                    return Err(format!(
                        "non résolu en 8 bits : détail {j} de signe faux sans bruit \
                         (macro-cellule {k}, amplitudes {:?})",
                        self.amplitudes
                    ));
                }
                worst = worst.min(v / half);
            }
        }
        if worst < 1.0 {
            return Err(format!(
                "non résolu en 8 bits : marge {worst:.2} × ½ pas de code linéaire (< 1) \
                 avec les amplitudes {:?}",
                self.amplitudes
            ));
        }
        Ok(worst)
    }

    /// Côté du granule en cellules.
    pub fn granule(&self) -> u32 {
        1 << self.depth
    }

    /// Symboles (= cellules) par macro-cellule : `4^D`.
    pub fn symbols_per_macro(&self) -> usize {
        1usize << (2 * self.depth)
    }

    /// Luminance linéaire du code de pixel `idx` (voir [`HaarParams::lut_index`]).
    pub fn lut_linear(&self, idx: usize) -> f64 {
        let d = self.depth;
        let b = (idx >> (2 * d)) & 1;
        let mut v = self.b_levels[b];
        for s in 1..=d {
            let n = (idx >> (2 * (s - 1))) & 3;
            v += self.amplitudes[(s - 1) as usize] * (2.0 * n as f64 - 3.0);
        }
        v
    }

    /// Table code sRGB de chaque indice de pixel (`2 · 4^D` entrées).
    pub fn code_lut(&self) -> Vec<u8> {
        (0..2 * self.symbols_per_macro())
            .map(|i| linear_to_code(self.lut_linear(i)))
            .collect()
    }

    /// Indice de pixel de la cellule `(i, j)` d'une macro-cellule dont les bits locaux sont
    /// `bits` (`[B, étage 1 (3), étage 2 (12), …]`, `4^D` valeurs 0/1) : `b · 4^D + Σ_s n_s ·
    /// 4^(s−1)`, `n_s` = nombre de termes positifs (0..3) de l'étage `s` au pixel.
    #[inline]
    pub fn lut_index(&self, bits: &[u8], i: u32, j: u32) -> usize {
        let d = self.depth;
        let mut idx = usize::from(bits[0] & 1) << (2 * d);
        for s in 1..=d {
            let sh = d - s;
            let (nx, ny) = (i >> (sh + 1), j >> (sh + 1));
            let node = ((ny << (s - 1)) | nx) as usize;
            let (qx, qy) = ((i >> sh) & 1, (j >> sh) & 1);
            let base = (1usize << (2 * (s - 1))) + 3 * node;
            let ph = (bits[base] & 1 == 1) == (qx == 0);
            let pv = (bits[base + 1] & 1 == 1) == (qy == 0);
            let pd = (bits[base + 2] & 1 == 1) == (qx == qy);
            let n = usize::from(ph) + usize::from(pv) + usize::from(pd);
            idx += n << (2 * (s - 1));
        }
        idx
    }
}

/// Correspondance granules ↔ macro-cellules de données.
#[derive(Clone, Debug)]
pub struct MacroMap {
    /// Côté du granule (cellules).
    pub g: u32,
    /// Granules par rangée.
    pub gcols: u32,
    /// Rangées de granules.
    pub grows: u32,
    /// Rang de macro-cellule de chaque granule (ligne-major), `u32::MAX` pour un pilote.
    pub ordinal: Vec<u32>,
    /// Granule `(gx, gy)` de chaque macro-cellule, dans l'ordre des rangs.
    pub list: Vec<(u32, u32)>,
}

impl MacroMap {
    /// Calcule la correspondance d'une grille dont le granule est la macro-cellule.
    pub fn new(grid: &CellGrid) -> MacroMap {
        let g = grid.granule.max(1);
        let (gcols, grows) = (grid.cols / g, grid.rows / g);
        let mut ordinal = vec![u32::MAX; (gcols * grows) as usize];
        let mut list = Vec::with_capacity(ordinal.len());
        for gy in 0..grows {
            for gx in 0..gcols {
                if grid.pilot_at(gx * g, gy * g).is_none() {
                    ordinal[(gy * gcols + gx) as usize] = list.len() as u32;
                    list.push((gx, gy));
                }
            }
        }
        MacroMap {
            g,
            gcols,
            grows,
            ordinal,
            list,
        }
    }
}

/// Modulation Haar (P0 ou P1) avec, éventuellement, un décodage limité aux étages `≤ K`.
#[derive(Clone, Debug)]
pub struct HaarModulation {
    name: String,
    family: HaarFamily,
    max_stage: Option<u32>,
}

impl HaarModulation {
    /// `haar_p0` : un étage, B + H, V, D par macro-cellule 2 × 2.
    pub fn p0() -> HaarModulation {
        HaarModulation {
            name: "haar_p0".into(),
            family: HaarFamily::P0,
            max_stage: None,
        }
    }

    /// `haar_p1` : pyramide récursive (profondeur 2 par défaut).
    pub fn p1() -> HaarModulation {
        HaarModulation {
            name: "haar_p1".into(),
            family: HaarFamily::P1,
            max_stage: None,
        }
    }

    /// Décodeur de la même famille limité aux étages `≤ k` (`k = 0` : B seul), nommé
    /// `haar_p0_s0`, `haar_p1_s0` … `haar_p1_s3`.
    pub fn up_to(family: HaarFamily, k: u32) -> HaarModulation {
        let base = match family {
            HaarFamily::P0 => "haar_p0",
            HaarFamily::P1 => "haar_p1",
        };
        HaarModulation {
            name: format!("{base}_s{k}"),
            family,
            max_stage: Some(k),
        }
    }

    /// Paramètres d'une condition (déjà validés par `check` ; défauts sinon).
    pub fn params(&self, cond: &Condition) -> HaarParams {
        HaarParams::from_condition(cond, self.family).unwrap_or_else(|_| {
            HaarParams::defaults(match self.family {
                HaarFamily::P0 => 1,
                HaarFamily::P1 => 2,
            })
        })
    }

    /// Étage le plus fin décodé.
    pub fn decoded_depth(&self, p: &HaarParams) -> u32 {
        self.max_stage.map_or(p.depth, |k| k.min(p.depth))
    }
}

/// Enregistre `haar_p0`, `haar_p0_s0`, `haar_p1` et `haar_p1_s0` … `haar_p1_s3`.
pub fn register_all(reg: &mut ModulationRegistry) {
    reg.register(std::sync::Arc::new(HaarModulation::p0()));
    reg.register(std::sync::Arc::new(HaarModulation::up_to(
        HaarFamily::P0,
        0,
    )));
    reg.register(std::sync::Arc::new(HaarModulation::p1()));
    for k in 0..MAX_DEPTH {
        reg.register(std::sync::Arc::new(HaarModulation::up_to(
            HaarFamily::P1,
            k,
        )));
    }
}

/// Code sRGB émis estimé (continu) à partir d'une valeur caméra `y`, des centroïdes locaux
/// `cent` des niveaux de pilotes et de leurs codes émis `codes` : interpolation linéaire par
/// morceaux, extrapolation aux extrémités, bornée à [0, 255] ; niveau le plus proche si les
/// centroïdes ne sont pas croissants. L'interpolation se fait en CODE et non en luminance : la
/// réponse caméra étant elle-même voisine d'une courbe gamma, elle est presque affine en code,
/// alors qu'en luminance l'interpolation entre pilotes déformerait les détails près du noir.
#[inline]
pub fn to_code(cent: &[f32], codes: &[f32], y: f32) -> f32 {
    let n = cent.len().min(codes.len());
    if n < 2 {
        return codes.first().copied().unwrap_or(y);
    }
    if !cent[..n].windows(2).all(|w| w[1] > w[0]) {
        let mut best = 0;
        for l in 1..n {
            if (y - cent[l]).abs() < (y - cent[best]).abs() {
                best = l;
            }
        }
        return codes[best];
    }
    let seg = match cent[..n].iter().position(|&c| c > y) {
        Some(0) => 0,
        Some(i) => i - 1,
        None => n - 2,
    };
    let t = (y - cent[seg]) / (cent[seg + 1] - cent[seg]);
    (codes[seg] + t * (codes[seg + 1] - codes[seg])).clamp(0.0, 255.0)
}

/// Luminance linéaire émise (courbe sRGB nominale, continue) d'un code estimé.
#[inline]
pub fn code_to_linear_f32(code: f32) -> f32 {
    srgb_to_linear(f64::from(code) / 255.0) as f32
}

/// Analyse de Haar récursive d'une macro-cellule : `cells` = `g × g` luminances (ligne-major,
/// NaN = non observée), `out` = `4^D` coefficients `[B, étage 1 (H, V, D), étage 2 …]` (NaN si
/// une cellule du support manque).
pub fn analyze_macro(depth: u32, cells: &[f32], out: &mut [f32]) {
    let mut cur = [0f32; 256];
    let mut next = [0f32; 64];
    let g = 1usize << depth;
    cur[..g * g].copy_from_slice(&cells[..g * g]);
    for s in (1..=depth).rev() {
        let cs = 1usize << s;
        let ns = cs / 2;
        let base = 1usize << (2 * (s - 1));
        for ny in 0..ns {
            for nx in 0..ns {
                let p00 = cur[2 * ny * cs + 2 * nx];
                let p01 = cur[2 * ny * cs + 2 * nx + 1];
                let p10 = cur[(2 * ny + 1) * cs + 2 * nx];
                let p11 = cur[(2 * ny + 1) * cs + 2 * nx + 1];
                let k = base + 3 * (ny * ns + nx);
                out[k] = (p00 - p01 + p10 - p11) * 0.25;
                out[k + 1] = (p00 + p01 - p10 - p11) * 0.25;
                out[k + 2] = (p00 - p01 - p10 + p11) * 0.25;
                next[ny * ns + nx] = (p00 + p01 + p10 + p11) * 0.25;
            }
        }
        cur[..ns * ns].copy_from_slice(&next[..ns * ns]);
    }
    out[0] = cur[0];
}

impl DataModulation for HaarModulation {
    fn name(&self) -> &str {
        &self.name
    }

    fn check(&self, cond: &Condition) -> LabResult<()> {
        let p = HaarParams::from_condition(cond, self.family)?;
        p.check_quantization()
            .map_err(|e| LabError::Modulation(format!("{} : {e}", cond.label)))?;
        if cond.channels != Channels::Luma {
            return Err(LabError::Modulation(format!(
                "{} : Haar n'est défini qu'en luma",
                cond.label
            )));
        }
        if cond.level_count() < MIN_PILOT_LEVELS {
            return Err(LabError::Modulation(format!(
                "{} : Haar linéarise par les pilotes : au moins {MIN_PILOT_LEVELS} niveaux de \
                 pilotes (« levels »), 8 recommandés",
                cond.label
            )));
        }
        if !cond.level_set().is_strictly_increasing() {
            return Err(LabError::Modulation(format!(
                "{} : niveaux de pilotes confondus après quantification 8 bits",
                cond.label
            )));
        }
        Ok(())
    }

    fn granule(&self, cond: &Condition) -> u32 {
        self.params(cond).granule()
    }

    fn symbol_layout(&self, ctx: &ModContext<'_>) -> SymbolLayout {
        // Une cellule de données = un bit (4^D symboles par macro-cellule de 4^D cellules).
        SymbolLayout {
            count: ctx.grid.data_cells(),
            bits: 1,
        }
    }

    fn render(&self, ctx: &ModContext<'_>, symbols: &[u16], out: &mut CellPlane) {
        let p = self.params(ctx.cond);
        let map = MacroMap::new(&ctx.grid);
        let m = map.list.len();
        let d = p.depth;
        let g = p.granule() as usize;
        let per = p.symbols_per_macro();
        let lut = p.code_lut();
        let cols = ctx.grid.cols as usize;
        let gcols = map.gcols as usize;
        out.rgb
            .par_chunks_mut(cols * g)
            .enumerate()
            .for_each(|(gy, band)| {
                let mut bits = [0u8; 256];
                for gx in 0..gcols {
                    let ord = map.ordinal[gy * gcols + gx];
                    if ord == u32::MAX {
                        continue;
                    }
                    let ord = ord as usize;
                    let sym = |i: usize| (symbols.get(i).copied().unwrap_or(0) & 1) as u8;
                    bits[0] = sym(ord);
                    for s in 1..=d {
                        let loc = 1usize << (2 * (s - 1));
                        let ns = 3 * loc;
                        let off = m * loc + ord * ns;
                        for k in 0..ns {
                            bits[loc + k] = sym(off + k);
                        }
                    }
                    for j in 0..g {
                        let row = &mut band[j * cols + gx * g..j * cols + (gx + 1) * g];
                        for (i, px) in row.iter_mut().enumerate() {
                            let c = lut[p.lut_index(&bits[..per], i as u32, j as u32)];
                            *px = [c; 3];
                        }
                    }
                }
            });
    }

    fn symbol_cells(&self, ctx: &ModContext<'_>) -> Vec<u32> {
        let p = self.params(ctx.cond);
        let map = MacroMap::new(&ctx.grid);
        let g = p.granule();
        let cols = ctx.grid.cols;
        let mut v = Vec::with_capacity(map.list.len() * p.symbols_per_macro());
        for &(gx, gy) in &map.list {
            v.push((gy * g + g / 2) * cols + gx * g + g / 2);
        }
        for s in 1..=p.depth {
            let ns = 1u32 << (s - 1);
            let size = g / ns;
            for &(gx, gy) in &map.list {
                for ny in 0..ns {
                    for nx in 0..ns {
                        let cell =
                            (gy * g + ny * size + size / 2) * cols + gx * g + nx * size + size / 2;
                        v.extend([cell; 3]);
                    }
                }
            }
        }
        v
    }

    fn soft_range(&self, ctx: &ModContext<'_>) -> (f32, f32) {
        let p = self.params(ctx.cond);
        let half = ((p.b_levels[1] - p.b_levels[0]) / 2.0) as f32;
        (-2.0 * half, 2.0 * half)
    }

    fn symbol_classes(&self, ctx: &ModContext<'_>) -> Vec<SymbolClass> {
        let p = self.params(ctx.cond);
        let m = ctx.grid.data_cells() / p.symbols_per_macro();
        let half = ((p.b_levels[1] - p.b_levels[0]) / 2.0) as f32;
        let g = p.granule();
        let mut v = vec![SymbolClass {
            name: "B".into(),
            start: 0,
            end: m,
            soft_range: (-2.0 * half, 2.0 * half),
            nominal_amplitude: Some(half),
            feature_cells: g,
        }];
        for s in 1..=p.depth {
            let a = p.amplitudes[(s - 1) as usize] as f32;
            let loc = 1usize << (2 * (s - 1));
            v.push(SymbolClass {
                name: format!("E{s}"),
                start: m * loc,
                end: m * 4 * loc,
                soft_range: (-4.0 * a, 4.0 * a),
                nominal_amplitude: Some(a),
                feature_cells: g >> s,
            });
        }
        v
    }

    fn demodulate(
        &self,
        ctx: &ModContext<'_>,
        obs: &CellObs<'_>,
        eq: &Equalizer,
        out: &mut Vec<Decision>,
    ) {
        let p = self.params(ctx.cond);
        let grid = ctx.grid;
        let map = MacroMap::new(&grid);
        let m = map.list.len();
        let d = p.depth;
        let g = p.granule() as usize;
        let per = p.symbols_per_macro();
        let cols = grid.cols as usize;
        out.clear();
        out.resize(m * per, Decision::default());
        // 1. Linéarisation locale par les centroïdes des pilotes : valeur caméra → code émis
        //    (interpolation entre centroïdes locaux) → luminance linéaire nominale.
        let level_codes: Vec<f32> = ctx.levels.codes.iter().map(|&c| f32::from(c)).collect();
        let nl = level_codes.len().min(eq.levels());
        let mut lin = vec![f32::NAN; grid.cells()];
        lin.par_chunks_mut(cols).enumerate().for_each(|(cy, row)| {
            let mut cent = vec![0f32; eq.levels()];
            for (cx, l) in row.iter_mut().enumerate() {
                let cell = cy * cols + cx;
                if !obs.valid.get(cell).copied().unwrap_or(false) {
                    continue;
                }
                eq.centroids(0, cx as u32, cy as u32, &mut cent);
                let code = to_code(&cent[..nl], &level_codes[..nl], obs.values[cell * obs.nch]);
                *l = code_to_linear_f32(code);
            }
        });
        // 2. Analyse de Haar de chaque macro-cellule (rangement macro-majeur).
        let mut coef = vec![f32::NAN; m * per];
        coef.par_chunks_mut(per)
            .zip(map.list.par_iter())
            .for_each(|(dst, &(gx, gy))| {
                let mut cells = [f32::NAN; 256];
                let (x0, y0) = (gx as usize * g, gy as usize * g);
                for j in 0..g {
                    let src = &lin[(y0 + j) * cols + x0..(y0 + j) * cols + x0 + g];
                    cells[j * g..(j + 1) * g].copy_from_slice(src);
                }
                analyze_macro(d, &cells, dst);
            });
        // 3. Seuil de B : deux classes (aveugle), repli au milieu nominal.
        let bvals: Vec<f32> = coef
            .iter()
            .step_by(per)
            .copied()
            .filter(|v| v.is_finite())
            .collect();
        let nominal = ((p.b_levels[0] + p.b_levels[1]) / 2.0) as f32;
        let span = (p.b_levels[1] - p.b_levels[0]) as f32;
        let thr = if bvals.len() >= 8 {
            let (t, lo, hi) = two_means(&bvals);
            if hi - lo >= 0.25 * span {
                t
            } else {
                nominal
            }
        } else {
            nominal
        };
        // 4. Décisions et sorties souples, ordre étage majeur.
        let (bpart, rest) = out.split_at_mut(m);
        bpart.par_iter_mut().enumerate().for_each(|(ord, dc)| {
            let b = coef[ord * per];
            if b.is_finite() {
                *dc = Decision {
                    symbol: u16::from(b > thr),
                    soft: b - thr,
                    valid: true,
                };
            }
        });
        let top = self.decoded_depth(&p);
        let mut rest = rest;
        for s in 1..=d {
            let loc = 1usize << (2 * (s - 1));
            let ns = 3 * loc;
            let (stage, tail) = rest.split_at_mut(m * ns);
            rest = tail;
            if s > top {
                continue;
            }
            stage.par_chunks_mut(ns).enumerate().for_each(|(ord, dst)| {
                let src = &coef[ord * per + loc..ord * per + loc + ns];
                for (dc, &c) in dst.iter_mut().zip(src) {
                    if c.is_finite() {
                        *dc = Decision {
                            symbol: u16::from(c > 0.0),
                            soft: c,
                            valid: true,
                        };
                    }
                }
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::campaign::Campaign;
    use crate::equalize::{EqMode, PilotObs};
    use crate::render::FrameRenderer;

    fn cond(modulation: &str, params: &str) -> Condition {
        let text = format!(
            r#"{{"format":"vqlab-campaign-1","name":"h","seed":1,"conditions":[
              {{"label":"x","modulation":"{modulation}","cell_px":1,"levels":8,"level_space":"linear",
                "hold":1,"duration_s":0.02,"params":{params}}}]}}"#
        );
        Campaign::from_json(&text).unwrap().conditions[0].clone()
    }

    /// Bits locaux d'une macro-cellule de profondeur 2 à partir de 16 bits d'état : B, H1, V1,
    /// D1, puis pour chaque quadrant q (0..4) H2, V2, D2.
    fn local_bits(state: u32) -> [u8; 16] {
        let mut b = [0u8; 16];
        for (k, x) in b.iter_mut().enumerate() {
            *x = ((state >> k) & 1) as u8;
        }
        b
    }

    #[test]
    fn quantization_check_rejects_unresolvable_amplitudes() {
        // Relecture : P0 avec a = 0,0008 et D = 2 avec a2 = 0,0005 étaient acceptés alors que
        // la synthèse quantifiée 8 bits ne porte plus le bit (erreurs sans aucun canal).
        let ok = HaarParams::defaults(2).check_quantization();
        assert!(ok.is_ok(), "{ok:?}");
        for depth in [1, 3] {
            assert!(HaarParams::defaults(depth).check_quantization().is_ok());
        }
        let mut p0 = HaarParams::defaults(1);
        p0.amplitudes = vec![0.0008];
        assert!(p0.validate().is_ok());
        assert!(p0.check_quantization().is_err());
        let mut p2 = HaarParams::defaults(2);
        p2.amplitudes = vec![0.055, 0.0005];
        assert!(p2.validate().is_ok());
        assert!(p2.check_quantization().is_err());
        // Refus au contrôle de campagne.
        let cond: Condition = serde_json::from_str(
            r#"{"label":"p0-faible","modulation":"haar_p0","levels":8,"level_space":"linear",
                "cell_px":2,"hold":4,"duration_s":0.1,"params":{"amplitudes":[0.0008]}}"#,
        )
        .unwrap();
        assert!(HaarModulation::p0().check(&cond).is_err());
    }

    #[test]
    fn matches_vq_phy_p0_and_p1() {
        // Profondeur 1 : P0 (DOSSIER §4.2), 16 états.
        let p0 = HaarParams::defaults(1);
        for state in 0u32..16 {
            let bits = [
                state & 1,
                (state >> 1) & 1,
                (state >> 2) & 1,
                (state >> 3) & 1,
            ]
            .map(|b| b as u8);
            let phy = vq_phy::haar::p0_cell(bits.map(|b| Some(b == 1)));
            for c in 0..4u32 {
                let (i, j) = (c & 1, c >> 1);
                let v = p0.lut_linear(p0.lut_index(&bits, i, j));
                assert!((v * 1000.0 - f64::from(phy[c as usize])).abs() < 1e-9);
            }
        }
        // Profondeur 2 : P1-Turbo (§4.5), 65 536 états, comparaison pixel à pixel.
        let p1 = HaarParams::defaults(2);
        for state in 0u32..65536 {
            let bits = local_bits(state);
            let parents = vq_phy::haar::p0_cell([0, 1, 2, 3].map(|k| Some(bits[k] == 1)));
            for q in 0..4usize {
                let fine = [0, 1, 2].map(|o| Some(bits[4 + 3 * q + o] == 1));
                let children = vq_phy::haar::p1_children(parents[q], fine);
                for (c, &want) in children.iter().enumerate() {
                    // Pixel (X, Y) : quadrant q = 2·(Y/2) + X/2, enfant c = 2·(Y%2) + X%2.
                    let x = 2 * (q as u32 & 1) + (c as u32 & 1);
                    let y = 2 * (q as u32 >> 1) + (c as u32 >> 1);
                    let v = p1.lut_linear(p1.lut_index(&bits, x, y));
                    assert!(
                        (v * 1000.0 - f64::from(want)).abs() < 1e-9,
                        "état {state:#x} pixel ({x},{y}) : {v} ≠ {want}"
                    );
                }
            }
        }
    }

    #[test]
    fn analysis_inverts_synthesis_for_every_depth() {
        let mut rng = 0x1234_5678_9ABC_DEF0u64;
        for depth in 1..=MAX_DEPTH {
            let p = HaarParams::defaults(depth);
            let g = p.granule();
            let per = p.symbols_per_macro();
            for _ in 0..200 {
                let mut bits = vec![0u8; per];
                for b in bits.iter_mut() {
                    rng = crate::prng::mix64(rng.wrapping_add(crate::prng::GAMMA));
                    *b = (rng & 1) as u8;
                }
                let cells: Vec<f32> = (0..g * g)
                    .map(|k| p.lut_linear(p.lut_index(&bits, k % g, k / g)) as f32)
                    .collect();
                let mut out = vec![0f32; per];
                analyze_macro(depth, &cells, &mut out);
                assert!((out[0] as f64 - p.b_levels[usize::from(bits[0])]).abs() < 1e-5);
                for s in 1..=depth {
                    let a = p.amplitudes[(s - 1) as usize] as f32;
                    let loc = 1usize << (2 * (s - 1));
                    for k in loc..4 * loc {
                        let want = if bits[k] == 1 { a } else { -a };
                        assert!((out[k] - want).abs() < 1e-5, "D={depth} s={s} k={k}");
                    }
                }
            }
        }
    }

    #[test]
    fn parameters_are_validated() {
        assert!(HaarParams::from_condition(&cond("haar_p1", "null"), HaarFamily::P1).is_ok());
        assert_eq!(
            HaarParams::from_condition(&cond("haar_p1", r#"{"depth":3}"#), HaarFamily::P1)
                .unwrap()
                .amplitudes,
            vec![0.055, 0.025, 0.0125]
        );
        for bad in [
            r#"{"depth":5}"#,
            r#"{"depth":2,"amplitudes":[0.1]}"#,
            r#"{"amplitudes":[0.1,0.1]}"#,
            r#"{"b_levels":[0.6,0.4]}"#,
            r#"{"bogus":1}"#,
        ] {
            assert!(
                HaarParams::from_condition(&cond("haar_p1", bad), HaarFamily::P1).is_err(),
                "{bad} accepté"
            );
        }
        assert!(
            HaarParams::from_condition(&cond("haar_p0", r#"{"depth":2}"#), HaarFamily::P0).is_err()
        );
    }

    /// Rend un état, observe chaque cellule sans canal (valeur caméra = code émis), ajuste
    /// l'égaliseur sur les pilotes exacts et démodule : 0 erreur à chaque étage, signe des
    /// sorties souples = décision, amplitude souple = amplitude émise à la quantification près.
    fn noiseless_roundtrip(depth: u32, cell_px: u32, pilot_spacing: u32) {
        let text = format!(
            r#"{{"format":"vqlab-campaign-1","name":"h","seed":9,"conditions":[
              {{"label":"x","modulation":"haar_p1","cell_px":{cell_px},"levels":8,"level_space":"linear",
                "pilot_spacing":{pilot_spacing},"hold":1,"duration_s":0.05,"params":{{"depth":{depth}}}}}]}}"#
        );
        let camp = Campaign::from_json(&text).unwrap();
        let mut reg = ModulationRegistry::empty();
        register_all(&mut reg);
        let r = FrameRenderer::new(&camp, &reg, 960, 600, 60.0).unwrap();
        let ctx = r.mod_context(0);
        let modu = HaarModulation::p1();
        let truth = r.symbols(0, 1);
        let plane = r.cell_plane(0, 1);
        let values: Vec<f32> = plane.rgb.iter().map(|c| f32::from(c[0])).collect();
        let valid = vec![true; values.len()];
        let grid = ctx.grid;
        let mut pilots = Vec::new();
        for idx in 0..grid.pilot_count() as u32 {
            let (ox, oy) = grid.pilot_origin(idx);
            let l = r.pilot_level(0, 1, idx, 0);
            pilots.push(PilotObs {
                cx: ox,
                cy: oy,
                ch: 0,
                level: l,
                value: f32::from(ctx.levels.codes[usize::from(l)]),
            });
        }
        let eq = Equalizer::fit(&grid, 1, ctx.levels.len(), &pilots, None, EqMode::Local);
        let mut dec = Vec::new();
        modu.demodulate(
            &ctx,
            &CellObs {
                values: &values,
                nch: 1,
                valid: &valid,
            },
            &eq,
            &mut dec,
        );
        assert_eq!(dec.len(), truth.len());
        let classes = modu.symbol_classes(&ctx);
        assert_eq!(classes.len(), depth as usize + 1);
        assert_eq!(classes.last().unwrap().end, truth.len());
        for c in &classes {
            let a = c.nominal_amplitude.unwrap();
            for i in c.start..c.end {
                let d = dec[i];
                assert!(d.valid);
                assert_eq!(
                    d.symbol, truth[i],
                    "D={depth} c={cell_px} {} symbole {i}",
                    c.name
                );
                assert_eq!(d.soft > 0.0, d.symbol == 1);
                // Quantification 8 bits sRGB : ±0,5 code ≈ ±0,0035 en linéaire au pire.
                assert!(
                    (d.soft.abs() - a).abs() < 0.35 * a + 0.004,
                    "{} : |souple| {} pour {a}",
                    c.name,
                    d.soft.abs()
                );
            }
        }
        // Décodeur limité à l'étage 1 : étages plus fins non observés, décisions identiques.
        let coarse = HaarModulation::up_to(HaarFamily::P1, 1);
        let mut dc = Vec::new();
        coarse.demodulate(
            &ctx,
            &CellObs {
                values: &values,
                nch: 1,
                valid: &valid,
            },
            &eq,
            &mut dc,
        );
        let cut = classes[1].end;
        assert!(dc[..cut].iter().zip(&dec[..cut]).all(|(a, b)| a == b));
        assert!(dc[cut..].iter().all(|d| !d.valid));
    }

    #[test]
    fn noiseless_roundtrip_every_depth() {
        for (depth, cell, ps) in [
            (1, 1, 8),
            (1, 3, 4),
            (2, 1, 8),
            (2, 2, 6),
            (3, 1, 4),
            (3, 2, 3),
            (4, 1, 2),
        ] {
            noiseless_roundtrip(depth, cell, ps);
        }
    }

    #[test]
    fn symbol_cells_follow_stage_major_order() {
        let c = cond("haar_p1", r#"{"depth":2}"#);
        let mut camp = Campaign::from_json(
            r#"{"format":"vqlab-campaign-1","name":"h","seed":1,"conditions":[
              {"label":"x","modulation":"binary","hold":1,"duration_s":0.02}]}"#,
        )
        .unwrap();
        camp.conditions[0] = c;
        let mut reg = ModulationRegistry::empty();
        register_all(&mut reg);
        let r = FrameRenderer::new(&camp, &reg, 960, 600, 60.0).unwrap();
        let ctx = r.mod_context(0);
        let m = HaarModulation::p1();
        let cells = m.symbol_cells(&ctx);
        assert_eq!(cells.len(), m.symbol_layout(&ctx).count);
        let map = MacroMap::new(&ctx.grid);
        // B de la macro 0 : centre de son granule.
        let (gx, gy) = map.list[0];
        assert_eq!(cells[0], (gy * 4 + 2) * ctx.grid.cols + gx * 4 + 2);
        assert!(cells.iter().all(|&c| ctx
            .grid
            .pilot_at(c % ctx.grid.cols, c / ctx.grid.cols)
            .is_none()));
    }
}
