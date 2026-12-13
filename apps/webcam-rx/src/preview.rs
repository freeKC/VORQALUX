//! Aperçu de la caméra pour viser (écran Recevoir de l'application de bureau) : copie RÉDUITE du
//! plan de luminance, en mémoire seulement, au plus une image toutes les [`MIN_INTERVAL_NS`]
//! (12,5 images par seconde).
//!
//! * Point de dérivation FACULTATIF : le fil de capture appelle [`PreviewTap::offer`] APRÈS la
//!   remise de l'image à la session, seulement si le destinataire des messages en porte un
//!   ([`crate::rx::Report::preview`]). La console du binaire n'en a pas : la ligne de commande ne
//!   calcule ni ne garde rien de plus.
//! * Jamais d'attente : si l'image d'aperçu précédente n'a pas encore été prise par l'interface,
//!   ou si l'interface tient le verrou à cet instant, l'image d'aperçu est sautée (et comptée).
//!   Le fil de capture ne prend le verrou que par `try_lock`.
//! * Aucune écriture sur disque, aucun envoi : la copie vit dans la mémoire du processus et
//!   disparaît avec la réception.
//! * Réduction : sous-échantillonnage simple d'un pas entier `pas = ⌈largeur / MAX_WIDTH⌉` (un
//!   pixel sur `pas` en largeur et en hauteur) : 1280 × 720 donne 427 × 240 (pas 3),
//!   1920 × 1080 donne 480 × 270 (pas 4), 640 × 480 donne 320 × 240 (pas 2).

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, TryLockError};
use std::time::Instant;

/// Largeur maximale de l'image d'aperçu (pixels).
pub const MAX_WIDTH: u32 = 480;

/// Intervalle minimal entre deux images d'aperçu (ns) : 12,5 images par seconde au plus.
pub const MIN_INTERVAL_NS: u64 = 80_000_000;

/// Image d'aperçu : luminance réduite, ligne par ligne, sans bourrage.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreviewFrame {
    /// Largeur (pixels).
    pub width: u32,
    /// Hauteur (pixels).
    pub height: u32,
    /// Luminance (`width × height` octets).
    pub luma: Vec<u8>,
    /// Largeur de l'image de la caméra.
    pub source_width: u32,
    /// Hauteur de l'image de la caméra.
    pub source_height: u32,
    /// Pas du sous-échantillonnage.
    pub step: u32,
    /// Rang de l'image d'aperçu (1, 2, …).
    pub seq: u64,
}

/// Compteurs de la dérivation (relevés pour le rendu et les tests).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PreviewStats {
    /// Images de la caméra vues par la dérivation.
    pub offered: u64,
    /// Images d'aperçu produites.
    pub delivered: u64,
    /// Images non réduites : moins de [`MIN_INTERVAL_NS`] depuis la précédente.
    pub skipped_rate: u64,
    /// Images non réduites : interface en retard (image précédente non prise) ou verrou tenu.
    pub skipped_busy: u64,
    /// Images d'aperçu prises par l'interface.
    pub taken: u64,
    /// Coût cumulé sur le fil de capture des images produites (réduction et dépôt, ns).
    pub cost_ns_total: u64,
    /// Coût maximal d'une image produite (ns).
    pub cost_ns_max: u64,
}

impl PreviewStats {
    /// Coût moyen d'une image produite (ns).
    pub fn cost_ns_mean(&self) -> Option<u64> {
        (self.delivered > 0).then(|| self.cost_ns_total / self.delivered)
    }
}

const NEVER: u64 = u64::MAX;

/// Point de dérivation de l'aperçu, partagé entre le fil de capture (qui dépose) et l'interface
/// (qui prend).
#[derive(Debug)]
pub struct PreviewTap {
    epoch: Instant,
    last_ns: AtomicU64,
    slot: Mutex<Option<PreviewFrame>>,
    offered: AtomicU64,
    delivered: AtomicU64,
    skipped_rate: AtomicU64,
    skipped_busy: AtomicU64,
    taken: AtomicU64,
    cost_total: AtomicU64,
    cost_max: AtomicU64,
}

impl Default for PreviewTap {
    fn default() -> PreviewTap {
        PreviewTap::new()
    }
}

/// Réduction par sous-échantillonnage simple : (largeur, hauteur, pas, luminance), ou `None` si
/// le plan est vide ou trop court.
pub fn reduce(luma: &[u8], width: u32, height: u32) -> Option<(u32, u32, u32, Vec<u8>)> {
    let (w, h) = (width as usize, height as usize);
    if w == 0 || h == 0 || luma.len() < w.checked_mul(h)? {
        return None;
    }
    let step = width.div_ceil(MAX_WIDTH).max(1);
    let (ow, oh) = (width.div_ceil(step), height.div_ceil(step));
    let s = step as usize;
    let mut out = Vec::with_capacity(ow as usize * oh as usize);
    for y in 0..oh as usize {
        let row = &luma[y * s * w..y * s * w + w];
        out.extend(row.iter().step_by(s));
    }
    debug_assert_eq!(out.len(), ow as usize * oh as usize);
    Some((ow, oh, step, out))
}

impl PreviewTap {
    /// Dérivation vide.
    pub fn new() -> PreviewTap {
        PreviewTap {
            epoch: Instant::now(),
            last_ns: AtomicU64::new(NEVER),
            slot: Mutex::new(None),
            offered: AtomicU64::new(0),
            delivered: AtomicU64::new(0),
            skipped_rate: AtomicU64::new(0),
            skipped_busy: AtomicU64::new(0),
            taken: AtomicU64::new(0),
            cost_total: AtomicU64::new(0),
            cost_max: AtomicU64::new(0),
        }
    }

    /// Fil de capture : propose l'image de la caméra (plan compact `width × height`). Ne bloque
    /// jamais ; rend vrai si une image d'aperçu a été déposée.
    pub fn offer(&self, luma: &[u8], width: u32, height: u32) -> bool {
        let now = self.epoch.elapsed().as_nanos().min(u128::from(NEVER - 1)) as u64;
        self.offer_at(luma, width, height, now)
    }

    /// [`Self::offer`] à l'instant `now_ns` (depuis la création de la dérivation).
    fn offer_at(&self, luma: &[u8], width: u32, height: u32, now_ns: u64) -> bool {
        self.offered.fetch_add(1, Ordering::Relaxed);
        let last = self.last_ns.load(Ordering::Relaxed);
        if last != NEVER && now_ns.saturating_sub(last) < MIN_INTERVAL_NS {
            self.skipped_rate.fetch_add(1, Ordering::Relaxed);
            return false;
        }
        // Interface en retard (image précédente non prise) ou en train de prendre : sautée.
        let free = match self.slot.try_lock() {
            Ok(g) => g.is_none(),
            Err(TryLockError::Poisoned(p)) => p.into_inner().is_none(),
            Err(TryLockError::WouldBlock) => false,
        };
        if !free {
            self.skipped_busy.fetch_add(1, Ordering::Relaxed);
            return false;
        }
        let t = Instant::now();
        let Some((w, h, step, out)) = reduce(luma, width, height) else {
            return false;
        };
        let seq = self.delivered.load(Ordering::Relaxed) + 1;
        let frame = PreviewFrame {
            width: w,
            height: h,
            luma: out,
            source_width: width,
            source_height: height,
            step,
            seq,
        };
        match self.slot.try_lock() {
            Ok(mut g) => *g = Some(frame),
            Err(TryLockError::Poisoned(p)) => *p.into_inner() = Some(frame),
            Err(TryLockError::WouldBlock) => {
                self.skipped_busy.fetch_add(1, Ordering::Relaxed);
                return false;
            }
        }
        let cost = t.elapsed().as_nanos().min(u128::from(u64::MAX)) as u64;
        self.last_ns.store(now_ns, Ordering::Relaxed);
        self.delivered.fetch_add(1, Ordering::Relaxed);
        self.cost_total.fetch_add(cost, Ordering::Relaxed);
        self.cost_max.fetch_max(cost, Ordering::Relaxed);
        true
    }

    /// Interface : prend la dernière image d'aperçu déposée, s'il y en a une.
    pub fn take(&self) -> Option<PreviewFrame> {
        let f = self.slot.lock().unwrap_or_else(|e| e.into_inner()).take();
        if f.is_some() {
            self.taken.fetch_add(1, Ordering::Relaxed);
        }
        f
    }

    /// Compteurs.
    pub fn stats(&self) -> PreviewStats {
        let l = |a: &AtomicU64| a.load(Ordering::Relaxed);
        PreviewStats {
            offered: l(&self.offered),
            delivered: l(&self.delivered),
            skipped_rate: l(&self.skipped_rate),
            skipped_busy: l(&self.skipped_busy),
            taken: l(&self.taken),
            cost_ns_total: l(&self.cost_total),
            cost_ns_max: l(&self.cost_max),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plane(w: u32, h: u32) -> Vec<u8> {
        (0..w * h).map(|i| ((i % w) ^ (i / w)) as u8).collect()
    }

    #[test]
    fn reduction_keeps_the_aspect_and_picks_pixels() {
        for (w, h, ow, oh, step) in [
            (1280, 720, 427, 240, 3),
            (1920, 1080, 480, 270, 4),
            (640, 480, 320, 240, 2),
            (480, 270, 480, 270, 1),
            (7, 5, 7, 5, 1),
        ] {
            let p = plane(w, h);
            let (rw, rh, rs, out) = reduce(&p, w, h).unwrap();
            assert_eq!((rw, rh, rs), (ow, oh, step), "{w}x{h}");
            assert_eq!(out.len(), (ow * oh) as usize);
            assert!(rw <= MAX_WIDTH);
            for (y, x) in [(0, 0), (oh - 1, ow - 1), (oh / 2, ow / 3)] {
                let src = p[((y * step) * w + x * step) as usize];
                assert_eq!(out[(y * ow + x) as usize], src, "{w}x{h} ({x}, {y})");
            }
        }
        assert!(reduce(&[0; 10], 4, 4).is_none());
        assert!(reduce(&[], 0, 4).is_none());
    }

    /// Cadence bornée, image sautée tant que l'interface n'a pas pris la précédente, jamais de
    /// blocage ; prise unique.
    #[test]
    fn offers_are_rate_limited_and_skipped_when_the_screen_lags() {
        let tap = PreviewTap::new();
        let p = plane(1280, 720);
        let ms = 1_000_000u64;
        assert!(tap.offer_at(&p, 1280, 720, 0));
        assert!(!tap.offer_at(&p, 1280, 720, 33 * ms), "trop tôt");
        assert!(
            !tap.offer_at(&p, 1280, 720, 90 * ms),
            "précédente non prise"
        );
        let f = tap.take().unwrap();
        assert_eq!((f.width, f.height, f.step, f.seq), (427, 240, 3, 1));
        assert_eq!((f.source_width, f.source_height), (1280, 720));
        assert!(tap.take().is_none());
        assert!(tap.offer_at(&p, 1280, 720, 100 * ms));
        assert_eq!(tap.take().unwrap().seq, 2);
        assert!(!tap.offer_at(&p, 1280, 720, 170 * ms), "trop tôt");
        assert!(tap.offer_at(&p, 1280, 720, 181 * ms));
        let s = tap.stats();
        assert_eq!(s.offered, 6);
        assert_eq!(s.delivered, 3);
        assert_eq!(s.skipped_rate, 2);
        assert_eq!(s.skipped_busy, 1);
        assert_eq!(s.taken, 2);
        assert!(s.cost_ns_mean().is_some() && s.cost_ns_max >= s.cost_ns_mean().unwrap());
        // Interface qui tient le verrou : sautée sans attendre.
        let _ = tap.take();
        let guard = tap.slot.lock().unwrap();
        assert!(!tap.offer_at(&p, 1280, 720, 400 * ms));
        drop(guard);
        assert_eq!(tap.stats().skipped_busy, 2);
        // Plan trop court : rien.
        assert!(!tap.offer_at(&p[..10], 1280, 720, 600 * ms));
    }
}
