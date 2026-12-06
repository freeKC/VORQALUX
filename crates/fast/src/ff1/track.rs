//! Suivi des marqueurs par région (ADR 0012 D6, lot L8a) : une fois au moins trois marqueurs
//! trouvés par la détection complète (quatre en général), chaque marqueur n'est plus cherché que dans une fenêtre
//! autour de sa position précédente ; repli sur la détection complète dès que le suivi n'est
//! pas sûr.
//!
//! # Fenêtre
//!
//! Fenêtre d'un marqueur = boîte de ses coins à l'image précédente, élargie de
//! [`TrackingOptions::drift_margin_px`] (dérive tolérée d'une image à l'autre) ET d'une marge
//! de CONTEXTE (blocs de seuillage local du détecteur : `r + 2` blocs, `r` = rayon de la
//! moyenne locale), puis alignée sur la grille des blocs de l'image de travail (16 pixels
//! capteur en réduction 2 × 2). Ainsi les moyennes de blocs et les seuils qui touchent le
//! marqueur sont exactement ceux de la détection complète : même composante sombre, même
//! quadrilatère, même lecture et même raffinement sous-pixel (lecture et raffinement se font
//! sur l'image pleine résolution) ; les coins rendus sont les MÊMES nombres que ceux de la
//! détection complète (vérifié par `tests/ff1_tracking.rs` et par le banc `ff1_rt markers`).
//! Seuls changent les faux candidats lointains, qui ne sont plus vus.
//!
//! # Repli sur la détection complète (jamais de verrouillage maintenu à tort)
//!
//! - aucune image précédente à trois marqueurs au moins (démarrage, perte, image noire) ;
//! - un marqueur suivi absent de sa fenêtre (après la passe permissive, comme la détection
//!   complète) ;
//! - incohérence géométrique : un marqueur suivi s'est déplacé de plus de la marge de dérive,
//!   ou son côté a changé de plus de [`TrackingOptions::max_side_change`] ;
//! - contrôle périodique : une détection complète toutes les
//!   [`TrackingOptions::control_every`] images suivies, même si tout va bien (un marqueur
//!   d'identifiant valide pourrait sinon être suivi dans une scène qui a changé autour de lui).
//!
//! Verrouillé sur trois marqueurs (le quatrième hors du capteur ou masqué : cadrage serré), le
//! suivi ne cherche pas le quatrième ; il n'est retrouvé qu'au contrôle périodique suivant (la
//! détection complète, qui fait en plus une passe permissive sur toute l'image à chaque image
//! où un marqueur manque, le retrouverait dès sa réapparition : homographie sur trois marqueurs
//! au lieu de quatre pendant au plus [`TrackingOptions::control_every`] images).
//!
//! Le suivi ne garde que des marqueurs relus et identifiés à chaque image (même lecture 6 × 6,
//! même distance de Hamming, même sélection [`super::front::select_markers`]) : il ne prédit
//! aucune position.

use vq_phy::detect::{Detector, MarkerDetection, Region};

use super::front::select_markers;
use crate::front::{Locator, Sensor};

/// Réglages du suivi des marqueurs (désactivé par défaut : détection complète à chaque image,
/// comportement des lots L3 à L6).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TrackingOptions {
    /// Suivi par région activé.
    pub enabled: bool,
    /// Dérive tolérée d'un marqueur d'une image à l'autre (pixels capteur).
    pub drift_margin_px: f64,
    /// Variation relative tolérée du côté d'un marqueur d'une image à l'autre.
    pub max_side_change: f64,
    /// Détection complète de contrôle toutes les `control_every` images suivies (0 : jamais).
    pub control_every: u32,
}

impl Default for TrackingOptions {
    fn default() -> Self {
        TrackingOptions {
            enabled: false,
            drift_margin_px: 48.0,
            max_side_change: 0.15,
            control_every: 30,
        }
    }
}

impl TrackingOptions {
    /// Réglages par défaut, suivi activé.
    pub fn enabled() -> TrackingOptions {
        TrackingOptions {
            enabled: true,
            ..TrackingOptions::default()
        }
    }
}

/// Comment les marqueurs d'une image ont été trouvés.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LocateMode {
    /// Détection complète (suivi désactivé).
    #[default]
    Full,
    /// Suivis dans leurs fenêtres.
    Tracked,
    /// Détection complète faute d'image précédente à trois marqueurs au moins.
    FullNotLocked,
    /// Détection complète de contrôle périodique.
    FullControl,
    /// Repli : un marqueur absent de sa fenêtre.
    FullLost,
    /// Repli : incohérence géométrique (déplacement ou taille).
    FullIncoherent,
}

impl LocateMode {
    /// Vrai pour toute détection complète.
    pub fn is_full(self) -> bool {
        self != LocateMode::Tracked
    }
}

/// Compteurs du suivi.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TrackingStats {
    /// Images suivies.
    pub tracked: u64,
    /// Détections complètes faute de verrouillage.
    pub full_not_locked: u64,
    /// Détections complètes de contrôle.
    pub full_control: u64,
    /// Replis : marqueur absent de sa fenêtre.
    pub full_lost: u64,
    /// Replis : incohérence géométrique.
    pub full_incoherent: u64,
    /// Contrôles périodiques dont un marqueur diffère du dernier suivi de plus de la marge.
    pub control_moved: u64,
    /// Images suivies avec trois marqueurs seulement (le quatrième hors champ ou masqué).
    pub tracked_three: u64,
}

/// Suivi des marqueurs (un par flux d'images).
pub struct MarkerTracker {
    opts: TrackingOptions,
    det: Detector,
    found: Vec<MarkerDetection>,
    prev: Option<[Option<MarkerDetection>; 4]>,
    since_full: u32,
    stats: TrackingStats,
}

/// Verrouillage : au moins trois marqueurs (homographie possible, règle du front).
fn lockable(best: &[Option<MarkerDetection>; 4]) -> Option<[Option<MarkerDetection>; 4]> {
    (best.iter().flatten().count() >= 3).then_some(*best)
}

/// Réduction 2 × 2 au-delà de cette largeur (règle de [`Locator::detect`]).
fn decimation(w: usize) -> usize {
    if w >= 2560 {
        2
    } else {
        1
    }
}

impl MarkerTracker {
    /// Suivi aux réglages `opts`.
    pub fn new(opts: TrackingOptions) -> MarkerTracker {
        MarkerTracker {
            opts,
            det: Detector::default(),
            found: Vec::new(),
            prev: None,
            since_full: 0,
            stats: TrackingStats::default(),
        }
    }

    /// Réglages.
    pub fn options(&self) -> TrackingOptions {
        self.opts
    }

    /// Compteurs depuis la création.
    pub fn stats(&self) -> TrackingStats {
        self.stats
    }

    /// Oublie la dernière position (la prochaine image passe par la détection complète).
    pub fn reset(&mut self) {
        self.prev = None;
    }

    /// Marge de contexte (pixels capteur) : `r + 2` blocs de seuillage de l'image de travail.
    fn context_margin(&self, w: usize) -> f64 {
        let cfg = self.det.config();
        let d = decimation(w) as f64;
        let b = cfg.block.max(2) as f64;
        let window_full = (cfg.window_frac * w as f64).max(24.0);
        let r = ((window_full / d / b - 1.0) / 2.0).round().max(1.0);
        (r + 2.0) * b * d
    }

    /// Fenêtre du marqueur `m` dans une image `w × h`, alignée sur la grille des blocs.
    fn window(&self, m: &MarkerDetection, w: usize, h: usize) -> Region {
        let cfg = self.det.config();
        let align = cfg.block.max(2) * decimation(w);
        let margin = self.opts.drift_margin_px.max(0.0) + self.context_margin(w);
        let (mut x0, mut y0, mut x1, mut y1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
        for c in &m.corners {
            x0 = x0.min(c.0);
            y0 = y0.min(c.1);
            x1 = x1.max(c.0);
            y1 = y1.max(c.1);
        }
        let lo = |v: f64| ((v - margin).floor().max(0.0) as usize) / align * align;
        let hi = |v: f64, n: usize| {
            (((v + margin).ceil().max(0.0) as usize).div_ceil(align) * align).min(n)
        };
        Region {
            x0: lo(x0).min(w),
            y0: lo(y0).min(h),
            x1: hi(x1, w),
            y1: hi(y1, h),
        }
    }

    /// Mêmes marqueurs présents, chacun déplacé de moins de la marge de dérive et de taille
    /// presque inchangée.
    fn coherent(
        &self,
        now: &[Option<MarkerDetection>; 4],
        prev: &[Option<MarkerDetection>; 4],
    ) -> bool {
        now.iter().zip(prev).all(|(a, b)| {
            let (a, b) = match (a, b) {
                (Some(a), Some(b)) => (a, b),
                (None, None) => return true,
                _ => return false,
            };
            let (ca, cb) = (a.center(), b.center());
            let moved = (ca.0 - cb.0).hypot(ca.1 - cb.1);
            let (sa, sb) = (a.side_px(), b.side_px());
            let change = if sb > 0.0 {
                (sa / sb - 1.0).abs()
            } else {
                f64::INFINITY
            };
            moved <= self.opts.drift_margin_px && change <= self.opts.max_side_change
        })
    }

    /// Essai de suivi : `Err(mode)` si le repli est nécessaire.
    fn try_track(
        &mut self,
        sensor: &Sensor<'_>,
        prev: &[Option<MarkerDetection>; 4],
    ) -> Result<[Option<MarkerDetection>; 4], LocateMode> {
        let view = sensor.view();
        let (w, h) = (view.width(), view.height());
        let d = decimation(w);
        self.found.clear();
        let regions: Vec<Region> = prev
            .iter()
            .flatten()
            .map(|m| self.window(m, w, h))
            .collect();
        for &reg in &regions {
            self.det.detect(&view, Some(reg), d, false, &mut self.found);
        }
        // Règle de `Locator::detect` : passe permissive quand la passe normale n'a pas trouvé
        // les quatre identifiants (ici dans les fenêtres seulement ; la détection complète la
        // fait sur toute l'image).
        let mut ids = [false; 4];
        for c in self.found.iter().filter(|c| c.id < 4) {
            ids[c.id] = true;
        }
        if ids.iter().any(|x| !x) {
            for &reg in &regions {
                self.det
                    .detect_permissive(&view, Some(reg), d, false, &mut self.found);
            }
        }
        let best = select_markers(&self.found);
        // Chaque marqueur suivi doit être retrouvé ; un identifiant non suivi qui apparaît dans
        // une fenêtre est une incohérence (repli).
        if prev
            .iter()
            .zip(&best)
            .any(|(p, b)| p.is_some() && b.is_none())
        {
            return Err(LocateMode::FullLost);
        }
        if !self.coherent(&best, prev) {
            return Err(LocateMode::FullIncoherent);
        }
        Ok(best)
    }

    /// Marqueurs de l'image (sélection FF1 de [`select_markers`]) et mode employé. `locator`
    /// fait la détection complète (la même que sans suivi).
    pub fn locate(
        &mut self,
        locator: &mut Locator,
        sensor: &Sensor<'_>,
    ) -> ([Option<MarkerDetection>; 4], LocateMode) {
        let full = |locator: &mut Locator| {
            locator.detect(sensor);
            select_markers(locator.candidates())
        };
        if !self.opts.enabled {
            return (full(locator), LocateMode::Full);
        }
        let control = self.opts.control_every > 0 && self.since_full >= self.opts.control_every;
        let mode = match self.prev {
            None => LocateMode::FullNotLocked,
            Some(_) if control => LocateMode::FullControl,
            Some(prev) => match self.try_track(sensor, &prev) {
                Ok(best) => {
                    self.since_full += 1;
                    self.prev = lockable(&best);
                    self.stats.tracked += 1;
                    if best.iter().flatten().count() == 3 {
                        self.stats.tracked_three += 1;
                    }
                    return (best, LocateMode::Tracked);
                }
                Err(m) => m,
            },
        };
        let best = full(locator);
        match mode {
            LocateMode::FullNotLocked => self.stats.full_not_locked += 1,
            LocateMode::FullControl => {
                self.stats.full_control += 1;
                if let (Some(p), Some(n)) = (self.prev, lockable(&best)) {
                    if !self.coherent(&n, &p) {
                        self.stats.control_moved += 1;
                    }
                }
            }
            LocateMode::FullLost => self.stats.full_lost += 1,
            LocateMode::FullIncoherent => self.stats.full_incoherent += 1,
            LocateMode::Full | LocateMode::Tracked => {}
        }
        self.since_full = 0;
        self.prev = lockable(&best);
        (best, mode)
    }
}
