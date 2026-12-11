//! Bilan d'émission : ce qui a été réellement **présenté** (docs/TRACE_FUNNEL.md §6.2).
//!
//! [`EmissionRecorder`] est alimenté une fois par présentation réelle (tampon d'échange remis à
//! `present`) avec l'horodatage monotone de l'acquisition, la nature de la présentation (état
//! logique neuf, prolongation faute d'image prête, pause) et la [`TickFrame`] affichée. Il ne
//! lit aucune horloge lui-même : la boucle de rendu lui passe `QueryPerformanceCounter`, les tests
//! et la simulation hors écran une horloge simulée. Aucune allocation par présentation.
//!
//! Les compteurs de voie viennent de la [`TickFrame`] affichée : ses `BroadcastCounters` sont
//! cumulés jusqu'à elle comprise, donc exactement ce qui a été montré. Deux prolongations sont
//! distinguées par voie : `states_prolonged` = `prolonged` du diffuseur (présentations sautées,
//! définition du contrat §6.2 ; 0 avec la file de pré-calcul, qui n'en saute aucune) et
//! `states_prolonged_underflow` = présentations où la voie active a tenu son état faute d'image
//! prête (file de pré-calcul vide : `pipeline_underflows`).
//!
//! `symbols_source`, `fragments_source` et `source_emise_octet_s` comptent des **émissions**
//! (réémissions des cycles et même symbole sur plusieurs voies comprises) ; les symboles sources
//! distincts sont dans `symbols_source_distinct` (`source_distincte_emise_octet_s`).
//!
//! Les rafraîchissements manqués sont une **estimation** : intervalle entre deux acquisitions du
//! tampon d'échange, `round(intervalle / période) − 1` au-delà de 1,5 période. wgpu n'expose pas
//! les statistiques de présentation DXGI (`IDXGISwapChain::GetFrameStatistics`) par son API
//! sûre ; elles ne sont pas lues.
//!
//! L'émetteur est aveugle : rien ici ne dépend d'un récepteur.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::Serialize;
use vq_sched::{
    BroadcastCounters, Lane, LaneSet, StateSummary, TickFrame, TxSession, CODEWORD_BYTES,
    FRAGMENTS_PER_SYMBOL, FRAGMENT_PAYLOAD_BYTES, PACKET_BYTES, SYMBOL_BYTES, TILES_PER_STATE,
};

use super::cadence::TxPlatform;

/// Version de l'objet `emission`.
pub const EMISSION_VERSION: u32 = 1;

/// Méthode d'estimation des rafraîchissements manqués, recopiée dans le bilan.
pub const MISSED_METHOD: &str = "estimation : intervalle entre deux acquisitions du tampon \
     d'échange (Fifo, latence 1), round(intervalle / période) − 1 au-delà de 1,5 période ; \
     statistiques DXGI non exposées par wgpu";

/// Tailles du profil émis : mêmes noms et mêmes valeurs que `FunnelGeometry` (vq-rx), tirées de
/// `vq_wire` par vq-sched.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct EmissionGeometry {
    pub codeword_bytes: u64,
    pub packet_bytes: u64,
    pub fragment_payload_bytes: u64,
    pub fragments_per_symbol: u64,
    pub symbol_bytes: u64,
}

impl EmissionGeometry {
    /// Profil V1 / P0 : 96, 60, 32, 8, 256.
    pub const V1_P0: EmissionGeometry = EmissionGeometry {
        codeword_bytes: CODEWORD_BYTES,
        packet_bytes: PACKET_BYTES,
        fragment_payload_bytes: FRAGMENT_PAYLOAD_BYTES,
        fragments_per_symbol: FRAGMENTS_PER_SYMBOL,
        symbol_bytes: SYMBOL_BYTES,
    };
}

/// Origine des présentations : écran réel ou simulation sans écran.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum EmissionSource {
    /// Diffusion réelle à l'écran (`send`, `selftest`, interface graphique).
    #[default]
    Materiel,
    /// Simulation sans écran (`simulate`) : horloge de présentation simulée, aucune heure UTC.
    Simulation,
}

impl EmissionSource {
    /// Valeur du champ `source` (mêmes mots que la trace du récepteur, contrat §6.3).
    pub fn source(self) -> &'static str {
        match self {
            EmissionSource::Materiel => "materiel",
            EmissionSource::Simulation => "simulation",
        }
    }

    /// Valeur historique du champ `nature`, conservée.
    pub fn nature(self) -> &'static str {
        match self {
            EmissionSource::Materiel => "ecran",
            EmissionSource::Simulation => "simulation, sans écran",
        }
    }
}

/// Ancre de l'horloge murale : un instant UTC et le compteur monotone lus l'un juste après
/// l'autre. La même ancre sert au bilan (`utc_start`, `utc_end`) et à la ligne `start` du
/// journal (`utc_ref`, `t_ns_ref`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UtcAnchor {
    pub utc: SystemTime,
    pub t_ns: u64,
}

impl UtcAnchor {
    /// Lit le compteur monotone puis l'horloge murale, sans rien entre les deux.
    pub fn capture(now_ns: impl Fn() -> u64) -> UtcAnchor {
        let t_ns = now_ns();
        let utc = SystemTime::now();
        UtcAnchor { utc, t_ns }
    }
}

/// Nature d'une présentation réelle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PresentKind {
    /// Première présentation d'une présentation logique neuve.
    New,
    /// Aucune présentation logique prête : l'état précédent est prolongé.
    Underflow,
    /// Diffusion en pause : l'état est tenu.
    Paused,
}

/// Enregistrement de taille fixe d'une présentation (journal `--txlog`), copié sans allocation
/// dans la file du journal.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PresentRecord {
    /// Rang de la présentation réelle (0 = première).
    pub presentation: u64,
    /// Compteur logique `n` de la `TickFrame` affichée.
    pub logical: u64,
    /// Horodatage monotone de l'acquisition du tampon (ns, QPC).
    pub t_ns: u64,
    /// Intervalle depuis l'acquisition précédente (`None` pour la première).
    pub interval_ns: Option<u64>,
    /// Rafraîchissements manqués estimés avant cette présentation.
    pub missed_refreshes: u64,
    pub paused: bool,
    pub underflow: bool,
    /// Voies montrant un état neuf à cette présentation (ordre B, H, V, D).
    pub updated: [bool; 4],
    /// Indice (0 = premier) de l'état affiché par chaque voie active.
    pub state_index: [Option<u64>; 4],
    /// Résumé de l'état affiché par chaque voie.
    pub states: [StateSummary; 4],
    /// Durée acquisition → retour de `present` (ns), si mesurée.
    pub work_ns: Option<u64>,
}

/// Accumulateur des présentations réelles.
#[derive(Debug, Clone)]
pub struct EmissionRecorder {
    period_ns: f64,
    lanes: LaneSet,
    presentations: u64,
    presentations_paused: u64,
    pipeline_underflows: u64,
    logical_frames: u64,
    missed_refreshes: u64,
    late_presentations: u64,
    paused_ns: u64,
    first_ns: Option<u64>,
    last_ns: Option<u64>,
    utc_anchor: Option<UtcAnchor>,
    counters: BroadcastCounters,
}

impl EmissionRecorder {
    pub fn new(nominal_hz: f64, lanes: LaneSet) -> EmissionRecorder {
        let period_ns = if nominal_hz.is_finite() && nominal_hz > 0.0 {
            1e9 / nominal_hz
        } else {
            f64::INFINITY
        };
        EmissionRecorder {
            period_ns,
            lanes,
            presentations: 0,
            presentations_paused: 0,
            pipeline_underflows: 0,
            logical_frames: 0,
            missed_refreshes: 0,
            late_presentations: 0,
            paused_ns: 0,
            first_ns: None,
            last_ns: None,
            utc_anchor: None,
            counters: BroadcastCounters::default(),
        }
    }

    /// Ancre l'horloge murale (jamais en simulation : un temps simulé n'a pas d'heure UTC).
    pub fn anchor_utc(&mut self, anchor: UtcAnchor) {
        self.utc_anchor = Some(anchor);
    }

    /// Rafraîchissements manqués estimés pour un intervalle.
    pub fn missed_for(&self, interval_ns: u64) -> u64 {
        let i = interval_ns as f64;
        if i > 1.5 * self.period_ns {
            ((i / self.period_ns).round() as u64).saturating_sub(1)
        } else {
            0
        }
    }

    /// Enregistre une présentation réelle et rend son enregistrement de journal.
    pub fn on_present(
        &mut self,
        t_ns: u64,
        kind: PresentKind,
        paused: bool,
        frame: &TickFrame,
    ) -> PresentRecord {
        let interval_ns = self.last_ns.map(|l| t_ns.saturating_sub(l));
        let missed = interval_ns.map_or(0, |i| self.missed_for(i));
        if missed > 0 {
            self.late_presentations += 1;
            self.missed_refreshes += missed;
        }
        match kind {
            PresentKind::New => self.logical_frames += 1,
            PresentKind::Underflow => self.pipeline_underflows += 1,
            PresentKind::Paused => {
                self.presentations_paused += 1;
                self.paused_ns += interval_ns.unwrap_or(0);
            }
        }
        self.first_ns.get_or_insert(t_ns);
        self.last_ns = Some(t_ns);
        let presentation = self.presentations;
        self.presentations += 1;
        self.counters = frame.counters;
        let updated = if kind == PresentKind::New {
            frame.updated
        } else {
            [false; 4]
        };
        let mut state_index = [None; 4];
        for lane in self.lanes.iter() {
            let i = lane.index();
            state_index[i] = frame.counters.lane_updates[i].checked_sub(1);
        }
        PresentRecord {
            presentation,
            logical: frame.presentation,
            t_ns,
            interval_ns,
            missed_refreshes: missed,
            paused,
            underflow: kind == PresentKind::Underflow,
            updated,
            state_index,
            states: frame.states,
            work_ns: None,
        }
    }

    pub fn presentations_paused(&self) -> u64 {
        self.presentations_paused
    }
    pub fn pipeline_underflows(&self) -> u64 {
        self.pipeline_underflows
    }
    pub fn logical_frames(&self) -> u64 {
        self.logical_frames
    }

    /// Octets de mots de code et de charge utile affichés, toutes voies (pour un débit récent).
    pub fn displayed_bytes(&self) -> (u64, u64) {
        Lane::ALL.iter().fold((0, 0), |(c, p), &l| {
            (
                c + self.counters.codeword_bytes(l),
                p + self.counters.payload_bytes(l),
            )
        })
    }

    fn utc_at(&self, t_ns: Option<u64>) -> Option<String> {
        let UtcAnchor { utc, t_ns: anchor } = self.utc_anchor?;
        let t = t_ns?;
        let at = if t >= anchor {
            utc.checked_add(Duration::from_nanos(t - anchor))
        } else {
            utc.checked_sub(Duration::from_nanos(anchor - t))
        }?;
        Some(utc_rfc3339(at))
    }

    /// Objet `emission` à cet instant (`journal_truncated` à 0 : il n'est connu que du thread
    /// d'écriture du journal, qui le complète dans la ligne `end`, puis de l'appelant pour le
    /// bilan).
    pub fn emission(&self, meta: &EmissionMeta, journal_dropped: u64) -> Emission {
        let g = EmissionGeometry::V1_P0;
        let c = &self.counters;
        let lanes: Vec<LaneEmission> = Lane::ALL
            .iter()
            .map(|&lane| {
                let i = lane.index();
                let active = self.lanes.contains(lane);
                let packets = c.packets[i];
                LaneEmission {
                    lane: lane_name(lane).into(),
                    active,
                    states_displayed: c.lane_updates[i],
                    states_prolonged: c.prolonged[i],
                    states_prolonged_underflow: if active { self.pipeline_underflows } else { 0 },
                    packets,
                    packets_manifest: c.packets_manifest[i],
                    packets_data: c.packets_data[i],
                    packets_idle: c.packets_idle[i],
                    fragments_source: c.fragments_source[i],
                    fragments_repair: c.fragments_repair[i],
                    symbols_source: c.symbols_source[i],
                    symbols_repair: c.symbols_repair[i],
                    codeword_bytes: packets * g.codeword_bytes,
                    packet_bytes: packets * g.packet_bytes,
                    payload_bytes: (c.packets_manifest[i] + c.packets_data[i])
                        * g.fragment_payload_bytes,
                }
            })
            .collect();
        let totals = LaneTotals::sum(&lanes);
        let duration_s = match (self.first_ns, self.last_ns) {
            (Some(f), Some(l)) => l.saturating_sub(f) as f64 / 1e9,
            _ => 0.0,
        };
        let paused_s = self.paused_ns as f64 / 1e9;
        let active = duration_s - paused_s;
        let active_s = (active.is_finite() && active > 0.0).then_some(active);
        let rate = |bytes: u64| active_s.map(|s| bytes as f64 / s);
        Emission {
            emission_version: EMISSION_VERSION,
            run_id: meta.run_id.clone(),
            profile: meta.profile.clone(),
            schedule: meta.schedule.clone(),
            manifest_id: meta.manifest_id.clone(),
            geometry: g,
            tiles_per_state: TILES_PER_STATE,
            utc_start: self.utc_at(self.first_ns),
            utc_end: self.utc_at(self.last_ns),
            first_present_ns: self.first_ns,
            last_present_ns: self.last_ns,
            duration_s,
            paused_s,
            presentations: self.presentations,
            presentations_paused: self.presentations_paused,
            missed_refreshes: self.missed_refreshes,
            late_presentations: self.late_presentations,
            pipeline_underflows: self.pipeline_underflows,
            journal_dropped,
            lanes,
            brut_affiche_octet_s: rate(totals.codeword_bytes),
            charge_utile_emise_octet_s: rate(totals.payload_bytes),
            donnees_emises_octet_s: rate(totals.packets_data * g.fragment_payload_bytes),
            source_emise_octet_s: rate(totals.fragments_source * g.fragment_payload_bytes),
            symbols_source_distinct: c.symbols_source_distinct,
            source_distincte_emise_octet_s: rate(c.symbols_source_distinct * g.symbol_bytes),
            totals,
            active_s,
            logical_presentations: self.logical_frames,
            nominal_hz: meta.nominal_hz,
            clock: meta.platform.clock_label.into(),
            missed_refreshes_method: MISSED_METHOD.into(),
            nature: meta.source.nature().into(),
            source: meta.source.source().into(),
            journal_truncated: 0,
        }
    }
}

/// Identification de la diffusion.
#[derive(Debug, Clone, Default)]
pub struct EmissionMeta {
    pub run_id: String,
    pub profile: String,
    pub schedule: String,
    pub manifest_id: String,
    pub nominal_hz: f64,
    /// Écran réel ou simulation (champs `source` et `nature`).
    pub source: EmissionSource,
    /// Services de l'hôte (libellé de l'horloge des champs `*_ns`, fréquence de la ligne
    /// `start` du journal).
    pub platform: TxPlatform,
}

impl EmissionMeta {
    /// Identification d'une diffusion de `session` (nouvel identifiant `run_id`) ; `platform` :
    /// services de l'hôte, ceux de l'horloge qui horodate les présentations.
    pub fn for_session(
        session: &TxSession,
        nominal_hz: f64,
        source: EmissionSource,
        platform: TxPlatform,
    ) -> EmissionMeta {
        EmissionMeta {
            run_id: new_run_id(),
            profile: "P0".into(),
            schedule: session.policy_choice().name(),
            manifest_id: super::prepare::hex(session.manifest_id()),
            nominal_hz,
            source,
            platform,
        }
    }
}

/// Par voie (`lanes[]`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct LaneEmission {
    pub lane: String,
    pub active: bool,
    pub states_displayed: u64,
    /// Présentations supplémentaires d'un état prolongé par le diffuseur (`prolonged`).
    pub states_prolonged: u64,
    /// Ajout : présentations où l'état de la voie active a été tenu faute d'image prête
    /// (file de pré-calcul vide, `pipeline_underflows`).
    pub states_prolonged_underflow: u64,
    pub packets: u64,
    pub packets_manifest: u64,
    pub packets_data: u64,
    pub packets_idle: u64,
    pub fragments_source: u64,
    pub fragments_repair: u64,
    pub symbols_source: u64,
    pub symbols_repair: u64,
    pub codeword_bytes: u64,
    pub packet_bytes: u64,
    pub payload_bytes: u64,
}

/// Sommes des champs numériques de `lanes[]`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct LaneTotals {
    pub states_displayed: u64,
    /// Présentations supplémentaires d'un état prolongé par le diffuseur (`prolonged`).
    pub states_prolonged: u64,
    /// Ajout : présentations où l'état de la voie active a été tenu faute d'image prête
    /// (file de pré-calcul vide, `pipeline_underflows`).
    pub states_prolonged_underflow: u64,
    pub packets: u64,
    pub packets_manifest: u64,
    pub packets_data: u64,
    pub packets_idle: u64,
    pub fragments_source: u64,
    pub fragments_repair: u64,
    pub symbols_source: u64,
    pub symbols_repair: u64,
    pub codeword_bytes: u64,
    pub packet_bytes: u64,
    pub payload_bytes: u64,
}

impl LaneTotals {
    fn sum(lanes: &[LaneEmission]) -> LaneTotals {
        let mut t = LaneTotals::default();
        for l in lanes {
            t.states_displayed += l.states_displayed;
            t.states_prolonged += l.states_prolonged;
            t.states_prolonged_underflow += l.states_prolonged_underflow;
            t.packets += l.packets;
            t.packets_manifest += l.packets_manifest;
            t.packets_data += l.packets_data;
            t.packets_idle += l.packets_idle;
            t.fragments_source += l.fragments_source;
            t.fragments_repair += l.fragments_repair;
            t.symbols_source += l.symbols_source;
            t.symbols_repair += l.symbols_repair;
            t.codeword_bytes += l.codeword_bytes;
            t.packet_bytes += l.packet_bytes;
            t.payload_bytes += l.payload_bytes;
        }
        t
    }
}

/// Objet `emission` du bilan JSON (contrat §6.2, champs dans l'ordre du contrat, puis ajouts).
#[derive(Debug, Clone, Default, Serialize)]
pub struct Emission {
    pub emission_version: u32,
    pub run_id: String,
    pub profile: String,
    pub schedule: String,
    pub manifest_id: String,
    pub geometry: EmissionGeometry,
    pub tiles_per_state: u64,
    pub utc_start: Option<String>,
    pub utc_end: Option<String>,
    pub first_present_ns: Option<u64>,
    pub last_present_ns: Option<u64>,
    pub duration_s: f64,
    pub paused_s: f64,
    pub presentations: u64,
    pub presentations_paused: u64,
    pub missed_refreshes: u64,
    pub late_presentations: u64,
    pub pipeline_underflows: u64,
    pub journal_dropped: u64,
    pub lanes: Vec<LaneEmission>,
    pub totals: LaneTotals,
    // --- Ajouts (débits côté émetteur, calculés sur `active_s = duration_s − paused_s`).
    pub active_s: Option<f64>,
    /// `totals.codeword_bytes / active_s` (parité RS, manifeste et bourrage compris).
    pub brut_affiche_octet_s: Option<f64>,
    /// `totals.payload_bytes / active_s` (manifeste + données, 32 o par paquet).
    pub charge_utile_emise_octet_s: Option<f64>,
    /// `totals.packets_data × 32 / active_s`.
    pub donnees_emises_octet_s: Option<f64>,
    /// `totals.fragments_source × 32 / active_s` : fragments sources **émis**, réémissions
    /// comprises (cycles du carrousel, même symbole sur plusieurs voies).
    pub source_emise_octet_s: Option<f64>,
    /// Symboles sources distincts (bloc, ESI < K) émis au moins une fois, toutes voies.
    pub symbols_source_distinct: u64,
    /// `symbols_source_distinct × symbol_bytes / active_s` (octets nominaux de 256 o).
    pub source_distincte_emise_octet_s: Option<f64>,
    pub logical_presentations: u64,
    pub nominal_hz: f64,
    pub clock: String,
    pub missed_refreshes_method: String,
    pub nature: String,
    /// `materiel` (écran réel) ou `simulation` (sans écran), comme la trace du récepteur.
    pub source: String,
    /// Lignes `present` non écrites parce que le journal a atteint sa taille maximale
    /// (`--txlog-max-mb`) ; distinctes de `journal_dropped` (file pleine).
    pub journal_truncated: u64,
}

impl Default for EmissionGeometry {
    fn default() -> Self {
        EmissionGeometry::V1_P0
    }
}

pub fn lane_name(l: Lane) -> &'static str {
    match l {
        Lane::B => "B",
        Lane::H => "H",
        Lane::V => "V",
        Lane::D => "D",
    }
}

/// Identifiant de diffusion : `tx-<pid>-<millisecondes Unix en hexadécimal>`.
pub fn new_run_id() -> String {
    let ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis());
    format!("tx-{}-{ms:x}", std::process::id())
}

/// Date UTC RFC 3339 à la milliseconde : `2026-12-02T10:00:00.000Z`.
pub fn utc_rfc3339(t: SystemTime) -> String {
    let d = t.duration_since(UNIX_EPOCH).unwrap_or(Duration::ZERO);
    let secs = d.as_secs();
    let ms = d.subsec_millis();
    let days = (secs / 86_400) as i64;
    let rem = secs % 86_400;
    // Jours depuis 1970-01-01 → date civile (algorithme de H. Hinnant).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}.{ms:03}Z",
        rem / 3600,
        (rem / 60) % 60,
        rem % 60
    )
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::sync::atomic::AtomicBool;
    use vq_sched::{BroadcastConfig, Broadcaster, PolicyChoice, TxConfig};

    pub(crate) fn sample_file(label: &str, len: usize) -> std::path::PathBuf {
        let dir =
            std::env::temp_dir().join(format!("vq-tx-emission-{}-{label}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("s.bin");
        let mut x = 0x9e37_79b9_7f4a_7c15u64;
        let data: Vec<u8> = (0..len)
            .map(|_| {
                x ^= x << 13;
                x ^= x >> 7;
                x ^= x << 17;
                (x >> 24) as u8
            })
            .collect();
        std::fs::write(&p, data).unwrap();
        p
    }

    /// Supprime le répertoire temporaire d'un fichier de [`sample_file`].
    pub(crate) fn cleanup(path: &std::path::Path) {
        if let Some(dir) = path.parent() {
            let _ = std::fs::remove_dir_all(dir);
        }
    }

    pub(crate) fn broadcaster(path: &std::path::Path, lanes: LaneSet) -> Broadcaster {
        let s = TxSession::open(
            path,
            &TxConfig {
                policy: PolicyChoice::P0Carousel,
                ..TxConfig::default()
            },
            &mut |_, _| {},
            &AtomicBool::new(false),
        )
        .unwrap();
        Broadcaster::new(s, BroadcastConfig::p0_120hz(lanes)).unwrap()
    }

    #[test]
    fn utc_formatting() {
        assert_eq!(utc_rfc3339(UNIX_EPOCH), "1970-01-01T00:00:00.000Z");
        // 2026-12-02T10:00:00.123Z = 1 796 205 600 s + 123 ms.
        let t = UNIX_EPOCH + Duration::from_millis(1_796_205_600_123);
        assert_eq!(utc_rfc3339(t), "2026-12-02T10:00:00.123Z");
        // 29 février 2024 23:59:59.
        let t = UNIX_EPOCH + Duration::from_secs(1_709_251_199);
        assert_eq!(utc_rfc3339(t), "2024-02-29T23:59:59.000Z");
        assert!(new_run_id().starts_with("tx-"));
    }

    /// Horloge simulée à 120 Hz : présentations neuves, prolongations, pause, rafraîchissements
    /// manqués ; sommes par voie, octets = paquets × taille, débits sur la durée active.
    #[test]
    fn recorder_counts_presented_states_with_simulated_clock() {
        let path = sample_file("rec", 300_000);
        let mut b = broadcaster(&path, LaneSet::ALL);
        let mut rec = EmissionRecorder::new(120.0, LaneSet::ALL);
        let period = 8_333_333u64;
        let mut t = 1_000_000_000u64;
        rec.anchor_utc(UtcAnchor {
            utc: UNIX_EPOCH + Duration::from_secs(1_796_205_600),
            t_ns: t,
        });
        let mut current = b.step().unwrap();
        let mut records = Vec::new();
        // 1 200 présentations : une prolongation toutes les 50, une pause de 12 présentations
        // à partir de 600, un rafraîchissement manqué (intervalle double) toutes les 100.
        for p in 0..1_200u64 {
            let kind = if p == 0 {
                PresentKind::New
            } else if (600..612).contains(&p) {
                PresentKind::Paused
            } else if p % 50 == 25 {
                PresentKind::Underflow
            } else {
                current = b.step().unwrap();
                PresentKind::New
            };
            if p > 0 {
                t += if p % 100 == 0 { 2 * period } else { period };
            }
            records.push(rec.on_present(t, kind, kind == PresentKind::Paused, &current));
        }
        let meta = EmissionMeta {
            run_id: "tx-test".into(),
            profile: "P0".into(),
            schedule: "p0".into(),
            manifest_id: "00".into(),
            nominal_hz: 120.0,
            source: EmissionSource::Materiel,
            platform: crate::runtime::cadence::TxPlatform::PORTABLE,
        };
        let e = rec.emission(&meta, 3);
        assert_eq!(
            (e.source.as_str(), e.nature.as_str()),
            ("materiel", "ecran")
        );
        assert_eq!(e.journal_truncated, 0);
        let underflows = (0..1_200u64)
            .filter(|p| *p > 0 && !(600..612).contains(p) && p % 50 == 25)
            .count() as u64;
        assert_eq!(e.presentations, 1_200);
        assert_eq!(e.presentations_paused, 12);
        assert_eq!(e.pipeline_underflows, underflows);
        assert_eq!(e.logical_presentations, 1_200 - 12 - underflows);
        assert_eq!(e.logical_presentations, current.presentation + 1);
        // 11 intervalles doubles (p = 100, 200, … 1 100) : 1 rafraîchissement manqué chacun.
        assert_eq!((e.late_presentations, e.missed_refreshes), (11, 11));
        assert_eq!(e.journal_dropped, 3);
        assert_eq!(e.first_present_ns, Some(1_000_000_000));
        let dur = (1_199 + 11) * period;
        assert_eq!(e.last_present_ns, Some(1_000_000_000 + dur));
        assert!((e.duration_s - dur as f64 / 1e9).abs() < 1e-12);
        // 12 intervalles avant les présentations en pause, dont un double (p = 600).
        assert!((e.paused_s - 13.0 * period as f64 / 1e9).abs() < 1e-12);
        assert_eq!(e.utc_start.as_deref(), Some("2026-12-02T10:00:00.000Z"));
        assert_eq!(e.utc_end.as_deref(), Some("2026-12-02T10:00:10.083Z"));
        let mut sum_states = 0;
        for l in &e.lanes {
            assert!(l.active);
            assert_eq!(l.packets, l.states_displayed * 18, "{}", l.lane);
            assert_eq!(
                l.packets,
                l.packets_manifest + l.packets_data + l.packets_idle
            );
            assert_eq!(l.packets_data, l.fragments_source + l.fragments_repair);
            assert_eq!(l.codeword_bytes, l.packets * 96);
            assert_eq!(l.packet_bytes, l.packets * 60);
            assert_eq!(l.payload_bytes, (l.packets_manifest + l.packets_data) * 32);
            // Contrat §6.2 : `states_prolonged` = `prolonged` du diffuseur (0 : `step()` ne
            // saute aucune présentation) ; les prolongations faute d'image prête sont à part.
            assert_eq!(l.states_prolonged, 0, "{}", l.lane);
            assert_eq!(l.states_prolonged_underflow, underflows, "{}", l.lane);
            sum_states += l.states_displayed;
        }
        // Somme par voie des états neufs présentés = somme des voies mises à jour dans le journal.
        let journal_states: u64 = records
            .iter()
            .map(|r| r.updated.iter().filter(|&&u| u).count() as u64)
            .sum();
        assert_eq!(sum_states, journal_states);
        assert_eq!(e.totals.states_displayed, sum_states);
        assert_eq!(e.totals.packets, sum_states * 18);
        assert_eq!(
            e.totals.codeword_bytes,
            e.lanes.iter().map(|l| l.codeword_bytes).sum::<u64>()
        );
        // Tenues 12/6 à 120 Hz sur 1 164 présentations logiques (n = 0..=1 163) : B 97 états,
        // H/V/D 194.
        assert_eq!(e.logical_presentations, 1_164);
        assert_eq!(e.lanes[0].states_displayed, 97);
        assert_eq!(e.lanes[1].states_displayed, 194);
        let active = e.active_s.unwrap();
        assert!((active - (e.duration_s - e.paused_s)).abs() < 1e-12);
        let brut = e.brut_affiche_octet_s.unwrap();
        assert!((brut - e.totals.codeword_bytes as f64 / active).abs() < 1e-6);
        let src = e.source_emise_octet_s.unwrap();
        assert!((src - e.totals.fragments_source as f64 * 32.0 / active).abs() < 1e-6);
        // Symboles sources distincts : au plus les émissions, débit sur 256 o par symbole.
        assert_eq!(
            e.symbols_source_distinct,
            current.counters.symbols_source_distinct
        );
        assert!(e.symbols_source_distinct > 0);
        assert!(e.symbols_source_distinct <= e.totals.symbols_source);
        let distinct = e.source_distincte_emise_octet_s.unwrap();
        assert!((distinct - e.symbols_source_distinct as f64 * 256.0 / active).abs() < 1e-6);
        assert_eq!(e.totals.states_prolonged_underflow, 4 * underflows);
        // Journal : présentations dans l'ordre, intervalles cohérents, prolongations sans état neuf.
        for (i, r) in records.iter().enumerate() {
            assert_eq!(r.presentation, i as u64);
            if r.underflow || r.paused {
                assert_eq!(r.updated, [false; 4]);
            }
        }
        assert_eq!(records[0].interval_ns, None);
        assert_eq!(records[0].updated, [true; 4]);
        assert_eq!(records[100].missed_refreshes, 1);
        assert_eq!(records[1].state_index, [Some(0), Some(0), Some(0), Some(0)]);
        drop(b);
        cleanup(&path);
    }

    /// Une seule présentation : durée nulle, débits indéfinis (jamais 0 fabriqué).
    #[test]
    fn rates_are_null_without_duration() {
        let path = sample_file("one", 10_000);
        let mut b = broadcaster(&path, LaneSet::B_ONLY);
        let mut rec = EmissionRecorder::new(60.0, LaneSet::B_ONLY);
        let f = b.step().unwrap();
        rec.on_present(5, PresentKind::New, false, &f);
        let e = rec.emission(&EmissionMeta::default(), 0);
        assert_eq!(e.duration_s, 0.0);
        assert_eq!(e.active_s, None);
        assert_eq!(e.brut_affiche_octet_s, None);
        assert_eq!(e.utc_start, None);
        assert!(!e.lanes[1].active);
        assert_eq!(e.lanes[1].packets, 0);
        assert_eq!(e.lanes[1].states_prolonged, 0);
        assert_eq!(e.lanes[1].states_prolonged_underflow, 0);
        assert_eq!(e.source_distincte_emise_octet_s, None);
        assert_eq!(e.totals.packets, 18);
        drop(b);
        cleanup(&path);
    }
}
