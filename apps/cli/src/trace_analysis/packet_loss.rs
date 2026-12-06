//! Perte par paquet émis : lignes `packets` du récepteur (paquets de données distincts vus pour
//! la première fois, par voie et par fenêtre d'environ une seconde) rapprochées, APRÈS COUP, des
//! paquets de données affichés par l'émetteur dans la même fenêtre (champ `data` de chaque état
//! neuf du journal `--txlog`, borné par `t_ns`).
//!
//! Définition, par voie, sur les fenêtres retenues (temps verrouillé, hors pause des deux côtés,
//! avant la fin du transfert, entièrement couvertes par le journal recalé) :
//!
//! ```text
//! taux de réception = Σ data_first_seen / Σ paquets de données affichés ;  perte = 1 − réception
//! ```
//!
//! Un état affiché à l'instant `t` (horloge de l'émetteur) est vu pour la première fois par le
//! récepteur à `t + décalage + délai`, délai ∈ [0, durée de l'état] (première capture pendant
//! l'affichage). La fenêtre du récepteur [A, B) correspond donc aux états affichés dans
//! [A − décalage + s, B − décalage + s) avec s ∈ [s_min, s_max] = [−(u + d), +u] : `u` =
//! incertitude déclarée du recalage (latence d'ingestion comprise), `d` = durée d'un état de la
//! voie (médiane des écarts entre états neufs du journal). À l'intérieur d'une suite de fenêtres
//! contiguës, un état vu à cheval sur deux fenêtres ne change pas la somme ; seuls les bords de
//! la suite sont ambigus. Par suite [A, B) : paquets affichés au moins dans
//! [A − décalage + s_max, B − décalage + s_min), au plus dans [A − décalage + s_min,
//! B − décalage + s_max) (encadrement exact si chaque état est vu avec un délai dans
//! l'intervalle). Les bornes du taux en découlent, avec les paquets non classés du récepteur
//! (plafond d'identités) et les paquets d'états réémis à moins de deux fenêtres
//! (`data_first_seen` ne les compte pas) ajoutés à la borne haute des paquets reçus ; la valeur
//! centrale prend le milieu de l'intervalle des décalages, fenêtre par fenêtre.
//!
//! Corrélation des pertes (indicateur simple, pas un test exact) : pertes centrales par bloc de
//! M fenêtres consécutives `L = affichés − vus`, indice de dispersion
//! `D = Σ (L − p̂·n)² / Σ n·p̂·(1 − p̂)` (≈ 1 pour des pertes indépendantes de probabilité p̂ par
//! paquet). L'attribution centrale d'un état à une fenêtre peut se tromper d'un état entier à
//! chaque borne, et ces erreurs dérivent lentement quand la caméra n'est pas en phase avec
//! l'écran : elles ne s'estiment pas sur les données. Elles ne font qu'AJOUTER de la variance (en
//! espérance), au plus `A = Σ (X_g + X_d)² / 4 / Σ n·p̂·(1 − p̂)`, où `X` = paquets affichés dans
//! l'intervalle des décalages autour d'une borne de bloc (variance d'une erreur bornée,
//! Popoviciu). D'où : « groupées » seulement si `D − A` dépasse le seuil haut ; « sous-dispersion »
//! si `D` est sous le seuil bas ; « compatible » si `D` est entre les deux seuils ; sinon non
//! concluant. La part des blocs sans perte et la plus longue suite de blocs avec pertes ne sont
//! pas calculées : le signe de `L` d'un bloc n'est pas mesurable à un état près.
//!
//! Sans journal mais avec un bilan `emission` recalé : repli global, émission supposée
//! stationnaire (`packets_data` de la voie / durée de l'émission, pauses réparties
//! uniformément), sans bornes ni corrélation. Sinon : `null`. Journal à lignes `present`
//! perdues : borne haute élargie du déficit de la voie (ligne `end`), ou `null`. Entrées
//! hostiles : tout est saturé ou vérifié, recherche dichotomique dans des sommes préfixes
//! (O(n log n)), aucune panique.

use std::collections::{HashMap, VecDeque};

use serde::Serialize;
use vq_rx::FunnelGeometry;

use super::{last_at_or_before, Counts, PauseIndex, Segment, TxInfo, TxLog, TxState, MAX_REPORTED};

/// Part minimale des images démodulées verrouillées pour qu'une fenêtre soit retenue.
pub const MIN_LOCKED_FRACTION: f64 = 0.9;
/// Fenêtres listées au plus dans `intervalles`.
const MAX_INTERVALS_LISTED: usize = 7_200;
/// Échelles (fenêtres par bloc) de l'indicateur de corrélation.
const SCALES: [usize; 7] = [1, 2, 4, 8, 16, 32, 64];
/// Blocs minimaux pour qu'une échelle soit interprétable.
const MIN_BLOCKS: usize = 10;

/// Quantile de χ²_k / k à `z` écarts-types (approximation de Wilson–Hilferty, bien meilleure
/// que `1 + z·√(2/k)` pour k petit : χ² est asymétrique).
fn chi2_ratio_quantile(k: f64, z: f64) -> f64 {
    let a = 2.0 / (9.0 * k);
    (1.0 - a + z * a.sqrt()).max(0.0).powi(3)
}
/// Tolérance de contiguïté de deux fenêtres (s).
const CONTIGUOUS_EPS: f64 = 1e-3;

const NAMES: [&str; 4] = ["B", "H", "V", "D"];

/// Fenêtres écartées, par motif (le premier motif rencontré, dans l'ordre des champs).
#[derive(Debug, Clone, Default, Serialize)]
pub struct Exclusions {
    /// Fenêtre commençant après la fin du transfert (`complete`, tous les chunks vérifiés).
    pub termine: u64,
    /// Fenêtre recouvrant une pause du récepteur.
    pub pause_recepteur: u64,
    /// Aucun relevé n'encadre la fenêtre (verrouillage inconnu).
    pub verrouillage_inconnu: u64,
    /// Moins de `MIN_LOCKED_FRACTION` des images démodulées verrouillées (ou, sans entonnoir
    /// PHY, aucun paquet valide).
    pub non_verrouille: u64,
    /// Fenêtre recalée (décalages compris) hors de la durée couverte par le journal.
    pub hors_journal: u64,
    /// Fenêtre recalée recouvrant une présentation en pause de l'émetteur.
    pub pause_emetteur: u64,
}

/// Indicateur de corrélation à une échelle.
#[derive(Debug, Clone, Serialize)]
pub struct ScaleStat {
    pub fenetres_par_bloc: usize,
    pub blocs: usize,
    /// Pertes attendues par bloc sous l'hypothèse d'indépendance (`p̂ · n̄`).
    pub pertes_attendues_par_bloc: f64,
    /// `D = Σ (L − p̂·n)² / Σ n·p̂·(1 − p̂)` (attribution aux bornes comprise).
    pub indice_dispersion: f64,
    /// Majorant de la part de `D` due à l'attribution des états aux bornes des blocs :
    /// `Σ (X_g + X_d)² / 4 / Σ n·p̂·(1 − p̂)`.
    pub attribution_max: f64,
    /// `D − attribution_max` : minorant de l'indice des seules pertes (en espérance).
    pub indice_min: f64,
    /// Seuils : quantiles de χ²_k / k à ±3 écarts-types, k = blocs (Wilson–Hilferty).
    pub seuil_haut: f64,
    pub seuil_bas: f64,
}

/// Corrélation des pertes d'une voie.
#[derive(Debug, Clone, Serialize)]
pub struct LossCorrelation {
    /// Probabilité de perte par paquet de l'hypothèse d'indépendance (taux central).
    pub p_independant: f64,
    pub echelles: Vec<ScaleStat>,
    /// Échelle du test de surdispersion (« pertes groupées ») : parmi les échelles éligibles
    /// (≥ 10 blocs, ≥ 1 perte attendue par bloc), celle où `attribution_max + max(seuil_haut, 2)`
    /// est le plus bas ; `null` si aucune.
    pub echelle_surdispersion: Option<usize>,
    /// Échelle des tests de compatibilité et de sous-dispersion : parmi les échelles éligibles,
    /// la plus grande dont le seuil haut est ≤ 2 (28 blocs ou plus), sinon celle qui a le plus
    /// de blocs ; `null` si aucune. Les deux choix sont fixés par la géométrie (blocs, majorant
    /// d'attribution), jamais par l'indice observé.
    pub echelle_retenue: Option<usize>,
    /// Indice, majorant de la part d'attribution et seuils à l'échelle retenue.
    pub indice_dispersion: Option<f64>,
    pub attribution_max: Option<f64>,
    pub seuil_haut: Option<f64>,
    pub seuil_bas: Option<f64>,
    pub verdict: String,
}

/// Perte par paquet émis d'une voie.
#[derive(Debug, Clone, Serialize)]
pub struct LanePacketLoss {
    pub voie: String,
    /// Fenêtres retenues où la voie a des comptes cohérents, et leur durée (s).
    pub fenetres: u64,
    pub secondes: f64,
    /// Sommes des champs de la ligne `packets` sur ces fenêtres.
    pub donnees_recues: u64,
    pub distincts: u64,
    pub premiere_vue: u64,
    pub recaptures: u64,
    pub non_classes: u64,
    /// `donnees_recues / premiere_vue` : captures par paquet distinct reçu.
    pub captures_par_paquet_distinct: Option<f64>,
    /// Durée d'un état de la voie (médiane du journal, s) et intervalle des décalages explorés.
    pub duree_etat_s: Option<f64>,
    pub decalage_min_s: Option<f64>,
    pub decalage_max_s: Option<f64>,
    /// Paquets de données affichés sur les mêmes fenêtres : valeur centrale (milieu des
    /// décalages), encadrement par suite de fenêtres contiguës (voir l'en-tête du module).
    pub emis: Option<u64>,
    pub emis_min: Option<u64>,
    pub emis_max: Option<u64>,
    /// Paquets de données d'états réémis à moins de deux fenêtres sur la même voie (ajoutés à la
    /// borne haute des paquets reçus).
    pub reemis_rapproches: Option<u64>,
    pub taux_reception: Option<f64>,
    /// Perte par paquet émis (valeur centrale) et ses bornes. Valeurs BRUTES : un taux hors de
    /// [0, 1] est signalé par `hors_domaine`, jamais tronqué en silence.
    pub taux_perte: Option<f64>,
    pub taux_perte_min: Option<f64>,
    pub taux_perte_max: Option<f64>,
    pub hors_domaine: bool,
    pub note: Option<String>,
    pub correlation: Option<LossCorrelation>,
}

/// Comptes d'une voie sur une fenêtre listée.
#[derive(Debug, Clone, Serialize)]
pub struct LaneInterval {
    pub voie: &'static str,
    pub donnees: u64,
    pub distincts: u64,
    pub premiere_vue: u64,
    pub recaptures: u64,
    pub non_classes: u64,
    /// Paquets de données affichés (décalage central) ; `null` sans journal recalé.
    pub emis: Option<u64>,
    /// `emis − premiere_vue` : peut être négatif (état vu dans la fenêtre voisine).
    pub pertes: Option<i64>,
}

/// Une fenêtre `packets`.
#[derive(Debug, Clone, Serialize)]
pub struct PacketInterval {
    pub segment: usize,
    pub t_debut_s: f64,
    pub t_fin_s: f64,
    pub retenue: bool,
    pub exclusion: Option<&'static str>,
    pub voies: Vec<LaneInterval>,
}

/// Perte par paquet émis (sortie `perte_par_paquet_emis`).
#[derive(Debug, Clone, Serialize)]
pub struct PacketLoss {
    /// `journal` (journal par présentation recalé), `bilan_stationnaire` (repli global : bilan
    /// `emission`, émission supposée stationnaire) ou `aucune`.
    pub methode: String,
    pub definition: String,
    pub alignement_methode: String,
    pub alignement_decalage_s: Option<f64>,
    pub alignement_incertitude_s: Option<f64>,
    pub seuil_verrouillage: f64,
    pub fenetres_lues: u64,
    pub fenetres_retenues: u64,
    pub secondes_retenues: f64,
    pub exclues: Exclusions,
    pub voies: Vec<LanePacketLoss>,
    pub intervalles: Vec<PacketInterval>,
    pub intervalles_non_listes: usize,
    pub avertissements: Vec<String>,
}

/// États d'une voie du journal en sommes préfixes : paquets de données et paquets d'états
/// réémis à moins de deux fenêtres.
struct LaneJournal {
    ts: Vec<f64>,
    cum: Vec<u64>,
    cum_reemit: Vec<u64>,
    /// Durée d'un état (médiane des écarts positifs).
    hold: Option<f64>,
}

#[derive(Clone, Copy, Default)]
struct Span {
    data: u64,
    reemit: u64,
}

impl LaneJournal {
    fn new(states: &[TxState], reemit_horizon: f64) -> LaneJournal {
        let n = states.len();
        let mut ts = Vec::with_capacity(n);
        let mut cum = Vec::with_capacity(n + 1);
        let mut cum_reemit = Vec::with_capacity(n + 1);
        cum.push(0u64);
        cum_reemit.push(0u64);
        // Fenêtre glissante des identités affichées dans les `reemit_horizon` dernières secondes.
        let mut recent: VecDeque<(f64, u64)> = VecDeque::new();
        let mut counts: HashMap<u64, u32> = HashMap::new();
        for s in states {
            while recent.front().is_some_and(|f| f.0 < s.t - reemit_horizon) {
                if let Some((_, id)) = recent.pop_front() {
                    if let Some(c) = counts.get_mut(&id) {
                        *c -= 1;
                        if *c == 0 {
                            counts.remove(&id);
                        }
                    }
                }
            }
            let reemit = s.first_id.is_some_and(|id| counts.contains_key(&id));
            if let Some(id) = s.first_id {
                recent.push_back((s.t, id));
                *counts.entry(id).or_insert(0) += 1;
            }
            ts.push(s.t);
            let last = |v: &Vec<u64>| v.last().copied().unwrap_or(0);
            cum.push(last(&cum).saturating_add(s.data));
            cum_reemit.push(last(&cum_reemit).saturating_add(if reemit { s.data } else { 0 }));
        }
        let mut gaps: Vec<f64> = ts
            .windows(2)
            .map(|w| w[1] - w[0])
            .filter(|g| g.is_finite() && *g > 0.0)
            .collect();
        gaps.sort_by(f64::total_cmp);
        LaneJournal {
            hold: gaps.get(gaps.len() / 2).copied(),
            ts,
            cum,
            cum_reemit,
        }
    }

    /// États affichés dans [t0, t1).
    fn span(&self, t0: f64, t1: f64) -> Span {
        if t1.is_nan() || t0.is_nan() || t1 <= t0 {
            return Span::default();
        }
        let i = self.ts.partition_point(|&t| t < t0);
        let j = self.ts.partition_point(|&t| t < t1);
        Span {
            data: self.cum[j].saturating_sub(self.cum[i]),
            reemit: self.cum_reemit[j].saturating_sub(self.cum_reemit[i]),
        }
    }
}

/// Une fenêtre retenue d'une voie, pour la corrélation.
#[derive(Clone, Copy)]
struct WinRec {
    a: f64,
    b: f64,
    rx: u64,
    em: u64,
    /// Paquets affichés dans l'intervalle des décalages autour de la borne gauche et de la
    /// borne droite : étendue de l'erreur d'attribution à chaque borne.
    xa: u64,
    xb: u64,
}

/// Journal de l'émetteur incomplet (calculé par l'appelant à partir des lignes `present` lues
/// et de la ligne `end`).
#[derive(Debug, Clone, Default)]
pub(super) struct JournalGap {
    /// Avertissement global.
    pub message: String,
    /// Lignes `present` manquantes à l'intérieur du journal (file pleine, numéros de
    /// présentation absents) : paquets affichés sous-comptés dans des fenêtres retenues.
    pub lines_lost: bool,
    /// Déficit de paquets de données par voie B, H, V, D : `packets_data` de la ligne `end` −
    /// Σ `data` des lignes `present` lues ; `None` si inconnu (pas de ligne `end`, voie absente).
    pub deficit: [Option<u64>; 4],
    /// Σ `data` des lignes `present` lues, par voie.
    pub present: [u64; 4],
}

/// Accumulateur d'une voie.
#[derive(Default)]
struct LaneAcc {
    windows: u64,
    seconds: f64,
    data: u64,
    distinct: u64,
    first: u64,
    recaptures: u64,
    untracked: u64,
    /// Paquets affichés : décalage central (somme par fenêtre), encadrement par suite.
    em_c: u64,
    em_lo: u64,
    em_hi: u64,
    /// Suite de fenêtres contiguës en cours : (segment, début, fin) sur l'axe commun.
    run: Option<(usize, f64, f64)>,
    reemit: u64,
    recs: Vec<WinRec>,
    stationary_em: f64,
}

impl LaneAcc {
    /// Ajoute l'encadrement de la suite en cours (journal de la voie, décalage, bornes des
    /// décalages) et la ferme.
    fn close_run(&mut self, j: &LaneJournal, offset: f64, s: (f64, f64)) {
        if let Some((_, a, b)) = self.run.take() {
            let (t0, t1) = (a - offset, b - offset);
            self.em_lo = self.em_lo.saturating_add(j.span(t0 + s.1, t1 + s.0).data);
            self.em_hi = self.em_hi.saturating_add(j.span(t0 + s.0, t1 + s.1).data);
        }
    }
}

/// Source des paquets affichés.
enum Emit<'a> {
    Journal {
        lanes: Vec<LaneJournal>,
        pauses: PauseIndex,
        last_t: f64,
        offset: f64,
        unc: f64,
        _log: &'a TxLog,
    },
    Stationary {
        /// Paquets de données affichés par seconde active, par voie.
        rates: [Option<f64>; 4],
        duration: f64,
        /// Temps en pause de l'émetteur (s), position inconnue sans journal.
        paused: f64,
        offset: f64,
    },
    None(String),
}

fn median_window(segments: &[Segment]) -> f64 {
    let mut d: Vec<f64> = segments
        .iter()
        .flat_map(|s| s.packet_windows.iter().map(|w| w.b - w.a))
        .filter(|x| x.is_finite() && *x > 0.0)
        .collect();
    d.sort_by(f64::total_cmp);
    d.get(d.len() / 2).copied().unwrap_or(1.0)
}

/// Analyse ; `None` si aucune trace ne porte de ligne `packets`.
#[allow(clippy::too_many_arguments)]
pub(super) fn analyze(
    segments: &[Segment],
    geom: &FunnelGeometry,
    log: Option<&TxLog>,
    tx: Option<&TxInfo>,
    align: (&str, Option<f64>, Option<f64>),
    total_chunks: Option<u64>,
    tx_journal_gap: Option<JournalGap>,
) -> Option<PacketLoss> {
    let total: usize = segments.iter().map(|s| s.packet_windows.len()).sum();
    if total == 0 {
        return None;
    }
    let (method, offset, unc) = align;
    let unc = unc.filter(|u| u.is_finite() && *u >= 0.0);
    let mut warnings: Vec<String> = Vec::new();
    let w_med = median_window(segments);
    let emit = match (log, offset) {
        (Some(l), Some(off)) if !l.states_without_data => Emit::Journal {
            lanes: l
                .states
                .iter()
                .map(|s| LaneJournal::new(s, 2.0 * w_med))
                .collect(),
            pauses: PauseIndex::new(l.pauses.clone()),
            last_t: l.last_t,
            offset: off,
            unc: unc.unwrap_or(0.0),
            _log: l,
        },
        (Some(_), Some(_)) => Emit::None(
            "journal de l'émetteur sans champ data par état (format antérieur) : paquets de données affichés par fenêtre inconnus".into(),
        ),
        (Some(_), None) => Emit::None(
            "aucun recalage émetteur → récepteur (ni --offset-s, ni UTC des deux côtés, ni simulation) : fenêtres non rapprochables".into(),
        ),
        (None, Some(off)) => match tx {
            Some(t) if t.lanes.iter().any(|l| l.data.is_some()) && t.seconds() > 0.0 => {
                let mut rates = [None; 4];
                for l in &t.lanes {
                    if let (Some(i), Some(d)) = (NAMES.iter().position(|n| *n == l.lane), l.data) {
                        rates[i] = Some(d as f64 / t.seconds());
                    }
                }
                if t.paused_s > 0.0 {
                    warnings.push(format!(
                        "bilan avec {:.3} s de pause de l'émetteur : leur position est inconnue sans journal ; la valeur centrale du repli les répartit uniformément sur l'émission, la note de chaque voie donne l'étendue selon leur position",
                        t.paused_s
                    ));
                }
                Emit::Stationary {
                    rates,
                    duration: t.duration_s,
                    paused: t.paused_s,
                    offset: off,
                }
            }
            _ => Emit::None(
                "ni journal --txlog, ni bilan emission donnant packets_data par voie : paquets de données affichés inconnus".into(),
            ),
        },
        (None, None) => Emit::None(
            "ni journal --txlog recalé, ni bilan emission recalé : perte par paquet émis non calculable (seuls les comptes du récepteur sont donnés)".into(),
        ),
    };
    let gap = tx_journal_gap.filter(|_| matches!(emit, Emit::Journal { .. }));
    if let Some(g) = &gap {
        warnings.push(g.message.clone());
    }

    // Décalages par voie (journal) : [−(u + d), +u].
    let shifts: [Option<(f64, f64)>; 4] = std::array::from_fn(|li| match &emit {
        Emit::Journal { lanes, unc, .. } => lanes[li].hold.map(|d| (-(unc + d), *unc)),
        _ => None,
    });

    let mut acc: [LaneAcc; 4] = std::array::from_fn(|_| LaneAcc::default());
    let mut excl = Exclusions::default();
    let mut retained = 0u64;
    let mut retained_s = 0.0f64;
    let mut intervals: Vec<PacketInterval> = Vec::new();
    let mut not_listed = 0usize;
    let mut read = 0u64;

    for (si, seg) in segments.iter().enumerate() {
        let pauses = PauseIndex::new(seg.pause_intervals());
        let t_fin = seg.finished_t(total_chunks);
        for w in &seg.packet_windows {
            read += 1;
            let (a, b) = (w.a, w.b);
            let (ca, cb) = (seg.offset + a, seg.offset + b);
            let reason = exclusion(seg, w.a, w.b, t_fin, &pauses, geom, &emit, &shifts, ca, cb);
            match reason {
                Some("termine") => excl.termine += 1,
                Some("pause_recepteur") => excl.pause_recepteur += 1,
                Some("verrouillage_inconnu") => excl.verrouillage_inconnu += 1,
                Some("non_verrouille") => excl.non_verrouille += 1,
                Some("hors_journal") => excl.hors_journal += 1,
                Some("pause_emetteur") => excl.pause_emetteur += 1,
                _ => {}
            }
            let mut lane_rows = Vec::new();
            if reason.is_none() {
                retained += 1;
                retained_s += cb - ca;
            }
            for (li, lw) in w.lanes.iter().enumerate() {
                let usable = reason.is_none() && lw.is_some();
                // Une fenêtre écartée (ou sans comptes de la voie) ferme la suite contiguë.
                if let (Emit::Journal { lanes, offset, .. }, Some(s)) = (&emit, shifts[li]) {
                    let la = &mut acc[li];
                    let contiguous = la
                        .run
                        .is_some_and(|(rs, _, rb)| rs == si && (ca - rb).abs() <= CONTIGUOUS_EPS);
                    if !(usable && contiguous) {
                        la.close_run(&lanes[li], *offset, s);
                    }
                    if usable {
                        la.run = Some(match la.run {
                            Some((rs, ra, _)) => (rs, ra, cb),
                            None => (si, ca, cb),
                        });
                    }
                }
                let Some(lw) = lw else {
                    continue;
                };
                let mut em_c: Option<u64> = None;
                if reason.is_none() {
                    let la = &mut acc[li];
                    la.windows += 1;
                    la.seconds += cb - ca;
                    la.data = la.data.saturating_add(lw.data);
                    la.distinct = la.distinct.saturating_add(lw.distinct);
                    la.first = la.first.saturating_add(lw.first_seen);
                    la.recaptures = la.recaptures.saturating_add(lw.recaptures);
                    la.untracked = la.untracked.saturating_add(lw.untracked);
                    match &emit {
                        Emit::Journal { lanes, offset, .. } if shifts[li].is_some() => {
                            let j = &lanes[li];
                            let (t0, t1) = (ca - offset, cb - offset);
                            let (lo, hi) = shifts[li].unwrap_or((0.0, 0.0));
                            let sc = (lo + hi) / 2.0;
                            let c = j.span(t0 + sc, t1 + sc);
                            la.em_c = la.em_c.saturating_add(c.data);
                            la.reemit = la.reemit.saturating_add(c.reemit);
                            la.recs.push(WinRec {
                                a: ca,
                                b: cb,
                                rx: lw.first_seen,
                                em: c.data,
                                xa: j.span(t0 + lo, t0 + hi).data,
                                xb: j.span(t1 + lo, t1 + hi).data,
                            });
                            em_c = Some(c.data);
                        }
                        Emit::Stationary { rates, .. } => {
                            if let Some(r) = rates[li] {
                                la.stationary_em += r * (cb - ca);
                            }
                        }
                        _ => {}
                    }
                }
                lane_rows.push(LaneInterval {
                    voie: NAMES[li],
                    donnees: lw.data,
                    distincts: lw.distinct,
                    premiere_vue: lw.first_seen,
                    recaptures: lw.recaptures,
                    non_classes: lw.untracked,
                    emis: em_c,
                    pertes: em_c.map(|e| {
                        i64::try_from(e)
                            .unwrap_or(i64::MAX)
                            .saturating_sub(i64::try_from(lw.first_seen).unwrap_or(i64::MAX))
                    }),
                });
            }
            if intervals.len() < MAX_INTERVALS_LISTED {
                intervals.push(PacketInterval {
                    segment: si,
                    t_debut_s: ca,
                    t_fin_s: cb,
                    retenue: reason.is_none(),
                    exclusion: reason,
                    voies: lane_rows,
                });
            } else {
                not_listed += 1;
            }
        }
    }

    let methode = match &emit {
        Emit::Journal { .. } => "journal",
        Emit::Stationary { .. } => "bilan_stationnaire",
        Emit::None(_) => "aucune",
    };
    if let Emit::None(why) = &emit {
        warnings.push(why.clone());
    }
    if let Emit::Stationary {
        duration, offset, ..
    } = &emit
    {
        warnings.push(format!(
            "repli global : paquets de données affichés = packets_data du bilan / durée de l'émission (pauses comprises, réparties uniformément) × durée des fenêtres retenues (émission supposée stationnaire sur [{offset:.3}, {:.3}] s) ; aucune borne d'alignement, aucune corrélation",
            offset + duration
        ));
    }
    if let Emit::Journal { lanes, offset, .. } = &emit {
        for (li, la) in acc.iter_mut().enumerate() {
            if let Some(s) = shifts[li] {
                la.close_run(&lanes[li], *offset, s);
            }
        }
    }
    let mut voies = Vec::new();
    for (li, la) in acc.iter().enumerate() {
        if la.windows == 0 {
            continue;
        }
        voies.push(lane_result(
            li,
            la,
            &emit,
            &shifts,
            gap.as_ref(),
            &mut warnings,
        ));
    }
    if retained == 0 {
        warnings.push("aucune fenêtre packets retenue (voir exclues)".into());
    }
    let definition = "par voie, sur les fenêtres retenues : taux de réception = Σ data_first_seen (paquets de données distincts vus pour la première fois par le récepteur) / paquets de données affichés par l'émetteur sur la même fenêtre recalée (Σ data des états neufs du journal, bornés par t_ns) ; perte = 1 − réception ; un état affiché à t est vu à t + décalage − s, s ∈ [−(u + durée d'un état), +u] (u = incertitude déclarée du recalage, latence d'ingestion comprise) ; valeur centrale : s au milieu, fenêtre par fenêtre ; bornes : encadrement des paquets affichés aux deux bords de chaque suite de fenêtres contiguës, plus paquets non classés et réémis à moins de deux fenêtres côté reçus ; recaptures exclues par construction (data_first_seen)".to_string();
    Some(PacketLoss {
        methode: methode.into(),
        definition,
        alignement_methode: method.into(),
        alignement_decalage_s: offset,
        alignement_incertitude_s: unc,
        seuil_verrouillage: MIN_LOCKED_FRACTION,
        fenetres_lues: read,
        fenetres_retenues: retained,
        secondes_retenues: retained_s,
        exclues: excl,
        voies,
        intervalles: intervals,
        intervalles_non_listes: not_listed,
        avertissements: warnings,
    })
}

/// Motif d'exclusion d'une fenêtre [a, b) (horloge du segment ; [ca, cb) sur l'axe commun).
#[allow(clippy::too_many_arguments)]
fn exclusion(
    seg: &Segment,
    a: f64,
    b: f64,
    t_fin: f64,
    pauses: &PauseIndex,
    geom: &FunnelGeometry,
    emit: &Emit<'_>,
    shifts: &[Option<(f64, f64)>; 4],
    ca: f64,
    cb: f64,
) -> Option<&'static str> {
    if a >= t_fin {
        return Some("termine");
    }
    if pauses.within(a, b) > 0.0 {
        return Some("pause_recepteur");
    }
    // Relevés qui encadrent la fenêtre (une ligne `packets` est écrite au même instant que la
    // ligne `progress` qui la clôt).
    let eps = 1e-6;
    let i = last_at_or_before(&seg.samples, a + eps);
    let j = seg.samples.partition_point(|s| s.t < b - eps);
    let (Some(i), true) = (i, j < seg.samples.len()) else {
        return Some("verrouillage_inconnu");
    };
    if j <= i {
        return Some("verrouillage_inconnu");
    }
    let c = Counts::between(&seg.samples[i], &seg.samples[j], geom);
    match (c.frames_locked, c.frames_demodulated) {
        (Some(l), Some(d)) => {
            if d == 0 || (l as f64) < MIN_LOCKED_FRACTION * d as f64 {
                return Some("non_verrouille");
            }
        }
        _ => match c.packets_valid {
            Some(v) if v > 0 => {}
            Some(_) => return Some("non_verrouille"),
            None => return Some("verrouillage_inconnu"),
        },
    }
    match emit {
        Emit::Journal {
            pauses: tx_pauses,
            last_t,
            offset,
            ..
        } => {
            let lo = shifts.iter().flatten().map(|s| s.0).fold(0.0f64, f64::min);
            let hi = shifts.iter().flatten().map(|s| s.1).fold(0.0f64, f64::max);
            let (t0, t1) = (ca - offset + lo, cb - offset + hi);
            if !(t0 >= 0.0 && t1 <= *last_t) {
                return Some("hors_journal");
            }
            if tx_pauses.within(t0, t1) > 0.0 {
                return Some("pause_emetteur");
            }
        }
        Emit::Stationary {
            duration, offset, ..
        } => {
            if !(ca - offset >= 0.0 && cb - offset <= *duration) {
                return Some("hors_journal");
            }
        }
        Emit::None(_) => {}
    }
    None
}

fn ratio(a: f64, b: f64) -> Option<f64> {
    (b > 0.0 && a.is_finite() && b.is_finite()).then(|| a / b)
}

fn push_note(out: &mut LanePacketLoss, msg: String) {
    out.note = Some(match out.note.take() {
        Some(n) => format!("{n} ; {msg}"),
        None => msg,
    });
}

fn lane_result(
    li: usize,
    la: &LaneAcc,
    emit: &Emit<'_>,
    shifts: &[Option<(f64, f64)>; 4],
    gap: Option<&JournalGap>,
    warnings: &mut Vec<String>,
) -> LanePacketLoss {
    let mut out = LanePacketLoss {
        voie: NAMES[li].into(),
        fenetres: la.windows,
        secondes: la.seconds,
        donnees_recues: la.data,
        distincts: la.distinct,
        premiere_vue: la.first,
        recaptures: la.recaptures,
        non_classes: la.untracked,
        captures_par_paquet_distinct: ratio(la.data as f64, la.first as f64),
        duree_etat_s: None,
        decalage_min_s: shifts[li].map(|s| s.0),
        decalage_max_s: shifts[li].map(|s| s.1),
        emis: None,
        emis_min: None,
        emis_max: None,
        reemis_rapproches: None,
        taux_reception: None,
        taux_perte: None,
        taux_perte_min: None,
        taux_perte_max: None,
        hors_domaine: false,
        note: None,
        correlation: None,
    };
    let rx_lo = la.first as f64;
    match emit {
        Emit::Journal { lanes, .. } => {
            out.duree_etat_s = lanes[li].hold;
            if shifts[li].is_none() {
                out.note = Some("moins de deux états neufs de la voie dans le journal : durée d'un état inconnue".into());
                return out;
            }
            let em_min = la.em_lo;
            // Lignes `present` perdues : les paquets affichés manquants (déficit de la voie, où
            // qu'ils soient) ne peuvent qu'augmenter les affichés ; la borne basse des affichés
            // reste valable, la borne haute est élargie du déficit, ou inconnue. Valeur
            // centrale : corrigée au prorata du déficit (lignes perdues supposées réparties
            // uniformément), sans correction si le déficit est inconnu.
            let lost_lines = gap.filter(|g| g.lines_lost);
            let (em_c, em_max) = match lost_lines {
                Some(g) => {
                    let c = match g.deficit[li] {
                        Some(d) if g.present[li] > 0 => {
                            let k = (g.present[li] as f64 + d as f64) / g.present[li] as f64;
                            (la.em_c as f64 * k).round() as u64
                        }
                        _ => la.em_c,
                    };
                    (c, g.deficit[li].map(|d| la.em_hi.saturating_add(d)))
                }
                None => (la.em_c, Some(la.em_hi)),
            };
            out.emis = Some(em_c);
            out.emis_min = Some(em_min);
            out.emis_max = em_max;
            out.reemis_rapproches = Some(la.reemit);
            let rx_hi = la
                .first
                .saturating_add(la.untracked)
                .saturating_add(la.reemit) as f64;
            out.taux_reception = ratio(rx_lo, em_c as f64);
            out.taux_perte = out.taux_reception.map(|r| 1.0 - r);
            out.taux_perte_min = ratio(rx_hi, em_min as f64).map(|r| 1.0 - r);
            out.taux_perte_max = em_max.and_then(|m| ratio(rx_lo, m as f64).map(|r| 1.0 - r));
            if em_c == 0 {
                out.note = Some("aucun paquet de données affiché sur les fenêtres retenues".into());
            }
            if let Some(g) = lost_lines {
                push_note(
                    &mut out,
                    match g.deficit[li] {
                        Some(d) => format!(
                            "journal incomplet (lignes present perdues) : borne haute des paquets affichés élargie de {d} (déficit de la voie : packets_data de la ligne end − Σ data des lignes present) ; valeur centrale corrigée au prorata du déficit ({} affichés lus → {em_c}), en supposant les lignes perdues réparties uniformément ; emis par fenêtre (intervalles) non corrigé",
                            la.em_c
                        ),
                        None => "journal incomplet (lignes present perdues) et déficit de la voie inconnu (pas de ligne end) : borne haute de la perte null, valeur centrale sous-estimée (non corrigée)".into(),
                    },
                );
            }
            if la.reemit > 0 {
                warnings.push(format!(
                    "voie {} : {} paquet(s) de données d'états réémis à moins de deux fenêtres (data_first_seen ne les compte pas) : borne basse de la perte élargie",
                    NAMES[li], la.reemit
                ));
            }
            out.correlation = correlation(&la.recs, out.taux_perte);
            // Une perte dont la borne basse est nulle n'est pas établie : l'indice ne décrit
            // alors que des artefacts d'attribution.
            if let (Some(c), Some(lo)) = (out.correlation.as_mut(), out.taux_perte_min) {
                if lo <= 0.0 {
                    c.verdict = format!(
                        "aucune perte établie (borne basse du taux {lo:.4} ≤ 0) : indice non interprétable ; {}",
                        c.verdict
                    );
                }
            }
            // Lignes perdues : les affichés par fenêtre sont sous-comptés là où elles manquent,
            // ce qui ajoute une dispersion qui n'est pas due aux pertes.
            if let (Some(c), Some(_)) = (out.correlation.as_mut(), lost_lines) {
                c.verdict = format!(
                    "non concluant : journal incomplet (lignes present perdues), paquets affichés sous-comptés dans des fenêtres inconnues ; indicateur brut : {}",
                    c.verdict
                );
            }
        }
        Emit::Stationary {
            rates,
            duration,
            paused,
            ..
        } => {
            if rates[li].is_some() && la.stationary_em > 0.0 {
                // `stationary_em` = débit actif × durée des fenêtres : vrai seulement si aucune
                // pause n'y tombe. Position des pauses inconnue : valeur centrale = pauses
                // réparties uniformément (débit moyen sur toute l'émission) ; étendue selon leur
                // position : de toutes hors des fenêtres à toutes dedans.
                let frac = if *duration > 0.0 {
                    (paused / duration).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                let em = la.stationary_em * (1.0 - frac);
                out.emis = Some(em.round() as u64);
                out.taux_reception = ratio(rx_lo, em);
                out.taux_perte = out.taux_reception.map(|r| 1.0 - r);
                out.note = Some("repli global (bilan, émission supposée stationnaire) : ni bornes, ni corrélation".into());
                if *paused > 0.0 && la.seconds > 0.0 {
                    let rate = la.stationary_em / la.seconds;
                    let em_all_in = rate * (la.seconds - paused).max(0.0);
                    // Toutes les pauses dans les fenêtres : moins d'affichés, perte la plus basse.
                    let lowest = ratio(rx_lo, em_all_in).map(|r| 1.0 - r);
                    let highest = ratio(rx_lo, la.stationary_em).map(|r| 1.0 - r);
                    push_note(
                        &mut out,
                        format!(
                            "{paused:.3} s de pause de l'émetteur, position inconnue : réparties uniformément dans la valeur centrale ; selon leur position, la perte irait de {} (toutes les pauses dans les fenêtres retenues) à {} (aucune) ; biais possible dans les deux sens",
                            fmt(lowest),
                            fmt(highest)
                        ),
                    );
                }
            } else {
                out.note = Some("paquets de données affichés de la voie inconnus".into());
            }
        }
        Emit::None(_) => {}
    }
    let outside = |v: Option<f64>| v.is_some_and(|x| !(0.0..=1.0).contains(&x));
    if outside(out.taux_perte) || outside(out.taux_perte_min) || outside(out.taux_perte_max) {
        out.hors_domaine = true;
        let msg = if outside(out.taux_perte) {
            format!(
                "voie {} : taux de perte hors de [0, 1] (central {}, bornes {} à {}) : plus de paquets vus pour la première fois qu'affichés sur les fenêtres recalées — recalage, durée d'état ou réémissions à revoir ; valeurs brutes, non tronquées",
                NAMES[li],
                fmt(out.taux_perte),
                fmt(out.taux_perte_min),
                fmt(out.taux_perte_max)
            )
        } else {
            format!(
                "voie {} : borne du taux de perte hors de [0, 1] (central {}, bornes {} à {}) : l'encadrement contient {} ; valeurs brutes, non tronquées",
                NAMES[li],
                fmt(out.taux_perte),
                fmt(out.taux_perte_min),
                fmt(out.taux_perte_max),
                if outside(out.taux_perte_min) {
                    "une perte nulle"
                } else {
                    "une perte totale"
                }
            )
        };
        out.note = Some(match out.note.take() {
            Some(n) => format!("{n} ; {msg}"),
            None => msg.clone(),
        });
        warnings.push(msg);
    }
    out
}

fn fmt(v: Option<f64>) -> String {
    v.map_or("—".into(), |x| format!("{x:.4}"))
}

/// Bloc de fenêtres contiguës : pertes centrales, paquets affichés (centraux), majorant de la
/// variance d'attribution aux deux bornes du bloc.
#[derive(Clone, Copy)]
struct Block {
    loss: f64,
    em: f64,
    attr: f64,
}

/// Indicateur de corrélation (voir l'en-tête du module).
fn correlation(recs: &[WinRec], p: Option<f64>) -> Option<LossCorrelation> {
    let p = p?;
    if recs.is_empty() {
        return None;
    }
    let empty = |verdict: String, scales: Vec<ScaleStat>| LossCorrelation {
        p_independant: p,
        echelles: scales,
        echelle_surdispersion: None,
        echelle_retenue: None,
        indice_dispersion: None,
        attribution_max: None,
        seuil_haut: None,
        seuil_bas: None,
        verdict,
    };
    if !(p > 0.0 && p < 1.0) {
        return Some(empty(
            format!(
                "taux central {p:.4} hors de ]0, 1[ : aucune perte mesurée (ou incohérence), indice de dispersion indéfini"
            ),
            Vec::new(),
        ));
    }
    // Suites de fenêtres contiguës, sans leur première ni leur dernière fenêtre : leur
    // attribution centrale dépend d'états vus dans une fenêtre écartée (bord de suite), ce qui
    // fabriquerait une perte ou un excès isolé.
    let mut runs: Vec<&[WinRec]> = Vec::new();
    let mut start = 0usize;
    for k in 1..=recs.len() {
        if k == recs.len() || (recs[k].a - recs[k - 1].b).abs() > CONTIGUOUS_EPS {
            if k - start > 2 {
                runs.push(&recs[start + 1..k - 1]);
            }
            start = k;
        }
    }
    // Blocs de M fenêtres. L'erreur d'attribution d'un bloc est la différence des erreurs à ses
    // deux bornes ; chacune est comprise dans un intervalle d'étendue X (paquets affichés dans
    // l'intervalle des décalages autour de la borne), d'où une variance ≤ (X_g + X_d)² / 4 quelle
    // que soit sa loi, sa dérive ou son autocorrélation.
    let blocks_of = |m: usize| -> Vec<Block> {
        let mut out = Vec::new();
        for run in &runs {
            for chunk in run.chunks_exact(m) {
                let em: u64 = chunk.iter().fold(0u64, |s, r| s.saturating_add(r.em));
                let rx: u64 = chunk.iter().fold(0u64, |s, r| s.saturating_add(r.rx));
                let x = chunk[0].xa.saturating_add(chunk[m - 1].xb) as f64;
                out.push(Block {
                    loss: em as f64 - rx as f64,
                    em: em as f64,
                    attr: x * x / 4.0,
                });
            }
        }
        out
    };
    let mut scales: Vec<ScaleStat> = Vec::new();
    for &m in &SCALES {
        let blocks = blocks_of(m);
        if blocks.len() < 2 {
            break;
        }
        let denom: f64 = blocks.iter().map(|b| b.em * p * (1.0 - p)).sum();
        if denom <= 0.0 {
            continue;
        }
        let nb = blocks.len() as f64;
        let num: f64 = blocks.iter().map(|b| (b.loss - p * b.em).powi(2)).sum();
        let attr: f64 = blocks.iter().map(|b| b.attr).sum::<f64>() / denom;
        let d = num / denom;
        scales.push(ScaleStat {
            fenetres_par_bloc: m,
            blocs: blocks.len(),
            pertes_attendues_par_bloc: blocks.iter().map(|b| b.em * p).sum::<f64>() / nb,
            indice_dispersion: d,
            attribution_max: attr,
            indice_min: d - attr,
            seuil_haut: chi2_ratio_quantile(nb, 3.0),
            seuil_bas: chi2_ratio_quantile(nb, -3.0),
        });
    }
    // Échelles choisies d'après la seule géométrie (nombre de blocs, pertes attendues, majorant
    // d'attribution), jamais d'après l'indice observé ; un seul test par conclusion.
    // - Surdispersion : l'échelle où le niveau à franchir `A + max(seuil haut, 2)` est le plus bas.
    // - Compatibilité et sous-dispersion : la plus grande échelle dont le seuil haut est ≤ 2
    //   (l'attribution aux bornes, constante par bloc, y pèse le moins), sinon celle qui a le
    //   plus de blocs.
    let eligible: Vec<&ScaleStat> = scales
        .iter()
        .filter(|s| s.blocs >= MIN_BLOCKS && s.pertes_attendues_par_bloc >= 1.0)
        .collect();
    let level = |s: &ScaleStat| s.attribution_max + s.seuil_haut.max(2.0);
    let over = eligible
        .iter()
        .min_by(|x, y| level(x).total_cmp(&level(y)))
        .map(|s| (*s).clone());
    let chosen = eligible
        .iter()
        .rev()
        .find(|s| s.seuil_haut <= 2.0)
        .or_else(|| eligible.iter().max_by_key(|s| s.blocs))
        .map(|s| (*s).clone());
    let (Some(s), Some(g)) = (chosen, over) else {
        return Some(empty(
            format!(
                "non concluant : aucune échelle n'a à la fois ≥ {MIN_BLOCKS} blocs et ≥ 1 perte attendue par bloc (fenêtres trop peu nombreuses ou pertes trop rares)"
            ),
            scales,
        ));
    };
    let (m, nb, d, a, hi, lo) = (
        s.fenetres_par_bloc,
        s.blocs,
        s.indice_dispersion,
        s.attribution_max,
        s.seuil_haut,
        s.seuil_bas,
    );
    let g_floor = g.seuil_haut.max(2.0);
    let verdict = if g.indice_min > g_floor {
        format!(
            "pertes groupées : surdispersion (indice {:.2}, dont au plus {:.2} dû à l'attribution des états aux bornes des blocs, soit au moins {:.2} > {g_floor:.2} à l'échelle de {} fenêtre(s), {} blocs) ; un modèle à pertes indépendantes n'est pas plausible",
            g.indice_dispersion, g.attribution_max, g.indice_min, g.fenetres_par_bloc, g.blocs
        )
    } else if d < lo {
        format!(
            "sous-dispersion : indice {d:.2} < seuil bas {lo:.2} à l'échelle de {m} fenêtre(s) ({nb} blocs) : pertes plus régulières que des pertes indépendantes (périodiques ?) ; un modèle à pertes indépendantes n'est pas plausible"
        )
    } else if d <= hi && hi <= 2.0 {
        if d - a >= lo {
            format!(
                "compatible avec des pertes indépendantes : indice {d:.2} entre {lo:.2} et {hi:.2} à l'échelle de {m} fenêtre(s) ({nb} blocs), attribution aux bornes au plus {a:.2}"
            )
        } else {
            format!(
                "compatible avec des pertes indépendantes : indice {d:.2} ≤ seuil haut {hi:.2} à l'échelle de {m} fenêtre(s) ({nb} blocs), pas de surdispersion ; une sous-dispersion n'est pas exclue (l'attribution des états aux bornes peut contribuer jusqu'à {a:.2} à l'indice)"
            )
        }
    } else if d > hi && d - a > hi {
        format!(
            "indéterminé : surdispersion modérée (indice entre {:.2} et {d:.2}, seuil haut {hi:.2}, moins de 2) à l'échelle de {m} fenêtre(s) ({nb} blocs)",
            d - a
        )
    } else if d > hi {
        format!(
            "non concluant : indice {d:.2} > seuil haut {hi:.2} à l'échelle de {m} fenêtre(s) ({nb} blocs), mais l'attribution des états aux bornes des blocs peut en expliquer jusqu'à {a:.2} : pertes indépendantes et pertes groupées ne sont pas séparables sur cette durée"
        )
    } else {
        format!(
            "non concluant : seuil haut {hi:.2} > 2 à l'échelle de {m} fenêtre(s) ({nb} blocs) : trop peu de blocs pour distinguer des pertes indépendantes de pertes groupées (indice {d:.2})"
        )
    };
    Some(LossCorrelation {
        p_independant: p,
        echelle_surdispersion: Some(g.fenetres_par_bloc),
        echelles: scales,
        echelle_retenue: Some(m),
        indice_dispersion: Some(d),
        attribution_max: Some(a),
        seuil_haut: Some(hi),
        seuil_bas: Some(lo),
        verdict,
    })
}

/// Lignes de texte du rapport.
pub(super) fn print(
    out: &mut dyn std::io::Write,
    r: &PacketLoss,
    tag: &str,
) -> std::io::Result<()> {
    writeln!(
        out,
        "{tag} perte par paquet émis (méthode {}, recalage {} décalage {} s ± {} s) : {} fenêtres packets lues, {} retenues ({:.1} s) ; exclues : terminé {}, pause récepteur {}, verrouillage inconnu {}, non verrouillé {}, hors journal {}, pause émetteur {}",
        r.methode,
        r.alignement_methode,
        r.alignement_decalage_s.map_or("—".into(), |v| format!("{v:.3}")),
        r.alignement_incertitude_s.map_or("—".into(), |v| format!("{v:.3}")),
        r.fenetres_lues,
        r.fenetres_retenues,
        r.secondes_retenues,
        r.exclues.termine,
        r.exclues.pause_recepteur,
        r.exclues.verrouillage_inconnu,
        r.exclues.non_verrouille,
        r.exclues.hors_journal,
        r.exclues.pause_emetteur
    )?;
    let pct = |v: Option<f64>| v.map_or("—".into(), |x| format!("{:.2} %", x * 100.0));
    for v in &r.voies {
        writeln!(
            out,
            "  voie {} : {} paquets de données reçus, {} vus pour la première fois ({} capture(s) par paquet distinct), {} non classés ; affichés {} (de {} à {}) ; perte par paquet émis {} (de {} à {}){}",
            v.voie,
            v.donnees_recues,
            v.premiere_vue,
            v.captures_par_paquet_distinct.map_or("—".into(), |x| format!("{x:.2}")),
            v.non_classes,
            v.emis.map_or("—".into(), |x| x.to_string()),
            v.emis_min.map_or("—".into(), |x| x.to_string()),
            v.emis_max.map_or("—".into(), |x| x.to_string()),
            pct(v.taux_perte),
            pct(v.taux_perte_min),
            pct(v.taux_perte_max),
            if v.hors_domaine { " — HORS DE [0, 1], voir la note" } else { "" }
        )?;
        if let Some(c) = &v.correlation {
            writeln!(out, "    corrélation : {}", c.verdict)?;
        }
        if let Some(n) = &v.note {
            writeln!(out, "    note : {n}")?;
        }
    }
    for w in r.avertissements.iter().take(MAX_REPORTED) {
        writeln!(out, "  avertissement : {w}")?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::chi2_ratio_quantile;

    /// Quantiles de χ²_k / k : valeurs de référence (quantiles 0,135 % et 99,865 % calculés par
    /// la fonction gamma incomplète régularisée) à 0,01 près ; le seuil haut passe sous 2 à
    /// 28 blocs.
    #[test]
    fn chi2_quantiles_match_tables() {
        // χ²_33 : 99,865 % = 62,75 ; 0,135 % = 13,83.
        assert!((chi2_ratio_quantile(33.0, 3.0) - 62.75 / 33.0).abs() < 0.01);
        assert!((chi2_ratio_quantile(33.0, -3.0) - 13.83 / 33.0).abs() < 0.01);
        // χ²_100 : 99,865 % = 147,79.
        assert!((chi2_ratio_quantile(100.0, 3.0) - 1.4779).abs() < 0.01);
        assert!(chi2_ratio_quantile(27.0, 3.0) > 2.0);
        assert!(chi2_ratio_quantile(28.0, 3.0) <= 2.0);
        // Jamais négatif, même pour k très petit.
        assert!(chi2_ratio_quantile(1.0, -3.0) >= 0.0);
    }
}
