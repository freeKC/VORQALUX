//! Ligne de trace `packets` des commandes qui démodulent (`sim`) : paquets de données remis au
//! récepteur pendant une fenêtre, par voie, avec leur identité (bloc, ESI, fragment). Même
//! sémantique et mêmes champs que la ligne `packets` du récepteur Android
//! (`crates/ffi/src/session/funnel.rs`, `PacketWindow`) : identités distinctes, et parmi elles
//! celles absentes de la fenêtre précédente (`data_first_seen`), recaptures, plafond de 4 096
//! identités par voie et par fenêtre (au-delà : `data_untracked`). Cette copie existe parce que
//! la CLI ne dépend pas de `vq-ffi` ; un test vérifie le comportement sur les cas du test FFI.
//!
//! Bornes de la fenêtre : nanosecondes de l'horloge de la trace qui l'écrit (`sim_time_ns` pour
//! `vorqalux sim`, dont la ligne porte aussi `sim_time_ns`), instants d'ingestion (= instant de
//! la capture simulée). Mémoire bornée : 2 × 4 × 4 096 identités, allouées une fois.

use serde::Serialize;
use vq_phy::Lane;
use vq_rx::IngestOutcome;
use vq_wire::{PacketType, PacketV1};

/// Identités gardées au plus par voie et par fenêtre (comme le récepteur Android).
pub const PACKET_IDS_PER_LANE: usize = 4096;

const NAMES: [&str; 4] = ["B", "H", "V", "D"];

/// Comptes d'une voie sur une fenêtre.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub struct LanePackets {
    pub lane: &'static str,
    /// Paquets de données remis au récepteur (hors invalides et pause).
    pub data: u64,
    /// Identités (bloc, ESI, fragment) distinctes parmi les paquets de données gardés.
    pub data_distinct: u64,
    /// Parmi elles, identités absentes de la fenêtre précédente.
    pub data_first_seen: u64,
    /// Paquets de données dont l'identité avait déjà été vue dans la fenêtre.
    pub data_recaptures: u64,
    /// Paquets de données non classés : plafond d'identités de la fenêtre atteint.
    pub data_untracked: u64,
    pub manifest: u64,
    pub idle: u64,
    /// Issues `Invalid` ou `Paused`.
    pub refused_or_paused: u64,
}

/// Champ `packets` de la ligne de trace.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct PacketsView {
    pub window_start_ns: u64,
    pub window_end_ns: u64,
    pub ids_per_lane: u64,
    /// Voies B, H, V, D.
    pub lanes: [LanePackets; 4],
}

/// Fenêtre courante et identités distinctes (triées) de la fenêtre précédente.
#[derive(Debug)]
pub struct PacketWindow {
    start_ns: u64,
    ids: [Vec<u64>; 4],
    previous: [Vec<u64>; 4],
    counts: [LanePackets; 4],
}

fn empty(i: usize) -> LanePackets {
    LanePackets {
        lane: NAMES[i],
        ..LanePackets::default()
    }
}

impl PacketWindow {
    /// Fenêtre vide commençant à `start_ns` (seule allocation).
    pub fn new(start_ns: u64) -> PacketWindow {
        PacketWindow {
            start_ns,
            ids: std::array::from_fn(|_| Vec::with_capacity(PACKET_IDS_PER_LANE)),
            previous: std::array::from_fn(|_| Vec::with_capacity(PACKET_IDS_PER_LANE)),
            counts: std::array::from_fn(empty),
        }
    }

    /// Identité d'un paquet de données : bloc (32 bits), ESI (24 bits), fragment (8 bits).
    pub fn identity(p: &PacketV1) -> u64 {
        (u64::from(p.block) << 32) | (u64::from(p.esi) << 8) | u64::from(p.frag)
    }

    /// Classe un paquet remis au récepteur sur `lane` (aucune allocation).
    pub fn record(&mut self, lane: Lane, p: &PacketV1, outcome: IngestOutcome) {
        let i = lane.index();
        let c = &mut self.counts[i];
        if matches!(outcome, IngestOutcome::Invalid | IngestOutcome::Paused) {
            c.refused_or_paused += 1;
            return;
        }
        match p.ptype {
            PacketType::Data => {
                c.data += 1;
                let ids = &mut self.ids[i];
                if ids.len() < PACKET_IDS_PER_LANE {
                    ids.push(Self::identity(p));
                } else {
                    c.data_untracked += 1;
                }
            }
            PacketType::Manifest => c.manifest += 1,
            PacketType::Idle => c.idle += 1,
        }
    }

    /// Clôt la fenêtre à `end_ns`, rend ses comptes et repart vide.
    pub fn close(&mut self, end_ns: u64) -> PacketsView {
        let mut lanes = self.counts;
        for k in 0..4 {
            let ids = &mut self.ids[k];
            let kept = ids.len() as u64;
            ids.sort_unstable();
            ids.dedup();
            let distinct = ids.len() as u64;
            let previous = &self.previous[k];
            let first_seen = ids
                .iter()
                .filter(|id| previous.binary_search(id).is_err())
                .count() as u64;
            lanes[k].data_distinct = distinct;
            lanes[k].data_first_seen = first_seen;
            lanes[k].data_recaptures = kept - distinct;
            std::mem::swap(&mut self.ids[k], &mut self.previous[k]);
            self.ids[k].clear();
            self.counts[k] = empty(k);
        }
        let view = PacketsView {
            window_start_ns: self.start_ns,
            window_end_ns: end_ns,
            ids_per_lane: PACKET_IDS_PER_LANE as u64,
            lanes,
        };
        self.start_ns = end_ns;
        view
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use vq_rx::FragmentOutcome;

    fn data(block: u32, esi: u32, frag: u8) -> PacketV1 {
        PacketV1::data([7; 8], block, esi, frag, [0; 32]).unwrap()
    }

    /// Mêmes cas que `window_counts_distinct_recaptures_and_overflow` du récepteur Android.
    #[test]
    fn window_counts_match_the_android_receiver_semantics() {
        let mut w = PacketWindow::new(10);
        let new = IngestOutcome::Fragment(FragmentOutcome::New);
        for k in 0..5u8 {
            w.record(Lane::H, &data(1, 2, k), new);
        }
        w.record(Lane::H, &data(1, 2, 0), new);
        w.record(Lane::H, &data(1, 2, 0), new);
        w.record(Lane::H, &data(1, 2, 4), new);
        w.record(Lane::B, &PacketV1::idle([7; 8]), IngestOutcome::Idle);
        w.record(Lane::B, &data(0, 0, 0), IngestOutcome::Paused);
        let v = w.close(1_000_000_010);
        assert_eq!((v.window_start_ns, v.window_end_ns), (10, 1_000_000_010));
        let h = v.lanes[Lane::H.index()];
        assert_eq!(h.lane, "H");
        assert_eq!((h.data, h.data_distinct, h.data_recaptures), (8, 5, 3));
        assert_eq!(h.data_first_seen, 5);
        let b = v.lanes[Lane::B.index()];
        assert_eq!((b.data, b.idle, b.refused_or_paused), (0, 1, 1));
        for k in 3..7u8 {
            w.record(Lane::H, &data(1, 2, k), new);
        }
        let v = w.close(1_500_000_010);
        let h = v.lanes[Lane::H.index()];
        assert_eq!((h.data, h.data_distinct, h.data_recaptures), (4, 4, 0));
        assert_eq!(h.data_first_seen, 2);
        let mut over = 0;
        for k in 0..(PACKET_IDS_PER_LANE as u32 + 10) {
            w.record(Lane::D, &data(0, k, 0), new);
            over += 1;
        }
        let v = w.close(2_000_000_010);
        assert!(w
            .previous
            .iter()
            .all(|v| v.capacity() == PACKET_IDS_PER_LANE));
        assert_eq!(v.window_start_ns, 1_500_000_010);
        let d = v.lanes[Lane::D.index()];
        assert_eq!(d.data, over);
        assert_eq!(d.data_distinct, PACKET_IDS_PER_LANE as u64);
        assert_eq!(d.data_untracked, 10);
        assert_eq!(v.lanes[Lane::H.index()].data, 0);
    }
}
