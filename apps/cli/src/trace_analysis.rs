//! `analyze-trace TRACE.jsonl [TRACE2.jsonl …] [--tx BILAN] [--txlog JOURNAL]` : entonnoir de
//! débits du pipeline (docs/TRACE_FUNNEL.md §4 et §6.3), de l'affichage jusqu'aux octets
//! prouvés par Merkle, à partir des traces locales du récepteur, rapprochées APRÈS COUP du bilan
//! et du journal de l'émetteur. Aucun canal ne relie les deux appareils : leurs horloges ne sont
//! pas synchronisées, le recalage est déclaré (`--offset-s`), tiré de l'UTC des deux côtés
//! (incertitude déclarée) ou exact en simulation (même processus).
//!
//! Deux bases de calcul :
//! - `funnel` : lignes portant l'objet `funnel` (contrat v1) ; débits et rendements par les
//!   formules du contrat (mêmes valeurs que `Funnel::rates_since`, vérifié par test) ;
//! - `historique` : traces 0.1.0 sans `funnel` ; repli sur `packets_valid`, `rs_failures`,
//!   `unique_symbols`, `duplicate_symbols`, `verified_bytes` (et `optical_verified_bytes` du
//!   récepteur Android). Les étages absents (fragments, décodage, verrouillage) valent `null`.
//!
//! Perte par paquet émis (module `packet_loss`, contrat §6.4) : lignes `packets` du récepteur
//! (identités des paquets de données vus pour la première fois, par voie et par fenêtre)
//! rapprochées des paquets de données affichés d'après le journal de l'émetteur recalé.
//!
//! Entrées hostiles : taille de fichier, longueur de ligne et nombre de relevés bornés ; ligne
//! invalide comptée et ignorée ; arithmétique saturée ou vérifiée ; aucune panique.
//!
//! La nature des données (`source` de la trace : `materiel` ou `simulation`) accompagne chaque
//! résultat ; un résultat tiré d'une trace de simulation n'est jamais une mesure.

use std::collections::BTreeMap;
use std::fs::File;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use vq_phy::profile::TILE_COLS;
use vq_rx::{Funnel, FunnelGeometry, FunnelRates};

use crate::common::{CliError, IoCtx};
use crate::emission::{Emission, PresentLine};

mod packet_loss;
pub use packet_loss::{
    LaneInterval, LanePacketLoss, LossCorrelation, PacketInterval, PacketLoss, ScaleStat,
    MIN_LOCKED_FRACTION,
};

/// Version de la sortie de l'analyse.
pub const ANALYSIS_VERSION: u64 = 1;
/// Nombre maximal de traces du récepteur.
pub const MAX_TRACES: usize = 64;
/// Octets lus au plus par trace (au-delà : lecture arrêtée, signalée).
pub const MAX_TRACE_BYTES: u64 = 2 << 30;
/// Longueur maximale d'une ligne (au-delà : ligne comptée trop longue et ignorée).
pub const MAX_LINE_BYTES: usize = 1 << 20;
/// Relevés (lignes à entonnoir) gardés au plus, toutes traces confondues.
pub const MAX_SAMPLES: usize = 200_000;
/// Points par voie gardés au plus, toutes traces confondues.
pub const MAX_LANE_POINTS: usize = 1_000_000;
/// Événements (`start`, `lock`, `pause`, `resume`) gardés au plus.
pub const MAX_EVENTS: usize = 100_000;
/// Segments (traces ou changements de `run_id`) au plus.
pub const MAX_SEGMENTS: usize = 256;
/// Taille maximale du bilan de l'émetteur.
pub const MAX_TX_BYTES: u64 = 64 << 20;
/// Taille maximale du journal par présentation.
pub const MAX_TXLOG_BYTES: u64 = 2 << 30;
/// Secondes d'émission gardées au plus dans le journal (cases d'une seconde).
pub const MAX_TXLOG_SECONDS: usize = 1_000_000;
/// Rafraîchissements manqués gardés au plus (instants).
pub const MAX_MISSED_EVENTS: usize = 1_000_000;
/// Fenêtres `packets` du récepteur gardées au plus, toutes traces confondues (≈ 55 h à une
/// fenêtre par seconde).
pub const MAX_PACKET_WINDOWS: usize = 200_000;
/// États neufs du journal de l'émetteur gardés au plus, toutes voies (≈ 16 h à 70 états/s).
pub const MAX_TXLOG_STATES: usize = 4_000_000;
/// Intervalles de pause de l'émetteur gardés au plus.
pub const MAX_TXLOG_PAUSES: usize = 1_000_000;
/// Indice de tuile maximal accepté d'une ligne `tiles`.
const MAX_TILES: usize = 64;
/// Périodes rapportées au plus par liste.
const MAX_REPORTED: usize = 200;
/// Entrées « instants des chunks » gardées au plus.
const MAX_CHUNK_INSTANTS: usize = 100_000;
/// Longueur gardée des chaînes lues (identifiants, modes).
const MAX_STR: usize = 200;
/// Demi-fenêtre (intervalles) et écart minimal de taux d'échec d'un changement de régime.
const REGIME_HALF_WINDOW: usize = 5;
const REGIME_MIN_DELTA: f64 = 0.05;
const REGIME_MIN_ATTEMPTS: u64 = 100;

/// Paramètres de l'analyse.
#[derive(Debug, Clone)]
pub struct AnalyzeTraceOptions {
    pub traces: Vec<PathBuf>,
    pub tx: Option<PathBuf>,
    pub txlog: Option<PathBuf>,
    /// Fenêtre d'agrégation (s) ; 0 : aucune.
    pub window_s: f64,
    /// Instant de la présentation 0 de l'émetteur sur l'axe commun du récepteur (s).
    pub offset_s: Option<f64>,
    pub offset_uncertainty_s: Option<f64>,
    /// Position de chaque segment sur l'axe commun (s).
    pub rx_offset_s: Vec<f64>,
    pub stall_min_s: f64,
    pub loss_threshold: f64,
}

impl AnalyzeTraceOptions {
    pub fn new(traces: Vec<PathBuf>) -> AnalyzeTraceOptions {
        AnalyzeTraceOptions {
            traces,
            tx: None,
            txlog: None,
            window_s: 10.0,
            offset_s: None,
            offset_uncertainty_s: None,
            rx_offset_s: Vec::new(),
            stall_min_s: 5.0,
            loss_threshold: 0.10,
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Lecture des traces
// ---------------------------------------------------------------------------------------------

/// Ligne `tiles` : cumul par tuile, tableaux B, H, V, D.
#[derive(Debug, Clone, Copy, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct TileLine {
    pub tile: u64,
    pub frames_visible: u64,
    pub valid: [u64; 4],
    pub rs_fail: [u64; 4],
    pub low_snr: [u64; 4],
}

/// Ligne de trace du récepteur (CLI ou Android), lecture tolérante.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct RxLine {
    run_id: Option<String>,
    monotonic_ns: Option<u64>,
    utc: Option<String>,
    source: Option<String>,
    event: Option<String>,
    lane: Option<String>,
    frame_id: Option<u64>,
    mode: Option<String>,
    sim_time_ns: Option<u64>,
    packets_valid: Option<u64>,
    unique_symbols: Option<u64>,
    duplicate_symbols: Option<u64>,
    verified_bytes: Option<u64>,
    verified_chunks: Option<u64>,
    rs_failures: Option<u64>,
    size: Option<u64>,
    status: Option<String>,
    time_to_lock_ms: Option<u64>,
    source_kind: Option<String>,
    cache_verified_bytes: Option<u64>,
    optical_verified_bytes: Option<u64>,
    tiles: Option<Vec<TileLine>>,
    funnel: Option<Funnel>,
    packets: Option<PacketsLine>,
}

/// Champ `packets` de la ligne `packets` du récepteur (paquets de données distincts par voie et
/// par fenêtre, `crates/ffi/src/session/funnel.rs`, `PacketsView`), lecture tolérante.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct PacketsLine {
    window_start_ns: Option<u64>,
    window_end_ns: Option<u64>,
    lanes: Option<Vec<LanePacketsLine>>,
}

/// Une voie de la ligne `packets` (`LanePackets`).
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct LanePacketsLine {
    lane: Option<String>,
    data: Option<u64>,
    data_distinct: Option<u64>,
    data_first_seen: Option<u64>,
    data_recaptures: Option<u64>,
    data_untracked: Option<u64>,
}

/// Comptes d'une voie sur une fenêtre `packets`, vérifiés à la lecture.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct LaneWindow {
    pub data: u64,
    pub distinct: u64,
    pub first_seen: u64,
    pub recaptures: u64,
    pub untracked: u64,
}

/// Fenêtre d'une ligne `packets` : bornes (ns bruts de la ligne, puis secondes sur l'horloge
/// du segment une fois celle-ci choisie) et comptes par voie (`None` : voie absente ou comptes
/// incohérents).
#[derive(Debug, Clone, Copy)]
pub(crate) struct PacketWin {
    start_ns: u64,
    end_ns: u64,
    /// Bornes sur l'horloge `sim_time_ns` (la ligne porte `sim_time_ns`) plutôt que
    /// `monotonic_ns`.
    sim_clock: bool,
    pub a: f64,
    pub b: f64,
    pub lanes: [Option<LaneWindow>; 4],
}

/// Fenêtre `packets` lue d'une ligne : bornes valides et comptes de chaque voie vérifiés
/// (`first_seen ≤ distinct ≤ data`, `untracked ≤ data`, `distinct + recaptures + untracked =
/// data` quand les trois sont donnés) ; `Err` : ligne inutilisable ; voies incohérentes
/// comptées dans le second terme.
fn packet_window(l: &RxLine) -> Result<(PacketWin, u64), ()> {
    let p = l.packets.as_ref().ok_or(())?;
    let (Some(s), Some(e)) = (p.window_start_ns, p.window_end_ns) else {
        return Err(());
    };
    if e <= s {
        return Err(());
    }
    let mut lanes = [None; 4];
    let mut bad = 0u64;
    for lp in p.lanes.iter().flatten().take(16) {
        let Some(i) = lp.lane.as_deref().and_then(lane_index) else {
            bad += 1;
            continue;
        };
        if lanes[i].is_some() {
            bad += 1;
            continue;
        }
        let (Some(data), Some(first)) = (lp.data, lp.data_first_seen) else {
            bad += 1;
            continue;
        };
        let distinct = lp.data_distinct.unwrap_or(first);
        let untracked = lp.data_untracked.unwrap_or(0);
        let recaptures = lp
            .data_recaptures
            .unwrap_or_else(|| data.saturating_sub(distinct).saturating_sub(untracked));
        let coherent = first <= distinct
            && distinct <= data
            && untracked <= data
            && distinct
                .checked_add(recaptures)
                .and_then(|x| x.checked_add(untracked))
                == Some(data);
        if !coherent {
            bad += 1;
            continue;
        }
        lanes[i] = Some(LaneWindow {
            data,
            distinct,
            first_seen: first,
            recaptures,
            untracked,
        });
    }
    Ok((
        PacketWin {
            start_ns: s,
            end_ns: e,
            sim_clock: l.sim_time_ns.is_some(),
            a: 0.0,
            b: 0.0,
            lanes,
        },
        bad,
    ))
}

/// Horodatage d'une ligne sur les deux horloges possibles (s).
#[derive(Debug, Clone, Copy, Default)]
struct Stamp {
    mono: Option<f64>,
    sim: Option<f64>,
}

impl Stamp {
    fn of(l: &RxLine) -> Stamp {
        Stamp {
            mono: l.monotonic_ns.map(|n| n as f64 / 1e9),
            sim: l.sim_time_ns.map(|n| n as f64 / 1e9),
        }
    }

    fn get(&self, clock: Clock) -> Option<f64> {
        match clock {
            Clock::Monotonic => self.mono,
            Clock::Sim => self.sim,
        }
    }
}

/// Horloge d'un segment.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Clock {
    /// `monotonic_ns` : horloge monotone du récepteur (matériel) ou murale (CLI).
    Monotonic,
    /// `sim_time_ns` : temps simulé (`sim`) ou horodatage des images (`decode-frames`).
    Sim,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SampleKind {
    Progress,
    Complete,
    Fail,
}

/// Relevé : ligne `progress` sans voie, `complete` ou `fail`.
#[derive(Debug, Clone)]
struct Sample {
    stamp: Stamp,
    t: f64,
    kind: SampleKind,
    frame_id: Option<u64>,
    packets_valid: Option<u64>,
    rs_failures: Option<u64>,
    unique_symbols: Option<u64>,
    duplicate_symbols: Option<u64>,
    verified_bytes: Option<u64>,
    verified_chunks: Option<u64>,
    /// Octets prouvés depuis l'optique (base historique).
    optical_level: Option<u64>,
    /// Octets repris du disque (`cache_verified_bytes` du récepteur Android).
    cache_bytes: Option<u64>,
    funnel: Option<Box<Funnel>>,
}

impl Sample {
    fn chunks(&self) -> Option<u64> {
        self.funnel
            .as_ref()
            .map(|f| f.chunks_verified)
            .or(self.verified_chunks)
    }
}

#[derive(Debug, Clone, Copy)]
struct LanePoint {
    stamp: Stamp,
    t: f64,
    t_ns_key: u64,
    valid: Option<u64>,
    fail: Option<u64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum EventKind {
    Start,
    Lock,
    Pause,
    Resume,
}

#[derive(Debug, Clone, Copy)]
struct EventPoint {
    kind: EventKind,
    stamp: Stamp,
}

/// Une trace (ou un `run_id`) : une exécution du récepteur, compteurs repartant de zéro.
#[derive(Debug)]
struct Segment {
    file: String,
    run_id: String,
    source: Option<String>,
    mode: Option<String>,
    ffi_format: bool,
    clock: Clock,
    samples: Vec<Sample>,
    lanes: [Vec<LanePoint>; 4],
    events: Vec<EventPoint>,
    last_tiles: Option<Vec<TileLine>>,
    time_to_lock_ms: Option<u64>,
    /// Époque UTC (s) de l'instant 0 de l'horloge du segment.
    utc0: Option<f64>,
    status: Option<String>,
    size: Option<u64>,
    start_verified_chunks: Option<u64>,
    /// Position de l'instant 0 du segment sur l'axe commun (s).
    offset: f64,
    placement: String,
    dropped_non_monotonic: u64,
    /// Fenêtres des lignes `packets`, dans l'ordre (triées, sans recouvrement, après
    /// `finalize_segment`).
    packet_windows: Vec<PacketWin>,
}

impl Segment {
    fn new(file: &str, run_id: &str) -> Segment {
        Segment {
            file: file.into(),
            run_id: clip(run_id),
            source: None,
            mode: None,
            ffi_format: false,
            clock: Clock::Monotonic,
            samples: Vec::new(),
            lanes: Default::default(),
            events: Vec::new(),
            last_tiles: None,
            time_to_lock_ms: None,
            utc0: None,
            status: None,
            size: None,
            start_verified_chunks: None,
            offset: 0.0,
            placement: String::new(),
            dropped_non_monotonic: 0,
            packet_windows: Vec::new(),
        }
    }

    fn first_t(&self) -> Option<f64> {
        self.samples.first().map(|s| s.t)
    }

    fn last_t(&self) -> Option<f64> {
        self.samples.last().map(|s| s.t)
    }

    /// Intervalles de pause [début, fin) sur l'horloge du segment.
    fn pause_intervals(&self) -> Vec<(f64, f64)> {
        let mut out = Vec::new();
        let mut open: Option<f64> = None;
        for e in &self.events {
            let Some(t) = e.stamp.get(self.clock) else {
                continue;
            };
            match e.kind {
                EventKind::Pause => {
                    if open.is_none() {
                        open = Some(t);
                    }
                }
                EventKind::Resume => {
                    if let Some(p) = open.take() {
                        if t > p {
                            out.push((p, t));
                        }
                    }
                }
                _ => {}
            }
        }
        if let (Some(p), Some(end)) = (open, self.last_t()) {
            if end > p {
                out.push((p, end));
            }
        }
        out
    }

    /// Indice du premier relevé où le transfert est terminé (relevé `complete`, ou tous les
    /// chunks vérifiés) ; `samples.len()` s'il ne l'est jamais. Calculé une fois par segment :
    /// « terminé au relevé i » ⇔ `i ≥` cet indice (relevés triés).
    fn finished_index(&self, total: Option<u64>) -> usize {
        self.samples
            .iter()
            .position(|s| {
                s.kind == SampleKind::Complete
                    || total.is_some_and(|t| t > 0 && s.chunks() >= Some(t))
            })
            .unwrap_or(self.samples.len())
    }

    /// Instant du premier relevé terminé (+∞ s'il n'y en a pas).
    fn finished_t(&self, total: Option<u64>) -> f64 {
        self.samples
            .get(self.finished_index(total))
            .map_or(f64::INFINITY, |s| s.t)
    }
}

/// Pauses fusionnées et triées, avec sommes préfixes : durée en pause d'un intervalle en
/// O(log P) (au lieu d'un parcours de toutes les pauses par intervalle, quadratique).
struct PauseIndex {
    iv: Vec<(f64, f64)>,
    /// `cum[i]` = durée totale des pauses `iv[..i]`.
    cum: Vec<f64>,
}

impl PauseIndex {
    fn new(mut raw: Vec<(f64, f64)>) -> PauseIndex {
        raw.retain(|(a, b)| a.is_finite() && b.is_finite() && b > a);
        raw.sort_by(|x, y| x.0.total_cmp(&y.0));
        let mut iv: Vec<(f64, f64)> = Vec::with_capacity(raw.len());
        for (a, b) in raw {
            match iv.last_mut() {
                Some(last) if a <= last.1 => last.1 = last.1.max(b),
                _ => iv.push((a, b)),
            }
        }
        let mut cum = Vec::with_capacity(iv.len() + 1);
        cum.push(0.0);
        for &(a, b) in &iv {
            let c = cum.last().copied().unwrap_or(0.0);
            cum.push(c + (b - a));
        }
        PauseIndex { iv, cum }
    }

    /// Durée en pause avant `t`.
    fn before(&self, t: f64) -> f64 {
        let k = self.iv.partition_point(|p| p.0 < t);
        match k.checked_sub(1) {
            None => 0.0,
            Some(j) => self.cum[j] + (self.iv[j].1.min(t) - self.iv[j].0),
        }
    }

    /// Durée en pause dans [a, b].
    fn within(&self, a: f64, b: f64) -> f64 {
        if b <= a {
            return 0.0;
        }
        (self.before(b) - self.before(a)).clamp(0.0, b - a)
    }
}

fn clip(s: &str) -> String {
    s.chars().take(MAX_STR).collect()
}

/// Compteurs de lecture d'un fichier d'entrée.
#[derive(Debug, Clone, Default, Serialize)]
pub struct InputStats {
    /// Nom du fichier (sans le chemin).
    pub fichier: String,
    pub lignes: u64,
    pub lignes_vides: u64,
    pub lignes_invalides: u64,
    pub lignes_trop_longues: u64,
    pub evenements_inconnus: u64,
    /// Lignes ignorées parce qu'une borne (relevés, points, segments) était atteinte.
    pub lignes_hors_bornes: u64,
    /// Relevés sans horodatage sur l'horloge du segment, ou reculant dans le temps.
    pub releves_ignores_horodatage: u64,
    pub releves: u64,
    pub releves_avec_entonnoir: u64,
    /// Lignes `packets` (paquets de données distincts par voie et par fenêtre) lues.
    pub lignes_paquets: u64,
    /// Lignes `packets` inutilisables : bornes absentes, nulles ou inversées.
    pub lignes_paquets_invalides: u64,
    /// Voies de lignes `packets` écartées : lettre inconnue ou répétée, `data` ou
    /// `data_first_seen` absent, comptes incohérents.
    pub voies_paquets_incoherentes: u64,
    /// Fenêtres `packets` écartées à l'ordonnancement : horloge différente de celle du
    /// segment, fenêtre qui recule ou recouvre la précédente.
    pub fenetres_paquets_desordonnees: u64,
    /// Lecture arrêtée à la borne de taille.
    pub tronque: bool,
}

enum LineRead {
    Line,
    TooLong,
    Eof,
}

/// Lit une ligne d'au plus `max` octets (sans fin de ligne) ; une ligne plus longue est sautée.
fn read_bounded_line<R: BufRead>(
    r: &mut R,
    buf: &mut Vec<u8>,
    max: usize,
) -> std::io::Result<LineRead> {
    buf.clear();
    let n = r.by_ref().take(max as u64 + 1).read_until(b'\n', buf)?;
    if n == 0 {
        return Ok(LineRead::Eof);
    }
    if buf.last() == Some(&b'\n') {
        buf.pop();
        if buf.last() == Some(&b'\r') {
            buf.pop();
        }
        return Ok(LineRead::Line);
    }
    if buf.len() <= max {
        return Ok(LineRead::Line);
    }
    loop {
        let avail = r.fill_buf()?;
        if avail.is_empty() {
            break;
        }
        if let Some(p) = avail.iter().position(|&c| c == b'\n') {
            r.consume(p + 1);
            break;
        }
        let l = avail.len();
        r.consume(l);
    }
    buf.clear();
    Ok(LineRead::TooLong)
}

fn file_name(p: &Path) -> String {
    clip(
        &p.file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "?".into()),
    )
}

fn lane_index(s: &str) -> Option<usize> {
    match s {
        "B" => Some(0),
        "H" => Some(1),
        "V" => Some(2),
        "D" => Some(3),
        _ => None,
    }
}

/// Compteurs partagés des bornes globales.
#[derive(Default)]
struct Budget {
    samples: usize,
    lane_points: usize,
    events: usize,
    packet_windows: usize,
}

/// Lit une trace : segments (un par `run_id`), compteurs de lecture.
fn read_trace(
    path: &Path,
    budget: &mut Budget,
    segments: &mut Vec<Segment>,
) -> Result<InputStats, CliError> {
    let name = file_name(path);
    let mut stats = InputStats {
        fichier: name.clone(),
        ..InputStats::default()
    };
    let f = File::open(path).ctx(format!("ouverture de la trace {}", path.display()))?;
    let len = f.metadata().map(|m| m.len()).unwrap_or(0);
    stats.tronque = len > MAX_TRACE_BYTES;
    let mut r = BufReader::new(f.take(MAX_TRACE_BYTES));
    let mut buf = Vec::new();
    let mut current: Option<usize> = None;
    loop {
        match read_bounded_line(&mut r, &mut buf, MAX_LINE_BYTES)
            .ctx(format!("lecture de {name}"))?
        {
            LineRead::Eof => break,
            LineRead::TooLong => {
                stats.lignes += 1;
                stats.lignes_trop_longues += 1;
                continue;
            }
            LineRead::Line => stats.lignes += 1,
        }
        if buf.iter().all(|c| c.is_ascii_whitespace()) {
            stats.lignes_vides += 1;
            continue;
        }
        let line: RxLine = match serde_json::from_slice(&buf) {
            Ok(l) => l,
            Err(_) => {
                stats.lignes_invalides += 1;
                continue;
            }
        };
        let Some(event) = line.event.as_deref() else {
            stats.lignes_invalides += 1;
            continue;
        };
        let run_id = line.run_id.as_deref().unwrap_or("");
        let seg_idx = match current {
            Some(i) if segments[i].run_id == clip(run_id) && segments[i].file == name => i,
            _ => {
                if segments.len() >= MAX_SEGMENTS {
                    stats.lignes_hors_bornes += 1;
                    continue;
                }
                segments.push(Segment::new(&name, run_id));
                segments.len() - 1
            }
        };
        current = Some(seg_idx);
        let seg = &mut segments[seg_idx];
        if seg.source.is_none() {
            seg.source = line.source.as_deref().map(clip);
        }
        if seg.mode.is_none() {
            seg.mode = line.mode.as_deref().map(clip);
        }
        if line.source_kind.is_some() {
            seg.ffi_format = true;
        }
        if seg.time_to_lock_ms.is_none() {
            seg.time_to_lock_ms = line.time_to_lock_ms;
        }
        if seg.size.is_none() {
            seg.size = line.size;
        }
        let stamp = Stamp::of(&line);
        if seg.utc0.is_none() {
            if let (Some(u), Some(m)) = (line.utc.as_deref().and_then(parse_utc), stamp.mono) {
                seg.utc0 = Some(u - m);
            }
        }
        match (event, line.lane.as_deref()) {
            ("progress", None) | ("complete", None) | ("fail", None) => {
                if budget.samples >= MAX_SAMPLES {
                    stats.lignes_hors_bornes += 1;
                    continue;
                }
                budget.samples += 1;
                stats.releves += 1;
                if line.funnel.is_some() {
                    stats.releves_avec_entonnoir += 1;
                }
                let kind = match event {
                    "complete" => SampleKind::Complete,
                    "fail" => SampleKind::Fail,
                    _ => SampleKind::Progress,
                };
                if kind != SampleKind::Progress {
                    seg.status = line.status.as_deref().map(clip);
                }
                seg.samples.push(Sample {
                    stamp,
                    t: 0.0,
                    kind,
                    frame_id: line.frame_id,
                    packets_valid: line.packets_valid,
                    rs_failures: line.rs_failures,
                    unique_symbols: line.unique_symbols,
                    duplicate_symbols: line.duplicate_symbols,
                    verified_bytes: line.verified_bytes,
                    verified_chunks: line.verified_chunks,
                    optical_level: legacy_optical(&line),
                    cache_bytes: line.cache_verified_bytes,
                    funnel: line.funnel.map(Box::new),
                });
            }
            ("progress", Some(lane)) => {
                let Some(i) = lane_index(lane) else {
                    stats.evenements_inconnus += 1;
                    continue;
                };
                if budget.lane_points >= MAX_LANE_POINTS {
                    stats.lignes_hors_bornes += 1;
                    continue;
                }
                budget.lane_points += 1;
                seg.lanes[i].push(LanePoint {
                    stamp,
                    t: 0.0,
                    t_ns_key: 0,
                    valid: line.packets_valid,
                    fail: line.rs_failures,
                });
            }
            ("tiles", _) => {
                if let Some(t) = line.tiles {
                    seg.last_tiles = Some(t);
                }
            }
            ("packets", _) => {
                stats.lignes_paquets += 1;
                if budget.packet_windows >= MAX_PACKET_WINDOWS {
                    stats.lignes_hors_bornes += 1;
                    continue;
                }
                match packet_window(&line) {
                    Ok((w, bad)) => {
                        budget.packet_windows += 1;
                        stats.voies_paquets_incoherentes += bad;
                        seg.packet_windows.push(w);
                    }
                    Err(()) => stats.lignes_paquets_invalides += 1,
                }
            }
            ("start" | "lock" | "pause" | "resume", _) => {
                if budget.events >= MAX_EVENTS {
                    stats.lignes_hors_bornes += 1;
                    continue;
                }
                budget.events += 1;
                let kind = match event {
                    "start" => {
                        if seg.start_verified_chunks.is_none() {
                            seg.start_verified_chunks = line.verified_chunks;
                        }
                        EventKind::Start
                    }
                    "lock" => EventKind::Lock,
                    "pause" => EventKind::Pause,
                    _ => EventKind::Resume,
                };
                seg.events.push(EventPoint { kind, stamp });
            }
            _ => stats.evenements_inconnus += 1,
        }
    }
    Ok(stats)
}

/// Octets prouvés depuis l'optique, base historique : `optical_verified_bytes` du récepteur
/// Android s'il est connu ; 0 si rien n'est vérifié ; `verified_bytes` pour une trace CLI
/// (champ absent) ; sinon inconnu.
fn legacy_optical(l: &RxLine) -> Option<u64> {
    if let Some(o) = l.optical_verified_bytes {
        return Some(o);
    }
    match l.verified_bytes {
        Some(0) => Some(0),
        Some(v) if l.source_kind.is_none() && l.cache_verified_bytes.is_none() => Some(v),
        _ => None,
    }
}

/// Choisit l'horloge, calcule les instants, retire les relevés non datés ou qui reculent.
fn finalize_segment(seg: &mut Segment, stats: &mut InputStats) {
    let all_sim = !seg.samples.is_empty() && seg.samples.iter().all(|s| s.stamp.sim.is_some());
    seg.clock = if all_sim {
        Clock::Sim
    } else {
        Clock::Monotonic
    };
    let clock = seg.clock;
    // Une trace CLI sans reprise (start sans chunk vérifié) : `verified_bytes` est optique.
    let cli_resumed = !seg.ffi_format && seg.start_verified_chunks.is_some_and(|c| c > 0);
    let mut last = f64::NEG_INFINITY;
    let mut dropped = 0u64;
    seg.samples.retain_mut(|s| match s.stamp.get(clock) {
        Some(t) if t.is_finite() && t >= last => {
            s.t = t;
            last = t;
            if cli_resumed && s.funnel.is_none() && s.verified_bytes != Some(0) {
                s.optical_level = None;
            }
            true
        }
        _ => {
            dropped += 1;
            false
        }
    });
    for lane in seg.lanes.iter_mut() {
        let mut last = f64::NEG_INFINITY;
        lane.retain_mut(|p| match p.stamp.get(clock) {
            Some(t) if t.is_finite() && t >= last => {
                p.t = t;
                p.t_ns_key = (t * 1e9).round() as u64;
                last = t;
                true
            }
            _ => false,
        });
    }
    seg.dropped_non_monotonic = dropped;
    stats.releves_ignores_horodatage += dropped;
    // Fenêtres `packets` : bornes sur l'horloge du segment (`sim_time_ns` pour une trace de
    // `vorqalux-lab sim`, dont les lignes portent `sim_time_ns` ; `monotonic_ns` sinon), triées par
    // début ; une fenêtre d'une autre horloge, qui recule ou recouvre la précédente est écartée
    // (tri O(n log n), aucune comparaison deux à deux).
    let sim = clock == Clock::Sim;
    let before = seg.packet_windows.len();
    seg.packet_windows.retain(|w| w.sim_clock == sim);
    for w in seg.packet_windows.iter_mut() {
        w.a = w.start_ns as f64 / 1e9;
        w.b = w.end_ns as f64 / 1e9;
    }
    seg.packet_windows
        .sort_by(|x, y| x.start_ns.cmp(&y.start_ns).then(x.end_ns.cmp(&y.end_ns)));
    let mut last_end = 0u64;
    let mut first = true;
    seg.packet_windows.retain(|w| {
        let ok = first || w.start_ns >= last_end;
        if ok {
            first = false;
            last_end = w.end_ns;
        }
        ok
    });
    stats.fenetres_paquets_desordonnees += (before - seg.packet_windows.len()) as u64;
}

// ---------------------------------------------------------------------------------------------
// Comptes entre deux relevés et débits
// ---------------------------------------------------------------------------------------------

/// Différences de compteurs entre deux relevés (ou sommes de différences) ; `null` = inconnu.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize)]
pub struct Counts {
    pub seconds: f64,
    pub frames_seen: Option<u64>,
    pub frames_demodulated: Option<u64>,
    pub frames_locked: Option<u64>,
    pub rs_attempts: Option<u64>,
    pub packets_valid: Option<u64>,
    pub rs_failures: Option<u64>,
    pub packets_handed: Option<u64>,
    pub fragments_new: Option<u64>,
    pub fragments_duplicate: Option<u64>,
    pub fragments_for_verified_chunks: Option<u64>,
    pub fragments_routed: Option<u64>,
    pub symbols_new: Option<u64>,
    pub symbols_duplicate: Option<u64>,
    pub symbols_useless: Option<u64>,
    pub symbols_completed: Option<u64>,
    pub decode_attempts: Option<u64>,
    pub decode_successes: Option<u64>,
    /// Octets prouvés par Merkle depuis l'optique (`utile_final`).
    pub optical_bytes: Option<u64>,
}

fn dopt(b: Option<u64>, a: Option<u64>) -> Option<u64> {
    b.zip(a).and_then(|(b, a)| b.checked_sub(a))
}

fn add_opt(a: Option<u64>, b: Option<u64>) -> Option<u64> {
    a.zip(b).map(|(a, b)| a.saturating_add(b))
}

fn sat(v: &[u64]) -> u64 {
    v.iter().fold(0u64, |a, &b| a.saturating_add(b))
}

/// Octets prouvés par Merkle depuis l'optique entre deux relevés à entonnoir.
///
/// 1. Règle du contrat (§4, `utile_final_octet_s`) appliquée par vq-rx elle-même : sur une
///    seconde, le débit vaut exactement le nombre d'octets (entier < 2^53).
/// 2. Complément de l'analyse, quand la règle 1 rend `null` parce qu'une reprise a eu lieu :
///    si AUCUNE session n'existait au relevé antérieur (`sessions_created + sessions_resumed`
///    nul) et qu'une seule existe au relevé postérieur, tous les octets optiques de cette
///    session ont été prouvés dans l'intervalle : `bytes_verified_optical` du relevé
///    postérieur, s'il est connu (`set_verified_at_attach`). C'est le cas du récepteur Android,
///    dont la trace démarre avant le manifeste. Une reprise par-dessus une session déjà
///    ouverte reste `null` (octets de l'ancienne session dans l'intervalle inconnus).
fn funnel_optical_bytes(fa: &Funnel, fb: &Funnel, geom: &FunnelGeometry) -> Option<u64> {
    let contract = fb
        .rates_since(fa, 1.0, geom)
        .utile_final_octet_s
        .filter(|v| v.is_finite() && *v >= 0.0)
        .map(|v| v.round() as u64);
    contract.or_else(|| {
        let sessions = |f: &Funnel| f.sessions_created.checked_add(f.sessions_resumed);
        (sessions(fa) == Some(0) && sessions(fb) == Some(1))
            .then_some(fb.bytes_verified_optical)
            .flatten()
    })
}

impl Counts {
    /// Différences de `a` à `b` (même segment, `a` antérieur).
    fn between(a: &Sample, b: &Sample, geom: &FunnelGeometry) -> Counts {
        let seconds = b.t - a.t;
        match (&a.funnel, &b.funnel) {
            (Some(fa), Some(fb)) => {
                let d = |x: u64, y: u64| x.checked_sub(y);
                Counts {
                    seconds,
                    frames_seen: dopt(fb.phy_frames_seen, fa.phy_frames_seen),
                    frames_demodulated: dopt(fb.phy_frames_demodulated, fa.phy_frames_demodulated),
                    frames_locked: dopt(fb.phy_frames_locked, fa.phy_frames_locked),
                    rs_attempts: dopt(fb.phy_rs_attempts, fa.phy_rs_attempts),
                    packets_valid: dopt(fb.phy_packets_valid, fa.phy_packets_valid),
                    rs_failures: dopt(fb.phy_rs_failures, fa.phy_rs_failures),
                    packets_handed: d(
                        sat(&[fb.packets_accepted, fb.packets_invalid]),
                        sat(&[fa.packets_accepted, fa.packets_invalid]),
                    ),
                    fragments_new: d(fb.fragments_new, fa.fragments_new),
                    fragments_duplicate: d(fb.fragments_duplicate, fa.fragments_duplicate),
                    fragments_for_verified_chunks: d(
                        fb.fragments_for_verified_chunks,
                        fa.fragments_for_verified_chunks,
                    ),
                    fragments_routed: d(fb.fragments_routed(), fa.fragments_routed()),
                    symbols_new: d(fb.symbols_new, fa.symbols_new),
                    symbols_duplicate: d(
                        sat(&[fb.symbols_duplicate, fb.prebuffer_duplicates]),
                        sat(&[fa.symbols_duplicate, fa.prebuffer_duplicates]),
                    ),
                    symbols_useless: d(
                        sat(&[fb.symbols_for_verified_chunks, fb.symbols_after_complete]),
                        sat(&[fa.symbols_for_verified_chunks, fa.symbols_after_complete]),
                    ),
                    symbols_completed: dopt(fb.symbols_completed, fa.symbols_completed),
                    decode_attempts: d(fb.decode_attempts, fa.decode_attempts),
                    decode_successes: d(fb.decode_successes, fa.decode_successes),
                    optical_bytes: funnel_optical_bytes(fa, fb, geom),
                }
            }
            _ => {
                let att = |s: &Sample| {
                    s.packets_valid
                        .zip(s.rs_failures)
                        .map(|(v, f)| sat(&[v, f]))
                };
                Counts {
                    seconds,
                    rs_attempts: dopt(att(b), att(a)),
                    packets_valid: dopt(b.packets_valid, a.packets_valid),
                    rs_failures: dopt(b.rs_failures, a.rs_failures),
                    symbols_new: dopt(b.unique_symbols, a.unique_symbols),
                    symbols_duplicate: dopt(b.duplicate_symbols, a.duplicate_symbols),
                    optical_bytes: dopt(b.optical_level, a.optical_level),
                    ..Counts::default()
                }
            }
        }
    }

    /// Comptes d'une suite de relevés consécutifs (`samples[0]` → dernier). Compteurs cumulés :
    /// différence premier → dernier. Octets optiques : somme des intervalles consécutifs (un
    /// niveau de session ne se soustrait pas à travers une reprise), sinon différence premier →
    /// dernier si elle est connue ; `null` si aucune des deux ne l'est.
    fn span(samples: &[Sample], geom: &FunnelGeometry) -> Option<Counts> {
        let (first, last) = (samples.first()?, samples.last()?);
        if samples.len() < 2 {
            return None;
        }
        let mut c = Counts::between(first, last, geom);
        let summed = samples.windows(2).try_fold(0u64, |acc, w| {
            Counts::between(&w[0], &w[1], geom)
                .optical_bytes
                .map(|b| acc.saturating_add(b))
        });
        c.optical_bytes = summed.or(c.optical_bytes);
        Some(c)
    }

    /// Somme de deux comptes (intervalles disjoints) ; un champ inconnu d'un côté est inconnu.
    fn add(&self, o: &Counts) -> Counts {
        Counts {
            seconds: self.seconds + o.seconds,
            frames_seen: add_opt(self.frames_seen, o.frames_seen),
            frames_demodulated: add_opt(self.frames_demodulated, o.frames_demodulated),
            frames_locked: add_opt(self.frames_locked, o.frames_locked),
            rs_attempts: add_opt(self.rs_attempts, o.rs_attempts),
            packets_valid: add_opt(self.packets_valid, o.packets_valid),
            rs_failures: add_opt(self.rs_failures, o.rs_failures),
            packets_handed: add_opt(self.packets_handed, o.packets_handed),
            fragments_new: add_opt(self.fragments_new, o.fragments_new),
            fragments_duplicate: add_opt(self.fragments_duplicate, o.fragments_duplicate),
            fragments_for_verified_chunks: add_opt(
                self.fragments_for_verified_chunks,
                o.fragments_for_verified_chunks,
            ),
            fragments_routed: add_opt(self.fragments_routed, o.fragments_routed),
            symbols_new: add_opt(self.symbols_new, o.symbols_new),
            symbols_duplicate: add_opt(self.symbols_duplicate, o.symbols_duplicate),
            symbols_useless: add_opt(self.symbols_useless, o.symbols_useless),
            symbols_completed: add_opt(self.symbols_completed, o.symbols_completed),
            decode_attempts: add_opt(self.decode_attempts, o.decode_attempts),
            decode_successes: add_opt(self.decode_successes, o.decode_successes),
            optical_bytes: add_opt(self.optical_bytes, o.optical_bytes),
        }
    }

    /// Débits et rendements (formules de docs/TRACE_FUNNEL.md §4).
    pub fn rates(&self, geom: &FunnelGeometry) -> FunnelRates {
        let s = self.seconds;
        let ok = s.is_finite() && s > 0.0;
        let per_s = |n: Option<u64>, unit: u64| -> Option<f64> {
            if !ok {
                return None;
            }
            n.map(|n| n as f64 * unit as f64 / s)
        };
        let ratio = |num: Option<u64>, den: Option<u64>| -> Option<f64> {
            match (num, den) {
                (Some(n), Some(m)) if m > 0 => Some(n as f64 / m as f64),
                _ => None,
            }
        };
        FunnelRates {
            seconds: s,
            brut_recu_correct_octet_s: per_s(self.packets_valid, geom.codeword_bytes),
            corrige_octet_s: per_s(self.packets_valid, geom.packet_bytes),
            nouveaux_octet_s: per_s(self.fragments_new, geom.fragment_payload_bytes),
            doublons_octet_s: per_s(self.fragments_duplicate, geom.fragment_payload_bytes),
            inutiles_octet_s: per_s(
                self.fragments_for_verified_chunks,
                geom.fragment_payload_bytes,
            ),
            symboles_nouveaux_par_s: per_s(self.symbols_new, 1),
            symboles_doublons_par_s: per_s(self.symbols_duplicate, 1),
            symboles_inutiles_par_s: per_s(self.symbols_useless, 1),
            utile_final_octet_s: per_s(self.optical_bytes, 1),
            rendement_verrouillage: ratio(self.frames_locked, self.frames_demodulated),
            rendement_rs: ratio(self.packets_valid, self.rs_attempts),
            rendement_remise: ratio(self.packets_handed, self.packets_valid),
            rendement_nouveaute: ratio(self.fragments_new, self.fragments_routed),
            rendement_symboles: ratio(self.symbols_new, self.symbols_completed),
            rendement_decodage: ratio(self.decode_successes, self.decode_attempts),
            rendement_utile: ratio(
                self.optical_bytes,
                self.fragments_new
                    .and_then(|n| n.checked_mul(geom.fragment_payload_bytes)),
            ),
            rendement_global: ratio(
                self.optical_bytes,
                self.packets_valid
                    .and_then(|n| n.checked_mul(geom.codeword_bytes)),
            ),
        }
    }
}

/// Débits principaux en Kio/s (1 Kio = 1 024 octets).
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize)]
pub struct KioRates {
    pub brut_affiche_kio_s: Option<f64>,
    pub brut_recu_correct_kio_s: Option<f64>,
    pub corrige_kio_s: Option<f64>,
    pub nouveaux_kio_s: Option<f64>,
    pub doublons_kio_s: Option<f64>,
    pub inutiles_kio_s: Option<f64>,
    pub utile_final_kio_s: Option<f64>,
}

fn kio(v: Option<f64>) -> Option<f64> {
    v.map(|v| v / 1024.0)
}

impl KioRates {
    fn of(r: &FunnelRates, brut_affiche: Option<f64>) -> KioRates {
        KioRates {
            brut_affiche_kio_s: kio(brut_affiche),
            brut_recu_correct_kio_s: kio(r.brut_recu_correct_octet_s),
            corrige_kio_s: kio(r.corrige_octet_s),
            nouveaux_kio_s: kio(r.nouveaux_octet_s),
            doublons_kio_s: kio(r.doublons_octet_s),
            inutiles_kio_s: kio(r.inutiles_octet_s),
            utile_final_kio_s: kio(r.utile_final_octet_s),
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Sorties
// ---------------------------------------------------------------------------------------------

/// Un intervalle entre deux relevés consécutifs (contrat §6.3 `series[]`).
#[derive(Debug, Clone, Serialize)]
pub struct SeriesPoint {
    pub segment: usize,
    /// Début et fin de l'intervalle sur l'axe commun (s).
    pub t_debut_s: f64,
    pub t_s: f64,
    /// `funnel` ou `historique`.
    pub base: &'static str,
    #[serde(flatten)]
    pub rates: FunnelRates,
}

/// Agrégat sur une fenêtre de temps.
#[derive(Debug, Clone, Serialize)]
pub struct WindowPoint {
    pub segment: usize,
    pub t_debut_s: f64,
    pub t_fin_s: f64,
    pub base: &'static str,
    /// Débit affiché par l'émetteur sur la même fenêtre (journal par présentation recalé).
    pub brut_affiche_octet_s: Option<f64>,
    #[serde(flatten)]
    pub rates: FunnelRates,
    pub kio_s: KioRates,
}

/// Description d'un segment.
#[derive(Debug, Clone, Serialize)]
pub struct SegmentInfo {
    pub index: usize,
    pub fichier: String,
    pub run_id: String,
    pub source: Option<String>,
    pub mode: Option<String>,
    pub horloge: Clock,
    /// Placement sur l'axe commun : `origine`, `declare`, `utc`, `enchaine_sans_ecart`.
    pub placement: String,
    pub decalage_s: f64,
    pub premier_releve_s: Option<f64>,
    pub dernier_releve_s: Option<f64>,
    pub duree_observee_s: f64,
    pub releves: usize,
    pub base: String,
    pub statut: Option<String>,
    pub taille: Option<u64>,
    pub chunks_verifies_fin: Option<u64>,
    pub octets_verifies_fin: Option<u64>,
    /// Instant du premier événement `lock` depuis le début de la trace (s).
    pub temps_au_premier_accrochage_s: Option<f64>,
    /// `time_to_lock_ms` du récepteur Android (premier non nul de la trace).
    pub time_to_lock_ms: Option<u64>,
    pub debits: FunnelRates,
    pub kio_s: KioRates,
}

/// Répartition du temps observé par état.
#[derive(Debug, Clone, Default, Serialize)]
pub struct StateTimes {
    pub observe_s: f64,
    pub pause_s: f64,
    pub termine_s: f64,
    pub sans_image_s: f64,
    pub accroche_s: f64,
    pub pas_d_ecran_s: f64,
    pub avant_premier_releve_s: f64,
    /// Parts du temps observé (hors `avant_premier_releve_s`).
    pub part_pause: Option<f64>,
    pub part_termine: Option<f64>,
    pub part_sans_image: Option<f64>,
    pub part_accroche: Option<f64>,
    pub part_pas_d_ecran: Option<f64>,
    pub methode: String,
}

/// Période sans symbole nouveau alors que des paquets valides arrivent.
#[derive(Debug, Clone, Serialize)]
pub struct Stall {
    pub segment: usize,
    pub t_debut_s: f64,
    pub t_fin_s: f64,
    pub duree_s: f64,
    pub paquets_valides: Option<u64>,
    pub paquets_valides_par_s: Option<f64>,
    pub fragments_nouveaux: Option<u64>,
    pub fragments_doublons: Option<u64>,
    pub fragments_chunks_verifies: Option<u64>,
    pub chunks_verifies_debut: Option<u64>,
    pub chunks_verifies_fin: Option<u64>,
    /// Tentatives RS (captures de tuiles × voies) de la période, échecs RS + CRC, et leur
    /// rapport : borne ce que le récepteur seul peut dire d'une perte optique.
    pub tentatives_rs: Option<u64>,
    pub echecs_rs: Option<u64>,
    pub taux_echec_rs: Option<f64>,
    pub interpretation: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct Stalls {
    pub duree_min_s: f64,
    pub total_s: f64,
    pub plus_longue_s: Option<f64>,
    pub periodes: Vec<Stall>,
    pub periodes_non_listees: usize,
}

/// Période de pertes d'une voie.
#[derive(Debug, Clone, Serialize)]
pub struct LossPeriod {
    pub segment: usize,
    pub t_debut_s: f64,
    pub t_fin_s: f64,
    pub duree_s: f64,
    pub taux_echec: f64,
    pub tentatives: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct LaneLoss {
    pub voie: String,
    /// Captures valides, toutes (y compris après la fin du transfert).
    pub captures_valides: u64,
    pub echecs: u64,
    pub taux_echec: Option<f64>,
    /// Captures valides des intervalles comptés dans la durée observée (hors fin de transfert) :
    /// numérateur de `captures_valides_par_s`.
    pub captures_valides_observees: u64,
    /// Durée observée (s) : hors pause et après la fin du transfert.
    pub secondes_observees: f64,
    /// `captures_valides_observees / secondes_observees`.
    pub captures_valides_par_s: Option<f64>,
    pub secondes_en_perte: f64,
    pub par_segment: Vec<LaneSegmentLoss>,
    pub periodes: Vec<LossPeriod>,
    pub periodes_non_listees: usize,
}

/// Captures valides et échecs d'une voie dans un segment.
#[derive(Debug, Clone, Serialize)]
pub struct LaneSegmentLoss {
    pub segment: usize,
    pub captures_valides: u64,
    pub echecs: u64,
    pub taux_echec: Option<f64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct RegimeChange {
    pub segment: usize,
    pub t_s: f64,
    pub taux_avant: f64,
    pub taux_apres: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct LaneLosses {
    pub seuil: f64,
    pub avertissement: String,
    pub voies: Vec<LaneLoss>,
    pub changements_de_regime: Vec<RegimeChange>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ChunkInstant {
    pub chunks: u64,
    pub t_s: f64,
    /// Instant du relevé précédent : le palier a été franchi dans ]borne, t_s].
    pub t_borne_inf_s: Option<f64>,
    pub segment: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct FinalWait {
    pub chunks_total: u64,
    pub transfert_complet: bool,
    pub t_avant_dernier_s: Option<f64>,
    pub t_dernier_s: Option<f64>,
    pub attente_s: Option<f64>,
    pub attente_min_s: Option<f64>,
    pub attente_max_s: Option<f64>,
    /// Part de l'attente dans le temps écoulé du premier relevé au dernier chunk.
    pub part_du_total: Option<f64>,
    pub note: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct TileStat {
    pub tuile: u64,
    pub rangee: u64,
    pub colonne: u64,
    pub images_visibles: u64,
    pub valides: [u64; 4],
    pub echecs_rs: [u64; 4],
    pub snr_faible: [u64; 4],
    pub taux_echec: Option<f64>,
    pub taux_snr_faible: Option<f64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct RowStat {
    pub rangee: u64,
    pub valides: [u64; 4],
    pub echecs_rs: [u64; 4],
    pub snr_faible: [u64; 4],
    pub taux_echec: Option<f64>,
    pub taux_echec_par_voie: [Option<f64>; 4],
    pub taux_snr_faible: Option<f64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct TilesReport {
    pub definition: String,
    pub tuiles: Vec<TileStat>,
    pub rangees: Vec<RowStat>,
}

#[derive(Debug, Clone, Serialize)]
pub struct EmissionLaneOut {
    pub voie: String,
    pub active: bool,
    pub paquets: u64,
    pub paquets_par_s: Option<f64>,
    pub paquets_manifeste: Option<u64>,
    pub paquets_donnees: Option<u64>,
    pub paquets_bourrage: Option<u64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct EmissionSecond {
    /// Début de la seconde sur l'horloge de l'émetteur (s depuis la présentation 0).
    pub t_s: f64,
    pub brut_affiche_octet_s: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct EmissionOut {
    /// `emission` (contrat v1) ou `bilan_historique` (vorqalux-tx 0.1.0).
    pub format: String,
    pub source: Option<String>,
    pub duree_s: f64,
    pub pause_s: f64,
    pub seconds: f64,
    pub brut_affiche_octet_s: Option<f64>,
    pub brut_affiche_kio_s: Option<f64>,
    pub presentations: Option<u64>,
    pub rafraichissements_manques: Option<u64>,
    pub presentations_en_retard: Option<u64>,
    pub sous_alimentations: Option<u64>,
    pub voies: Vec<EmissionLaneOut>,
    /// Journal par présentation : débit affiché par seconde.
    pub par_seconde: Vec<EmissionSecond>,
    pub journal: Option<TxLogStats>,
    pub hypotheses: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct TxLogStats {
    pub fichier: String,
    pub lignes: u64,
    pub presentations: u64,
    pub lignes_invalides: u64,
    pub lignes_trop_longues: u64,
    pub autres_evenements: u64,
    pub lignes_hors_bornes: u64,
    pub rafraichissements_manques: u64,
    pub presentations_avec_manque: u64,
    /// Lignes `present` sans `interval_ns` (la première ligne d'un journal de vorqalux).
    pub presentations_sans_intervalle: u64,
    /// Présentations en pause (`paused = true`).
    pub presentations_en_pause: u64,
    /// États neufs lus (`states[]`), toutes voies.
    pub etats_neufs: u64,
    /// États neufs sans champ `data` (journal antérieur) : perte par paquet émis impossible.
    pub etats_sans_donnees: u64,
    /// Entrées de `states[]` à voie absente ou inconnue (ignorées).
    pub etats_voie_inconnue: u64,
    /// Paquets de données affichés (Σ `data` des états neufs), par voie B, H, V, D.
    pub paquets_donnees_par_voie: [u64; 4],
    /// Numéros de présentation absents entre le plus petit et le plus grand lus (lignes
    /// `present` perdues ou illisibles au milieu du journal ; 0 pour un journal sans numéros).
    pub presentations_manquantes: u64,
    pub tronque: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct Rapprochement {
    /// `declare` (--offset-s), `simulation` (même processus), `utc`, `aucun`.
    pub method: String,
    pub offset_s: Option<f64>,
    pub uncertainty_s: Option<f64>,
    pub overlap_s: Option<f64>,
    pub brut_recu_correct_sur_affiche: Option<f64>,
    pub utile_sur_affiche: Option<f64>,
    /// Sans recalage : rapport des débits moyens de deux fenêtres NON alignées.
    pub non_aligne_brut_recu_correct_sur_affiche: Option<f64>,
    pub non_aligne_utile_sur_affiche: Option<f64>,
    /// Le débit affiché sur le recouvrement vient du bilan global (émission supposée
    /// stationnaire) faute de journal par présentation.
    pub affiche_suppose_stationnaire: bool,
    pub note: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct LaneReception {
    pub voie: String,
    pub captures_valides_par_s: Option<f64>,
    pub paquets_affiches_par_s: Option<f64>,
    /// Captures valides par paquet affiché : recaptures comprises (peut dépasser 1).
    pub captures_par_paquet_affiche: Option<f64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ReceptionPerEmitted {
    pub avertissement: String,
    pub voies: Vec<LaneReception>,
    /// Fragments nouveaux du récepteur / paquets de manifeste et de données affichés.
    pub fragments_nouveaux_sur_paquets_utiles_affiches: Option<f64>,
    pub note_fragments: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct CorrelationDetail {
    pub t_s: f64,
    pub taux_avant: f64,
    pub taux_apres: f64,
    /// Écart au rafraîchissement manqué le plus proche (recalé), s.
    pub ecart_au_manque_s: Option<f64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct TxLogCorrelation {
    pub method: String,
    pub offset_s: Option<f64>,
    pub uncertainty_s: Option<f64>,
    pub tolerance_s: f64,
    pub changements_de_regime: usize,
    pub changements_pres_d_un_manque: usize,
    pub attendu_par_hasard: Option<f64>,
    pub instants_de_manque: usize,
    pub details: Vec<CorrelationDetail>,
    pub avertissement: String,
}

/// Rapport complet.
#[derive(Debug, Clone, Serialize)]
pub struct AnalysisReport {
    pub analysis_version: u64,
    pub source: String,
    pub nature: String,
    pub geometry: FunnelGeometry,
    pub entrees: Vec<InputStats>,
    pub segments: Vec<SegmentInfo>,
    pub rx_window: Option<RxWindow>,
    pub series: Vec<SeriesPoint>,
    pub fenetre_s: f64,
    pub fenetres: Vec<WindowPoint>,
    /// Somme des intervalles observés de tous les segments.
    pub global: FunnelRates,
    pub global_kio_s: KioRates,
    pub global_comptes: Counts,
    pub bout_en_bout: Option<EndToEnd>,
    pub etats: StateTimes,
    pub sans_symbole_nouveau: Stalls,
    pub pertes_par_voie: LaneLosses,
    pub instants_des_chunks: Vec<ChunkInstant>,
    pub attente_finale: Option<FinalWait>,
    pub tuiles: Option<TilesReport>,
    pub emission: Option<EmissionOut>,
    pub rapprochement: Option<Rapprochement>,
    pub reception_par_paquet_emis: Option<ReceptionPerEmitted>,
    pub correlation_journal: Option<TxLogCorrelation>,
    /// Perte par paquet émis tirée des lignes `packets` du récepteur et du journal de
    /// l'émetteur recalé ; `null` si aucune trace ne porte de ligne `packets`.
    pub perte_par_paquet_emis: Option<PacketLoss>,
    pub avertissements: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct RxWindow {
    pub first_s: f64,
    pub last_s: f64,
    pub seconds: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct EndToEnd {
    /// Du premier relevé au dernier, axe commun (écarts entre traces compris s'ils sont connus).
    pub duree_s: f64,
    pub octets_optiques: Option<u64>,
    pub utile_final_octet_s: Option<f64>,
    pub utile_final_kio_s: Option<f64>,
    pub ecarts_connus: bool,
    /// Du premier relevé à la vérification du dernier chunk (transfert complet) : exclut le
    /// temps passé après la fin, que la fenêtre observée compte.
    pub duree_jusqu_au_dernier_chunk_s: Option<f64>,
    pub utile_jusqu_au_dernier_chunk_octet_s: Option<f64>,
    pub utile_jusqu_au_dernier_chunk_kio_s: Option<f64>,
}

// ---------------------------------------------------------------------------------------------
// Émetteur
// ---------------------------------------------------------------------------------------------

#[derive(Debug, Clone)]
struct TxLane {
    lane: String,
    active: bool,
    packets: u64,
    manifest: Option<u64>,
    data: Option<u64>,
    idle: Option<u64>,
}

#[derive(Debug, Clone)]
struct TxInfo {
    format: String,
    source: Option<String>,
    geometry: Option<FunnelGeometry>,
    duration_s: f64,
    paused_s: f64,
    presentations: Option<u64>,
    missed: Option<u64>,
    late: Option<u64>,
    underflows: Option<u64>,
    utc_start: Option<f64>,
    rx_clock_offset_s: Option<f64>,
    lanes: Vec<TxLane>,
    codeword_bytes: Option<u64>,
}

fn finite_nonneg(v: f64) -> f64 {
    if v.is_finite() && v >= 0.0 {
        v
    } else {
        0.0
    }
}

impl TxInfo {
    fn from_emission(e: &Emission, format: &str) -> TxInfo {
        TxInfo {
            format: format.into(),
            source: e.source.as_deref().map(clip),
            geometry: e.geometry,
            duration_s: finite_nonneg(e.duration_s),
            paused_s: finite_nonneg(e.paused_s),
            presentations: Some(e.presentations),
            missed: Some(e.missed_refreshes),
            late: Some(e.late_presentations),
            underflows: Some(e.pipeline_underflows),
            utc_start: e.utc_start.as_deref().and_then(parse_utc),
            rx_clock_offset_s: e.rx_clock_offset_s.filter(|v| v.is_finite()),
            lanes: e
                .lanes
                .iter()
                .take(16)
                .map(|l| TxLane {
                    lane: clip(&l.lane),
                    active: l.active,
                    packets: l.packets,
                    manifest: Some(l.packets_manifest),
                    data: Some(l.packets_data),
                    idle: Some(l.packets_idle),
                })
                .collect(),
            codeword_bytes: Some(e.totals.codeword_bytes),
        }
    }

    /// Résumé tiré du seul journal par présentation (ni bilan, ni ligne `end`).
    fn from_txlog(log: &TxLog) -> TxInfo {
        let names = ["B", "H", "V", "D"];
        TxInfo {
            format: "journal_par_presentation".into(),
            source: None,
            geometry: None,
            duration_s: log.last_t,
            paused_s: 0.0,
            presentations: Some(log.stats.presentations),
            missed: Some(log.stats.rafraichissements_manques),
            late: None,
            underflows: None,
            utc_start: None,
            rx_clock_offset_s: None,
            lanes: names
                .iter()
                .zip(log.lane_packets.iter())
                .filter(|(_, &p)| p > 0)
                .map(|(n, &p)| TxLane {
                    lane: (*n).into(),
                    active: true,
                    packets: p,
                    manifest: None,
                    data: None,
                    idle: None,
                })
                .collect(),
            codeword_bytes: None,
        }
    }

    fn seconds(&self) -> f64 {
        (self.duration_s - self.paused_s).max(0.0)
    }

    fn brut_affiche(&self, geom: &FunnelGeometry) -> Option<f64> {
        let s = self.seconds();
        if s <= 0.0 {
            return None;
        }
        let bytes = self.codeword_bytes.unwrap_or_else(|| {
            sat(&self.lanes.iter().map(|l| l.packets).collect::<Vec<_>>())
                .saturating_mul(geom.codeword_bytes)
        });
        Some(bytes as f64 / s)
    }
}

/// Bilan historique de vorqalux-tx 0.1.0 (`stats.lanes[]`, `stats.elapsed_s`…).
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct LegacyTxLane {
    lane: String,
    active: bool,
    packets: u64,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct LegacyTxStats {
    elapsed_s: Option<f64>,
    paused_s: Option<f64>,
    presents: Option<u64>,
    missed_refreshes_est: Option<u64>,
    late_presents: Option<u64>,
    pipeline_underflows: Option<u64>,
    lanes: Vec<LegacyTxLane>,
}

fn read_tx(path: &Path) -> Result<TxInfo, CliError> {
    let f = File::open(path).ctx(format!("ouverture du bilan {}", path.display()))?;
    let mut s = String::new();
    f.take(MAX_TX_BYTES + 1)
        .read_to_string(&mut s)
        .ctx(format!("lecture du bilan {}", path.display()))?;
    if s.len() as u64 > MAX_TX_BYTES {
        return Err(CliError::Usage(format!(
            "bilan de l'émetteur au-delà de {MAX_TX_BYTES} octets"
        )));
    }
    let v: serde_json::Value = serde_json::from_str(&s)
        .map_err(|e| CliError::Usage(format!("bilan de l'émetteur illisible : {e}")))?;
    let bad = |e: serde_json::Error| CliError::Usage(format!("objet emission invalide : {e}"));
    if let Some(e) = v.get("emission").filter(|e| !e.is_null()) {
        let e: Emission = serde_json::from_value(e.clone()).map_err(bad)?;
        return Ok(TxInfo::from_emission(&e, "emission"));
    }
    if v.get("emission_version").is_some() {
        let e: Emission = serde_json::from_value(v).map_err(bad)?;
        return Ok(TxInfo::from_emission(&e, "emission"));
    }
    if let Some(st) = v.get("stats").filter(|s| s.get("lanes").is_some()) {
        let st: LegacyTxStats = serde_json::from_value(st.clone())
            .map_err(|e| CliError::Usage(format!("bilan historique invalide : {e}")))?;
        return Ok(TxInfo {
            format: "bilan_historique".into(),
            source: None,
            geometry: None,
            duration_s: finite_nonneg(st.elapsed_s.unwrap_or(0.0)),
            paused_s: finite_nonneg(st.paused_s.unwrap_or(0.0)),
            presentations: st.presents,
            missed: st.missed_refreshes_est,
            late: st.late_presents,
            underflows: st.pipeline_underflows,
            utc_start: None,
            rx_clock_offset_s: None,
            lanes: st
                .lanes
                .iter()
                .take(16)
                .map(|l| TxLane {
                    lane: clip(&l.lane),
                    active: l.active,
                    packets: l.packets,
                    manifest: None,
                    data: None,
                    idle: None,
                })
                .collect(),
            codeword_bytes: None,
        });
    }
    Err(CliError::Usage(
        "bilan de l'émetteur non reconnu (ni objet emission, ni bilan historique stats.lanes)"
            .into(),
    ))
}

/// Journal de l'émetteur incomplet : lignes perdues au milieu (`journal_dropped` de la ligne
/// `end`, numéros de présentation absents) ou non écrites en fin (`journal_truncated`), et
/// déficit de paquets de données par voie (`packets_data` de la ligne `end` − Σ `data` lus).
fn journal_gap(l: &TxLog) -> Option<packet_loss::JournalGap> {
    let e = l.emission.as_ref();
    let dropped = e.map_or(0, |e| e.journal_dropped);
    let truncated = e.map_or(0, |e| e.journal_truncated);
    let missing = l.stats.presentations_manquantes;
    let mut gaps = Vec::new();
    if dropped > 0 || truncated > 0 {
        gaps.push(format!(
            "{dropped} ligne(s) present perdue(s) (file pleine) et {truncated} non écrite(s) (taille maximale)"
        ));
    }
    if missing > 0 {
        gaps.push(format!(
            "{missing} numéro(s) de présentation absent(s) entre le premier et le dernier lus"
        ));
    }
    let mut deficit = [None; 4];
    if let Some(e) = e {
        for (i, name) in ["B", "H", "V", "D"].iter().enumerate() {
            if let Some(el) = e.lanes.iter().find(|x| x.lane == *name) {
                let got = l.stats.paquets_donnees_par_voie[i];
                deficit[i] = Some(el.packets_data.saturating_sub(got));
                if got != el.packets_data {
                    gaps.push(format!(
                        "voie {name} : {got} paquets de données dans les lignes present, {} dans la ligne end",
                        el.packets_data
                    ));
                }
            }
        }
    }
    if gaps.is_empty() {
        return None;
    }
    // Un déficit sans troncature ni perte déclarée vient aussi de lignes manquantes.
    let lines_lost =
        dropped > 0 || missing > 0 || (truncated == 0 && deficit.iter().flatten().any(|d| *d > 0));
    let consequence = if lines_lost {
        "paquets affichés sous-comptés dans des fenêtres retenues : borne haute de la perte par paquet émis élargie du déficit de chaque voie (null s'il est inconnu), valeur centrale corrigée au prorata du déficit (lignes perdues supposées réparties uniformément ; sous-estimée si le déficit est inconnu), corrélation non concluante"
    } else {
        "lignes non écrites en fin de journal seulement : fenêtres au-delà écartées (hors journal)"
    };
    Some(packet_loss::JournalGap {
        message: format!(
            "journal de l'émetteur incomplet ({}) : {consequence}",
            gaps.join(" ; ")
        ),
        lines_lost,
        deficit,
        present: l.stats.paquets_donnees_par_voie,
    })
}

/// Journal par présentation : octets affichés par seconde, rafraîchissements manqués.
#[derive(Debug, Default)]
struct TxLog {
    stats: TxLogStats,
    /// Paquets présentés pour la première fois par seconde depuis la présentation 0.
    bins: Vec<u64>,
    /// (instant depuis la présentation 0 (s), rafraîchissements manqués).
    missed: Vec<(f64, u64)>,
    emission: Option<Emission>,
    /// Paquets présentés par voie (B, H, V, D) et instant de la dernière présentation (s).
    lane_packets: [u64; 4],
    last_t: f64,
    paused_presentations: u64,
    /// États neufs par voie : (instant depuis la présentation 0 (s), paquets de données,
    /// identité du premier paquet de données). Triés après lecture.
    states: [Vec<TxState>; 4],
    /// Intervalles en pause [présentation précédente, présentation en pause] (s).
    pauses: Vec<(f64, f64)>,
    /// Un état au moins sans champ `data`.
    states_without_data: bool,
}

/// État neuf d'une voie dans le journal de l'émetteur.
#[derive(Debug, Clone, Copy)]
pub(crate) struct TxState {
    pub t: f64,
    pub data: u64,
    /// `(bloc << 32) | (ESI << 8) | fragment` du premier paquet de données, même codage que
    /// l'identité du récepteur.
    pub first_id: Option<u64>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct TxLogLine {
    event: Option<String>,
    emission: Option<Emission>,
}

fn read_txlog(path: &Path) -> Result<TxLog, CliError> {
    let f = File::open(path).ctx(format!("ouverture du journal {}", path.display()))?;
    let len = f.metadata().map(|m| m.len()).unwrap_or(0);
    let mut log = TxLog {
        stats: TxLogStats {
            fichier: file_name(path),
            tronque: len > MAX_TXLOG_BYTES,
            ..TxLogStats::default()
        },
        ..TxLog::default()
    };
    let mut r = BufReader::new(f.take(MAX_TXLOG_BYTES));
    let mut buf = Vec::new();
    let mut t0: Option<u64> = None;
    let mut n_states = 0usize;
    // Plus petit et plus grand numéros de présentation lus.
    let mut pres_range: Option<(u64, u64)> = None;
    loop {
        match read_bounded_line(&mut r, &mut buf, MAX_LINE_BYTES)
            .ctx("lecture du journal de l'émetteur")?
        {
            LineRead::Eof => break,
            LineRead::TooLong => {
                log.stats.lignes += 1;
                log.stats.lignes_trop_longues += 1;
                continue;
            }
            LineRead::Line => log.stats.lignes += 1,
        }
        if buf.iter().all(|c| c.is_ascii_whitespace()) {
            continue;
        }
        let head: TxLogLine = match serde_json::from_slice(&buf) {
            Ok(h) => h,
            Err(_) => {
                log.stats.lignes_invalides += 1;
                continue;
            }
        };
        match head.event.as_deref() {
            Some("present") => {
                let Ok(p) = serde_json::from_slice::<PresentLine>(&buf) else {
                    log.stats.lignes_invalides += 1;
                    continue;
                };
                let base = *t0.get_or_insert(p.t_ns);
                let Some(dt) = p.t_ns.checked_sub(base) else {
                    log.stats.lignes_invalides += 1;
                    continue;
                };
                log.stats.presentations += 1;
                pres_range = Some(match pres_range {
                    Some((a, b)) => (a.min(p.presentation), b.max(p.presentation)),
                    None => (p.presentation, p.presentation),
                });
                if p.interval_ns.is_none() {
                    log.stats.presentations_sans_intervalle += 1;
                }
                let t = dt as f64 / 1e9;
                let bin = (dt / 1_000_000_000) as usize;
                if bin >= MAX_TXLOG_SECONDS {
                    log.stats.lignes_hors_bornes += 1;
                    continue;
                }
                if log.bins.len() <= bin {
                    log.bins.resize(bin + 1, 0);
                }
                let packets = sat(&p.states.iter().map(|s| s.packets).collect::<Vec<_>>());
                log.bins[bin] = log.bins[bin].saturating_add(packets);
                for st in p.states.iter().take(16) {
                    let li = usize::from(st.lane);
                    let Some(l) = log.lane_packets.get_mut(li) else {
                        log.stats.etats_voie_inconnue += 1;
                        continue;
                    };
                    *l = l.saturating_add(st.packets);
                    log.stats.etats_neufs += 1;
                    let Some(data) = st.data else {
                        log.stats.etats_sans_donnees += 1;
                        log.states_without_data = true;
                        continue;
                    };
                    let d = &mut log.stats.paquets_donnees_par_voie[li];
                    *d = d.saturating_add(data);
                    if n_states >= MAX_TXLOG_STATES {
                        log.stats.lignes_hors_bornes += 1;
                        continue;
                    }
                    n_states += 1;
                    log.states[li].push(TxState {
                        t,
                        data,
                        first_id: st.first_data.map(|[b, e, f]| {
                            (u64::from(b) << 32)
                                | (u64::from(e & 0x00ff_ffff) << 8)
                                | u64::from(f & 0xff)
                        }),
                    });
                }
                if p.paused {
                    log.paused_presentations += 1;
                    log.stats.presentations_en_pause += 1;
                    let from = p.interval_ns.map_or(t, |i| t - i as f64 / 1e9).max(0.0);
                    if log.pauses.len() < MAX_TXLOG_PAUSES {
                        log.pauses.push((from, t));
                    } else {
                        log.stats.lignes_hors_bornes += 1;
                    }
                }
                log.last_t = log.last_t.max(t);
                if p.missed_refreshes > 0 {
                    log.stats.presentations_avec_manque += 1;
                    log.stats.rafraichissements_manques = log
                        .stats
                        .rafraichissements_manques
                        .saturating_add(p.missed_refreshes);
                    if log.missed.len() < MAX_MISSED_EVENTS {
                        log.missed.push((t, p.missed_refreshes));
                    } else {
                        log.stats.lignes_hors_bornes += 1;
                    }
                }
            }
            Some("end") => {
                if let Some(e) = head.emission {
                    log.emission = Some(e);
                }
            }
            _ => log.stats.autres_evenements += 1,
        }
    }
    // Numéros absents (doublons hostiles : sous-estimé, jamais négatif).
    if let Some((a, b)) = pres_range {
        log.stats.presentations_manquantes = (b - a)
            .saturating_add(1)
            .saturating_sub(log.stats.presentations);
    }
    // Lignes éventuellement désordonnées : états triés par instant (O(n log n)).
    for s in log.states.iter_mut() {
        s.sort_by(|a, b| a.t.total_cmp(&b.t));
    }
    Ok(log)
}

// ---------------------------------------------------------------------------------------------
// Analyse
// ---------------------------------------------------------------------------------------------

/// UTC « AAAA-MM-JJTHH:MM:SS[.fraction](Z|±HH:MM) » en secondes depuis l'époque Unix.
pub fn parse_utc(s: &str) -> Option<f64> {
    let b = s.as_bytes();
    if b.len() < 20 || b.len() > 64 {
        return None;
    }
    let digits = |r: std::ops::Range<usize>| -> Option<i64> {
        let part = s.get(r)?;
        if part.bytes().all(|c| c.is_ascii_digit()) {
            part.parse().ok()
        } else {
            None
        }
    };
    if b[4] != b'-' || b[7] != b'-' || !(b[10] == b'T' || b[10] == b' ') {
        return None;
    }
    if b[13] != b':' || b[16] != b':' {
        return None;
    }
    let (y, mo, d) = (digits(0..4)?, digits(5..7)?, digits(8..10)?);
    let (h, mi, se) = (digits(11..13)?, digits(14..16)?, digits(17..19)?);
    if !(1..=12).contains(&mo) || !(1..=31).contains(&d) || h > 23 || mi > 59 || se > 60 {
        return None;
    }
    let mut i = 19;
    let mut frac = 0.0;
    if b.get(i) == Some(&b'.') {
        let start = i + 1;
        let mut j = start;
        while j < b.len() && b[j].is_ascii_digit() {
            j += 1;
        }
        if j == start {
            return None;
        }
        frac = format!("0.{}", s.get(start..j.min(start + 9))?)
            .parse()
            .ok()?;
        i = j;
    }
    let tz = match s.get(i..)? {
        "Z" | "z" => 0,
        rest if rest.len() == 6 && (rest.starts_with('+') || rest.starts_with('-')) => {
            if rest.as_bytes()[3] != b':' {
                return None;
            }
            let hh = digits(i + 1..i + 3)?;
            let mm = digits(i + 4..i + 6)?;
            if hh > 23 || mm > 59 {
                return None;
            }
            let sign = if rest.starts_with('-') { -1 } else { 1 };
            sign * (hh * 3600 + mm * 60)
        }
        _ => return None,
    };
    let days = days_from_civil(y, mo, d);
    let secs = days * 86_400 + h * 3600 + mi * 60 + se - tz;
    Some(secs as f64 + frac)
}

fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

fn overlap(a: (f64, f64), b: (f64, f64)) -> f64 {
    (a.1.min(b.1) - a.0.max(b.0)).max(0.0)
}

fn part(x: f64, total: f64) -> Option<f64> {
    (total > 0.0).then(|| x / total)
}

/// Indice du dernier relevé d'instant ≤ `t` (relevés triés).
fn last_at_or_before(samples: &[Sample], t: f64) -> Option<usize> {
    let n = samples.partition_point(|s| s.t <= t);
    n.checked_sub(1)
}

fn basis_of(a: &Sample, b: &Sample) -> &'static str {
    if a.funnel.is_some() && b.funnel.is_some() {
        "funnel"
    } else {
        "historique"
    }
}

/// Exécute l'analyse.
pub fn run(opts: &AnalyzeTraceOptions) -> Result<AnalysisReport, CliError> {
    if opts.traces.is_empty() {
        return Err(CliError::Usage("aucune trace du récepteur".into()));
    }
    if opts.traces.len() > MAX_TRACES {
        return Err(CliError::Usage(format!(
            "au plus {MAX_TRACES} traces du récepteur"
        )));
    }
    if !(opts.window_s.is_finite() && opts.window_s >= 0.0) {
        return Err(CliError::Usage("--window doit être un nombre ≥ 0".into()));
    }
    if !(opts.stall_min_s.is_finite() && opts.stall_min_s >= 0.0) {
        return Err(CliError::Usage(
            "--stall-min-s doit être un nombre ≥ 0".into(),
        ));
    }
    if !(opts.loss_threshold.is_finite() && (0.0..=1.0).contains(&opts.loss_threshold)) {
        return Err(CliError::Usage(
            "--loss-threshold doit être compris entre 0 et 1".into(),
        ));
    }
    if opts.offset_s.is_some_and(|v| !v.is_finite())
        || opts
            .offset_uncertainty_s
            .is_some_and(|v| !(v.is_finite() && v >= 0.0))
        || opts.rx_offset_s.iter().any(|v| !v.is_finite())
    {
        return Err(CliError::Usage(
            "décalages et incertitudes : nombres finis (incertitude ≥ 0)".into(),
        ));
    }

    let mut warnings: Vec<String> = Vec::new();
    let mut budget = Budget::default();
    let mut segments: Vec<Segment> = Vec::new();
    let mut inputs = Vec::new();
    for path in &opts.traces {
        let first = segments.len();
        let mut st = read_trace(path, &mut budget, &mut segments)?;
        for seg in segments[first..].iter_mut() {
            finalize_segment(seg, &mut st);
        }
        if st.tronque {
            warnings.push(format!(
                "{} : lecture arrêtée à {MAX_TRACE_BYTES} octets",
                st.fichier
            ));
        }
        inputs.push(st);
    }
    let total_invalid: u64 = inputs
        .iter()
        .map(|i| i.lignes_invalides + i.lignes_trop_longues)
        .sum();
    if total_invalid > 0 {
        warnings.push(format!(
            "{total_invalid} ligne(s) invalide(s) ou trop longue(s) ignorée(s)"
        ));
    }
    // Segments sans relevé : gardés pour leurs événements mais hors de l'axe des débits.
    let usable = segments.iter().filter(|s| s.samples.len() >= 2).count();
    if usable == 0 {
        return Err(CliError::Other(
            "aucune trace exploitable : il faut au moins deux relevés (lignes progress sans voie, complete ou fail) datés".into(),
        ));
    }
    if !opts.rx_offset_s.is_empty() && opts.rx_offset_s.len() != segments.len() {
        return Err(CliError::Usage(format!(
            "--rx-offset-s : {} valeur(s) pour {} segment(s) (une par trace, une de plus par changement de run_id)",
            opts.rx_offset_s.len(),
            segments.len()
        )));
    }

    // Placement sur l'axe commun.
    let utc_base = segments.first().and_then(|s| s.utc0);
    for i in 0..segments.len() {
        let (offset, placement) = if let Some(&o) = opts.rx_offset_s.get(i) {
            (o, "declare")
        } else if i == 0 {
            (0.0, "origine")
        } else if let (Some(u), Some(b)) = (segments[i].utc0, utc_base) {
            (u - b, "utc")
        } else {
            let prev_end = segments[..i]
                .iter()
                .rev()
                .find_map(|s| s.last_t().map(|t| s.offset + t));
            let first = segments[i].first_t().unwrap_or(0.0);
            (prev_end.map_or(0.0, |e| e - first), "enchaine_sans_ecart")
        };
        segments[i].offset = offset;
        segments[i].placement = placement.into();
    }
    let gaps_known = segments
        .iter()
        .skip(1)
        .all(|s| s.placement != "enchaine_sans_ecart");
    if !gaps_known {
        warnings.push(
            "traces enchaînées sans écart : l'intervalle réel entre elles est inconnu (aucune heure UTC, aucun --rx-offset-s) et n'est pas compté".into(),
        );
    }

    // Géométrie : celle du bilan de l'émetteur si elle est donnée, sinon P0 (seul profil des
    // traces V1).
    let tx = opts.tx.as_deref().map(read_tx).transpose()?;
    let txlog = opts.txlog.as_deref().map(read_txlog).transpose()?;
    let geom = tx
        .as_ref()
        .and_then(|t| t.geometry)
        .or_else(|| {
            txlog
                .as_ref()
                .and_then(|l| l.emission.as_ref())
                .and_then(|e| e.geometry)
        })
        .unwrap_or_else(FunnelGeometry::v1_p0);
    if geom.codeword_bytes == 0 || geom.packet_bytes == 0 || geom.fragment_payload_bytes == 0 {
        return Err(CliError::Usage("géométrie de l'émetteur invalide".into()));
    }

    // Nombre total de chunks : relevé `complete` (PASS), sinon taille annoncée.
    let complete_chunks = segments
        .iter()
        .flat_map(|s| s.samples.iter())
        .filter(|s| s.kind == SampleKind::Complete)
        .filter_map(|s| s.chunks())
        .max();
    let size = segments.iter().filter_map(|s| s.size).max();
    let total_chunks = complete_chunks.or_else(|| {
        size.map(|s| {
            s.div_ceil(u64::from(vq_wire::ManifestV1::CHUNK_SIZE))
                .max(1)
        })
    });

    // Recalage émetteur / récepteur.
    let tx_info = tx.clone().or_else(|| {
        txlog.as_ref().map(|l| match &l.emission {
            Some(e) => TxInfo::from_emission(e, "emission"),
            None => TxInfo::from_txlog(l),
        })
    });
    let (align_method, align_offset, align_unc) = alignment(opts, &segments, tx_info.as_ref());

    // Séries, fenêtres, global, états, périodes.
    let mut series = Vec::new();
    let mut windows = Vec::new();
    let mut global: Option<Counts> = None;
    let mut seg_infos = Vec::new();
    let mut states = StateTimes::default();
    let mut stall_list: Vec<Stall> = Vec::new();
    let mut chunk_instants: Vec<ChunkInstant> = Vec::new();
    let mut max_chunks: Option<u64> = None;
    let mut any_funnel = false;
    let mut any_legacy = false;
    let mut state_method_legacy = false;
    for (si, seg) in segments.iter().enumerate() {
        let n = seg.samples.len();
        let pauses = PauseIndex::new(seg.pause_intervals());
        let fin_idx = seg.finished_index(total_chunks);
        // Paliers de chunks : un palier présent dès le premier relevé d'une trace, ou apporté par
        // une reprise (journal des commits rejoué, octets repris du disque), n'est pas un instant
        // de vérification optique.
        for (i, s) in seg.samples.iter().enumerate() {
            let Some(c) = s.chunks() else {
                continue;
            };
            if max_chunks.is_none_or(|m| c > m) {
                max_chunks = Some(c);
                let resumed_here = i.checked_sub(1).is_some_and(|j| {
                    let p = &seg.samples[j];
                    match (&p.funnel, &s.funnel) {
                        (Some(fa), Some(fb)) => {
                            fb.commit_entries_replayed != fa.commit_entries_replayed
                                || fb.sessions_resumed != fa.sessions_resumed
                        }
                        _ => s.cache_bytes.unwrap_or(0) > p.cache_bytes.unwrap_or(0),
                    }
                });
                if i == 0 || resumed_here {
                    continue;
                }
                if chunk_instants.len() < MAX_CHUNK_INSTANTS {
                    chunk_instants.push(ChunkInstant {
                        chunks: c,
                        t_s: seg.offset + s.t,
                        t_borne_inf_s: i.checked_sub(1).map(|j| seg.offset + seg.samples[j].t),
                        segment: si,
                    });
                }
            }
        }
        let start_t = match seg.clock {
            Clock::Sim => Some(0.0),
            Clock::Monotonic => seg
                .events
                .iter()
                .find(|e| e.kind == EventKind::Start)
                .and_then(|e| e.stamp.mono)
                .or(seg.first_t()),
        };
        if let (Some(st), Some(ft)) = (start_t, seg.first_t()) {
            states.avant_premier_releve_s += (ft - st).max(0.0);
        }
        for w in seg.samples.windows(2) {
            let (a, b) = (&w[0], &w[1]);
            let c = Counts::between(a, b, &geom);
            let base = basis_of(a, b);
            if base == "funnel" {
                any_funnel = true;
            } else {
                any_legacy = true;
            }
            series.push(SeriesPoint {
                segment: si,
                t_debut_s: seg.offset + a.t,
                t_s: seg.offset + b.t,
                base,
                rates: c.rates(&geom),
            });
        }
        // États et périodes sans symbole nouveau, par intervalle.
        let mut run: Option<(usize, usize, Counts)> = None;
        let flush = |run: &mut Option<(usize, usize, Counts)>, out: &mut Vec<Stall>| {
            if let Some((ia, ib, c)) = run.take() {
                let dur = seg.samples[ib].t - seg.samples[ia].t;
                if dur >= opts.stall_min_s {
                    out.push(make_stall(si, seg, ia, ib, &c, opts.loss_threshold));
                }
            }
        };
        for i in 1..n {
            let (a, b) = (&seg.samples[i - 1], &seg.samples[i]);
            let dt = b.t - a.t;
            let paused = pauses.within(a.t, b.t);
            let np = (dt - paused).max(0.0);
            states.observe_s += dt;
            states.pause_s += paused.min(dt);
            let c = Counts::between(a, b, &geom);
            // Terminé au relevé i − 1 (début de l'intervalle).
            let done = i > fin_idx;
            let frames = match (&a.funnel, &b.funnel) {
                (Some(fa), Some(fb)) => dopt(fb.phy_frames_seen, fa.phy_frames_seen),
                _ => match (a.frame_id, b.frame_id) {
                    (Some(x), Some(y)) if x == y => Some(0),
                    _ => None,
                },
            };
            if done {
                states.termine_s += np;
            } else if frames == Some(0) {
                states.sans_image_s += np;
            } else if let (Some(l), Some(d)) = (c.frames_locked, c.frames_demodulated) {
                let f = if d > 0 { l as f64 / d as f64 } else { 0.0 };
                states.accroche_s += np * f;
                states.pas_d_ecran_s += np * (1.0 - f);
            } else {
                state_method_legacy = true;
                if c.packets_valid.is_some_and(|v| v > 0) {
                    states.accroche_s += np;
                } else {
                    states.pas_d_ecran_s += np;
                }
            }
            let stalled = !done
                && np > 0.0
                && c.symbols_new == Some(0)
                && c.packets_valid.is_some_and(|v| v > 0);
            // Un intervalle entièrement en pause, sans symbole nouveau, ne rompt pas une période.
            let neutral = !done && np <= 0.0 && c.symbols_new == Some(0) && run.is_some();
            if stalled || neutral {
                run = Some(match run.take() {
                    Some((ia, _, acc)) => (ia, i, acc.add(&c)),
                    None => (i - 1, i, c),
                });
            } else {
                flush(&mut run, &mut stall_list);
            }
        }
        flush(&mut run, &mut stall_list);

        // Fenêtres.
        // Fenêtres de `window_s` alignées sur le premier relevé du segment ; chaque fenêtre va
        // du dernier relevé de la précédente au dernier relevé avant sa borne (un trou entre
        // relevés allonge la fenêtre : sa durée réelle est `seconds`). Au plus n − 1 fenêtres.
        if opts.window_s > 0.0 && n >= 2 {
            let t0 = seg.samples[0].t;
            let mut prev_idx = 0usize;
            while prev_idx + 1 < n {
                let k = ((seg.samples[prev_idx + 1].t - t0) / opts.window_s).floor();
                let bound = t0 + (k + 1.0) * opts.window_s;
                let idx = last_at_or_before(&seg.samples, bound)
                    .unwrap_or(0)
                    .max(prev_idx + 1);
                {
                    let (a, b) = (&seg.samples[prev_idx], &seg.samples[idx]);
                    let c = Counts::span(&seg.samples[prev_idx..=idx], &geom)
                        .unwrap_or_else(|| Counts::between(a, b, &geom));
                    let rates = c.rates(&geom);
                    let affiche = txlog.as_ref().and_then(|l| {
                        brut_affiche_over(
                            l,
                            align_offset?,
                            seg.offset + a.t,
                            seg.offset + b.t,
                            &geom,
                        )
                    });
                    windows.push(WindowPoint {
                        segment: si,
                        t_debut_s: seg.offset + a.t,
                        t_fin_s: seg.offset + b.t,
                        base: basis_of(a, b),
                        brut_affiche_octet_s: affiche,
                        kio_s: KioRates::of(&rates, affiche),
                        rates,
                    });
                    prev_idx = idx;
                }
            }
        }

        // Global du segment.
        let seg_counts = Counts::span(&seg.samples, &geom);
        if let Some(c) = &seg_counts {
            global = Some(match global {
                Some(g) => g.add(c),
                None => *c,
            });
        }
        let rates = seg_counts.map(|c| c.rates(&geom)).unwrap_or_default();
        let first_lock = seg
            .events
            .iter()
            .find(|e| e.kind == EventKind::Lock)
            .and_then(|e| e.stamp.get(seg.clock));
        let last = seg.samples.last();
        let funnel_samples = seg.samples.iter().filter(|s| s.funnel.is_some()).count();
        seg_infos.push(SegmentInfo {
            index: si,
            fichier: seg.file.clone(),
            run_id: seg.run_id.clone(),
            source: seg.source.clone(),
            mode: seg.mode.clone(),
            horloge: seg.clock,
            placement: seg.placement.clone(),
            decalage_s: seg.offset,
            premier_releve_s: seg.first_t(),
            dernier_releve_s: seg.last_t(),
            duree_observee_s: match (seg.first_t(), seg.last_t()) {
                (Some(a), Some(b)) => b - a,
                _ => 0.0,
            },
            releves: n,
            base: if funnel_samples == n && n > 0 {
                "funnel".into()
            } else if funnel_samples == 0 {
                "historique".into()
            } else {
                "mixte".into()
            },
            statut: seg.status.clone(),
            taille: seg.size,
            chunks_verifies_fin: last.and_then(Sample::chunks),
            octets_verifies_fin: last.and_then(|s| {
                s.funnel
                    .as_ref()
                    .map(|f| f.bytes_verified)
                    .or(s.verified_bytes)
            }),
            temps_au_premier_accrochage_s: match (first_lock, start_t) {
                (Some(l), Some(s)) => Some((l - s).max(0.0)),
                _ => None,
            },
            time_to_lock_ms: seg.time_to_lock_ms,
            kio_s: KioRates::of(&rates, None),
            debits: rates,
        });
    }
    let global_counts = global.unwrap_or_default();
    let global_rates = global_counts.rates(&geom);
    let tx_brut = tx_info.as_ref().and_then(|t| t.brut_affiche(&geom));
    let global_kio = KioRates::of(&global_rates, tx_brut);

    states.methode = if state_method_legacy {
        "accroché = intervalle avec au moins un paquet valide (trace sans entonnoir PHY) ; pas d'écran = aucun paquet valide ; sans image = frame_id inchangé ; terminé = après complete".into()
    } else {
        "accroché = part des images démodulées verrouillées (Δphy_frames_locked / Δphy_frames_demodulated) ; sans image = Δphy_frames_seen nul ; terminé = après complete".into()
    };
    let obs = states.observe_s;
    states.part_pause = part(states.pause_s, obs);
    states.part_termine = part(states.termine_s, obs);
    states.part_sans_image = part(states.sans_image_s, obs);
    states.part_accroche = part(states.accroche_s, obs);
    states.part_pas_d_ecran = part(states.pas_d_ecran_s, obs);

    // Fenêtre et bout en bout sur l'axe commun.
    let first_s = segments
        .iter()
        .filter_map(|s| s.first_t().map(|t| s.offset + t))
        .fold(f64::INFINITY, f64::min);
    let last_s = segments
        .iter()
        .filter_map(|s| s.last_t().map(|t| s.offset + t))
        .fold(f64::NEG_INFINITY, f64::max);
    let rx_window = (first_s.is_finite() && last_s.is_finite()).then_some(RxWindow {
        first_s,
        last_s,
        seconds: last_s - first_s,
    });
    // Attente finale.
    let attente_finale = total_chunks.filter(|&t| t > 0).map(|total| {
        let reach = |lvl: u64| chunk_instants.iter().find(|c| c.chunks >= lvl);
        let last = reach(total);
        let prev = if total >= 2 { reach(total - 1) } else { None };
        let wait = last.zip(prev).map(|(l, p)| l.t_s - p.t_s);
        let wmin = last
            .zip(prev)
            .and_then(|(l, p)| l.t_borne_inf_s.map(|lo| (lo - p.t_s).max(0.0)));
        let wmax = last
            .zip(prev)
            .and_then(|(l, p)| p.t_borne_inf_s.map(|lo| l.t_s - lo));
        let across = last.zip(prev).is_some_and(|(l, p)| l.segment != p.segment);
        FinalWait {
            chunks_total: total,
            transfert_complet: complete_chunks.is_some(),
            t_avant_dernier_s: prev.map(|p| p.t_s),
            t_dernier_s: last.map(|l| l.t_s),
            attente_s: wait,
            attente_min_s: wmin,
            attente_max_s: wmax,
            part_du_total: wait
                .zip(last)
                .and_then(|(w, l)| part(w, l.t_s - first_s)),
            note: if across && !gaps_known {
                "avant-dernier et dernier chunk dans deux traces enchaînées sans écart connu : attente sous-estimée".into()
            } else {
                "instants = premiers relevés où le palier est atteint (résolution : intervalle entre relevés)".into()
            },
        }
    });

    let bout_en_bout = rx_window.as_ref().map(|w| {
        let per = |d: f64| {
            (d > 0.0)
                .then(|| global_counts.optical_bytes.map(|b| b as f64 / d))
                .flatten()
        };
        let ute = per(w.seconds);
        let to_last = attente_finale
            .as_ref()
            .filter(|a| a.transfert_complet)
            .and_then(|a| a.t_dernier_s)
            .map(|t| t - w.first_s);
        let utl = to_last.and_then(per);
        EndToEnd {
            duree_s: w.seconds,
            octets_optiques: global_counts.optical_bytes,
            utile_final_octet_s: ute,
            utile_final_kio_s: kio(ute),
            ecarts_connus: gaps_known,
            duree_jusqu_au_dernier_chunk_s: to_last,
            utile_jusqu_au_dernier_chunk_octet_s: utl,
            utile_jusqu_au_dernier_chunk_kio_s: kio(utl),
        }
    });

    let stalls = {
        let total = stall_list.iter().fold(0.0, |a, s| a + s.duree_s);
        let longest = stall_list
            .iter()
            .map(|s| s.duree_s)
            .fold(None, |m: Option<f64>, d| Some(m.map_or(d, |m| m.max(d))));
        let n = stall_list.len();
        stall_list.truncate(MAX_REPORTED);
        Stalls {
            duree_min_s: opts.stall_min_s,
            total_s: total,
            plus_longue_s: longest,
            periodes: stall_list,
            periodes_non_listees: n.saturating_sub(MAX_REPORTED),
        }
    };

    let lane_losses = lane_losses(&segments, opts.loss_threshold, total_chunks);
    let tuiles = tiles_report(&segments);
    if tuiles.is_none() {
        warnings.push("aucune ligne tiles : pas de pertes par tuile ni par rangée".into());
    }

    // Émetteur.
    let emission = tx_info.as_ref().map(|t| {
        let s = t.seconds();
        let mut hyp = Vec::new();
        if t.format == "bilan_historique" {
            hyp.push(
                "bilan historique vorqalux-tx : géométrie P0 supposée (96 octets par mot de code), paquets par type inconnus".into(),
            );
        }
        if t.format == "journal_par_presentation" {
            hyp.push(
                "résumé tiré du seul journal par présentation : durée = dernière présentation, pauses non déduites, paquets par type inconnus".into(),
            );
            if txlog.as_ref().is_some_and(|l| l.paused_presentations > 0) {
                hyp.push("le journal contient des présentations en pause, non déduites de la durée".into());
            }
        }
        EmissionOut {
            format: t.format.clone(),
            source: t.source.clone(),
            duree_s: t.duration_s,
            pause_s: t.paused_s,
            seconds: s,
            brut_affiche_octet_s: tx_brut,
            brut_affiche_kio_s: kio(tx_brut),
            presentations: t.presentations,
            rafraichissements_manques: t.missed,
            presentations_en_retard: t.late,
            sous_alimentations: t.underflows,
            voies: t
                .lanes
                .iter()
                .map(|l| EmissionLaneOut {
                    voie: l.lane.clone(),
                    active: l.active,
                    paquets: l.packets,
                    paquets_par_s: (s > 0.0).then(|| l.packets as f64 / s),
                    paquets_manifeste: l.manifest,
                    paquets_donnees: l.data,
                    paquets_bourrage: l.idle,
                })
                .collect(),
            par_seconde: txlog
                .as_ref()
                .map(|l| {
                    l.bins
                        .iter()
                        .enumerate()
                        .take(MAX_REPORTED * 50)
                        .map(|(i, &p)| EmissionSecond {
                            t_s: i as f64,
                            brut_affiche_octet_s: p as f64 * geom.codeword_bytes as f64,
                        })
                        .collect()
                })
                .unwrap_or_default(),
            journal: txlog.as_ref().map(|l| l.stats.clone()),
            hypotheses: hyp,
        }
    });

    let rapprochement = tx_info.as_ref().map(|t| {
        rapprochement(
            &segments,
            &geom,
            t,
            txlog.as_ref(),
            (&align_method, align_offset, align_unc),
            &global_rates,
            tx_brut,
            total_chunks,
        )
    });

    let reception = tx_info
        .as_ref()
        .map(|t| reception_per_emitted(&lane_losses, t, &global_counts));

    let correlation = txlog.as_ref().map(|l| {
        correlate(
            l,
            &lane_losses.changements_de_regime,
            &segments,
            (&align_method, align_offset, align_unc),
            rx_window.as_ref(),
        )
    });

    // Journal incomplet : lignes `present` perdues (ligne `end`, numéros de présentation absents)
    // et paquets de données comparés à ceux de la ligne `end`.
    let journal_gap = txlog.as_ref().and_then(journal_gap);
    let packet_loss = packet_loss::analyze(
        &segments,
        &geom,
        txlog.as_ref(),
        tx_info.as_ref(),
        (&align_method, align_offset, align_unc),
        total_chunks,
        journal_gap,
    );

    let sources: Vec<&str> = segments
        .iter()
        .filter_map(|s| s.source.as_deref())
        .collect();
    let source = if sources.is_empty() {
        "inconnu".to_string()
    } else if sources.iter().all(|s| *s == sources[0]) {
        sources[0].to_string()
    } else {
        "mixte".to_string()
    };
    let nature = match source.as_str() {
        "materiel" => "MESURE matérielle : traces du récepteur sur appareil réel ; les débits sont dérivés de compteurs relevés environ une fois par seconde".to_string(),
        "simulation" => "SIMULATION : aucune mesure physique ; débits sur l'horloge de la simulation".to_string(),
        other => format!("nature « {other} » : à qualifier ; ne pas présenter comme une mesure"),
    };
    if any_funnel && any_legacy {
        warnings.push("traces mêlant lignes avec et sans entonnoir : base de calcul par intervalle indiquée (champ base)".into());
    }
    if !any_funnel {
        warnings.push("traces sans objet funnel (format 0.1.0) : repli sur les champs historiques ; fragments, décodage et verrouillage non disponibles (null)".into());
    }

    Ok(AnalysisReport {
        analysis_version: ANALYSIS_VERSION,
        source,
        nature,
        geometry: geom,
        entrees: inputs,
        segments: seg_infos,
        rx_window,
        series,
        fenetre_s: opts.window_s,
        fenetres: windows,
        global: global_rates,
        global_kio_s: global_kio,
        global_comptes: global_counts,
        bout_en_bout,
        etats: states,
        sans_symbole_nouveau: stalls,
        pertes_par_voie: lane_losses,
        instants_des_chunks: chunk_instants,
        attente_finale,
        tuiles,
        emission,
        rapprochement,
        reception_par_paquet_emis: reception,
        correlation_journal: correlation,
        perte_par_paquet_emis: packet_loss,
        avertissements: warnings,
    })
}

fn make_stall(
    si: usize,
    seg: &Segment,
    ia: usize,
    ib: usize,
    c: &Counts,
    low_failure: f64,
) -> Stall {
    let (a, b) = (&seg.samples[ia], &seg.samples[ib]);
    let dur = b.t - a.t;
    let failures = c.rs_failures.or_else(|| {
        c.rs_attempts
            .zip(c.packets_valid)
            .and_then(|(t, v)| t.checked_sub(v))
    });
    let fail_rate = match (failures, c.rs_attempts) {
        (Some(f), Some(t)) if t > 0 && f <= t => Some(f as f64 / t as f64),
        _ => None,
    };
    let low = fail_rate.is_some_and(|r| r <= low_failure);
    // Le récepteur seul ne voit ni les paquets jamais capturés ni le contenu des captures
    // perdues : « queue d'ordonnancement » n'est qu'une hypothèse, réservée aux périodes à
    // faible taux d'échec ; le journal de l'émetteur (bloc, ESI affichés) peut seul l'établir.
    let what = match c.fragments_new {
        Some(0) => "aucun fragment nouveau reçu",
        Some(_) => {
            "fragments nouveaux sans symbole nouveau : symboles incomplets (fragments manquants) ou recaptures après éviction"
        }
        None => "paquets valides sans symbole nouveau (trace sans entonnoir, fragments non distingués)",
    };
    let interpretation = if c.fragments_new.is_some_and(|n| n > 0) {
        what.to_string()
    } else if low {
        format!(
            "{what} ; taux d'échec RS faible ({}, seuil {}) : rediffusion de données déjà reçues ou de chunks déjà vérifiés probable (queue d'ordonnancement), non établie sans journal de l'émetteur (des états jamais capturés ne laissent aucune trace côté récepteur)",
            pct(fail_rate),
            pct(Some(low_failure))
        )
    } else {
        format!(
            "{what} ; taux d'échec RS {} ({}) : sans journal de l'émetteur, des fragments nouveaux affichés puis perdus optiquement ne peuvent pas être exclus",
            if fail_rate.is_some() { "élevé" } else { "inconnu" },
            pct(fail_rate)
        )
    };
    Stall {
        segment: si,
        t_debut_s: seg.offset + a.t,
        t_fin_s: seg.offset + b.t,
        duree_s: dur,
        paquets_valides: c.packets_valid,
        paquets_valides_par_s: c
            .packets_valid
            .and_then(|p| (dur > 0.0).then(|| p as f64 / dur)),
        fragments_nouveaux: c.fragments_new,
        fragments_doublons: c.fragments_duplicate,
        fragments_chunks_verifies: c.fragments_for_verified_chunks,
        chunks_verifies_debut: a.chunks(),
        chunks_verifies_fin: b.chunks(),
        tentatives_rs: c.rs_attempts,
        echecs_rs: failures,
        taux_echec_rs: fail_rate,
        interpretation,
    }
}

/// Recalage émetteur → axe commun : (méthode, décalage, incertitude).
fn alignment(
    opts: &AnalyzeTraceOptions,
    segments: &[Segment],
    tx: Option<&TxInfo>,
) -> (String, Option<f64>, Option<f64>) {
    if let Some(o) = opts.offset_s {
        return ("declare".into(), Some(o), opts.offset_uncertainty_s);
    }
    let Some(tx) = tx else {
        return ("aucun".into(), None, None);
    };
    let seg0 = segments.first();
    if let (Some(o), Some(seg)) = (tx.rx_clock_offset_s, seg0) {
        if seg.clock == Clock::Sim {
            // Recalage exact (même processus) ; une incertitude déclarée (temps de pose et de
            // lecture de la caméra simulée, pour la perte par paquet émis) est reprise.
            return (
                "simulation".into(),
                Some(seg.offset + o),
                Some(opts.offset_uncertainty_s.unwrap_or(0.0)),
            );
        }
    }
    if let (Some(u), Some(seg)) = (tx.utc_start, seg0) {
        if let Some(r) = seg.utc0 {
            return (
                "utc".into(),
                Some(seg.offset + (u - r)),
                Some(opts.offset_uncertainty_s.unwrap_or(1.0)),
            );
        }
    }
    ("aucun".into(), None, None)
}

/// Débit affiché (octets/s) entre deux instants de l'axe commun, d'après le journal recalé.
fn brut_affiche_over(
    log: &TxLog,
    offset: f64,
    t0: f64,
    t1: f64,
    geom: &FunnelGeometry,
) -> Option<f64> {
    if t1 <= t0 || log.bins.is_empty() {
        return None;
    }
    let (a, b) = (t0 - offset, t1 - offset);
    let n = log.bins.len() as f64;
    // Fenêtre entièrement couverte par le journal, sinon inconnu.
    if a < 0.0 || b > n {
        return None;
    }
    let mut packets = 0.0;
    let first = a.floor().max(0.0) as usize;
    let last = (b.ceil() as usize).min(log.bins.len());
    for (i, &p) in log.bins.iter().enumerate().take(last).skip(first) {
        let ov = overlap((i as f64, i as f64 + 1.0), (a, b));
        packets += p as f64 * ov;
    }
    Some(packets * geom.codeword_bytes as f64 / (t1 - t0))
}

#[allow(clippy::too_many_arguments)]
fn rapprochement(
    segments: &[Segment],
    geom: &FunnelGeometry,
    tx: &TxInfo,
    log: Option<&TxLog>,
    align: (&str, Option<f64>, Option<f64>),
    global: &FunnelRates,
    tx_brut: Option<f64>,
    total_chunks: Option<u64>,
) -> Rapprochement {
    let (method, offset, unc) = align;
    let ratio = |a: Option<f64>, b: Option<f64>| match (a, b) {
        (Some(a), Some(b)) if b > 0.0 => Some(a / b),
        _ => None,
    };
    let mut r = Rapprochement {
        method: method.into(),
        offset_s: offset,
        uncertainty_s: unc,
        overlap_s: None,
        brut_recu_correct_sur_affiche: None,
        utile_sur_affiche: None,
        non_aligne_brut_recu_correct_sur_affiche: None,
        non_aligne_utile_sur_affiche: None,
        affiche_suppose_stationnaire: false,
        note: String::new(),
    };
    let Some(off) = offset else {
        r.non_aligne_brut_recu_correct_sur_affiche =
            ratio(global.brut_recu_correct_octet_s, tx_brut);
        r.non_aligne_utile_sur_affiche = ratio(global.utile_final_octet_s, tx_brut);
        r.note = "aucun recalage possible (ni --offset-s, ni UTC des deux côtés) : seuls les rapports des débits moyens de deux fenêtres non alignées sont donnés".into();
        return r;
    };
    let win = (off, off + tx.duration_s);
    let mut rx = Counts::default();
    let mut tx_bytes = 0.0f64;
    let mut any = false;
    for seg in segments {
        let fin_idx = seg.finished_index(total_chunks);
        for (i, w) in seg.samples.windows(2).enumerate() {
            let (a, b) = (&w[0], &w[1]);
            if i >= fin_idx {
                continue;
            }
            let (ta, tb) = (seg.offset + a.t, seg.offset + b.t);
            if ta < win.0 || tb > win.1 || tb <= ta {
                continue;
            }
            let c = Counts::between(a, b, geom);
            rx = if any { rx.add(&c) } else { c };
            any = true;
            match log.and_then(|l| brut_affiche_over(l, off, ta, tb, geom)) {
                Some(rate) => tx_bytes += rate * (tb - ta),
                None => {
                    r.affiche_suppose_stationnaire = true;
                    tx_bytes += tx_brut.unwrap_or(0.0) * (tb - ta);
                }
            }
        }
    }
    if !any {
        r.note = "aucun intervalle du récepteur dans la fenêtre d'émission recalée".into();
        return r;
    }
    r.overlap_s = Some(rx.seconds);
    let rx_brut = rx
        .packets_valid
        .map(|p| p as f64 * geom.codeword_bytes as f64);
    let rx_utile = rx.optical_bytes.map(|b| b as f64);
    r.brut_recu_correct_sur_affiche = ratio(rx_brut, Some(tx_bytes));
    r.utile_sur_affiche = ratio(rx_utile, Some(tx_bytes));
    r.note = format!(
        "recouvrement = intervalles du récepteur (hors fin de transfert) inclus dans la fenêtre d'émission recalée ; incertitude du recalage {} ; {}",
        unc.map_or("non déclarée".to_string(), |u| format!("{u} s")),
        if r.affiche_suppose_stationnaire {
            "débit affiché pris au bilan global (émission supposée stationnaire)"
        } else {
            "débit affiché pris au journal par présentation"
        }
    );
    r
}

fn reception_per_emitted(losses: &LaneLosses, tx: &TxInfo, global: &Counts) -> ReceptionPerEmitted {
    let s = tx.seconds();
    let voies = losses
        .voies
        .iter()
        .map(|l| {
            let tx_lane = tx.lanes.iter().find(|t| t.lane == l.voie);
            let affiches = tx_lane.and_then(|t| (s > 0.0).then(|| t.packets as f64 / s));
            LaneReception {
                voie: l.voie.clone(),
                captures_valides_par_s: l.captures_valides_par_s,
                paquets_affiches_par_s: affiches,
                captures_par_paquet_affiche: match (l.captures_valides_par_s, affiches) {
                    (Some(r), Some(a)) if a > 0.0 => Some(r / a),
                    _ => None,
                },
            }
        })
        .collect();
    let useful: Option<u64> = tx
        .lanes
        .iter()
        .map(|l| add_opt(l.manifest, l.data))
        .try_fold(0u64, |acc, v| v.map(|v| acc.saturating_add(v)));
    ReceptionPerEmitted {
        avertissement: "captures valides par paquet affiché, recaptures comprises (un état est photographié plusieurs fois) : ce n'est PAS un taux de réception par paquet émis ; une perte par paquet émis exige l'identité des paquets reçus (hors contrat v1)".into(),
        voies,
        fragments_nouveaux_sur_paquets_utiles_affiches: match (global.fragments_new, useful) {
            (Some(n), Some(u)) if u > 0 => Some(n as f64 / u as f64),
            _ => None,
        },
        note_fragments: "fragments nouveaux (récepteur, toutes traces) / paquets de manifeste et de données affichés (émetteur, toute l'émission) : borne de la part des paquets utiles affichés reçus au moins une fois, valable si les deux fenêtres coïncident ; sur-estimée par les recaptures après éviction, sous-estimée par les réémissions d'un même fragment".into(),
    }
}

/// Pertes par voie, périodes de pertes, changements de régime.
fn lane_losses(segments: &[Segment], threshold: f64, total_chunks: Option<u64>) -> LaneLosses {
    let names = ["B", "H", "V", "D"];
    let mut voies = Vec::new();
    // Agrégat toutes voies par instant (clé en ns) et par segment, pour les régimes.
    let mut per_seg_agg: Vec<BTreeMap<u64, (f64, u64, u64)>> = Vec::new();
    for _ in segments {
        per_seg_agg.push(BTreeMap::new());
    }
    // Une fois par segment : pauses indexées, instant de fin du transfert.
    let seg_pauses: Vec<PauseIndex> = segments
        .iter()
        .map(|s| PauseIndex::new(s.pause_intervals()))
        .collect();
    let seg_fin: Vec<f64> = segments
        .iter()
        .map(|s| s.finished_t(total_chunks))
        .collect();
    for (li, name) in names.iter().enumerate() {
        let mut valid_total = 0u64;
        let mut fail_total = 0u64;
        let mut valid_obs = 0u64;
        let mut obs_s = 0.0f64;
        let mut in_loss_s = 0.0f64;
        let mut periods: Vec<LossPeriod> = Vec::new();
        let mut n_periods = 0usize;
        let mut any = false;
        let mut par_segment = Vec::new();
        for (si, seg) in segments.iter().enumerate() {
            let pts = &seg.lanes[li];
            // `vorqalux-lab sim` : `packets_valid` par voie est un incrément depuis la ligne
            // précédente (cumul dans la trace Android), `rs_failures` un cumul.
            let delta_valid = seg.mode.as_deref() == Some("optical-sim");
            let Some(&p0) = pts.first() else {
                continue;
            };
            if pts.len() < 2 && !delta_valid {
                continue;
            }
            any = true;
            let (seg_v0, seg_f0) = (valid_total, fail_total);
            let pauses = &seg_pauses[si];
            let t_fin = seg_fin[si];
            // En incréments, le premier point porte les captures depuis l'origine du segment
            // (premier relevé, instant 0 de `sim`) : intervalle virtuel depuis un point nul.
            let origin = seg.first_t().map_or(p0.t, |t| t.min(p0.t));
            let virtual_first = (delta_valid
                && (p0.t > origin || p0.valid.unwrap_or(0) > 0 || p0.fail.unwrap_or(0) > 0))
                .then_some((
                    LanePoint {
                        t: origin,
                        valid: Some(0),
                        fail: Some(0),
                        ..p0
                    },
                    p0,
                ));
            let pairs = virtual_first
                .into_iter()
                .chain(pts.windows(2).map(|w| (w[0], w[1])));
            let mut cur: Option<(f64, f64, u64, u64)> = None;
            let close = |cur: &mut Option<(f64, f64, u64, u64)>,
                         periods: &mut Vec<LossPeriod>,
                         n: &mut usize| {
                if let Some((t0, t1, v, f)) = cur.take() {
                    *n += 1;
                    if periods.len() < MAX_REPORTED {
                        periods.push(LossPeriod {
                            segment: si,
                            t_debut_s: seg.offset + t0,
                            t_fin_s: seg.offset + t1,
                            duree_s: t1 - t0,
                            taux_echec: f as f64 / v.saturating_add(f).max(1) as f64,
                            tentatives: v.saturating_add(f),
                        });
                    }
                }
            };
            for (a, b) in pairs {
                let dv = if delta_valid {
                    b.valid
                } else {
                    dopt(b.valid, a.valid)
                };
                let df = dopt(b.fail, a.fail);
                let (Some(dv), Some(df)) = (dv, df) else {
                    close(&mut cur, &mut periods, &mut n_periods);
                    continue;
                };
                let dt = b.t - a.t;
                let paused = pauses.within(a.t, b.t);
                // Terminé : un relevé terminé existe à l'instant du début de l'intervalle.
                let done = a.t >= t_fin;
                valid_total = valid_total.saturating_add(dv);
                fail_total = fail_total.saturating_add(df);
                // Taux par seconde : numérateur et dénominateur sur les mêmes intervalles
                // (hors fin de transfert ; en pause, le récepteur ne démodule pas).
                if !done {
                    obs_s += (dt - paused).max(0.0);
                    valid_obs = valid_obs.saturating_add(dv);
                }
                let e = per_seg_agg[si].entry(b.t_ns_key).or_insert((b.t, 0, 0));
                e.1 = e.1.saturating_add(dv);
                e.2 = e.2.saturating_add(df);
                let att = dv.saturating_add(df);
                let rate = if att > 0 { df as f64 / att as f64 } else { 0.0 };
                if att > 0 && rate >= threshold && threshold > 0.0 {
                    in_loss_s += dt;
                    cur = Some(match cur.take() {
                        Some((t0, _, v, f)) => {
                            (t0, b.t, v.saturating_add(dv), f.saturating_add(df))
                        }
                        None => (a.t, b.t, dv, df),
                    });
                } else {
                    close(&mut cur, &mut periods, &mut n_periods);
                }
            }
            close(&mut cur, &mut periods, &mut n_periods);
            let (sv, sf) = (valid_total - seg_v0, fail_total - seg_f0);
            let sa = sv.saturating_add(sf);
            par_segment.push(LaneSegmentLoss {
                segment: si,
                captures_valides: sv,
                echecs: sf,
                taux_echec: (sa > 0).then(|| sf as f64 / sa as f64),
            });
        }
        if !any {
            continue;
        }
        let att = valid_total.saturating_add(fail_total);
        voies.push(LaneLoss {
            voie: (*name).into(),
            captures_valides: valid_total,
            echecs: fail_total,
            taux_echec: (att > 0).then(|| fail_total as f64 / att as f64),
            captures_valides_observees: valid_obs,
            secondes_observees: obs_s,
            captures_valides_par_s: (obs_s > 0.0).then(|| valid_obs as f64 / obs_s),
            secondes_en_perte: in_loss_s,
            par_segment,
            periodes_non_listees: n_periods.saturating_sub(periods.len()),
            periodes: periods,
        });
    }
    // Changements de régime : taux d'échec toutes voies, moyennes glissantes avant / après.
    let mut changes = Vec::new();
    for (si, agg) in per_seg_agg.iter().enumerate() {
        let pts: Vec<(f64, u64, u64)> = agg.values().copied().collect();
        let w = REGIME_HALF_WINDOW;
        if pts.len() < 2 * w + 1 {
            continue;
        }
        let rate_of = |r: &[(f64, u64, u64)]| -> Option<f64> {
            let v = r.iter().fold(0u64, |a, p| a.saturating_add(p.1));
            let f = r.iter().fold(0u64, |a, p| a.saturating_add(p.2));
            let a = v.saturating_add(f);
            (a >= REGIME_MIN_ATTEMPTS).then(|| f as f64 / a as f64)
        };
        let mut diffs: Vec<Option<(f64, f64)>> = vec![None; pts.len()];
        for (i, d) in diffs.iter_mut().enumerate().take(pts.len() - w + 1).skip(w) {
            if let (Some(before), Some(after)) = (rate_of(&pts[i - w..i]), rate_of(&pts[i..i + w]))
            {
                *d = Some((before, after));
            }
        }
        let mag = |d: &Option<(f64, f64)>| d.map_or(0.0, |(a, b)| (b - a).abs());
        let mut last_kept: Option<usize> = None;
        for i in 0..pts.len() {
            let m = mag(&diffs[i]);
            if m < REGIME_MIN_DELTA {
                continue;
            }
            let lo = i.saturating_sub(w);
            let hi = (i + w).min(pts.len() - 1);
            let is_max = (lo..=hi).all(|j| mag(&diffs[j]) <= m || j == i)
                && (lo..i).all(|j| mag(&diffs[j]) < m);
            if !is_max || last_kept.is_some_and(|k| i - k < w) {
                continue;
            }
            last_kept = Some(i);
            if let Some((before, after)) = diffs[i] {
                if changes.len() < MAX_REPORTED {
                    // Le changement a lieu au début de l'intervalle i (fin du point i − 1).
                    changes.push(RegimeChange {
                        segment: si,
                        t_s: segments[si].offset + pts[i - 1].0,
                        taux_avant: before,
                        taux_apres: after,
                    });
                }
            }
        }
    }
    LaneLosses {
        seuil: threshold,
        avertissement: "taux d'échec RS + CRC par CAPTURE de tuile (une tentative par tuile d'image verrouillée), pas par paquet émis : un état affiché est photographié plusieurs fois".into(),
        voies,
        changements_de_regime: changes,
    }
}

/// Valides, échecs RS et SNR faible par voie.
type LaneTriple = ([u64; 4], [u64; 4], [u64; 4]);

/// Pertes par tuile et par rangée (dernière ligne `tiles` de chaque segment, cumulée).
fn tiles_report(segments: &[Segment]) -> Option<TilesReport> {
    let mut acc: BTreeMap<u64, TileLine> = BTreeMap::new();
    let mut any = false;
    for seg in segments {
        let Some(tiles) = &seg.last_tiles else {
            continue;
        };
        any = true;
        for t in tiles.iter().filter(|t| (t.tile as usize) < MAX_TILES) {
            let e = acc.entry(t.tile).or_insert(TileLine {
                tile: t.tile,
                ..TileLine::default()
            });
            e.frames_visible = e.frames_visible.saturating_add(t.frames_visible);
            for l in 0..4 {
                e.valid[l] = e.valid[l].saturating_add(t.valid[l]);
                e.rs_fail[l] = e.rs_fail[l].saturating_add(t.rs_fail[l]);
                e.low_snr[l] = e.low_snr[l].saturating_add(t.low_snr[l]);
            }
        }
    }
    if !any {
        return None;
    }
    let cols = u64::from(TILE_COLS);
    let rate = |v: &[u64; 4], f: &[u64; 4], extra: Option<&[u64; 4]>| -> Option<f64> {
        let sv = sat(v);
        let sf = sat(f);
        let se = extra.map_or(0, |e| sat(e));
        let den = sv.saturating_add(sf).saturating_add(se);
        let num = if extra.is_some() { se } else { sf };
        (den > 0).then(|| num as f64 / den as f64)
    };
    let tuiles: Vec<TileStat> = acc
        .values()
        .map(|t| TileStat {
            tuile: t.tile,
            rangee: t.tile / cols,
            colonne: t.tile % cols,
            images_visibles: t.frames_visible,
            valides: t.valid,
            echecs_rs: t.rs_fail,
            snr_faible: t.low_snr,
            taux_echec: rate(&t.valid, &t.rs_fail, None),
            taux_snr_faible: rate(&t.valid, &t.rs_fail, Some(&t.low_snr)),
        })
        .collect();
    let mut rows: BTreeMap<u64, LaneTriple> = BTreeMap::new();
    for t in &tuiles {
        let e = rows.entry(t.rangee).or_default();
        for l in 0..4 {
            e.0[l] = e.0[l].saturating_add(t.valides[l]);
            e.1[l] = e.1[l].saturating_add(t.echecs_rs[l]);
            e.2[l] = e.2[l].saturating_add(t.snr_faible[l]);
        }
    }
    let rangees = rows
        .into_iter()
        .map(|(r, (v, f, lo))| RowStat {
            rangee: r,
            valides: v,
            echecs_rs: f,
            snr_faible: lo,
            taux_echec: rate(&v, &f, None),
            taux_echec_par_voie: std::array::from_fn(|l| {
                let a = v[l].saturating_add(f[l]);
                (a > 0).then(|| f[l] as f64 / a as f64)
            }),
            taux_snr_faible: rate(&v, &f, Some(&lo)),
        })
        .collect();
    Some(TilesReport {
        definition: format!(
            "cumuls de la dernière ligne tiles de chaque trace ; grille {} colonnes ; taux_echec = échecs RS / (valides + échecs RS) ; taux_snr_faible = SNR sous le seuil / (valides + échecs + SNR faible) ; par capture de tuile, pas par paquet émis",
            TILE_COLS
        ),
        tuiles,
        rangees,
    })
}

fn correlate(
    log: &TxLog,
    changes: &[RegimeChange],
    segments: &[Segment],
    align: (&str, Option<f64>, Option<f64>),
    window: Option<&RxWindow>,
) -> TxLogCorrelation {
    let (method, offset, unc) = align;
    // Résolution : intervalle médian entre relevés.
    let mut gaps: Vec<f64> = segments
        .iter()
        .flat_map(|s| s.samples.windows(2).map(|w| w[1].t - w[0].t))
        .filter(|g| g.is_finite() && *g > 0.0)
        .collect();
    gaps.sort_by(f64::total_cmp);
    let resolution = gaps.get(gaps.len() / 2).copied().unwrap_or(1.0);
    let tol = unc.unwrap_or(0.0) + resolution;
    let avertissement = "corrélation temporelle simple entre rafraîchissements manqués de l'émetteur et changements de régime de pertes du récepteur ; horloges des deux appareils NON synchronisées : recalage par un décalage annoncé (method, offset_s, uncertainty_s) ; une coïncidence n'établit pas une cause".to_string();
    let Some(off) = offset else {
        return TxLogCorrelation {
            method: method.into(),
            offset_s: None,
            uncertainty_s: unc,
            tolerance_s: tol,
            changements_de_regime: changes.len(),
            changements_pres_d_un_manque: 0,
            attendu_par_hasard: None,
            instants_de_manque: log.missed.len(),
            details: Vec::new(),
            avertissement: format!("{avertissement} ; aucun recalage disponible (--offset-s) : corrélation non calculée"),
        };
    };
    let missed: Vec<f64> = log.missed.iter().map(|m| m.0 + off).collect();
    let mut details = Vec::new();
    let mut near = 0usize;
    for c in changes {
        let d = missed
            .iter()
            .map(|m| (m - c.t_s).abs())
            .fold(None, |a: Option<f64>, x| Some(a.map_or(x, |a| a.min(x))));
        if d.is_some_and(|d| d <= tol) {
            near += 1;
        }
        if details.len() < MAX_REPORTED {
            details.push(CorrelationDetail {
                t_s: c.t_s,
                taux_avant: c.taux_avant,
                taux_apres: c.taux_apres,
                ecart_au_manque_s: d,
            });
        }
    }
    // Hasard : part de la fenêtre du récepteur couverte par ±tol autour des manques.
    let expected = window.filter(|w| w.seconds > 0.0).map(|w| {
        let mut iv: Vec<(f64, f64)> = missed
            .iter()
            .map(|m| ((m - tol).max(w.first_s), (m + tol).min(w.last_s)))
            .filter(|(a, b)| b > a)
            .collect();
        iv.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut covered = 0.0;
        let mut cur: Option<(f64, f64)> = None;
        for (a, b) in iv {
            cur = match cur {
                Some((ca, cb)) if a <= cb => Some((ca, cb.max(b))),
                Some((ca, cb)) => {
                    covered += cb - ca;
                    Some((a, b))
                }
                None => Some((a, b)),
            };
        }
        if let Some((ca, cb)) = cur {
            covered += cb - ca;
        }
        changes.len() as f64 * (covered / w.seconds).min(1.0)
    });
    TxLogCorrelation {
        method: method.into(),
        offset_s: Some(off),
        uncertainty_s: unc,
        tolerance_s: tol,
        changements_de_regime: changes.len(),
        changements_pres_d_un_manque: near,
        attendu_par_hasard: expected,
        instants_de_manque: missed.len(),
        details,
        avertissement,
    }
}

// ---------------------------------------------------------------------------------------------
// Sorties texte et CSV
// ---------------------------------------------------------------------------------------------

fn f(v: Option<f64>, digits: usize) -> String {
    match v {
        Some(v) => format!("{v:.digits$}"),
        None => "-".into(),
    }
}

fn pct(v: Option<f64>) -> String {
    match v {
        Some(v) => format!("{:.1} %", v * 100.0),
        None => "-".into(),
    }
}

fn wr(out: &mut dyn Write, s: std::fmt::Arguments<'_>) -> Result<(), CliError> {
    out.write_fmt(s).ctx("sortie standard")
}

/// Rapport texte.
pub fn print_report(out: &mut dyn Write, r: &AnalysisReport) -> Result<(), CliError> {
    let tag = match r.source.as_str() {
        "materiel" => "[MESURE matérielle]",
        "simulation" => "[SIMULATION]",
        _ => "[nature à qualifier]",
    };
    wr(out, format_args!("{tag} {}\n", r.nature))?;
    for (i, e) in r.entrees.iter().enumerate() {
        wr(out, format_args!(
            "trace {i} {} : {} lignes, {} relevés ({} avec entonnoir), {} invalides, {} trop longues, {} événements inconnus, {} hors bornes, {} relevés mal datés\n",
            e.fichier, e.lignes, e.releves, e.releves_avec_entonnoir, e.lignes_invalides,
            e.lignes_trop_longues, e.evenements_inconnus, e.lignes_hors_bornes, e.releves_ignores_horodatage
        ))?;
    }
    for s in &r.segments {
        wr(out, format_args!(
            "segment {} ({}, run {}) : horloge {}, placement {} (décalage {:.3} s), {:.1} s observées, {} relevés, base {}, statut {}, chunks {} ; premier accrochage {} s après le début (time_to_lock_ms {})\n",
            s.index, s.fichier, s.run_id, match s.horloge { Clock::Monotonic => "monotonic_ns", Clock::Sim => "sim_time_ns" }, s.placement, s.decalage_s, s.duree_observee_s,
            s.releves, s.base, s.statut.as_deref().unwrap_or("-"),
            s.chunks_verifies_fin.map_or("-".into(), |c| c.to_string()),
            f(s.temps_au_premier_accrochage_s, 2),
            s.time_to_lock_ms.map_or("-".into(), |v| v.to_string())
        ))?;
    }
    let g = &r.global;
    let k = &r.global_kio_s;
    wr(
        out,
        format_args!(
            "{tag} entonnoir global ({:.1} s observées, somme des segments) :\n",
            g.seconds
        ),
    )?;
    let line = |out: &mut dyn Write, name: &str, o: Option<f64>, ki: Option<f64>, rend: &str| {
        wr(
            out,
            format_args!(
                "  {name:<28} {:>14} octet/s  {:>10} Kio/s  {rend}\n",
                f(o, 1),
                f(ki, 2)
            ),
        )
    };
    if let Some(e) = &r.emission {
        line(
            out,
            "brut affiché (émetteur)",
            e.brut_affiche_octet_s,
            e.brut_affiche_kio_s,
            "",
        )?;
    }
    line(
        out,
        "brut reçu correct",
        g.brut_recu_correct_octet_s,
        k.brut_recu_correct_kio_s,
        &format!(
            "rendement RS {} ; verrouillage {}",
            pct(g.rendement_rs),
            pct(g.rendement_verrouillage)
        ),
    )?;
    line(
        out,
        "corrigé (60 o, CRC compris)",
        g.corrige_octet_s,
        k.corrige_kio_s,
        &format!("remise {}", pct(g.rendement_remise)),
    )?;
    line(
        out,
        "fragments nouveaux",
        g.nouveaux_octet_s,
        k.nouveaux_kio_s,
        &format!("nouveauté {}", pct(g.rendement_nouveaute)),
    )?;
    line(
        out,
        "fragments doublons",
        g.doublons_octet_s,
        k.doublons_kio_s,
        "",
    )?;
    line(
        out,
        "fragments inutiles",
        g.inutiles_octet_s,
        k.inutiles_kio_s,
        "",
    )?;
    wr(out, format_args!(
        "  symboles/s : nouveaux {}, doublons {}, inutiles {} ; rendement symboles {}, décodage {}\n",
        f(g.symboles_nouveaux_par_s, 2), f(g.symboles_doublons_par_s, 2), f(g.symboles_inutiles_par_s, 2),
        pct(g.rendement_symboles), pct(g.rendement_decodage)
    ))?;
    line(
        out,
        "utile final (Merkle, optique)",
        g.utile_final_octet_s,
        k.utile_final_kio_s,
        &format!(
            "utile/nouveaux {} ; global {}",
            pct(g.rendement_utile),
            pct(g.rendement_global)
        ),
    )?;
    if let Some(b) = &r.bout_en_bout {
        wr(
            out,
            format_args!(
                "  bout en bout : {} octets optiques en {:.1} s = {} octet/s ({} Kio/s){}\n",
                b.octets_optiques.map_or("-".into(), |v| v.to_string()),
                b.duree_s,
                f(b.utile_final_octet_s, 1),
                f(b.utile_final_kio_s, 2),
                if b.ecarts_connus {
                    ""
                } else {
                    " - écart entre traces inconnu, non compté"
                }
            ),
        )?;
        if let Some(d) = b.duree_jusqu_au_dernier_chunk_s {
            wr(
                out,
                format_args!(
                    "  jusqu'au dernier chunk : {:.1} s, {} octet/s ({} Kio/s)\n",
                    d,
                    f(b.utile_jusqu_au_dernier_chunk_octet_s, 1),
                    f(b.utile_jusqu_au_dernier_chunk_kio_s, 2)
                ),
            )?;
        }
    }
    let s = &r.etats;
    wr(out, format_args!(
        "{tag} temps : observé {:.1} s ; accroché {:.1} s ({}), pas d'écran {:.1} s ({}), sans image {:.1} s ({}), pause {:.1} s ({}), terminé {:.1} s ({}) ; avant le premier relevé {:.1} s\n  méthode : {}\n",
        s.observe_s, s.accroche_s, pct(s.part_accroche), s.pas_d_ecran_s, pct(s.part_pas_d_ecran),
        s.sans_image_s, pct(s.part_sans_image), s.pause_s, pct(s.part_pause), s.termine_s,
        pct(s.part_termine), s.avant_premier_releve_s, s.methode
    ))?;
    let st = &r.sans_symbole_nouveau;
    wr(out, format_args!(
        "{tag} périodes sans symbole nouveau avec paquets valides (≥ {} s) : {} période(s), {:.1} s au total, la plus longue {} s\n",
        st.duree_min_s, st.periodes.len() + st.periodes_non_listees, st.total_s, f(st.plus_longue_s, 1)
    ))?;
    for p in st.periodes.iter().take(20) {
        wr(out, format_args!(
            "  segment {} de {:.1} à {:.1} s ({:.1} s) : {} paquets valides ({} /s), chunks {}→{} ; {}\n",
            p.segment, p.t_debut_s, p.t_fin_s, p.duree_s,
            p.paquets_valides.map_or("-".into(), |v| v.to_string()),
            f(p.paquets_valides_par_s, 1),
            p.chunks_verifies_debut.map_or("-".into(), |v| v.to_string()),
            p.chunks_verifies_fin.map_or("-".into(), |v| v.to_string()),
            p.interpretation
        ))?;
    }
    if let Some(a) = &r.attente_finale {
        wr(out, format_args!(
            "{tag} chunks : {} au total ({}) ; avant-dernier à {} s, dernier à {} s : attente {} s (entre {} et {} s), {} du temps écoulé ; {}\n",
            a.chunks_total,
            if a.transfert_complet { "transfert complet" } else { "transfert incomplet" },
            f(a.t_avant_dernier_s, 1), f(a.t_dernier_s, 1), f(a.attente_s, 1),
            f(a.attente_min_s, 1), f(a.attente_max_s, 1), pct(a.part_du_total), a.note
        ))?;
    }
    let inst: Vec<String> = r
        .instants_des_chunks
        .iter()
        .take(64)
        .map(|c| format!("{}@{:.1}", c.chunks, c.t_s))
        .collect();
    if !inst.is_empty() {
        wr(
            out,
            format_args!("  instants (chunks@s) : {}\n", inst.join(" ")),
        )?;
    }
    let ll = &r.pertes_par_voie;
    wr(
        out,
        format_args!("{tag} pertes par voie ({}) :\n", ll.avertissement),
    )?;
    for l in &ll.voies {
        wr(out, format_args!(
            "  voie {} : {} captures valides, {} échecs ({}) ; {} captures valides en {:.1} s de transfert hors pause = {} captures valides/s ; {:.0} s au-dessus de {} ({} période(s))\n",
            l.voie, l.captures_valides, l.echecs, pct(l.taux_echec), l.captures_valides_observees,
            l.secondes_observees, f(l.captures_valides_par_s, 1),
            l.secondes_en_perte, pct(Some(ll.seuil)), l.periodes.len() + l.periodes_non_listees
        ))?;
        if l.par_segment.len() > 1 {
            let p: Vec<String> = l
                .par_segment
                .iter()
                .map(|x| format!("segment {} : {}", x.segment, pct(x.taux_echec)))
                .collect();
            wr(out, format_args!("    {}\n", p.join(" ; ")))?;
        }
    }
    if !ll.changements_de_regime.is_empty() {
        let c: Vec<String> = ll
            .changements_de_regime
            .iter()
            .take(30)
            .map(|c| {
                format!(
                    "{:.0} s : {}→{}",
                    c.t_s,
                    pct(Some(c.taux_avant)),
                    pct(Some(c.taux_apres))
                )
            })
            .collect();
        wr(
            out,
            format_args!("  changements de régime : {}\n", c.join(" ; ")),
        )?;
    }
    if let Some(t) = &r.tuiles {
        for row in &t.rangees {
            wr(
                out,
                format_args!(
                    "{tag} rangée de tuiles {} : échec {} (B {} H {} V {} D {}), SNR faible {}\n",
                    row.rangee,
                    pct(row.taux_echec),
                    pct(row.taux_echec_par_voie[0]),
                    pct(row.taux_echec_par_voie[1]),
                    pct(row.taux_echec_par_voie[2]),
                    pct(row.taux_echec_par_voie[3]),
                    pct(row.taux_snr_faible)
                ),
            )?;
        }
    }
    if let Some(e) = &r.emission {
        wr(out, format_args!(
            "émetteur ({}{}) : {:.1} s d'émission ({:.1} s de pause), brut affiché {} octet/s ({} Kio/s), {} présentations, {} rafraîchissements manqués, {} en retard\n",
            e.format,
            e.source.as_deref().map_or(String::new(), |s| format!(", {s}")),
            e.duree_s, e.pause_s, f(e.brut_affiche_octet_s, 1), f(e.brut_affiche_kio_s, 2),
            e.presentations.map_or("-".into(), |v| v.to_string()),
            e.rafraichissements_manques.map_or("-".into(), |v| v.to_string()),
            e.presentations_en_retard.map_or("-".into(), |v| v.to_string())
        ))?;
        for h in &e.hypotheses {
            wr(out, format_args!("  hypothèse : {h}\n"))?;
        }
    }
    if let Some(p) = &r.rapprochement {
        wr(out, format_args!(
            "rapprochement ({}, décalage {} s, incertitude {} s) : recouvrement {} s, brut reçu correct / affiché {}, utile / affiché {} ; non aligné : {} / {} ; {}\n",
            p.method, f(p.offset_s, 3), f(p.uncertainty_s, 3), f(p.overlap_s, 1),
            f(p.brut_recu_correct_sur_affiche, 3), f(p.utile_sur_affiche, 4),
            f(p.non_aligne_brut_recu_correct_sur_affiche, 3), f(p.non_aligne_utile_sur_affiche, 4), p.note
        ))?;
    }
    if let Some(rp) = &r.reception_par_paquet_emis {
        for v in &rp.voies {
            wr(out, format_args!(
                "  voie {} : {} captures valides/s pour {} paquets affichés/s = {} capture(s) valide(s) par paquet affiché\n",
                v.voie, f(v.captures_valides_par_s, 1), f(v.paquets_affiches_par_s, 1),
                f(v.captures_par_paquet_affiche, 3)
            ))?;
        }
        wr(out, format_args!("  ({})\n", rp.avertissement))?;
        if let Some(x) = rp.fragments_nouveaux_sur_paquets_utiles_affiches {
            wr(
                out,
                format_args!(
                    "  fragments nouveaux / paquets utiles affichés : {:.3} ({})\n",
                    x, rp.note_fragments
                ),
            )?;
        }
    }
    if let Some(c) = &r.correlation_journal {
        wr(out, format_args!(
            "journal émetteur : {} changement(s) de régime, {} à moins de {:.2} s d'un rafraîchissement manqué (attendu par hasard : {}), {} instant(s) de manque ; {}\n",
            c.changements_de_regime, c.changements_pres_d_un_manque, c.tolerance_s,
            f(c.attendu_par_hasard, 2), c.instants_de_manque, c.avertissement
        ))?;
    }
    if let Some(p) = &r.perte_par_paquet_emis {
        packet_loss::print(out, p, tag).ctx("sortie standard")?;
    }
    for w in &r.avertissements {
        wr(out, format_args!("avertissement : {w}\n"))?;
    }
    Ok(())
}

/// CSV des fenêtres (ou des intervalles si aucune fenêtre) : séparateur virgule, point décimal,
/// champ vide = inconnu.
pub fn write_csv(path: &Path, r: &AnalysisReport) -> Result<(), CliError> {
    let mut w =
        std::io::BufWriter::new(File::create(path).ctx(format!("création de {}", path.display()))?);
    let o = |v: Option<f64>| v.map_or(String::new(), |v| format!("{v}"));
    let header = "segment,t_debut_s,t_fin_s,seconds,base,brut_affiche_octet_s,brut_recu_correct_octet_s,corrige_octet_s,nouveaux_octet_s,doublons_octet_s,inutiles_octet_s,symboles_nouveaux_par_s,symboles_doublons_par_s,symboles_inutiles_par_s,utile_final_octet_s,utile_final_kio_s,rendement_verrouillage,rendement_rs,rendement_remise,rendement_nouveaute,rendement_symboles,rendement_decodage,rendement_utile,rendement_global\n";
    w.write_all(header.as_bytes()).ctx("écriture du CSV")?;
    let mut row =
        |seg: usize, t0: f64, t1: f64, base: &str, affiche: Option<f64>, x: &FunnelRates| {
            let line = format!(
            "{seg},{t0},{t1},{},{base},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{}\n",
            x.seconds,
            o(affiche),
            o(x.brut_recu_correct_octet_s),
            o(x.corrige_octet_s),
            o(x.nouveaux_octet_s),
            o(x.doublons_octet_s),
            o(x.inutiles_octet_s),
            o(x.symboles_nouveaux_par_s),
            o(x.symboles_doublons_par_s),
            o(x.symboles_inutiles_par_s),
            o(x.utile_final_octet_s),
            o(kio(x.utile_final_octet_s)),
            o(x.rendement_verrouillage),
            o(x.rendement_rs),
            o(x.rendement_remise),
            o(x.rendement_nouveaute),
            o(x.rendement_symboles),
            o(x.rendement_decodage),
            o(x.rendement_utile),
            o(x.rendement_global),
        );
            w.write_all(line.as_bytes()).ctx("écriture du CSV")
        };
    if r.fenetre_s > 0.0 {
        for p in &r.fenetres {
            row(
                p.segment,
                p.t_debut_s,
                p.t_fin_s,
                p.base,
                p.brut_affiche_octet_s,
                &p.rates,
            )?;
        }
    } else {
        for p in &r.series {
            row(p.segment, p.t_debut_s, p.t_s, p.base, None, &p.rates)?;
        }
    }
    w.flush().ctx("écriture du CSV")
}

#[cfg(test)]
mod tests {
    use super::*;
    use vq_rx::{Counters, PhyCounters};

    #[test]
    fn utc_parsing() {
        assert_eq!(parse_utc("1970-01-01T00:00:00Z"), Some(0.0));
        assert_eq!(parse_utc("1970-01-02T00:00:01.500Z"), Some(86_401.5));
        assert_eq!(parse_utc("2000-03-01T00:00:00+01:00"), Some(951_865_200.0));
        assert_eq!(parse_utc("2026-12-02T10:00:00.000Z"), Some(1_796_205_600.0));
        for bad in [
            "",
            "2026-12-02",
            "2026-13-02T10:00:00Z",
            "2026-12-02T10:00:00",
            "2026-12-02T10:00:00.Z",
            "2026-12-02T1a:00:00Z",
            "2026-12-02T10:00:00+0100",
            "+026-12-02T10:00:00Z",
        ] {
            assert_eq!(parse_utc(bad), None, "{bad}");
        }
    }

    fn sample(t: f64, f: Funnel) -> Sample {
        Sample {
            stamp: Stamp::default(),
            t,
            kind: SampleKind::Progress,
            frame_id: None,
            packets_valid: None,
            rs_failures: None,
            unique_symbols: None,
            duplicate_symbols: None,
            verified_bytes: None,
            verified_chunks: None,
            optical_level: None,
            cache_bytes: None,
            funnel: Some(Box::new(f)),
        }
    }

    /// Les débits de l'analyse sont ceux du contrat (`Funnel::rates_since`).
    #[test]
    fn counts_rates_match_funnel_rates_since() {
        let g = FunnelGeometry::v1_p0();
        let mut a = Funnel::from_counters(&Counters::default(), 0, 0);
        a.set_phy(&PhyCounters::default());
        a.packets_manifest = Some(0);
        a.packets_data = Some(0);
        a.symbols_completed = Some(0);
        let c = Counters {
            packets_accepted: 1000,
            packets_invalid: 3,
            fragments_new: 500,
            fragments_duplicate: 300,
            fragments_for_verified_chunks: 100,
            symbols_unique: 60,
            symbols_duplicate: 2,
            prebuffer_duplicates: 1,
            symbols_for_verified_chunks: 4,
            symbols_after_complete: 5,
            decode_attempts: 3,
            decode_successes: 2,
            sessions_created: 1,
            ..Counters::default()
        };
        let mut b = Funnel::from_counters(&c, 262_144, 1);
        b.set_phy(&PhyCounters {
            frames_seen: 300,
            frames_demodulated: 290,
            frames_locked: 250,
            rs_attempts: 1200,
            packets_valid: 1010,
            rs_failures: 190,
            ..PhyCounters::default()
        });
        b.packets_manifest = Some(40);
        b.packets_data = Some(860);
        b.symbols_completed = Some(62);
        let expected = b.rates_since(&a, 7.5, &g);
        let got = Counts::between(&sample(1.0, a), &sample(8.5, b), &g).rates(&g);
        let close = |x: Option<f64>, y: Option<f64>| match (x, y) {
            (Some(x), Some(y)) => (x - y).abs() <= 1e-9 * x.abs().max(1.0),
            (None, None) => true,
            _ => false,
        };
        assert!((got.seconds - expected.seconds).abs() < 1e-12);
        let pairs = [
            (
                got.brut_recu_correct_octet_s,
                expected.brut_recu_correct_octet_s,
            ),
            (got.corrige_octet_s, expected.corrige_octet_s),
            (got.nouveaux_octet_s, expected.nouveaux_octet_s),
            (got.doublons_octet_s, expected.doublons_octet_s),
            (got.inutiles_octet_s, expected.inutiles_octet_s),
            (
                got.symboles_nouveaux_par_s,
                expected.symboles_nouveaux_par_s,
            ),
            (
                got.symboles_doublons_par_s,
                expected.symboles_doublons_par_s,
            ),
            (
                got.symboles_inutiles_par_s,
                expected.symboles_inutiles_par_s,
            ),
            (got.utile_final_octet_s, expected.utile_final_octet_s),
            (got.rendement_verrouillage, expected.rendement_verrouillage),
            (got.rendement_rs, expected.rendement_rs),
            (got.rendement_remise, expected.rendement_remise),
            (got.rendement_nouveaute, expected.rendement_nouveaute),
            (got.rendement_symboles, expected.rendement_symboles),
            (got.rendement_decodage, expected.rendement_decodage),
            (got.rendement_utile, expected.rendement_utile),
            (got.rendement_global, expected.rendement_global),
        ];
        for (i, (x, y)) in pairs.iter().enumerate() {
            assert!(close(*x, *y), "champ {i} : {x:?} ≠ {y:?}");
            assert!(y.is_some(), "champ {i} non calculé");
        }
    }

    #[test]
    fn bounded_reader_skips_long_lines() {
        let data = b"court\n0123456789abcdef\nfin\r\nsans-fin";
        let mut r = std::io::BufReader::with_capacity(4, &data[..]);
        let mut buf = Vec::new();
        let mut got = Vec::new();
        loop {
            match read_bounded_line(&mut r, &mut buf, 8).unwrap() {
                LineRead::Eof => break,
                LineRead::TooLong => got.push("<long>".to_string()),
                LineRead::Line => got.push(String::from_utf8(buf.clone()).unwrap()),
            }
        }
        assert_eq!(got, ["court", "<long>", "fin", "sans-fin"]);
    }

    #[test]
    fn days_from_civil_known_values() {
        assert_eq!(days_from_civil(1970, 1, 1), 0);
        assert_eq!(days_from_civil(2000, 3, 1), 11_017);
        assert_eq!(days_from_civil(1969, 12, 31), -1);
    }

    /// L'index des pauses (sommes préfixes) rend la même durée que le parcours direct de
    /// pauses disjointes ; chevauchements et intervalles vides ou non finis sont neutralisés.
    #[test]
    fn pause_index_matches_direct_overlap() {
        let raw: Vec<(f64, f64)> = (0..50)
            .map(|k| (k as f64 * 3.0 + 0.5, k as f64 * 3.0 + 1.7))
            .collect();
        let idx = PauseIndex::new(raw.clone());
        for a10 in 0..160 {
            for len10 in [0, 3, 7, 15, 40, 400] {
                let (a, b) = (a10 as f64 * 0.95, a10 as f64 * 0.95 + len10 as f64 * 0.1);
                let direct: f64 = raw.iter().map(|&p| overlap(p, (a, b))).sum();
                assert!((idx.within(a, b) - direct).abs() < 1e-9, "{a} {b}");
            }
        }
        let messy = PauseIndex::new(vec![
            (5.0, 8.0),
            (1.0, 3.0),
            (2.0, 4.0),
            (7.0, 6.0),
            (f64::NAN, 9.0),
            (6.0, f64::INFINITY),
        ]);
        assert_eq!(messy.within(0.0, 10.0), 6.0);
        assert_eq!(messy.within(3.5, 5.5), 1.0);
        assert_eq!(messy.within(9.0, 1.0), 0.0);
    }
}
