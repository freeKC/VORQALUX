//! Comptes de présentation du profil rapide FF1 (ADR 0012, lot L5), communs au chemin fenêtre
//! et au chemin hors écran : tenue de `hold` rafraîchissements par état, détection des états
//! prolongés, une ligne `state` de journal par état réellement présenté.
//!
//! Règles (reprises de `lab-tx`, `research/lab/docs/EMETTEUR.md` §4 et §7) :
//! - une présentation par rafraîchissement ; un état reçoit au moins sa tenue, jamais moins
//!   (sauf arrêt : `truncated`) ; aucun état n'est sauté ;
//! - état suivant non prêt quand la tenue est atteinte : l'état courant est re-présenté
//!   (`underflow`), il est prolongé ;
//! - intervalle d'acquisition > 1,5 période : `round(intervalle / période) − 1`
//!   rafraîchissements manqués estimés (borne haute), attribués à l'état affiché ; ceux
//!   détectés à la PREMIÈRE présentation d'un état (`missed_at_boundary`) peuvent appartenir à
//!   l'état précédent (file de profondeur 1) : un état prolongé seulement par eux est
//!   `prolonged_uncertain`.
//!
//! Aucune information de réception : l'émetteur est aveugle.

use serde::Serialize;

use super::fast_prod::{BlockCounts, PreparedState, StateType};

/// Identité et coûts d'un état présenté (sans l'image).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct StateMeta {
    pub seq: u64,
    pub counter: u32,
    /// Type de l'état (session mêlée seulement).
    pub kind: Option<StateType>,
    pub tour: u64,
    pub window: u32,
    pub counts: BlockCounts,
    pub symbols_ms: f64,
    pub render_ms: f64,
    pub prep_ms: f64,
    pub ready_ns: u64,
    /// Écriture dans la texture (chemin fenêtre seulement).
    pub upload_ms: Option<f64>,
    /// Empreinte de l'image (chemin hors écran seulement).
    pub sha256: Option<String>,
}

impl StateMeta {
    pub fn of(s: &PreparedState) -> StateMeta {
        StateMeta {
            seq: s.seq,
            counter: s.counter,
            kind: s.kind,
            tour: s.tour,
            window: s.window,
            counts: s.counts,
            symbols_ms: s.symbols_ms,
            render_ms: s.render_ms,
            prep_ms: s.prep_ms,
            ready_ns: s.ready_ns,
            upload_ms: None,
            sha256: None,
        }
    }
}

/// Ligne `state` du journal (format `vorqalux-ff1-txlog-1`, voir `fast_log`).
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct StateRecord {
    #[serde(rename = "type")]
    pub kind: &'static str,
    /// Rang de l'état dans l'émission (0, 1, 2… sans trou).
    pub seq: u64,
    /// Compteur du bandeau (`[8..12]`).
    pub counter: u32,
    pub tour: u64,
    pub window: u32,
    /// Session mêlée seulement (révision FF1-H § 3) : rang du type de l'état dans le programme
    /// (`T[compteur mod p]`), sa cellule et son code. Absents à un type (journal inchangé).
    /// La clé `type` étant déjà celle de la nature de la ligne, le rang s'appelle `type_index`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub type_index: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cell: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub code: Option<u8>,
    /// Tenue demandée (rafraîchissements).
    pub hold: u32,
    /// Présentations de l'état (re-présentations comprises).
    pub presents: u32,
    /// Présentations au-delà de la tenue faute d'état suivant prêt.
    pub underflow_presents: u32,
    /// Rafraîchissements manqués estimés pendant l'affichage (borne haute).
    pub missed_est: u32,
    /// Part de `missed_est` détectée à la première présentation de l'état.
    pub missed_at_boundary: u32,
    /// Durée estimée en rafraîchissements : présentations + manqués.
    pub refreshes_est: u32,
    /// Affiché plus longtemps que sa tenue (état suivant non prêt, ou manqués hors frontière).
    pub prolonged: bool,
    /// Prolongé seulement par des manqués de frontière : imputation incertaine à ±1 état.
    pub prolonged_uncertain: bool,
    /// Coupé par l'arrêt avant sa tenue (ni prolongé ni raccourci : à exclure des durées).
    pub truncated: bool,
    pub first_present: u64,
    pub last_present: u64,
    /// Horloge monotone (ns) : acquisition de la première et de la dernière présentation, fin de
    /// la préparation. Chemin hors écran : horloge SIMULÉE (sauf `--paced`).
    pub t_first_ns: u64,
    pub t_last_ns: u64,
    pub t_ready_ns: u64,
    /// Avance de la préparation sur la première présentation (ms) ; absente quand l'horloge
    /// des présentations est simulée (hors écran non cadencé).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lead_ms: Option<f64>,
    pub prep_ms: f64,
    pub symbols_ms: f64,
    pub render_ms: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub upload_ms: Option<f64>,
    pub manifest_blocks: u32,
    pub data_blocks: u32,
    pub catchup_blocks: u32,
    pub padding_blocks: u32,
    pub data_symbols: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sha256: Option<String>,
}

#[derive(Debug, Clone)]
struct Current {
    meta: StateMeta,
    presents: u32,
    underflow_presents: u32,
    missed_est: u32,
    missed_at_boundary: u32,
    first_present: u64,
    last_present: u64,
    t_first: u64,
    t_last: u64,
}

/// Bilan des présentations (côté émetteur).
#[derive(Debug, Clone, Default, Serialize, PartialEq)]
pub struct PresentSummary {
    pub presents: u64,
    pub underflow_presents: u64,
    pub late_presents: u64,
    pub missed_refreshes_est: u64,
    /// États dont au moins une présentation a eu lieu.
    pub states_presented: u64,
    /// États ayant reçu leur tenue complète (non coupés par l'arrêt).
    pub states_complete: u64,
    pub states_prolonged: u64,
    pub states_prolonged_uncertain: u64,
    pub states_truncated: u64,
    /// Part des états complets prolongés (critère de l'ADR : ≤ 2 % à l'écran).
    pub prolonged_ratio: Option<f64>,
    /// Durée entre la première et la dernière acquisition (s).
    pub span_s: f64,
    /// États présentés par seconde sur cette durée.
    pub states_per_s: Option<f64>,
    pub prep_ms: Quantiles,
    pub symbols_ms: Quantiles,
    pub render_ms: Quantiles,
    pub upload_ms: Option<Quantiles>,
    /// Avance minimale de la préparation sur la première présentation (ms).
    pub lead_ms_min: Option<f64>,
}

/// Quantiles d'une série (ms).
#[derive(Debug, Clone, Default, Serialize, PartialEq)]
pub struct Quantiles {
    pub n: usize,
    pub mean: f64,
    pub p50: f64,
    pub p90: f64,
    pub p99: f64,
    pub max: f64,
}

impl Quantiles {
    /// Quantile par rang le plus proche (`⌈q·n⌉`-ième valeur triée).
    pub fn of(values: &[f64]) -> Quantiles {
        if values.is_empty() {
            return Quantiles::default();
        }
        let mut v = values.to_vec();
        v.sort_by(f64::total_cmp);
        let n = v.len();
        let q = |p: f64| v[((p * n as f64).ceil() as usize).clamp(1, n) - 1];
        Quantiles {
            n,
            mean: v.iter().sum::<f64>() / n as f64,
            p50: q(0.5),
            p90: q(0.9),
            p99: q(0.99),
            max: v[n - 1],
        }
    }
}

/// Comptes de présentation.
#[derive(Debug, Clone)]
pub struct Presenter {
    hold: u32,
    period_ns: f64,
    real_clock: bool,
    cur: Option<Current>,
    present_index: u64,
    last_acquire: Option<u64>,
    first_acquire: Option<u64>,
    sum: PresentSummary,
    prep: Vec<f64>,
    symbols: Vec<f64>,
    render: Vec<f64>,
    upload: Vec<f64>,
}

impl Presenter {
    /// Tenue `hold` à la fréquence `hz` ; `real_clock` : instants de présentation lus sur
    /// l'horloge monotone (écran, hors écran cadencé), sinon simulés.
    pub fn new(hold: u32, hz: f64, real_clock: bool) -> Presenter {
        Presenter {
            hold,
            period_ns: 1e9 / hz,
            real_clock,
            cur: None,
            present_index: 0,
            last_acquire: None,
            first_acquire: None,
            sum: PresentSummary::default(),
            prep: Vec::new(),
            symbols: Vec::new(),
            render: Vec::new(),
            upload: Vec::new(),
        }
    }

    /// Vrai quand l'état courant a reçu sa tenue (ou qu'aucun n'est affiché).
    pub fn needs_next(&self) -> bool {
        self.cur.as_ref().is_none_or(|c| c.presents >= self.hold)
    }

    /// Rang du prochain état attendu.
    pub fn current_seq(&self) -> Option<u64> {
        self.cur.as_ref().map(|c| c.meta.seq)
    }

    /// Passe à l'état `meta` ; rend la ligne de l'état quitté.
    pub fn switch_to(&mut self, meta: StateMeta) -> Option<StateRecord> {
        let old = self.cur.take().map(|c| self.close(c));
        self.cur = Some(Current {
            meta,
            presents: 0,
            underflow_presents: 0,
            missed_est: 0,
            missed_at_boundary: 0,
            first_present: 0,
            last_present: 0,
            t_first: 0,
            t_last: 0,
        });
        old
    }

    /// Une présentation de l'état courant, tampon acquis à `acquire_ns` ; `underflow` : état
    /// suivant non prêt alors que la tenue était atteinte. Rend les manqués estimés.
    pub fn on_present(&mut self, acquire_ns: u64, underflow: bool) -> u32 {
        let missed = match self.last_acquire {
            Some(prev) => {
                let dt = acquire_ns.saturating_sub(prev) as f64;
                if dt > 1.5 * self.period_ns {
                    ((dt / self.period_ns).round() as u32).saturating_sub(1)
                } else {
                    0
                }
            }
            None => 0,
        };
        if missed > 0 {
            self.sum.late_presents += 1;
            self.sum.missed_refreshes_est += u64::from(missed);
        }
        self.last_acquire = Some(acquire_ns);
        self.first_acquire.get_or_insert(acquire_ns);
        let idx = self.present_index;
        self.present_index += 1;
        self.sum.presents += 1;
        if underflow {
            self.sum.underflow_presents += 1;
        }
        if let Some(c) = self.cur.as_mut() {
            if c.presents == 0 {
                c.first_present = idx;
                c.t_first = acquire_ns;
                c.missed_at_boundary += missed;
            }
            c.presents += 1;
            c.missed_est += missed;
            if underflow {
                c.underflow_presents += 1;
            }
            c.last_present = idx;
            c.t_last = acquire_ns;
        }
        missed
    }

    /// Fin de l'émission : ligne de l'état affiché (coupé s'il n'a pas reçu sa tenue).
    pub fn finish(&mut self) -> Option<StateRecord> {
        self.cur.take().map(|c| self.close(c))
    }

    /// Ajoute la durée d'écriture dans la texture de l'état courant (chemin fenêtre).
    pub fn set_upload_ms(&mut self, ms: f64) {
        if let Some(c) = self.cur.as_mut() {
            c.meta.upload_ms = Some(ms);
        }
    }

    fn close(&mut self, c: Current) -> StateRecord {
        let truncated = c.presents < self.hold;
        let beyond = c.missed_est - c.missed_at_boundary;
        let prolonged = !truncated && (c.underflow_presents > 0 || beyond > 0);
        let uncertain = !truncated && !prolonged && c.missed_at_boundary > 0;
        // Avance : seulement si l'horloge des présentations est l'horloge réelle.
        let lead_ms = (self.real_clock && c.presents > 0)
            .then(|| (c.t_first as f64 - c.meta.ready_ns as f64) / 1e6);
        if c.presents > 0 {
            self.sum.states_presented += 1;
            self.prep.push(c.meta.prep_ms);
            self.symbols.push(c.meta.symbols_ms);
            self.render.push(c.meta.render_ms);
            if let Some(u) = c.meta.upload_ms {
                self.upload.push(u);
            }
            if let Some(l) = lead_ms {
                self.sum.lead_ms_min = Some(self.sum.lead_ms_min.map_or(l, |m| m.min(l)));
            }
        }
        if truncated {
            self.sum.states_truncated += 1;
        } else {
            self.sum.states_complete += 1;
        }
        if prolonged {
            self.sum.states_prolonged += 1;
        }
        if uncertain {
            self.sum.states_prolonged_uncertain += 1;
        }
        let m = &c.meta;
        StateRecord {
            kind: "state",
            seq: m.seq,
            counter: m.counter,
            tour: m.tour,
            window: m.window,
            type_index: m.kind.map(|k| k.index),
            cell: m.kind.map(|k| k.cell),
            code: m.kind.map(|k| k.code),
            hold: self.hold,
            presents: c.presents,
            underflow_presents: c.underflow_presents,
            missed_est: c.missed_est,
            missed_at_boundary: c.missed_at_boundary,
            refreshes_est: c.presents + c.missed_est,
            prolonged,
            prolonged_uncertain: uncertain,
            truncated,
            first_present: c.first_present,
            last_present: c.last_present,
            t_first_ns: c.t_first,
            t_last_ns: c.t_last,
            t_ready_ns: m.ready_ns,
            lead_ms,
            prep_ms: m.prep_ms,
            symbols_ms: m.symbols_ms,
            render_ms: m.render_ms,
            upload_ms: m.upload_ms,
            manifest_blocks: m.counts.manifest_blocks,
            data_blocks: m.counts.data_blocks,
            catchup_blocks: m.counts.catchup_blocks,
            padding_blocks: m.counts.padding_blocks,
            data_symbols: m.counts.data_symbols,
            sha256: m.sha256.clone(),
        }
    }

    /// Bilan (à appeler après [`Self::finish`]).
    pub fn summary(&self) -> PresentSummary {
        let mut s = self.sum.clone();
        s.prolonged_ratio =
            (s.states_complete > 0).then(|| s.states_prolonged as f64 / s.states_complete as f64);
        s.span_s = match (self.first_acquire, self.last_acquire) {
            (Some(a), Some(b)) => b.saturating_sub(a) as f64 / 1e9,
            _ => 0.0,
        };
        // Durée couverte par les présentations : dernière acquisition + une période.
        let covered = s.span_s + self.period_ns / 1e9;
        s.states_per_s = (s.presents > 0).then(|| s.states_presented as f64 / covered);
        s.prep_ms = Quantiles::of(&self.prep);
        s.symbols_ms = Quantiles::of(&self.symbols);
        s.render_ms = Quantiles::of(&self.render);
        s.upload_ms = (!self.upload.is_empty()).then(|| Quantiles::of(&self.upload));
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const P: u64 = 8_333_333; // 120 Hz

    fn meta(seq: u64) -> StateMeta {
        StateMeta {
            seq,
            counter: 1000 + seq as u32,
            prep_ms: seq as f64,
            ..StateMeta::default()
        }
    }

    /// Présente `n` états à cadence parfaite, tenue 8 : aucun prolongé, un état par 8
    /// rafraîchissements, 15 états/s à 120 Hz.
    #[test]
    fn exact_cadence_gives_full_holds_and_no_prolongation() {
        let mut p = Presenter::new(8, 1e9 / P as f64, true);
        let mut t = 0u64;
        let mut records = Vec::new();
        let mut seq = 0;
        for _ in 0..80 {
            if p.needs_next() {
                records.extend(p.switch_to(meta(seq)));
                seq += 1;
            }
            assert_eq!(p.on_present(t, false), 0);
            t += P;
        }
        records.extend(p.finish());
        assert_eq!(records.len(), 10);
        for (i, r) in records.iter().enumerate() {
            assert_eq!((r.seq, r.presents, r.refreshes_est), (i as u64, 8, 8));
            assert!(!r.prolonged && !r.truncated && !r.prolonged_uncertain);
            assert_eq!(r.first_present, 8 * i as u64);
            assert_eq!(r.counter, 1000 + i as u32);
        }
        let s = p.summary();
        assert_eq!(
            (s.presents, s.states_complete, s.states_prolonged),
            (80, 10, 0)
        );
        assert_eq!(s.prolonged_ratio, Some(0.0));
        let rate = s.states_per_s.unwrap();
        assert!((rate - 15.0).abs() < 1e-6, "{rate}");
        assert_eq!(s.prep_ms.n, 10);
        assert_eq!(s.prep_ms.max, 9.0);
    }

    /// État suivant non prêt : re-présentation comptée comme prolongation ; rafraîchissement
    /// manqué au milieu d'un état : prolongé ; à la frontière seulement : incertain ; arrêt en
    /// cours de tenue : coupé.
    #[test]
    fn underflow_missed_and_truncation_are_classified() {
        let mut p = Presenter::new(8, 1e9 / P as f64, true);
        let mut t = 0u64;
        // État 0 : 8 présentations, puis 2 re-présentations faute d'état prêt.
        p.switch_to(meta(0));
        for i in 0..10 {
            p.on_present(t, i >= 8);
            t += P;
        }
        // État 1 : un intervalle de 3 périodes au milieu (2 manqués).
        let r0 = p.switch_to(meta(1)).unwrap();
        assert!(r0.prolonged && !r0.prolonged_uncertain);
        assert_eq!((r0.presents, r0.underflow_presents), (10, 2));
        for i in 0..8 {
            if i == 4 {
                t += 2 * P;
            }
            p.on_present(t, false);
            t += P;
        }
        // État 2 : manqué détecté à sa première présentation seulement.
        let r1 = p.switch_to(meta(2)).unwrap();
        assert!(r1.prolonged);
        assert_eq!(
            (r1.missed_est, r1.missed_at_boundary, r1.refreshes_est),
            (2, 0, 10)
        );
        t += P;
        for _ in 0..8 {
            p.on_present(t, false);
            t += P;
        }
        // État 3 : coupé après 3 présentations.
        let r2 = p.switch_to(meta(3)).unwrap();
        assert!(!r2.prolonged && r2.prolonged_uncertain);
        assert_eq!(r2.missed_at_boundary, 1);
        for _ in 0..3 {
            p.on_present(t, false);
            t += P;
        }
        let r3 = p.finish().unwrap();
        assert!(r3.truncated && !r3.prolonged);
        let s = p.summary();
        assert_eq!(s.states_complete, 3);
        assert_eq!(s.states_truncated, 1);
        assert_eq!(s.states_prolonged, 2);
        assert_eq!(s.states_prolonged_uncertain, 1);
        assert_eq!(s.underflow_presents, 2);
        assert_eq!(s.missed_refreshes_est, 3);
        assert_eq!(s.late_presents, 2);
    }

    /// Journal (révision FF1-H § 3) : en session à un type, la ligne `state` n'a aucune clé
    /// nouvelle ; en session mêlée, elle porte `type_index`, `cell` et `code` de l'état.
    #[test]
    fn state_line_carries_the_type_only_in_mixed_sessions() {
        let mut p = Presenter::new(8, 120.0, false);
        p.switch_to(meta(0));
        p.on_present(0, false);
        let mixed = StateMeta {
            kind: Some(StateType {
                index: 2,
                cell: 8,
                code: 0,
            }),
            ..meta(1)
        };
        let single = serde_json::to_value(p.switch_to(mixed).unwrap()).unwrap();
        p.on_present(P, false);
        let typed = serde_json::to_value(p.finish().unwrap()).unwrap();
        for k in ["type_index", "cell", "code"] {
            assert!(single.get(k).is_none(), "{k} : {single}");
        }
        assert_eq!(single["type"], "state");
        assert_eq!(
            (
                &typed["type"],
                &typed["type_index"],
                &typed["cell"],
                &typed["code"]
            ),
            (
                &serde_json::json!("state"),
                &serde_json::json!(2),
                &serde_json::json!(8),
                &serde_json::json!(0)
            )
        );
    }

    #[test]
    fn quantiles_by_nearest_rank() {
        let v: Vec<f64> = (1..=100).map(f64::from).collect();
        let q = Quantiles::of(&v);
        assert_eq!((q.p50, q.p90, q.p99, q.max), (50.0, 90.0, 99.0, 100.0));
        assert_eq!(Quantiles::of(&[]).n, 0);
        assert_eq!(Quantiles::of(&[3.0]).p99, 3.0);
    }
}
