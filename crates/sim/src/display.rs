//! Modèle d'écran : cadence fixe, conversion en lumière émise, temps de réponse des pixels,
//! présentations manquées (vsync raté côté émetteur).

use std::borrow::Cow;
use std::collections::HashMap;

use rayon::prelude::*;
use serde::{Deserialize, Serialize};

use crate::error::{check_prob, check_range, SimError};
use crate::image::LinearImage;
use crate::rng::{derive_key, positioned_rng, uniform01, DOMAIN_DISPLAY};
use crate::tone::{Quantizer, TransferCurve};

/// Source des présentations de l'émetteur.
///
/// La présentation `index` est l'image que l'émetteur veut afficher pendant le rafraîchissement
/// numéro `index`, qui commence à `t_start_s` (temps de simulation). Le contenu est la lumière
/// linéaire VOULUE (0..1) ; la conversion par l'écran est faite par [`DisplayModel`].
/// Les deux arguments sont fournis pour accepter aussi bien une source indexée qu'une source
/// fonction du temps (contrat `Fn(f64) -> Canvas` de l'architecture).
pub trait ScreenSource {
    /// Dimensions (largeur, hauteur) en pixels écran, identiques pour toutes les présentations.
    fn dimensions(&self) -> (u32, u32);
    /// Image de la présentation `index`.
    fn presentation(&self, index: i64, t_start_s: f64) -> Cow<'_, LinearImage>;
}

/// Écran affichant toujours la même image.
#[derive(Clone, Debug)]
pub struct StaticScreen(pub LinearImage);

impl ScreenSource for StaticScreen {
    fn dimensions(&self) -> (u32, u32) {
        (self.0.width, self.0.height)
    }
    fn presentation(&self, _index: i64, _t: f64) -> Cow<'_, LinearImage> {
        Cow::Borrowed(&self.0)
    }
}

/// Comportement d'une [`FrameSequence`] hors de ses bornes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SequenceEnd {
    /// Rejoue la séquence en boucle (carrousel).
    Loop,
    /// Garde la première image avant 0 et la dernière après la fin.
    Hold,
}

/// Séquence finie de présentations.
#[derive(Clone, Debug)]
pub struct FrameSequence {
    frames: Vec<LinearImage>,
    end: SequenceEnd,
}

impl FrameSequence {
    /// Vérifie que la séquence est non vide et de dimensions homogènes.
    pub fn new(frames: Vec<LinearImage>, end: SequenceEnd) -> Result<Self, SimError> {
        let first = frames
            .first()
            .ok_or_else(|| SimError::InvalidParam("séquence vide".into()))?;
        for f in &frames {
            f.validate()?;
            if (f.width, f.height) != (first.width, first.height) {
                return Err(SimError::ImageSize(
                    "séquence de dimensions hétérogènes".into(),
                ));
            }
        }
        Ok(FrameSequence { frames, end })
    }

    pub fn len(&self) -> usize {
        self.frames.len()
    }

    pub fn is_empty(&self) -> bool {
        self.frames.is_empty()
    }

    fn slot(&self, index: i64) -> usize {
        let n = self.frames.len() as i64;
        let i = match self.end {
            SequenceEnd::Loop => index.rem_euclid(n),
            SequenceEnd::Hold => index.clamp(0, n - 1),
        };
        i as usize
    }
}

impl ScreenSource for FrameSequence {
    fn dimensions(&self) -> (u32, u32) {
        (self.frames[0].width, self.frames[0].height)
    }
    fn presentation(&self, index: i64, _t: f64) -> Cow<'_, LinearImage> {
        Cow::Borrowed(&self.frames[self.slot(index)])
    }
}

/// Source définie par une fonction `(index, t_start_s) -> image` (rendu à la volée par un
/// modulateur, par exemple).
pub struct FnScreen<F> {
    width: u32,
    height: u32,
    f: F,
}

impl<F: Fn(i64, f64) -> LinearImage> FnScreen<F> {
    pub fn new(width: u32, height: u32, f: F) -> Self {
        FnScreen { width, height, f }
    }
}

impl<F: Fn(i64, f64) -> LinearImage> ScreenSource for FnScreen<F> {
    fn dimensions(&self) -> (u32, u32) {
        (self.width, self.height)
    }
    fn presentation(&self, index: i64, t: f64) -> Cow<'_, LinearImage> {
        Cow::Owned((self.f)(index, t))
    }
}

/// Ordre des sous-pixels d'une dalle à bandes verticales, de gauche à droite.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SubpixelOrder {
    Rgb,
    Bgr,
}

/// Structure physique d'un pixel d'écran : trois sous-pixels en bandes verticales (R, V, B)
/// d'un tiers de pixel de large chacun, séparés par une matrice noire.
///
/// Chaque sous-pixel n'émet que sur la fraction centrée `fill_x` de sa largeur et `fill_y` de la
/// hauteur du pixel (surface émissive = `fill_x * fill_y`). La densité d'émission est relevée en
/// conséquence : la luminance moyenne sur un pixel complet, pour chaque couleur, reste la
/// luminance émise du pixel. Le contenu étant en niveaux de gris, les trois sous-pixels émettent
/// la même luminance ; c'est le capteur (sensibilités R, V, B, mosaïque de Bayer) qui les
/// distingue. Cette structure, échantillonnée sans filtre passe-bas optique, produit le moiré.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SubpixelLayout {
    pub order: SubpixelOrder,
    /// Fraction émissive de la largeur d'un sous-pixel, dans `]0, 1]`.
    pub fill_x: f64,
    /// Fraction émissive de la hauteur du pixel, dans `]0, 1]`.
    pub fill_y: f64,
}

impl SubpixelLayout {
    pub fn validate(&self) -> Result<(), SimError> {
        check_range("display.subpixels.fill_x", self.fill_x, 0.01, 1.0)?;
        check_range("display.subpixels.fill_y", self.fill_y, 0.01, 1.0)
    }

    /// Bande émissive `[début, fin]` de la couleur `c` (0 = R, 1 = V, 2 = B), en fraction de
    /// pixel à partir du bord gauche.
    pub fn stripe(&self, c: usize) -> (f64, f64) {
        let slot = match self.order {
            SubpixelOrder::Rgb => c,
            SubpixelOrder::Bgr => 2 - c.min(2),
        } as f64;
        let start = (slot + 0.5 * (1.0 - self.fill_x)) / 3.0;
        (start, start + self.fill_x / 3.0)
    }

    /// Bande émissive verticale `[début, fin]`, en fraction de pixel à partir du bord haut.
    pub fn rows(&self) -> (f64, f64) {
        (0.5 * (1.0 - self.fill_y), 0.5 * (1.0 + self.fill_y))
    }
}

/// Modulation de largeur d'impulsion du rétroéclairage (LCD) ou de l'émission (OLED) :
/// l'écran est allumé pendant la fraction `duty` de chaque période, éteint le reste du temps.
///
/// `depth` règle la part modulée : l'émission instantanée vaut `1 - depth + depth / duty`
/// pendant la phase allumée et `1 - depth` pendant la phase éteinte (luminance moyenne
/// conservée). Combinée au rolling shutter, une exposition courte non multiple de la période
/// produit des bandes horizontales.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PwmParams {
    /// Fréquence de modulation (Hz).
    pub freq_hz: f64,
    /// Rapport cyclique de la phase allumée, dans `]0, 1]`.
    pub duty: f64,
    /// Profondeur de modulation dans `[0, 1]` (1 = extinction complète).
    pub depth: f64,
    /// Instant de début d'une phase allumée (s).
    pub phase_s: f64,
}

impl PwmParams {
    pub fn validate(&self) -> Result<(), SimError> {
        check_range("display.pwm.freq_hz", self.freq_hz, 1.0, 100_000.0)?;
        check_range("display.pwm.duty", self.duty, 0.001, 1.0)?;
        check_range("display.pwm.depth", self.depth, 0.0, 1.0)?;
        check_range("display.pwm.phase_s", self.phase_s, -1e6, 1e6)
    }

    /// Facteurs d'émission (allumé, éteint).
    fn levels(&self) -> (f64, f64) {
        (1.0 - self.depth + self.depth / self.duty, 1.0 - self.depth)
    }

    /// Facteur d'émission à l'instant `t`.
    fn level_at(&self, t: f64) -> f64 {
        let x = ((t - self.phase_s) * self.freq_hz).rem_euclid(1.0);
        let (on, off) = self.levels();
        if x < self.duty {
            on
        } else {
            off
        }
    }

    /// Découpe `[lo, hi]` en intervalles de facteur constant : appelle `f(a, b, facteur)`.
    fn for_each_segment(&self, lo: f64, hi: f64, mut f: impl FnMut(f64, f64, f64)) {
        let period = 1.0 / self.freq_hz;
        let (on, off) = self.levels();
        let mut k = ((lo - self.phase_s) / period).floor();
        loop {
            let start = self.phase_s + k * period;
            if start >= hi {
                break;
            }
            let mid = start + self.duty * period;
            let end = start + period;
            for (a, b, lvl) in [(start, mid, on), (mid, end, off)] {
                let (a, b) = (a.max(lo), b.min(hi));
                if b > a {
                    f(a, b, lvl);
                }
            }
            k += 1.0;
        }
    }
}

/// Paramètres de l'écran émetteur.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DisplayParams {
    /// Cadence de rafraîchissement (Hz).
    pub refresh_hz: f64,
    /// Instant de début de la présentation 0 (s) : phase quelconque vis-à-vis de la caméra.
    pub phase_s: f64,
    /// Constante de temps de la réponse exponentielle des pixels (s) ; 0 = transition immédiate.
    pub response_time_s: f64,
    /// Encodage appliqué par l'émetteur (lumière voulue -> code), normalement sRGB.
    pub tx_encoding: TransferCurve,
    /// Quantifie le code émis sur 8 bits (cas réel d'un framebuffer 8 bits).
    pub quantize_8bit: bool,
    /// Décodage réel du panneau (code -> lumière) ; un écart avec `tx_encoding` modélise un
    /// gamma d'écran non conforme.
    pub panel_curve: TransferCurve,
    /// Luminance relative du blanc (1.0 = pleine échelle du capteur à gain 1).
    pub peak: f64,
    /// Luminance relative du noir (fuite de rétroéclairage).
    pub black: f64,
    /// Probabilité qu'un rafraîchissement remontre l'image précédente (vsync manqué) ;
    /// la présentation remplacée est alors perdue pour la caméra.
    pub repeat_prob: f64,
    /// Structure de sous-pixels ; `None` = pixels émissifs pleins et uniformes (modèle idéal,
    /// sans moiré possible). Absent du JSON = `None`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subpixels: Option<SubpixelLayout>,
    /// Modulation PWM de l'émission ; `None` = émission continue. Absent du JSON = `None`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pwm: Option<PwmParams>,
}

impl DisplayParams {
    /// Écran parfait 60 Hz : lumière émise = lumière voulue.
    pub fn ideal() -> Self {
        DisplayParams {
            refresh_hz: 60.0,
            phase_s: 0.0,
            response_time_s: 0.0,
            tx_encoding: TransferCurve::Linear,
            quantize_8bit: false,
            panel_curve: TransferCurve::Linear,
            peak: 1.0,
            black: 0.0,
            repeat_prob: 0.0,
            subpixels: None,
            pwm: None,
        }
    }

    pub fn validate(&self) -> Result<(), SimError> {
        check_range("display.refresh_hz", self.refresh_hz, 1.0, 1000.0)?;
        check_range("display.phase_s", self.phase_s, -1e6, 1e6)?;
        check_range("display.response_time_s", self.response_time_s, 0.0, 0.1)?;
        self.tx_encoding.validate()?;
        self.panel_curve.validate()?;
        check_range("display.peak", self.peak, 0.0, 100.0)?;
        check_range("display.black", self.black, 0.0, 100.0)?;
        if self.black > self.peak {
            return Err(SimError::InvalidParam(
                "display.black > display.peak".into(),
            ));
        }
        check_prob("display.repeat_prob", self.repeat_prob)?;
        if self.repeat_prob >= 1.0 {
            return Err(SimError::InvalidParam(
                "display.repeat_prob doit être < 1".into(),
            ));
        }
        if let Some(s) = &self.subpixels {
            s.validate()?;
        }
        if let Some(p) = &self.pwm {
            p.validate()?;
        }
        Ok(())
    }
}

/// Nombre maximal de rafraîchissements remontés en arrière pour un vsync manqué.
const MAX_REPEAT_CHAIN: usize = 64;
/// Poids temporels négligés (puis renormalisés) pour limiter le nombre de présentations à rendre.
const MIN_WEIGHT: f64 = 1e-4;

/// Écran instancié : paramètres validés et tables précalculées.
#[derive(Clone, Debug)]
pub struct DisplayModel {
    params: DisplayParams,
    key: [u8; 32],
    period: f64,
    /// `coefs[j-1]` : part de la présentation `s-j` dans l'état des pixels au début de `s`.
    coefs: Vec<f64>,
    quant: Option<(Quantizer, Box<[f32; 256]>)>,
}

impl DisplayModel {
    pub fn new(params: DisplayParams, seed: u64) -> Result<Self, SimError> {
        params.validate()?;
        let period = 1.0 / params.refresh_hz;
        let tau = params.response_time_s;
        // Sous réponse exponentielle, l'état au début de s est sum_j (1-rho) rho^(j-1) C_{s-j} :
        // on tronque quand la queue devient négligeable et on reporte le reste sur le dernier terme
        // pour que les poids somment exactement à 1 (conservation de la moyenne lumineuse).
        let rho = if tau > 0.0 {
            (-period / tau).exp()
        } else {
            0.0
        };
        let mut coefs = Vec::new();
        let mut tail = 1.0f64;
        while coefs.len() < 32 {
            if tail * rho < 1e-5 || rho == 0.0 {
                coefs.push(tail);
                break;
            }
            coefs.push(tail * (1.0 - rho));
            tail *= rho;
        }
        let quant = if params.quantize_8bit {
            let q = Quantizer::for_curve(&params.tx_encoding);
            let mut lut = Box::new([0f32; 256]);
            for (c, v) in lut.iter_mut().enumerate() {
                let light = params.panel_curve.decode(c as f64 / 255.0);
                *v = (params.black + (params.peak - params.black) * light) as f32;
            }
            Some((q, lut))
        } else {
            None
        };
        Ok(DisplayModel {
            key: derive_key(seed, DOMAIN_DISPLAY),
            period,
            coefs,
            quant,
            params,
        })
    }

    pub fn params(&self) -> &DisplayParams {
        &self.params
    }

    /// Rafraîchissement en cours à l'instant `t`.
    pub fn slot_at(&self, t_s: f64) -> i64 {
        ((t_s - self.params.phase_s) * self.params.refresh_hz).floor() as i64
    }

    /// Instant de début du rafraîchissement `slot`.
    pub fn slot_start(&self, slot: i64) -> f64 {
        self.params.phase_s + slot as f64 * self.period
    }

    fn repeated(&self, slot: i64) -> bool {
        if self.params.repeat_prob <= 0.0 {
            return false;
        }
        // Accès direct par numéro de rafraîchissement : le tirage ne dépend pas de l'ordre
        // dans lequel les captures interrogent l'écran.
        let mut rng = positioned_rng(&self.key, 0, (slot as u64 as u128) * 4);
        uniform01(&mut rng) < self.params.repeat_prob
    }

    /// Présentation réellement affichée pendant le rafraîchissement `slot`.
    pub fn content_of_slot(&self, slot: i64) -> i64 {
        let mut s = slot;
        for _ in 0..MAX_REPEAT_CHAIN {
            if !self.repeated(s) {
                return s;
            }
            s = s.saturating_sub(1);
        }
        s
    }

    /// Image affichée à l'instant `t` : (index de présentation, contenu voulu).
    pub fn frame_at<'a>(
        &self,
        source: &'a dyn ScreenSource,
        t_s: f64,
    ) -> (i64, Cow<'a, LinearImage>) {
        let c = self.content_of_slot(self.slot_at(t_s));
        (c, source.presentation(c, self.slot_start(c)))
    }

    /// Lumière émise par l'écran pour un contenu voulu (avant toute dynamique temporelle).
    pub fn emitted(&self, img: &LinearImage) -> Result<Vec<f32>, SimError> {
        img.validate()?;
        let p = &self.params;
        let (black, span) = (p.black as f32, (p.peak - p.black) as f32);
        let mut out = vec![0f32; img.data.len()];
        let linear = matches!(p.tx_encoding, TransferCurve::Linear)
            && matches!(p.panel_curve, TransferCurve::Linear);
        out.par_chunks_mut(4096)
            .zip(img.data.par_chunks(4096))
            .for_each(|(o, i)| {
                for (o, &v) in o.iter_mut().zip(i) {
                    *o = match &self.quant {
                        Some((q, lut)) => lut[q.code(v) as usize],
                        None if linear => {
                            black + span * if v.is_nan() { 0.0 } else { v.clamp(0.0, 1.0) }
                        }
                        None => {
                            let c = p.tx_encoding.encode(v as f64);
                            black + span * p.panel_curve.decode(c) as f32
                        }
                    };
                }
            });
        Ok(out)
    }

    /// Poids temporels de l'intégrale d'exposition sur `[a, a + exposure]` : la lumière moyenne
    /// reçue vaut `sum_k w_k * Emis(présentation k)`. Sans PWM, `sum_k w_k = 1` ; avec PWM, la
    /// somme est le facteur d'émission moyen sur la fenêtre (1 en moyenne sur une période).
    ///
    /// Pendant le rafraîchissement s (début t_s), un pixel suit
    /// `v(t) = C_s + (v(t_s) - C_s) exp(-(t - t_s)/tau)` ; l'intégrale sur `[lo, hi]` vaut
    /// `C_s (hi - lo - m) + v(t_s) m` avec `m = tau (exp(-(lo-t_s)/tau) - exp(-(hi-t_s)/tau))`.
    /// Le PWM multiplie l'émission instantanée par un facteur constant par morceaux : la fenêtre
    /// est découpée à chaque front et chaque morceau est pondéré par son facteur.
    /// `memo` met en cache la correspondance rafraîchissement -> présentation entre lignes.
    pub fn exposure_weights(
        &self,
        a: f64,
        exposure: f64,
        memo: &mut HashMap<i64, i64>,
    ) -> Vec<(i64, f64)> {
        let tau = self.params.response_time_s;
        let pwm = self.params.pwm.as_ref();
        let mut by_slot: Vec<(i64, f64)> = Vec::new();
        let push_with_history = |slot: i64, own: f64, m: f64, out: &mut Vec<(i64, f64)>| {
            out.push((slot, own));
            if m != 0.0 {
                for (j, c) in self.coefs.iter().enumerate() {
                    out.push((slot - 1 - j as i64, m * c));
                }
            }
        };
        // Part de l'état initial du rafraîchissement (début ts) dans l'intégrale sur [lo, hi].
        let decay = |ts: f64, lo: f64, hi: f64| {
            if tau > 0.0 {
                tau * ((-(lo - ts) / tau).exp() - (-(hi - ts) / tau).exp())
            } else {
                0.0
            }
        };
        if exposure <= 1e-12 {
            let s = self.slot_at(a);
            let x = (a - self.slot_start(s)).max(0.0);
            let e = if tau > 0.0 { (-x / tau).exp() } else { 0.0 };
            let lvl = pwm.map_or(1.0, |p| p.level_at(a));
            push_with_history(s, lvl * (1.0 - e), lvl * e, &mut by_slot);
        } else {
            let b = a + exposure;
            let (s0, s1) = (self.slot_at(a), self.slot_at(b));
            for s in s0..=s1 {
                let ts = self.slot_start(s);
                let lo = a.max(ts);
                let hi = b.min(self.slot_start(s + 1));
                if hi <= lo {
                    continue;
                }
                let (own, m) = match pwm {
                    None => {
                        let m = decay(ts, lo, hi);
                        (hi - lo - m, m)
                    }
                    Some(p) => {
                        let (mut own, mut hist) = (0.0, 0.0);
                        p.for_each_segment(lo, hi, |x0, x1, lvl| {
                            let m = decay(ts, x0, x1);
                            own += lvl * (x1 - x0 - m);
                            hist += lvl * m;
                        });
                        (own, hist)
                    }
                };
                push_with_history(s, own / exposure, m / exposure, &mut by_slot);
            }
        }
        let raw_total: f64 = by_slot.iter().map(|e| e.1).sum();
        // Rafraîchissement -> présentation affichée, puis fusion des doublons.
        let mut merged: Vec<(i64, f64)> = Vec::with_capacity(by_slot.len());
        for (slot, w) in by_slot {
            let c = *memo
                .entry(slot)
                .or_insert_with(|| self.content_of_slot(slot));
            match merged.iter_mut().find(|(k, _)| *k == c) {
                Some(e) => e.1 += w,
                None => merged.push((c, w)),
            }
        }
        // Les poids négligés sont reportés proportionnellement sur les autres : la somme vaut 1
        // sans PWM (exactement, comme avant), le facteur d'émission moyen de la fenêtre avec PWM.
        let target = if pwm.is_some() { raw_total } else { 1.0 };
        merged.retain(|&(_, w)| w > MIN_WEIGHT * target.max(1e-300));
        let total: f64 = merged.iter().map(|e| e.1).sum();
        if total > 0.0 {
            for e in &mut merged {
                e.1 = e.1 / total * target;
            }
        }
        merged.sort_by_key(|e| e.0);
        merged
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn weights(d: &DisplayModel, a: f64, e: f64) -> Vec<(i64, f64)> {
        d.exposure_weights(a, e, &mut HashMap::new())
    }

    #[test]
    fn box_exposure_splits_between_slots() {
        let d = DisplayModel::new(DisplayParams::ideal(), 0).unwrap();
        let t = 1.0 / 60.0;
        let w = weights(&d, t - 0.001, 0.004);
        assert_eq!(w.len(), 2);
        assert!((w[0].1 - 0.25).abs() < 1e-9 && (w[1].1 - 0.75).abs() < 1e-9);
        let w = weights(&d, 0.002, 0.0);
        assert_eq!(w, vec![(0, 1.0)]);
    }

    #[test]
    fn response_time_weights_sum_to_one_and_lag() {
        let p = DisplayParams {
            response_time_s: 0.004,
            ..DisplayParams::ideal()
        };
        let d = DisplayModel::new(p, 0).unwrap();
        let t = 1.0 / 60.0;
        // Juste après la transition, la présentation précédente domine encore.
        let w = weights(&d, t, 0.001);
        let s: f64 = w.iter().map(|e| e.1).sum();
        assert!((s - 1.0).abs() < 1e-12);
        let prev = w.iter().find(|e| e.0 == 0).map_or(0.0, |e| e.1);
        // Part de l'état initial (m / exposition) dont la présentation 0 porte (1 - rho).
        let rho = (-(1.0 / 60.0) / 0.004f64).exp();
        let expected_prev = 0.004 * (1.0 - (-0.25f64).exp()) / 0.001 * (1.0 - rho);
        assert!(
            (prev - expected_prev).abs() < 1e-3,
            "{prev} vs {expected_prev}"
        );
    }

    #[test]
    fn pwm_weights_follow_mean_emission_factor() {
        let pwm = PwmParams {
            freq_hz: 300.0,
            duty: 0.25,
            depth: 0.8,
            phase_s: 0.0004,
        };
        let p = DisplayParams {
            response_time_s: 0.002,
            pwm: Some(pwm.clone()),
            ..DisplayParams::ideal()
        };
        let d = DisplayModel::new(p.clone(), 0).unwrap();
        let sum = |w: &[(i64, f64)]| w.iter().map(|e| e.1).sum::<f64>();
        // Nombre entier de périodes : facteur moyen 1, quelle que soit la phase.
        for a in [0.0, 0.0011, 0.0157] {
            let w = weights(&d, a, 2.0 / 300.0);
            assert!((sum(&w) - 1.0).abs() < 1e-9, "{a} : {}", sum(&w));
        }
        // Fenêtre entièrement dans une phase allumée, puis éteinte.
        let (on, off) = (1.0 - 0.8 + 0.8 / 0.25, 1.0 - 0.8);
        let w = weights(&d, 0.0005, 0.0005);
        assert!((sum(&w) - on).abs() < 1e-9);
        let w = weights(&d, 0.0020, 0.0010);
        assert!((sum(&w) - off).abs() < 1e-9);
        // Échantillonnage instantané : facteur instantané.
        assert!((sum(&weights(&d, 0.0006, 0.0)) - on).abs() < 1e-9);
        // Sans PWM, mêmes poids relatifs qu'avant (somme 1, répartition par présentation).
        let plain = DisplayModel::new(
            DisplayParams {
                pwm: None,
                ..p.clone()
            },
            0,
        )
        .unwrap();
        let t = 1.0 / 60.0;
        let wp = weights(&plain, t - 0.002, 0.004);
        assert!((sum(&wp) - 1.0).abs() < 1e-12);
        // Profondeur nulle : identique au cas sans PWM.
        let flat = DisplayModel::new(
            DisplayParams {
                pwm: Some(PwmParams { depth: 0.0, ..pwm }),
                ..p
            },
            0,
        )
        .unwrap();
        let wf = weights(&flat, t - 0.002, 0.004);
        assert_eq!(wf.len(), wp.len());
        for (a, b) in wf.iter().zip(&wp) {
            assert_eq!(a.0, b.0);
            assert!((a.1 - b.1).abs() < 1e-12);
        }
    }

    #[test]
    fn repeats_replace_presentations() {
        let p = DisplayParams {
            repeat_prob: 0.3,
            ..DisplayParams::ideal()
        };
        let d = DisplayModel::new(p, 99).unwrap();
        let n = 20_000;
        let repeated = (0..n).filter(|&s| d.content_of_slot(s) != s).count();
        let rate = repeated as f64 / n as f64;
        assert!((rate - 0.3).abs() < 0.015, "{rate}");
        for s in 0..1000 {
            assert!(d.content_of_slot(s) <= s);
        }
    }

    #[test]
    fn quantized_srgb_emission() {
        let p = DisplayParams {
            tx_encoding: TransferCurve::Srgb,
            quantize_8bit: true,
            panel_curve: TransferCurve::Srgb,
            peak: 0.8,
            black: 0.01,
            ..DisplayParams::ideal()
        };
        let d = DisplayModel::new(p, 0).unwrap();
        let img = LinearImage::new(3, 1, vec![0.0, 0.5, 1.0]).unwrap();
        let e = d.emitted(&img).unwrap();
        assert!((e[0] - 0.01).abs() < 1e-6 && (e[2] - 0.8).abs() < 1e-6);
        // 0.5 linéaire -> code sRGB 188 -> 0.5029 -> 0.01 + 0.79 * 0.5029.
        let code = (255.0 * TransferCurve::Srgb.encode(0.5)).round();
        let expect = 0.01 + 0.79 * TransferCurve::Srgb.decode(code / 255.0);
        assert!((e[1] as f64 - expect).abs() < 1e-6);
    }
}
