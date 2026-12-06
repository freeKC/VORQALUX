//! Entonnoir de débits du récepteur Android (contrat normatif : docs/TRACE_FUNNEL.md) et
//! identité des paquets reçus, seconde par seconde (événement de trace `packets`).
//!
//! * [`CallerCounters`] : les trois compteurs que le contrat confie à l'appelant
//!   (`packets_manifest`, `packets_data`, `symbols_completed`), tenus par le thread de réception
//!   à partir de l'issue de `Receiver::ingest_v1` et du type du paquet ; entiers cumulés, aucune
//!   allocation.
//! * [`phy_counters`] : étage capture/PHY tiré des compteurs **existants** de [`Telemetry`]
//!   (formules du §2.1 du contrat), sans nouveau compteur.
//! * [`FunnelHistory`] : relevés gardés toutes les 250 ms (au plus 32, soit 8 s) pour les débits
//!   instantanés sur 5 s ; pour les débits moyens, relevé de base (premier accrochage, puis
//!   rattachement de chaque session active) et relevé de fin (session complète) ; tous calculés
//!   par [`Funnel::rates_since`].
//! * [`PacketWindow`] : paquets de données **distincts** (identité bloc, ESI, fragment) et
//!   recaptures par voie, sur la fenêtre d'une seconde de la trace, mémoire bornée.

use std::collections::VecDeque;

use serde::Serialize;
use vq_phy::Lane;
use vq_rx::{
    Funnel, FunnelGeometry, FunnelRates, IngestOutcome, PhyCounters, Progress, SymbolOutcome,
};
use vq_wire::{PacketType, PacketV1};

use super::telemetry::Telemetry;
use super::util::lane_name_at;
use super::window::{MIN_SPAN_MS, SAMPLE_PERIOD_MS, WINDOW_MS};

/// Relevés gardés au plus (8 s à 250 ms).
const HISTORY: usize = 32;

/// Compteurs de l'entonnoir tenus par l'appelant (thread de réception), docs/TRACE_FUNNEL.md
/// §2.2 et §2.4.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CallerCounters {
    /// Paquets V1 de manifeste, issue ni `Invalid` ni `Paused`.
    pub packets_manifest: u64,
    /// Paquets V1 de données, issue ni `Invalid` ni `Paused`.
    pub packets_data: u64,
    /// Symboles complétés par l'assemblage V1 : issues `Symbol(o)` avec `o ≠ InvalidBlock`.
    pub symbols_completed: u64,
}

impl CallerCounters {
    /// Classe l'issue de `ingest_v1(pkt)`.
    pub fn record(&mut self, pkt: &PacketV1, outcome: IngestOutcome) {
        match outcome {
            IngestOutcome::Invalid | IngestOutcome::Paused => {}
            _ => match pkt.ptype {
                PacketType::Manifest => self.packets_manifest += 1,
                PacketType::Data => self.packets_data += 1,
                PacketType::Idle => {}
            },
        }
        if let IngestOutcome::Symbol(o) = outcome {
            if o != SymbolOutcome::InvalidBlock {
                self.symbols_completed += 1;
            }
        }
    }
}

/// Étage capture/PHY (docs/TRACE_FUNNEL.md §2.1) à partir des compteurs cumulés existants.
///
/// `frames_seen` = images en pause + occupées + refusées + paniques + démodulées : toutes les
/// issues de `process_frame` comptées aujourd'hui (une image sans rapport, `E_INTERNAL` sans
/// panique, n'est comptée nulle part). `packets_dropped` = paquets valides d'images dont le lot
/// n'a pas pu être déposé (file pleine) : un lot ne peut pas être tronqué en P0 (18 tuiles ×
/// 4 voies = `MAX_PACKETS_PER_FRAME`).
pub fn phy_counters(t: &Telemetry) -> PhyCounters {
    let lanes = &t.lanes;
    PhyCounters {
        frames_seen: t.frames_paused
            + t.frames_busy
            + t.frames_invalid
            + t.demod_panics
            + t.frames_processed,
        frames_demodulated: t.frames_processed,
        frames_locked: t.frames_locked,
        lane_tiles_active: lanes.iter().map(|l| l.tiles_active).sum(),
        rs_attempts: lanes.iter().map(|l| l.attempted).sum(),
        packets_valid: lanes.iter().map(|l| l.crc_ok).sum(),
        rs_failures: lanes.iter().map(|l| l.rs_crc_failures()).sum(),
        low_snr: t.tiles.iter().flat_map(|c| c.low_snr).sum(),
        rs_corrected_bytes: lanes.iter().map(|l| l.rs_corrected_bytes).sum(),
        packets_dropped: t.packets_backlog_dropped,
    }
}

/// Relevé complet de l'entonnoir : `vq-rx` (progression), PHY (télémétrie), compteurs de
/// l'appelant, partage optique/repris quand la session active est rattachée à ce handle
/// (`verified_at_attach` : octets déjà vérifiés au rattachement).
pub fn build(
    p: &Progress,
    tele: &Telemetry,
    caller: &CallerCounters,
    verified_at_attach: Option<u64>,
) -> Funnel {
    let mut f = Funnel::from_progress(p);
    f.set_phy(&phy_counters(tele));
    f.packets_manifest = Some(caller.packets_manifest);
    f.packets_data = Some(caller.packets_data);
    f.symbols_completed = Some(caller.symbols_completed);
    if let Some(at) = verified_at_attach {
        f.set_verified_at_attach(at);
    }
    f
}

/// Relevé daté (ms de session ; temps actif en ms).
#[derive(Debug, Clone)]
struct Stamped {
    t_ms: u64,
    active_ms: u64,
    funnel: Funnel,
}

/// Base du débit moyen : premier accrochage du handle (aucune session rattachée depuis), ou
/// rattachement de la session active (création, reprise explicite ou automatique) s'il est
/// postérieur au premier accrochage.
pub const BASIS_FIRST_LOCK: &str = "temps_actif_depuis_premier_accrochage";
/// Voir [`BASIS_FIRST_LOCK`].
pub const BASIS_SESSION_ATTACH: &str = "temps_actif_depuis_rattachement_session";

/// Historique des relevés pour les débits instantanés (5 s) et moyens.
///
/// Débits moyens : de la **base** (dernier des deux instants : premier accrochage, rattachement
/// de la session active) à la **fin** (relevé pris quand tous les chunks de la session active
/// sont prouvés ; à défaut, l'instant de l'instantané), sur le temps de réception actif. Une
/// nouvelle session (autre `manifest_id`) rebase le moyen et efface la fin : deux fichiers reçus
/// sur le même handle ont chacun leur moyen, et la queue après la complétion (écran laissé
/// ouvert, images de chunks déjà vérifiés) n'y entre pas (docs/TRACE_FUNNEL.md §5).
#[derive(Debug, Clone)]
pub struct FunnelHistory {
    samples: VecDeque<Stamped>,
    last_push_ms: Option<u64>,
    base: Option<Stamped>,
    basis: &'static str,
    /// Une session est rattachée : la base attendue au premier accrochage est celle du
    /// rattachement (session rattachée avant le premier accrochage : reprise explicite).
    attached: bool,
    end: Option<Stamped>,
}

impl Default for FunnelHistory {
    fn default() -> FunnelHistory {
        FunnelHistory {
            samples: VecDeque::with_capacity(HISTORY),
            last_push_ms: None,
            base: None,
            basis: BASIS_FIRST_LOCK,
            attached: false,
            end: None,
        }
    }
}

impl FunnelHistory {
    /// Un relevé est attendu : période écoulée, ou base du moyen encore absente après le
    /// premier accrochage.
    pub fn due(&self, now_ms: u64, locked_once: bool) -> bool {
        (locked_once && self.base.is_none())
            || self
                .last_push_ms
                .is_none_or(|t| now_ms >= t.saturating_add(SAMPLE_PERIOD_MS))
    }

    /// Nouvelle session active rattachée à `now_ms` (relevé `f` pris à cet instant) : base du
    /// moyen à ce relevé si l'écran a déjà été accroché (sinon au premier accrochage), fin
    /// effacée.
    pub fn rebase(&mut self, now_ms: u64, active_ms: u64, locked_once: bool, f: Funnel) {
        self.attached = true;
        self.end = None;
        self.base = locked_once.then_some(Stamped {
            t_ms: now_ms,
            active_ms,
            funnel: f,
        });
        self.basis = BASIS_SESSION_ATTACH;
    }

    /// La fin du moyen est figée (session active complète).
    pub fn is_frozen(&self) -> bool {
        self.end.is_some()
    }

    /// Fige la fin du moyen au relevé `f` (tous les chunks de la session active prouvés) ; sans
    /// effet si elle l'est déjà.
    pub fn freeze(&mut self, now_ms: u64, active_ms: u64, f: Funnel) {
        if self.end.is_none() {
            self.end = Some(Stamped {
                t_ms: now_ms,
                active_ms,
                funnel: f,
            });
        }
    }

    /// La session active n'est plus complète (révocation) : le moyen court de nouveau.
    pub fn unfreeze(&mut self) {
        self.end = None;
    }

    /// Enregistre `f` ; s'il n'y a pas encore de base et que l'écran a déjà été accroché, `f`
    /// devient la base des débits moyens.
    pub fn push(&mut self, now_ms: u64, active_ms: u64, locked_once: bool, f: Funnel) {
        let s = Stamped {
            t_ms: now_ms,
            active_ms,
            funnel: f,
        };
        if locked_once && self.base.is_none() {
            self.base = Some(s.clone());
            self.basis = if self.attached {
                BASIS_SESSION_ATTACH
            } else {
                BASIS_FIRST_LOCK
            };
        }
        if self
            .last_push_ms
            .is_some_and(|t| now_ms < t.saturating_add(SAMPLE_PERIOD_MS))
        {
            return;
        }
        if self.samples.len() == HISTORY {
            self.samples.pop_front();
        }
        self.samples.push_back(s);
        self.last_push_ms = Some(now_ms);
    }

    /// Débits instantanés : entre le plus ancien relevé de moins de 5 s et `cur`, sur l'écart
    /// de temps mesuré ; `None` avec moins de 0,5 s d'historique.
    pub fn instant(&self, now_ms: u64, cur: &Funnel, g: &FunnelGeometry) -> Option<FunnelRates> {
        let base = self
            .samples
            .iter()
            .find(|b| now_ms.saturating_sub(b.t_ms) <= WINDOW_MS)?;
        let span = now_ms.saturating_sub(base.t_ms);
        (span >= MIN_SPAN_MS).then(|| cur.rates_since(&base.funnel, span as f64 / 1000.0, g))
    }

    /// Débits moyens de la base à la fin figée, ou à défaut jusqu'à `cur` (temps actif
    /// `active_ms`), sur le temps de réception actif (pauses exclues) ; `None` sans base
    /// (avant le premier accrochage) ou avec moins de 0,5 s.
    pub fn average(&self, active_ms: u64, cur: &Funnel, g: &FunnelGeometry) -> Option<FunnelRates> {
        let base = self.base.as_ref()?;
        let (end_ms, end) = match &self.end {
            Some(e) => (e.active_ms, &e.funnel),
            None => (active_ms, cur),
        };
        let span = end_ms.saturating_sub(base.active_ms);
        (span >= MIN_SPAN_MS).then(|| end.rates_since(&base.funnel, span as f64 / 1000.0, g))
    }

    /// Instant (ms de session) de la base des débits moyens.
    pub fn average_since_ms(&self) -> Option<u64> {
        self.base.as_ref().map(|s| s.t_ms)
    }

    /// Instant (ms de session) de la fin figée des débits moyens ; `None` : ils courent.
    pub fn average_until_ms(&self) -> Option<u64> {
        self.end.as_ref().map(|s| s.t_ms)
    }

    /// Base des débits moyens ([`BASIS_FIRST_LOCK`] ou [`BASIS_SESSION_ATTACH`]).
    pub fn basis(&self) -> &'static str {
        self.basis
    }
}

/// Débits de l'entonnoir dans l'instantané (`funnel_rates`).
#[derive(Debug, Clone, Serialize)]
pub struct FunnelRatesView {
    /// Fenêtre glissante des débits instantanés (ms).
    pub window_ms: u64,
    /// Tailles qui convertissent les compteurs en octets (P0).
    pub geometry: FunnelGeometry,
    /// Débits sur la fenêtre (`seconds` = écart mesuré, ≤ 5 s) ; null avant 0,5 s d'historique.
    pub instant: Option<FunnelRates>,
    /// Débits moyens de la session active (voir [`FunnelHistory`]) ; null avant le premier
    /// accrochage et pendant les 0,5 premières secondes.
    pub average: Option<FunnelRates>,
    /// Base des débits moyens (temps de réception actif, pauses exclues) :
    /// `temps_actif_depuis_premier_accrochage` (aucune session rattachée depuis le premier
    /// accrochage) ou `temps_actif_depuis_rattachement_session` (création, reprise explicite ou
    /// automatique de la session active ; au premier accrochage si elle l'a précédé).
    pub average_basis: &'static str,
    /// Instant (ms de session) du relevé de base des débits moyens.
    pub average_since_ms: Option<u64>,
    /// Instant (ms de session) où la fin des débits moyens a été figée : tous les chunks de la
    /// session active prouvés. Null tant qu'ils courent jusqu'à l'instantané.
    pub average_until_ms: Option<u64>,
}

// ---------------------------------------------------------------------- paquets par seconde

/// Identités gardées au plus par voie et par fenêtre (une seconde) : 4 096 paquets de données,
/// soit 227 images par seconde à 18 tuiles. Au-delà, les paquets sont comptés dans
/// `data_untracked` sans être classés. Mémoire : fenêtre courante et fenêtre précédente,
/// 2 × 4 voies × 4 096 × 8 octets = 256 Kio, allouée au démarrage de la trace seulement.
pub const PACKET_IDS_PER_LANE: usize = 4096;

/// Comptes d'une voie sur une fenêtre (ligne de trace `packets`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub struct LanePackets {
    pub lane: &'static str,
    /// Paquets de données remis au récepteur (hors invalides et pause).
    pub data: u64,
    /// Identités (bloc, ESI, fragment) distinctes parmi les paquets de données gardés.
    pub data_distinct: u64,
    /// Parmi elles, identités absentes de la fenêtre précédente : un état capté à cheval sur la
    /// limite de deux fenêtres n'y est compté qu'une fois. Σ `data_first_seen` sur une période
    /// = paquets distincts reçus, tant qu'un même paquet n'est pas réémis à moins de 2 s.
    pub data_first_seen: u64,
    /// Paquets de données dont l'identité avait déjà été vue dans la fenêtre.
    pub data_recaptures: u64,
    /// Paquets de données non classés : plafond d'identités de la fenêtre atteint.
    pub data_untracked: u64,
    /// Paquets de manifeste (sans identité distincte : le manifeste est répété).
    pub manifest: u64,
    /// Paquets de bourrage.
    pub idle: u64,
    /// Paquets refusés par le récepteur (champs invalides) ou ignorés pendant la pause.
    pub refused_or_paused: u64,
}

/// Contenu de la ligne de trace `packets`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct PacketsView {
    /// Début et fin de la fenêtre (ns, même horloge que `monotonic_ns`), instants d'ingestion.
    pub window_start_ns: u64,
    pub window_end_ns: u64,
    /// Plafond d'identités par voie et par fenêtre.
    pub ids_per_lane: u64,
    /// Voies B, H, V, D.
    pub lanes: [LanePackets; 4],
}

/// Fenêtre courante : identités vues et comptes par voie ; identités distinctes (triées) de la
/// fenêtre précédente.
pub struct PacketWindow {
    start_ns: u64,
    ids: [Vec<u64>; 4],
    previous: [Vec<u64>; 4],
    counts: [LanePackets; 4],
}

impl PacketWindow {
    /// Fenêtre vide commençant à `start_ns` ; seule allocation (identités préallouées).
    pub fn new(start_ns: u64) -> PacketWindow {
        PacketWindow {
            start_ns,
            ids: std::array::from_fn(|_| Vec::with_capacity(PACKET_IDS_PER_LANE)),
            previous: std::array::from_fn(|_| Vec::with_capacity(PACKET_IDS_PER_LANE)),
            counts: std::array::from_fn(|i| LanePackets {
                lane: lane_name_at(i),
                ..LanePackets::default()
            }),
        }
    }

    /// Identité d'un paquet de données : bloc (32 bits), ESI (24 bits), fragment (3 bits).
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

    /// Clôt la fenêtre à `end_ns`, rend ses comptes et repart vide ; ses identités distinctes
    /// deviennent la fenêtre précédente (tri et dédoublonnage en place, échange des tampons :
    /// aucune allocation).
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
            self.counts[k] = LanePackets {
                lane: lane_name_at(k),
                ..LanePackets::default()
            };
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

    #[test]
    fn identity_is_injective_on_the_v1_ranges() {
        let a = PacketWindow::identity(&data(0, 0, 7));
        let b = PacketWindow::identity(&data(0, 1, 0));
        let c = PacketWindow::identity(&data(1, 0, 0));
        let d = PacketWindow::identity(&data(u32::MAX - 1, vq_wire::MAX_ESI, 7));
        assert!(a < b && b < c && c < d);
        assert_eq!(d >> 32, u64::from(u32::MAX - 1));
    }

    #[test]
    fn window_counts_distinct_recaptures_and_overflow() {
        let mut w = PacketWindow::new(10);
        let new = IngestOutcome::Fragment(FragmentOutcome::New);
        for k in 0..5u8 {
            w.record(Lane::H, &data(1, 2, k), new);
        }
        // Trois recaptures, dont deux du même paquet.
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
        assert_eq!(h.data_first_seen, 5, "première fenêtre");
        let b = v.lanes[Lane::B.index()];
        assert_eq!((b.data, b.idle, b.refused_or_paused), (0, 1, 1));
        // État à cheval sur la limite : fragments 3 et 4 déjà vus dans la fenêtre précédente.
        for k in 3..7u8 {
            w.record(Lane::H, &data(1, 2, k), new);
        }
        let v = w.close(1_500_000_010);
        let h = v.lanes[Lane::H.index()];
        assert_eq!((h.data, h.data_distinct, h.data_recaptures), (4, 4, 0));
        assert_eq!(
            h.data_first_seen, 2,
            "seuls les fragments 5 et 6 sont nouveaux"
        );
        // Fenêtre suivante vide, mémoire bornée.
        let mut over = 0;
        for k in 0..(PACKET_IDS_PER_LANE as u32 + 10) {
            w.record(Lane::D, &data(0, k, 0), new);
            over += 1;
        }
        assert!(w.ids.iter().all(|v| v.capacity() == PACKET_IDS_PER_LANE));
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

    #[test]
    fn history_rates_need_half_a_second_and_a_first_lock() {
        let g = FunnelGeometry::v1_p0();
        let mut h = FunnelHistory::default();
        let mut f = Funnel {
            phy_packets_valid: Some(0),
            ..Funnel::default()
        };
        assert!(h.due(0, false));
        h.push(0, 0, false, f.clone());
        assert!(!h.due(100, false));
        assert!(
            h.due(100, true),
            "base du moyen attendue au premier accrochage"
        );
        h.push(100, 100, true, f.clone());
        assert_eq!(h.average_since_ms(), Some(100));
        assert_eq!(h.basis(), BASIS_FIRST_LOCK);
        f.phy_packets_valid = Some(1000);
        f.fragments_new = 500;
        assert!(h.instant(300, &f, &g).is_none(), "moins de 0,5 s");
        let r = h.instant(2_000, &f, &g).unwrap();
        assert_eq!(r.seconds, 2.0);
        assert_eq!(r.brut_recu_correct_octet_s, Some(1000.0 * 96.0 / 2.0));
        assert_eq!(r.nouveaux_octet_s, Some(500.0 * 32.0 / 2.0));
        let a = h.average(1_100, &f, &g).unwrap();
        assert_eq!(a.seconds, 1.0);
        assert_eq!(a.corrige_octet_s, Some(60_000.0));
        assert!(FunnelHistory::default().average(5_000, &f, &g).is_none());
    }

    fn at(valid: u64, bytes: u64, created: u64) -> Funnel {
        let mut f = Funnel {
            phy_packets_valid: Some(valid),
            bytes_verified: bytes,
            sessions_created: created,
            ..Funnel::default()
        };
        f.set_verified_at_attach(0);
        f
    }

    #[test]
    fn average_is_rebased_on_each_session_and_frozen_at_completion() {
        let g = FunnelGeometry::v1_p0();
        let mut h = FunnelHistory::default();
        h.push(0, 0, true, at(0, 0, 0));
        // Session A rattachée à 1 s : base au rattachement.
        h.rebase(1_000, 1_000, true, at(100, 0, 1));
        assert_eq!(
            (h.average_since_ms(), h.basis()),
            (Some(1_000), BASIS_SESSION_ATTACH)
        );
        assert!(h.average_until_ms().is_none());
        let a = h.average(3_000, &at(300, 4_000, 1), &g).unwrap();
        assert_eq!(a.seconds, 2.0);
        assert_eq!(a.utile_final_octet_s, Some(2_000.0));
        assert_eq!(a.brut_recu_correct_octet_s, Some(200.0 * 96.0 / 2.0));
        // A complète à 5 s : fin figée, le moyen ne bouge plus ensuite (queue exclue).
        h.freeze(5_000, 5_000, at(500, 8_000, 1));
        h.freeze(6_000, 6_000, at(600, 8_000, 1));
        assert_eq!(h.average_until_ms(), Some(5_000));
        let a = h.average(60_000, &at(9_000, 8_000, 1), &g).unwrap();
        assert_eq!(a.seconds, 4.0);
        assert_eq!(a.utile_final_octet_s, Some(2_000.0));
        assert_eq!(a.brut_recu_correct_octet_s, Some(400.0 * 96.0 / 4.0));
        // Session B rattachée à 10 s (temps actif 9 s) : nouvelle base, fin effacée ; seuls
        // ses octets comptent.
        h.rebase(10_000, 9_000, true, at(900, 0, 2));
        assert!(!h.is_frozen());
        let a = h.average(11_000, &at(1_000, 1_000, 2), &g).unwrap();
        assert_eq!(a.seconds, 2.0);
        assert_eq!(a.utile_final_octet_s, Some(500.0));
        // Révocation : le moyen court de nouveau.
        h.freeze(12_000, 12_000, at(1_100, 2_000, 2));
        h.unfreeze();
        assert!(h.average_until_ms().is_none());
    }

    #[test]
    fn session_attached_before_the_first_lock_takes_its_base_at_the_lock() {
        let g = FunnelGeometry::v1_p0();
        let mut h = FunnelHistory::default();
        // Reprise explicite avant toute image : pas de base (le temps d'acquisition n'entre pas
        // dans le moyen).
        h.rebase(0, 0, false, at(0, 0, 0));
        assert!(h.average_since_ms().is_none());
        assert!(h.due(10, true));
        h.push(800, 0, true, at(0, 0, 0));
        assert_eq!(
            (h.average_since_ms(), h.basis()),
            (Some(800), BASIS_SESSION_ATTACH)
        );
        assert!(
            h.average(400, &at(10, 0, 0), &g).is_none(),
            "moins de 0,5 s"
        );
        assert_eq!(h.average(1_000, &at(10, 0, 0), &g).unwrap().seconds, 1.0);
    }
}
