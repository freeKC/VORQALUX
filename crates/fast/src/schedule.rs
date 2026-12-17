//! Positions d'état et résolution des règles temporelles, sans aucune synchronisation avec
//! l'émetteur (`research/lab/docs/FORMAT.md` §1, §4.2 ; ADR 0012 D2). Porté de
//! `research/lab/crates/vq-lab-core/src/campaign.rs` (`Schedule`) et `analyze.rs` (`resolve_code`,
//! `previous_reference`, `temporal_order`).
//!
//! Une « position » est le rang d'un état sur le cycle d'émission ; la règle porte
//! `gray(position mod 64)`. En lab-frame v2, le cycle est la campagne (conditions
//! concaténées) ; en FF1 ce sera le compteur d'état du bandeau.

/// Ordonnancement d'un cycle : états et tenue par condition.
#[derive(Clone, Debug, PartialEq)]
pub struct CycleSchedule {
    /// Cadence de l'écran (Hz) lue dans les en-têtes ou la campagne.
    pub refresh_hz: f64,
    /// États par condition.
    pub states: Vec<u32>,
    /// Tenue (rafraîchissements par état) par condition.
    pub holds: Vec<u32>,
    /// Position du premier état de chaque condition.
    pub offsets: Vec<u64>,
    /// Nombre total d'états du cycle.
    pub total: u64,
}

impl CycleSchedule {
    /// Cycle de conditions `(durée visée en s, tenue)` à la cadence `refresh_hz`
    /// (`états = max(1, ⌈durée × f / tenue − 10⁻⁹⌉)`, `FORMAT.md` §1).
    pub fn from_durations(conds: &[(f64, u32)], refresh_hz: f64) -> CycleSchedule {
        let mut states = Vec::with_capacity(conds.len());
        let mut holds = Vec::with_capacity(conds.len());
        let mut offsets = Vec::with_capacity(conds.len());
        let mut total = 0u64;
        for &(d, hold) in conds {
            let n = (d * refresh_hz / f64::from(hold.max(1)) - 1e-9).ceil();
            let n = if n.is_finite() && n >= 1.0 {
                n.min(f64::from(u32::MAX)) as u32
            } else {
                1
            };
            offsets.push(total);
            states.push(n);
            holds.push(hold);
            total += u64::from(n);
        }
        CycleSchedule {
            refresh_hz,
            states,
            holds,
            offsets,
            total,
        }
    }

    /// Position de (condition, état).
    pub fn position(&self, cond: u16, state: u32) -> Option<u64> {
        let c = usize::from(cond);
        if c >= self.states.len() || state >= self.states[c] {
            return None;
        }
        Some(self.offsets[c] + u64::from(state))
    }

    /// (condition, état) d'une position (modulo le cycle).
    pub fn locate(&self, pos: u64) -> (u16, u32) {
        let p = pos % self.total.max(1);
        let c = match self.offsets.binary_search(&p) {
            Ok(i) => i,
            Err(i) => i - 1,
        };
        (c as u16, (p - self.offsets[c]) as u32)
    }

    /// États par seconde de la condition `cond`.
    pub fn states_per_s(&self, cond: u16) -> f64 {
        self.refresh_hz / f64::from(self.holds[usize::from(cond)].max(1))
    }
}

/// Position congrue à `gray⁻¹(code)` modulo 64 la plus proche de `reference` (≤ 32 positions,
/// cycle compris).
pub fn resolve_code(code: u8, reference: u64, total: u64) -> Option<u64> {
    let low = u64::from(crate::labgen::gray_inverse(u32::from(code)));
    let total = total.max(1);
    for d in 0..=32u64 {
        for p in [
            (reference + d) % total,
            (reference + total - d % total) % total,
        ] {
            if p % 64 == low {
                return Some(p);
            }
        }
    }
    None
}

/// Référence de position tirée de la dernière image identifiée (en-têtes illisibles) :
/// `p + Δt × e` par les horodatages capteur, refusée au-delà de 16 positions ; sans horodatage,
/// au plus 3 rangs d'images.
pub fn previous_reference(
    prev_pos: u64,
    prev_ts: Option<i64>,
    ts: Option<i64>,
    frame_gap: u64,
    states_per_s: f64,
    total: u64,
) -> Option<u64> {
    match (prev_ts, ts) {
        (Some(a), Some(b)) => {
            // Recul, ou écart hors de `i64` (horodatages hostiles) : pas de prédiction.
            let d = b.checked_sub(a).filter(|d| *d >= 0)?;
            let shift = d as f64 * 1e-9 * states_per_s;
            if !(shift.is_finite() && shift <= 16.0) {
                return None;
            }
            Some((prev_pos + shift.round() as u64) % total.max(1))
        }
        _ => (frame_gap <= 3).then_some(prev_pos),
    }
}

/// Positions d'une image dans l'ordre temporel (bouclage du cycle déroulé).
pub fn temporal_order(mut pos: Vec<u64>, total: u64) -> Vec<u64> {
    pos.sort_unstable();
    if let (Some(&lo), Some(&hi)) = (pos.first(), pos.last()) {
        if total > 0 && hi - lo > total / 2 {
            let mut u: Vec<(u64, u64)> = pos
                .iter()
                .map(|&p| (if p - lo <= total / 2 { p + total } else { p }, p))
                .collect();
            u.sort_unstable();
            return u.into_iter().map(|(_, p)| p).collect();
        }
    }
    pos
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn campaign_a_d1_positions() {
        // aplats-9 (0,5667 s) puis 28 conditions de 0,3667 s, tenue 8 à 120 Hz : 9 + 28 × 6.
        let mut c = vec![(0.5667, 8u32)];
        c.extend(std::iter::repeat_n((0.3667, 8u32), 28));
        let s = CycleSchedule::from_durations(&c, 120.0);
        assert_eq!(s.total, 9 + 28 * 6);
        assert_eq!(s.position(15, 0), Some(9 + 14 * 6));
        assert_eq!(s.locate(9 + 14 * 6 + 5), (15, 5));
        assert_eq!(
            resolve_code(crate::labgen::gray(40) as u8, 70, s.total),
            Some(40)
        );
        assert_eq!(temporal_order(vec![2, 175], 177), vec![175, 2]);
        assert_eq!(previous_reference(10, None, None, 4, 15.0, 177), None);
    }

    /// Horodatages hostiles : aucun débordement, pas de prédiction.
    #[test]
    fn previous_reference_with_extreme_timestamps() {
        let r = |a, b| previous_reference(10, Some(a), Some(b), 1, 15.0, 177);
        assert_eq!(r(i64::MIN, i64::MAX), None);
        assert_eq!(r(i64::MAX, i64::MIN), None);
        assert_eq!(r(0, 66_666_667), Some(11));
        assert_eq!(
            previous_reference(10, None, None, u64::MAX, 15.0, 177),
            None
        );
    }
}
