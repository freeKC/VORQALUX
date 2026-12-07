//! Assemblage des observations d'un même état vues sur plusieurs images (ADR 0012 D2, D3), sans
//! aucune synchronisation avec l'émetteur : un état est identifié par sa position, lue dans
//! l'image (bandeaux et règles).
//!
//! Trois règles, mesurées côte à côte par le lot L1 :
//! - [`Combine::Best`] : la meilleure observation seule (le plus de cellules observées, la
//!   première à égalité) : règle du labo (`CODES.md` §2.2) ;
//! - [`Combine::Union`] : union des rangées propres ; une rangée vue proprement dans plusieurs
//!   images est prise dans celle de plus grande pureté (la première à égalité) ;
//! - [`Combine::Mean`] : moyenne des valeurs souples de toutes les observations propres de
//!   chaque cellule, avec le nombre d'observations (les LLR se calibrent alors par nombre
//!   d'observations : 1, ≥ 2).
//!
//! Clôture d'un état (D2) : dès qu'une image ne montre que des positions ≥ s + 2, ou 150 ms
//! (horodatage capteur) après sa dernière observation ; [`StateAssembler::flush`] clôt tout.

use std::collections::BTreeMap;

use crate::front::StateObservation;
use crate::layout::CellGrid;

/// Règle de combinaison des observations d'un état.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Combine {
    /// Meilleure observation.
    Best,
    /// Union des rangées propres (la plus pure).
    Union,
    /// Moyenne des observations.
    Mean,
}

impl Combine {
    /// Nom court (CSV).
    pub fn name(self) -> &'static str {
        match self {
            Combine::Best => "meilleure",
            Combine::Union => "union",
            Combine::Mean => "moyenne",
        }
    }
}

/// État assemblé : valeurs souples et nombre d'observations par cellule.
#[derive(Clone, Debug)]
pub struct AssembledState {
    /// Condition.
    pub cond: u16,
    /// État.
    pub state: u32,
    /// Position.
    pub pos: u64,
    /// Règle.
    pub combine: Combine,
    /// Images ayant contribué.
    pub frames: Vec<u64>,
    /// Grille.
    pub grid: CellGrid,
    /// Valeur souple par cellule de données (NaN : jamais observée).
    pub soft: Vec<f32>,
    /// Observations combinées par cellule de données (0 : jamais observée).
    pub nobs: Vec<u8>,
    /// Valeur souple par pilote.
    pub pilot_soft: Vec<f32>,
    /// Observations par pilote.
    pub pilot_nobs: Vec<u8>,
    /// Niveau de chaque pilote (format).
    pub pilot_level: Vec<u8>,
}

impl AssembledState {
    /// Cellules de données observées au moins une fois.
    pub fn observed(&self) -> usize {
        self.nobs.iter().filter(|&&n| n > 0).count()
    }

    /// Longueurs cohérentes avec la grille (cellules de données et pilotes). Les étalonneurs
    /// refusent un état incohérent au lieu de paniquer.
    pub fn is_consistent(&self) -> bool {
        let (nd, np) = (self.grid.data_cells(), self.grid.pilot_count());
        self.soft.len() == nd
            && self.nobs.len() == nd
            && self.pilot_soft.len() == np
            && self.pilot_nobs.len() == np
            && self.pilot_level.len() == np
    }
}

/// Observation cohérente avec sa grille.
fn observation_consistent(o: &StateObservation) -> bool {
    let g = o.grid;
    let rows = g.rows as usize;
    o.soft.len() == g.data_cells()
        && o.pilot_soft.len() == g.pilot_count()
        && o.pilot_level.len() == g.pilot_count()
        && o.row_clean.len() == rows
        && o.row_purity.len() == rows
}

/// Combine les observations `obs` d'un même état (même condition, même état, même position,
/// même grille). `None` si `obs` est vide ou si les observations ne sont pas compatibles
/// (grille, état ou longueurs différents) : relecture L1b, une grille différente faisait
/// paniquer `Best` et `Mean` et mélangeait en silence avec `Union`.
pub fn combine(obs: &[&StateObservation], how: Combine) -> Option<AssembledState> {
    let first = obs.first()?;
    let grid = first.grid;
    if !obs.iter().all(|o| {
        o.grid == grid
            && o.cond == first.cond
            && o.state == first.state
            && o.pos == first.pos
            && o.pilot_level == first.pilot_level
            && observation_consistent(o)
    }) {
        return None;
    }
    let nd = grid.data_cells();
    let np = grid.pilot_count();
    let mut st = AssembledState {
        cond: first.cond,
        state: first.state,
        pos: first.pos,
        combine: how,
        frames: obs.iter().map(|o| o.frame).collect(),
        grid,
        soft: vec![f32::NAN; nd],
        nobs: vec![0; nd],
        pilot_soft: vec![f32::NAN; np],
        pilot_nobs: vec![0; np],
        pilot_level: first.pilot_level.clone(),
    };
    match how {
        Combine::Best => {
            let mut best = 0usize;
            for (i, o) in obs.iter().enumerate() {
                if o.data_valid > obs[best].data_valid {
                    best = i;
                }
            }
            let o = obs[best];
            st.frames = vec![o.frame];
            for (i, &v) in o.soft.iter().enumerate() {
                if v.is_finite() {
                    st.soft[i] = v;
                    st.nobs[i] = 1;
                }
            }
            for (i, &v) in o.pilot_soft.iter().enumerate() {
                if v.is_finite() {
                    st.pilot_soft[i] = v;
                    st.pilot_nobs[i] = 1;
                }
            }
        }
        Combine::Union => {
            for cy in 0..grid.rows {
                let r = cy as usize;
                let mut pick: Option<usize> = None;
                for (i, o) in obs.iter().enumerate() {
                    if o.row_clean[r] && pick.is_none_or(|p| o.row_purity[r] > obs[p].row_purity[r])
                    {
                        pick = Some(i);
                    }
                }
                let Some(p) = pick else { continue };
                let o = obs[p];
                let a = grid.data_row_start(cy);
                for i in a..a + grid.data_row_len(cy) {
                    if o.soft[i].is_finite() {
                        st.soft[i] = o.soft[i];
                        st.nobs[i] = 1;
                    }
                }
                if grid.row_has_pilots(cy) {
                    let pc = grid.pilot_cols() as usize;
                    let pr = (cy / grid.pilot_spacing) as usize;
                    for i in pr * pc..(pr + 1) * pc {
                        if o.pilot_soft[i].is_finite() {
                            st.pilot_soft[i] = o.pilot_soft[i];
                            st.pilot_nobs[i] = 1;
                        }
                    }
                }
            }
        }
        Combine::Mean => {
            // Cellule par cellule (lot L8a) : mêmes sommes en f64 dans l'ordre des observations,
            // sans tableau intermédiaire de 8 octets par cellule (8,8 Mo par état en FF1).
            for i in 0..nd {
                let (mut acc, mut n) = (0f64, 0u8);
                for o in obs {
                    let v = o.soft[i];
                    if v.is_finite() {
                        acc += f64::from(v);
                        n = n.saturating_add(1);
                    }
                }
                if n > 0 {
                    st.soft[i] = (acc / f64::from(n)) as f32;
                    st.nobs[i] = n;
                }
            }
            for i in 0..np {
                let (mut acc, mut n) = (0f64, 0u8);
                for o in obs {
                    let v = o.pilot_soft[i];
                    if v.is_finite() {
                        acc += f64::from(v);
                        n = n.saturating_add(1);
                    }
                }
                if n > 0 {
                    st.pilot_soft[i] = (acc / f64::from(n)) as f32;
                    st.pilot_nobs[i] = n;
                }
            }
        }
    }
    Some(st)
}

/// Délai de clôture d'un état après sa dernière observation (horodatage capteur, ns).
pub const CLOSE_AFTER_NS: i64 = 150_000_000;

/// Images sans nouvelle observation d'un état ouvert après lesquelles il est clos quand
/// l'horodatage capteur manque (repli de la règle des 150 ms).
pub const CLOSE_AFTER_FRAMES: u32 = 8;

/// Réunit les observations par position et clôt les états selon la règle de D2.
///
/// Les positions sont comparées MODULO le cycle (`cycle_total` positions) : une image montrant
/// `p + 2 … p + total/2` (cycliquement) clôt `p`, y compris au rebouclage (relecture L1b : un état
/// ouvert en fin de cycle n'était pas clos par les positions 0, 1… du cycle suivant et
/// réunissait deux passages). Sans horodatage, un état est aussi clos après
/// [`CLOSE_AFTER_FRAMES`] images sans nouvelle observation.
pub struct StateAssembler {
    total: u64,
    open: BTreeMap<u64, Vec<StateObservation>>,
    last_ts: BTreeMap<u64, Option<i64>>,
    unseen_frames: BTreeMap<u64, u32>,
}

impl StateAssembler {
    /// Assembleur vide pour un cycle de `cycle_total` positions (0 : positions non cycliques).
    pub fn new(cycle_total: u64) -> StateAssembler {
        StateAssembler {
            total: cycle_total,
            open: BTreeMap::new(),
            last_ts: BTreeMap::new(),
            unseen_frames: BTreeMap::new(),
        }
    }

    /// `s` est au moins deux positions APRÈS `p` (cycliquement, à moins d'un demi-cycle).
    fn after(&self, s: u64, p: u64) -> bool {
        if self.total == 0 {
            return s >= p.saturating_add(2);
        }
        let d = (s % self.total + self.total - p % self.total) % self.total;
        d >= 2 && d <= self.total / 2
    }

    /// Ajoute les observations d'une image dont les positions vues sont `seen` (toutes
    /// conditions, propres ou non) et l'horodatage `ts` ; rend les états clos, dans l'ordre des
    /// positions.
    pub fn push_frame(
        &mut self,
        seen: &[u64],
        ts: Option<i64>,
        obs: Vec<StateObservation>,
    ) -> Vec<Vec<StateObservation>> {
        for n in self.unseen_frames.values_mut() {
            *n = n.saturating_add(1);
        }
        for o in obs {
            self.last_ts.insert(o.pos, o.ts);
            self.unseen_frames.insert(o.pos, 0);
            self.open.entry(o.pos).or_default().push(o);
        }
        let closing: Vec<u64> = self
            .open
            .keys()
            .copied()
            .filter(|&p| {
                let after = !seen.is_empty() && seen.iter().all(|&s| self.after(s, p));
                let late = match (ts, self.last_ts.get(&p).copied().flatten()) {
                    // Saturé : des horodatages hostiles ne débordent pas (signe conservé).
                    (Some(t), Some(l)) => t.saturating_sub(l) > CLOSE_AFTER_NS,
                    _ => self
                        .unseen_frames
                        .get(&p)
                        .is_some_and(|&n| n >= CLOSE_AFTER_FRAMES),
                };
                after || late
            })
            .collect();
        closing
            .into_iter()
            .filter_map(|p| {
                self.last_ts.remove(&p);
                self.unseen_frames.remove(&p);
                self.open.remove(&p)
            })
            .collect()
    }

    /// Nombre d'états ouverts.
    pub fn open_count(&self) -> usize {
        self.open.len()
    }

    /// Observations retenues pour la position `pos` (0 si elle n'est pas ouverte).
    pub fn observations_of(&self, pos: u64) -> usize {
        self.open.get(&pos).map_or(0, Vec::len)
    }

    /// L'observation `o` peut rejoindre l'état ouvert de sa position : aucun état ouvert, ou
    /// même type FF1 et même grille que ses observations (révision FF1-H § 4.3 : un état ne
    /// mêle jamais deux types ; l'appelant compte les refus).
    pub fn admits(&self, o: &StateObservation) -> bool {
        self.open
            .get(&o.pos)
            .and_then(|v| v.first())
            .is_none_or(|f| f.kind == o.kind && f.grid == o.grid)
    }

    /// Clôt l'état ouvert le plus en arrière de `reference` (cycliquement, à moins d'un
    /// demi-cycle ; sans cycle, la plus petite position) : borne le nombre d'états ouverts
    /// (ADR 0012 D2 : au plus 4).
    pub fn close_oldest(&mut self, reference: u64) -> Option<Vec<StateObservation>> {
        let behind = |p: u64| -> u64 {
            if self.total == 0 {
                u64::MAX - p
            } else {
                let d = (reference % self.total + self.total - p % self.total) % self.total;
                if d <= self.total / 2 {
                    d
                } else {
                    0
                }
            }
        };
        let p = self.open.keys().copied().max_by_key(|&p| behind(p))?;
        self.last_ts.remove(&p);
        self.unseen_frames.remove(&p);
        self.open.remove(&p)
    }

    /// Clôt tous les états ouverts.
    pub fn flush(&mut self) -> Vec<Vec<StateObservation>> {
        self.last_ts.clear();
        self.unseen_frames.clear();
        std::mem::take(&mut self.open).into_values().collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::front::OffsetField;
    use crate::layout::Rect;

    fn obs(pos: u64, frame: u64, grid: CellGrid, v: f32) -> StateObservation {
        let rows = grid.rows as usize;
        StateObservation {
            cond: 0,
            state: pos as u32,
            pos,
            frame,
            ts: None,
            grid,
            row_purity: vec![1.0; rows],
            row_clean: vec![true; rows],
            soft: vec![v; grid.data_cells()],
            pilot_soft: vec![v; grid.pilot_count()],
            pilot_level: vec![0; grid.pilot_count()],
            data_valid: grid.data_cells() as u64,
            align_score: 1.0,
            align_shift: 0.0,
            offsets: OffsetField::zero(),
            kind: 0,
        }
    }

    fn grid(w: u32) -> CellGrid {
        CellGrid::new(Rect::new(0, 0, w, 64), 2, 8).unwrap()
    }

    /// Relecture L1b : grilles différentes → panique (`Best`, `Mean`) ou mélange (`Union`).
    #[test]
    fn combine_refuses_incompatible_observations() {
        let (a, b) = (obs(5, 0, grid(64), 0.2), obs(5, 1, grid(96), 0.8));
        for how in [Combine::Best, Combine::Union, Combine::Mean] {
            assert!(combine(&[&a, &b], how).is_none(), "{how:?}");
            assert!(combine(&[&a, &a.clone()], how).is_some(), "{how:?}");
        }
        let mut other_state = a.clone();
        other_state.state += 1;
        assert!(combine(&[&a, &other_state], Combine::Mean).is_none());
        let mut short = a.clone();
        short.soft.pop();
        assert!(combine(&[&short], Combine::Best).is_none());
        let m = combine(&[&a, &obs(5, 1, grid(64), 0.6)], Combine::Mean).unwrap();
        assert!(m.is_consistent());
        assert!(m.nobs.iter().all(|&n| n == 2));
        assert!(m.soft.iter().all(|&v| (v - 0.4).abs() < 1e-6));
    }

    /// Révision FF1-H § 4.3 : un état ouvert n'admet que des observations de son type et de sa
    /// grille ; deux états voisins de types différents restent deux états.
    #[test]
    fn assembler_admits_only_the_type_of_an_open_state() {
        let mut asm = StateAssembler::new(1 << 32);
        let mut a = obs(7, 0, grid(64), 0.1);
        a.kind = 0x23;
        assert!(asm.admits(&a));
        asm.push_frame(&[7], None, vec![a.clone()]);
        let mut same = obs(7, 1, grid(64), 0.2);
        same.kind = 0x23;
        assert!(asm.admits(&same));
        let mut other_code = same.clone();
        other_code.kind = 0x20;
        assert!(!asm.admits(&other_code));
        let mut other_grid = obs(7, 1, grid(96), 0.2);
        other_grid.kind = 0x23;
        assert!(!asm.admits(&other_grid));
        // État voisin d'un autre type (image à cheval sur deux types) : admis, à part.
        let mut next = obs(8, 1, grid(96), 0.2);
        next.kind = 0xC3;
        assert!(asm.admits(&next));
        asm.push_frame(&[7, 8], None, vec![same, next]);
        assert_eq!((asm.observations_of(7), asm.observations_of(8)), (2, 1));
    }

    /// Relecture L1b : sans horodatage, un état ouvert en fin de cycle doit être clos au
    /// rebouclage, et ne pas réunir deux passages.
    #[test]
    fn assembler_closes_across_the_cycle_wrap() {
        let g = grid(64);
        let mut asm = StateAssembler::new(177);
        assert!(asm
            .push_frame(&[175], None, vec![obs(175, 0, g, 0.1)])
            .is_empty());
        assert!(asm
            .push_frame(&[176], None, vec![obs(176, 1, g, 0.1)])
            .is_empty());
        // Position 0 du cycle suivant : 175 est deux positions avant → clos ; 176 pas encore.
        let c = asm.push_frame(&[0], None, vec![obs(0, 2, g, 0.1)]);
        assert_eq!(c.len(), 1);
        assert_eq!(c[0][0].pos, 175);
        let c = asm.push_frame(&[1], None, vec![]);
        assert_eq!(c.iter().map(|v| v[0].pos).collect::<Vec<_>>(), vec![176]);
        // Une position « en arrière » (image tardive) ne clôt rien.
        assert!(asm.push_frame(&[176], None, vec![]).is_empty());
        // Repli sans horodatage : clos après CLOSE_AFTER_FRAMES images sans observation.
        let mut closed = Vec::new();
        for _ in 0..CLOSE_AFTER_FRAMES {
            closed.extend(asm.push_frame(&[], None, vec![]));
        }
        assert_eq!(closed.len(), 1);
        assert_eq!(closed[0][0].pos, 0);
        assert!(asm.flush().is_empty());
        // Le même état revu au cycle suivant forme un nouvel ensemble d'observations.
        let mut asm = StateAssembler::new(177);
        asm.push_frame(&[175], None, vec![obs(175, 0, g, 0.1)]);
        asm.push_frame(&[2], None, vec![]);
        asm.push_frame(&[175], None, vec![obs(175, 200, g, 0.9)]);
        let all = asm.flush();
        assert_eq!(all.len(), 1);
        assert_eq!(all[0].len(), 1);
        assert_eq!(all[0][0].frame, 200);
    }
}
