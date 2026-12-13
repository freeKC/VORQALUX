//! Journal local par présentation (`--txlog FICHIER.jsonl`, docs/TRACE_FUNNEL.md §6.2).
//!
//! Le thread de rendu dépose un [`PresentRecord`] de taille fixe dans une file bornée
//! (`sync_channel`, tampon préalloué) par `try_send` : jamais d'attente ni d'allocation. Si la
//! file est pleine, la ligne est perdue et comptée (`journal_dropped`). Un thread d'écriture
//! sonde la file toutes les 20 ms (jamais de réveil à provoquer depuis le thread de rendu),
//! sérialise chaque enregistrement en une ligne JSON et vide son tampon dès que la file est vide.
//!
//! Lignes : `start` (identification, horloge murale UTC de référence et compteur monotone lus au
//! même instant, la même ancre que le bilan ; `utc_ref` à `null` en simulation), une ligne
//! `present` par présentation réelle, `end` (objet `emission` final).
//!
//! Taille bornée (`--txlog-max-mb`, défaut 1 024 Mo) : au-delà, les lignes `present` ne sont plus
//! écrites mais comptées (`journal_truncated`) ; les lignes `start` et `end` sont toujours
//! écrites. `interval_ns` est absent de la première ligne `present` (aucune présentation
//! précédente) : ni `null`, que la lecture de `vorqalux-lab analyze-trace` refuse, ni un 0 fabriqué.
//!
//! Instrument local : aucun réseau, rapprochement avec la trace du récepteur après coup.

use std::io::{self, BufWriter, Write};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, SyncSender, TryRecvError, TrySendError};
use std::thread::JoinHandle;
use std::time::SystemTime;

use serde::Serialize;
use vq_sched::{DataId, Lane, LaneSet, StateSummary, TxSession, TILES_PER_STATE};

use super::cadence::Cadence;
use super::emission::{
    lane_name, utc_rfc3339, Emission, EmissionGeometry, EmissionMeta, PresentRecord,
    EMISSION_VERSION, MISSED_METHOD,
};

/// Période de sondage de la file par le thread d'écriture.
const POLL: std::time::Duration = std::time::Duration::from_millis(20);

/// Capacité par défaut de la file : 4 096 présentations (34 s à 120 Hz).
pub const DEFAULT_CAPACITY: usize = 4096;

/// Taille maximale par défaut du journal (`--txlog-max-mb`), en Mo (10⁶ octets) : environ
/// 6 h 30 à 120 Hz sur quatre voies (≈ 157 Mo/h mesurés en simulation sans écran).
pub const DEFAULT_MAX_MB: u64 = 1024;

/// Journal demandé : chemin et taille maximale.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TxLogTarget {
    pub path: PathBuf,
    /// Taille au-delà de laquelle les lignes `present` ne sont plus écrites (octets).
    pub max_bytes: u64,
}

impl TxLogTarget {
    /// Cible de `--txlog CHEMIN --txlog-max-mb N` (N ≥ 1 vérifié par l'analyse des arguments).
    pub fn new(path: PathBuf, max_mb: u64) -> TxLogTarget {
        TxLogTarget {
            path,
            max_bytes: max_mb.saturating_mul(1_000_000),
        }
    }
}

/// Ligne `start`.
#[derive(Debug, Clone, Default, Serialize)]
pub struct StartLine {
    pub run_id: String,
    pub emission_version: u32,
    /// `ecran` ou `simulation, sans écran`.
    pub nature: String,
    /// `materiel` ou `simulation` (comme l'objet `emission` et la trace du récepteur).
    pub source: String,
    pub profile: String,
    pub schedule: String,
    pub manifest_id: String,
    /// Horloge murale UTC lue juste après `t_ns_ref` (même ancre que le bilan) ; `null` en
    /// simulation (un temps simulé n'a pas d'heure UTC).
    pub utc_ref: Option<String>,
    /// Compteur monotone de l'ancre (simulation : origine de l'horloge simulée).
    pub t_ns_ref: u64,
    pub clock: String,
    pub qpc_frequency_hz: Option<u64>,
    pub nominal_hz: f64,
    pub period_ns: f64,
    pub hold_b: u32,
    pub hold_detail: u32,
    pub lanes: String,
    pub tiles_per_state: u64,
    pub geometry: EmissionGeometry,
    pub chunk_count: u32,
    pub k: u32,
    pub r: u32,
    pub file_size: u64,
    pub display: String,
    pub missed_refreshes_method: String,
    /// Taille maximale du journal (octets), au-delà de laquelle les lignes `present` sont
    /// comptées dans `journal_truncated` au lieu d'être écrites.
    pub journal_max_bytes: u64,
}

impl StartLine {
    /// Ligne `start` d'une diffusion. `t_ns_ref` et `utc_ref` sont l'ancre de la diffusion
    /// ([`super::emission::UtcAnchor`], la même que celle du bilan) ; `utc_ref = None` en
    /// simulation.
    #[allow(clippy::too_many_arguments)] // identification de la diffusion, tous nommés
    pub fn new(
        meta: &EmissionMeta,
        session: &TxSession,
        cadence: &Cadence,
        lanes: LaneSet,
        display: String,
        t_ns_ref: u64,
        utc_ref: Option<SystemTime>,
        journal_max_bytes: u64,
    ) -> StartLine {
        let g = session.geometry();
        StartLine {
            run_id: meta.run_id.clone(),
            emission_version: EMISSION_VERSION,
            nature: meta.source.nature().into(),
            source: meta.source.source().into(),
            profile: meta.profile.clone(),
            schedule: meta.schedule.clone(),
            manifest_id: meta.manifest_id.clone(),
            utc_ref: utc_ref.map(utc_rfc3339),
            t_ns_ref,
            clock: meta.platform.clock_label.into(),
            qpc_frequency_hz: (meta.platform.frequency_hz)(),
            nominal_hz: cadence.refresh_hz,
            period_ns: 1e9 / cadence.refresh_hz,
            hold_b: cadence.hold_b,
            hold_detail: cadence.hold_detail,
            lanes: lanes.iter().map(lane_name).collect(),
            tiles_per_state: TILES_PER_STATE,
            geometry: EmissionGeometry::V1_P0,
            chunk_count: g.chunk_count(),
            k: g.k(),
            r: g.repair_count(),
            file_size: session.manifest().file_size,
            display,
            missed_refreshes_method: MISSED_METHOD.into(),
            journal_max_bytes,
        }
    }
}

/// Bilan du journal.
#[derive(Debug, Clone, Default, Serialize)]
pub struct TxLogSummary {
    pub path: Option<String>,
    pub capacity: usize,
    /// Enregistrements `present` acceptés par la file.
    pub records_queued: u64,
    /// Lignes `present` perdues (file pleine ou thread d'écriture arrêté).
    pub journal_dropped: u64,
    /// Taille maximale du journal (octets).
    pub max_bytes: u64,
    /// Lignes `present` non écrites : taille maximale atteinte.
    pub journal_truncated: u64,
    /// Lignes écrites (start, present, end).
    pub lines_written: u64,
    pub bytes_written: u64,
    pub error: Option<String>,
}

// La variante `Present` est volontairement grande : l'enregistrement de taille fixe est copié
// dans le tampon préalloué de la file, sans allocation par présentation (pas de `Box`).
#[allow(clippy::large_enum_variant)]
enum Msg {
    Present(PresentRecord),
    End(Box<Emission>),
}

#[derive(Default)]
struct WriterResult {
    lines: u64,
    bytes: u64,
    truncated: u64,
    error: Option<String>,
}

/// Journal par présentation.
pub struct TxLog {
    tx: Option<SyncSender<Msg>>,
    worker: Option<JoinHandle<WriterResult>>,
    capacity: usize,
    max_bytes: u64,
    queued: u64,
    dropped: u64,
    path: Option<String>,
}

impl std::fmt::Debug for TxLog {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TxLog")
            .field("capacity", &self.capacity)
            .field("queued", &self.queued)
            .field("dropped", &self.dropped)
            .finish_non_exhaustive()
    }
}

impl TxLog {
    /// Crée (ou tronque) `path` et lance le thread d'écriture.
    pub fn create(
        path: &Path,
        capacity: usize,
        max_bytes: u64,
        start: StartLine,
    ) -> io::Result<TxLog> {
        let file = std::fs::File::create(path)?;
        let mut log = Self::spawn(
            BufWriter::with_capacity(1 << 16, file),
            capacity,
            max_bytes,
            start,
        )?;
        log.path = Some(path.display().to_string());
        Ok(log)
    }

    /// Lance le thread d'écriture sur un `Write` quelconque (tests : écrivain bloquant).
    pub fn spawn<W: Write + Send + 'static>(
        writer: W,
        capacity: usize,
        max_bytes: u64,
        start: StartLine,
    ) -> io::Result<TxLog> {
        let capacity = capacity.max(1);
        let (tx, rx) = mpsc::sync_channel::<Msg>(capacity);
        let worker = std::thread::Builder::new()
            .name("vq-tx-journal".into())
            .spawn(move || write_loop(writer, rx, start, max_bytes))?;
        Ok(TxLog {
            tx: Some(tx),
            worker: Some(worker),
            capacity,
            max_bytes,
            queued: 0,
            dropped: 0,
            path: None,
        })
    }

    /// Dépose un enregistrement sans jamais bloquer ; file pleine : ligne perdue et comptée.
    #[allow(clippy::result_large_err)] // erreur de `try_send` rendue par la file, jamais propagée
    pub fn push(&mut self, rec: &PresentRecord) {
        match self.tx.as_ref().map(|tx| tx.try_send(Msg::Present(*rec))) {
            Some(Ok(())) => self.queued += 1,
            Some(Err(TrySendError::Full(_) | TrySendError::Disconnected(_))) | None => {
                self.dropped += 1
            }
        }
    }

    /// Lignes perdues jusqu'ici.
    pub fn dropped(&self) -> u64 {
        self.dropped
    }

    /// Écrit la ligne `end` (attente bornée par l'écriture des lignes en file), ferme le
    /// journal et rend son bilan. `end.journal_dropped` doit valoir [`TxLog::dropped`] ;
    /// `journal_truncated` de la ligne `end` est complété par le thread d'écriture, et rendu
    /// dans le bilan pour que l'appelant le recopie dans son objet `emission`.
    pub fn finish(mut self, end: &Emission) -> TxLogSummary {
        if let Some(tx) = self.tx.take() {
            let _ = tx.send(Msg::End(Box::new(end.clone())));
        }
        let r = self
            .worker
            .take()
            .and_then(|h| h.join().ok())
            .unwrap_or_else(|| WriterResult {
                error: Some("thread d'écriture du journal interrompu".into()),
                ..WriterResult::default()
            });
        TxLogSummary {
            path: self.path.clone(),
            capacity: self.capacity,
            records_queued: self.queued,
            journal_dropped: self.dropped,
            max_bytes: self.max_bytes,
            journal_truncated: r.truncated,
            lines_written: r.lines,
            bytes_written: r.bytes,
            error: r.error,
        }
    }
}

impl Drop for TxLog {
    fn drop(&mut self) {
        // Sans `finish` (erreur, panique) : fermer la file et attendre l'écriture de ce qui y est.
        self.tx = None;
        if let Some(h) = self.worker.take() {
            let _ = h.join();
        }
    }
}

#[derive(Serialize)]
struct StartOut<'a> {
    event: &'static str,
    #[serde(flatten)]
    start: &'a StartLine,
}

#[derive(Serialize)]
struct StateOut {
    lane: &'static str,
    slot_first: u64,
    packets: u32,
    manifest: u32,
    data: u32,
    idle: u32,
    source: u32,
    repair: u32,
    symbols_source: u32,
    symbols_repair: u32,
    /// `[bloc, ESI, fragment]` du premier paquet de données de l'état.
    first_data: Option<[u32; 3]>,
    last_data: Option<[u32; 3]>,
}

fn id3(d: Option<DataId>) -> Option<[u32; 3]> {
    d.map(|d| [d.block, d.esi, u32::from(d.frag)])
}

impl StateOut {
    fn new(lane: Lane, s: &StateSummary) -> StateOut {
        StateOut {
            lane: lane_name(lane),
            slot_first: s.slot_first,
            packets: s.packets,
            manifest: s.manifest,
            data: s.data,
            idle: s.idle,
            source: s.fragments_source,
            repair: s.fragments_repair,
            symbols_source: s.symbols_source,
            symbols_repair: s.symbols_repair,
            first_data: id3(s.first_data),
            last_data: id3(s.last_data),
        }
    }
}

#[derive(Serialize)]
struct PresentOut<'a> {
    event: &'static str,
    run_id: &'a str,
    presentation: u64,
    logical: u64,
    t_ns: u64,
    /// Absent (et non `null`) sur la première présentation : aucune précédente.
    #[serde(skip_serializing_if = "Option::is_none")]
    interval_ns: Option<u64>,
    missed_refreshes: u64,
    paused: bool,
    underflow: bool,
    updated: &'a str,
    state_index: [Option<u64>; 4],
    states: Vec<StateOut>,
    work_ns: Option<u64>,
}

#[derive(Serialize)]
struct EndOut<'a> {
    event: &'static str,
    run_id: &'a str,
    emission: &'a Emission,
}

/// Ligne `present` (sans saut de ligne final). Exposée pour les tests et la mesure de taille.
pub fn present_line(run_id: &str, r: &PresentRecord) -> String {
    let mut updated = String::with_capacity(4);
    let mut states = Vec::new();
    for lane in Lane::ALL {
        let i = lane.index();
        if r.updated[i] {
            updated.push_str(lane_name(lane));
            states.push(StateOut::new(lane, &r.states[i]));
        }
    }
    let out = PresentOut {
        event: "present",
        run_id,
        presentation: r.presentation,
        logical: r.logical,
        t_ns: r.t_ns,
        interval_ns: r.interval_ns,
        missed_refreshes: r.missed_refreshes,
        paused: r.paused,
        underflow: r.underflow,
        updated: &updated,
        state_index: r.state_index,
        states,
        work_ns: r.work_ns,
    };
    serde_json::to_string(&out).unwrap_or_default()
}

fn write_loop<W: Write>(
    writer: W,
    rx: Receiver<Msg>,
    start: StartLine,
    max_bytes: u64,
) -> WriterResult {
    let mut w = Counting {
        inner: writer,
        bytes: 0,
    };
    let mut res = WriterResult::default();
    let run_id = start.run_id.clone();
    let start_line = serde_json::to_string(&StartOut {
        event: "start",
        start: &start,
    })
    .unwrap_or_default();
    if put(&mut w, &start_line, &mut res) {
        if let Err(e) = w.flush() {
            res.error = Some(e.to_string());
        }
    }
    loop {
        let msg = match rx.try_recv() {
            Ok(m) => m,
            Err(TryRecvError::Empty) => {
                // File vide : vider le tampon (les lignes restent lisibles en cas d'arrêt brutal).
                if res.error.is_none() {
                    if let Err(e) = w.flush() {
                        res.error = Some(e.to_string());
                    }
                }
                // Sondage plutôt qu'attente bloquante : un récepteur endormi dans `recv` doit
                // être réveillé par l'émetteur (appel système, jusqu'à ~1 ms mesuré au p99,9
                // dans le thread qui dépose) ; avec le sondage, `try_send` reste une écriture
                // dans le tampon de la file. 4 096 places = 34 s à 120 Hz ≫ POLL.
                std::thread::sleep(POLL);
                continue;
            }
            Err(TryRecvError::Disconnected) => break,
        };
        let line = match msg {
            Msg::Present(r) => {
                let line = present_line(&run_id, &r);
                // Taille maximale : la ligne n'est pas écrite, elle est comptée (la ligne `end`,
                // elle, est toujours écrite).
                if w.bytes.saturating_add(line.len() as u64 + 1) > max_bytes {
                    res.truncated += 1;
                    continue;
                }
                line
            }
            Msg::End(mut e) => {
                e.journal_truncated = res.truncated;
                serde_json::to_string(&EndOut {
                    event: "end",
                    run_id: &run_id,
                    emission: &e,
                })
                .unwrap_or_default()
            }
        };
        // Après une erreur d'écriture, la file continue d'être vidée (aucun blocage du rendu).
        put(&mut w, &line, &mut res);
    }
    if res.error.is_none() {
        if let Err(e) = w.flush() {
            res.error = Some(e.to_string());
        }
    }
    res.bytes = w.bytes;
    res
}

/// Écrit une ligne ; après une erreur, n'écrit plus rien (l'erreur est gardée).
fn put<W: Write>(w: &mut Counting<W>, line: &str, res: &mut WriterResult) -> bool {
    if res.error.is_some() {
        return false;
    }
    match w
        .write_all(line.as_bytes())
        .and_then(|()| w.write_all(b"\n"))
    {
        Ok(()) => {
            res.lines += 1;
            true
        }
        Err(e) => {
            res.error = Some(e.to_string());
            false
        }
    }
}

/// Compte les octets acceptés par l'écrivain.
struct Counting<W: Write> {
    inner: W,
    bytes: u64,
}

impl<W: Write> Write for Counting<W> {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let n = self.inner.write(buf)?;
        self.bytes += n as u64;
        Ok(n)
    }
    fn flush(&mut self) -> io::Result<()> {
        self.inner.flush()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runtime::emission::{EmissionRecorder, PresentKind};
    use std::sync::{Arc, Condvar, Mutex};
    use vq_sched::LaneSet;

    /// Écrivain en mémoire bloqué tant que la porte est fermée.
    #[derive(Clone)]
    struct GatedWriter {
        out: Arc<Mutex<Vec<u8>>>,
        gate: Arc<(Mutex<bool>, Condvar)>,
    }

    impl Write for GatedWriter {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            let (open, cv) = &*self.gate;
            let mut g = open.lock().unwrap();
            while !*g {
                g = cv.wait(g).unwrap();
            }
            self.out.lock().unwrap().extend_from_slice(buf);
            Ok(buf.len())
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    fn start_line() -> StartLine {
        StartLine {
            run_id: "tx-test-1".into(),
            emission_version: 1,
            nature: "test".into(),
            profile: "P0".into(),
            utc_ref: Some("2026-12-02T10:00:00.000Z".into()),
            t_ns_ref: 1_000,
            nominal_hz: 120.0,
            ..StartLine::default()
        }
    }

    /// File pleine : les présentations en trop sont comptées, jamais bloquantes ; les lignes
    /// écrites restent dans l'ordre ; chaque ligne est un JSON valide de la forme attendue.
    #[test]
    fn full_queue_drops_and_counts_and_lines_are_ordered_json() {
        let path = crate::runtime::emission::tests::sample_file("txlog", 100_000);
        let mut b = crate::runtime::emission::tests::broadcaster(&path, LaneSet::ALL);
        let gate = Arc::new((Mutex::new(false), Condvar::new()));
        let out = Arc::new(Mutex::new(Vec::new()));
        let writer = GatedWriter {
            out: out.clone(),
            gate: gate.clone(),
        };
        let capacity = 8;
        // Tampon BufWriter : la ligne start est vidée (flush) → l'écrivain bloque sur la porte.
        let mut log =
            TxLog::spawn(BufWriter::new(writer), capacity, u64::MAX, start_line()).unwrap();
        // Laisser le thread d'écriture atteindre la porte.
        std::thread::sleep(std::time::Duration::from_millis(50));
        let mut rec = EmissionRecorder::new(120.0, LaneSet::ALL);
        let period = 8_333_333u64;
        let pushes = 20u64;
        let t0 = std::time::Instant::now();
        let mut frame = b.step().unwrap();
        for p in 0..pushes {
            if p > 0 && p != 5 {
                frame = b.step().unwrap();
            }
            let kind = if p == 5 {
                PresentKind::Underflow
            } else {
                PresentKind::New
            };
            // Horloge simulée, avec un intervalle triple avant la présentation 3.
            let t = 1_000 + p * period + if p >= 3 { 2 * period } else { 0 };
            let mut r = rec.on_present(t, kind, false, &frame);
            r.work_ns = Some(1_234);
            log.push(&r);
        }
        // Jamais bloquant : 20 dépôts en bien moins que la seconde, porte fermée.
        assert!(t0.elapsed() < std::time::Duration::from_millis(500));
        assert_eq!(log.dropped(), pushes - capacity as u64);
        let meta = EmissionMeta {
            run_id: "tx-test-1".into(),
            ..EmissionMeta::default()
        };
        let emission = rec.emission(&meta, log.dropped());
        // Ouvrir la porte puis terminer.
        {
            let (open, cv) = &*gate;
            *open.lock().unwrap() = true;
            cv.notify_all();
        }
        let summary = log.finish(&emission);
        assert_eq!(summary.records_queued, capacity as u64);
        assert_eq!(summary.journal_dropped, pushes - capacity as u64);
        assert_eq!(summary.lines_written, 1 + capacity as u64 + 1);
        assert_eq!(summary.error, None);
        let text = String::from_utf8(out.lock().unwrap().clone()).unwrap();
        assert_eq!(summary.bytes_written, text.len() as u64);
        let lines: Vec<serde_json::Value> = text
            .lines()
            .map(|l| serde_json::from_str(l).expect("ligne JSON"))
            .collect();
        assert_eq!(lines.len(), 2 + capacity);
        assert_eq!(lines[0]["event"], "start");
        assert_eq!(lines[0]["run_id"], "tx-test-1");
        assert_eq!(lines[0]["utc_ref"], "2026-12-02T10:00:00.000Z");
        assert_eq!(lines[0]["geometry"]["codeword_bytes"], 96);
        // Les 8 premières présentations, dans l'ordre.
        for (i, l) in lines[1..=capacity].iter().enumerate() {
            assert_eq!(l["event"], "present");
            assert_eq!(l["run_id"], "tx-test-1");
            assert_eq!(l["presentation"], i as u64);
            assert_eq!(l["work_ns"], 1_234);
            // `interval_ns` : absent sur la première présentation, présent ensuite.
            assert_eq!(l.get("interval_ns").is_some(), i > 0, "{l}");
            for key in [
                "logical",
                "t_ns",
                "missed_refreshes",
                "paused",
                "underflow",
                "updated",
                "state_index",
                "states",
            ] {
                assert!(l.get(key).is_some(), "{key} absent : {l}");
            }
            let states = l["states"].as_array().unwrap();
            assert_eq!(
                states.len(),
                l["updated"].as_str().unwrap().len(),
                "une entrée par voie mise à jour"
            );
            for s in states {
                assert_eq!(s["packets"], 18);
                let parts = s["manifest"].as_u64().unwrap()
                    + s["data"].as_u64().unwrap()
                    + s["idle"].as_u64().unwrap();
                assert_eq!(parts, 18);
            }
        }
        assert_eq!(lines[1]["interval_ns"], serde_json::Value::Null);
        assert_eq!(lines[1]["updated"], "BHVD");
        assert_eq!(lines[1]["states"][0]["slot_first"], 0);
        assert_eq!(
            lines[1]["states"][0]["first_data"],
            serde_json::json!([0, 0, 0])
        );
        assert_eq!(lines[2]["interval_ns"], period);
        assert_eq!(lines[4]["missed_refreshes"], 2);
        assert_eq!(lines[6]["underflow"], true);
        assert_eq!(lines[6]["updated"], "");
        let end = &lines[capacity + 1];
        assert_eq!(end["event"], "end");
        assert_eq!(end["emission"]["journal_dropped"], pushes - capacity as u64);
        assert_eq!(end["emission"]["presentations"], pushes);
        assert_eq!(end["emission"]["pipeline_underflows"], 1);
        drop(b);
        crate::runtime::emission::tests::cleanup(&path);
    }

    /// Erreur d'écriture : le dépôt ne bloque pas, l'erreur est rapportée.
    #[test]
    fn write_error_is_reported_without_blocking() {
        struct Broken;
        impl Write for Broken {
            fn write(&mut self, _: &[u8]) -> io::Result<usize> {
                Err(io::Error::other("disque plein"))
            }
            fn flush(&mut self) -> io::Result<()> {
                Ok(())
            }
        }
        let path = crate::runtime::emission::tests::sample_file("txlog-err", 10_000);
        let mut b = crate::runtime::emission::tests::broadcaster(&path, LaneSet::B_ONLY);
        let mut rec = EmissionRecorder::new(60.0, LaneSet::B_ONLY);
        let mut log = TxLog::spawn(Broken, 4, u64::MAX, start_line()).unwrap();
        for p in 0..100u64 {
            let f = b.step().unwrap();
            let r = rec.on_present(p * 16_666_667, PresentKind::New, false, &f);
            log.push(&r);
        }
        let e = rec.emission(&EmissionMeta::default(), log.dropped());
        let s = log.finish(&e);
        assert_eq!(s.records_queued + s.journal_dropped, 100);
        assert_eq!(s.lines_written, 0);
        assert!(s.error.unwrap().contains("disque plein"));
        drop(b);
        crate::runtime::emission::tests::cleanup(&path);
    }

    /// Taille maximale : au-delà, les lignes `present` sont comptées (`journal_truncated`) au
    /// lieu d'être écrites ; la ligne `end` est toujours écrite, chaque ligne reste un JSON
    /// complet (avant correction : aucune borne, 157 Mo/h à 120 Hz sur quatre voies).
    #[test]
    fn journal_size_is_bounded_and_end_is_always_written() {
        let path = crate::runtime::emission::tests::sample_file("txlog-max", 50_000);
        let mut b = crate::runtime::emission::tests::broadcaster(&path, LaneSet::ALL);
        let out = Arc::new(Mutex::new(Vec::new()));
        let writer = GatedWriter {
            out: out.clone(),
            gate: Arc::new((Mutex::new(true), Condvar::new())),
        };
        let start = start_line();
        let start_len = serde_json::to_string(&StartOut {
            event: "start",
            start: &start,
        })
        .unwrap()
        .len() as u64
            + 1;
        // Place pour la ligne start et environ trois lignes `present` de quatre états.
        let max_bytes = start_len + 3 * 1_100;
        let mut log = TxLog::spawn(writer, 64, max_bytes, start).unwrap();
        let mut rec = EmissionRecorder::new(120.0, LaneSet::ALL);
        let pushes = 40u64;
        for p in 0..pushes {
            let f = b.step().unwrap();
            let r = rec.on_present(1_000 + p * 8_333_333, PresentKind::New, false, &f);
            log.push(&r);
        }
        assert_eq!(log.dropped(), 0);
        let e = rec.emission(&EmissionMeta::default(), log.dropped());
        assert_eq!(e.journal_truncated, 0, "inconnu du thread de rendu");
        let s = log.finish(&e);
        let text = String::from_utf8(out.lock().unwrap().clone()).unwrap();
        let lines: Vec<serde_json::Value> = text
            .lines()
            .map(|l| serde_json::from_str(l).expect("ligne JSON complète"))
            .collect();
        let presents = lines.iter().filter(|l| l["event"] == "present").count() as u64;
        assert!(presents >= 1 && presents < pushes, "{presents}");
        assert_eq!(s.journal_truncated, pushes - presents);
        assert_eq!(s.max_bytes, max_bytes);
        assert_eq!(s.lines_written, presents + 2);
        assert_eq!(lines[0]["event"], "start");
        let end = lines.last().unwrap();
        assert_eq!(end["event"], "end");
        assert_eq!(end["emission"]["journal_truncated"], pushes - presents);
        assert_eq!(end["emission"]["presentations"], pushes);
        // Tout sauf la ligne `end` tient dans la borne.
        let end_len = text.lines().last().unwrap().len() as u64 + 1;
        assert!(s.bytes_written - end_len <= max_bytes);
        assert_eq!(s.bytes_written, text.len() as u64);
        drop(b);
        crate::runtime::emission::tests::cleanup(&path);
    }

    /// Une seule ancre UTC : la ligne `start` (`utc_ref`, `t_ns_ref`) et le bilan (`utc_start`)
    /// en dérivent tous deux ; en simulation (`utc_ref = None`), aucune heure n'est écrite.
    #[test]
    fn start_line_and_report_share_one_utc_anchor() {
        use crate::runtime::cadence::{Cadence, CadenceMode};
        use crate::runtime::emission::{EmissionSource, UtcAnchor};
        use std::time::{Duration, UNIX_EPOCH};
        let path = crate::runtime::emission::tests::sample_file("txlog-anchor", 20_000);
        let b = crate::runtime::emission::tests::broadcaster(&path, LaneSet::ALL);
        let session = b.session();
        let cadence = Cadence::for_refresh(120.0, CadenceMode::Normal).unwrap();
        let meta = EmissionMeta::for_session(
            session,
            120.0,
            EmissionSource::Materiel,
            crate::runtime::cadence::TxPlatform::PORTABLE,
        );
        let anchor = UtcAnchor {
            utc: UNIX_EPOCH + Duration::from_millis(1_796_205_600_250),
            t_ns: 7_000_000_000,
        };
        let start = StartLine::new(
            &meta,
            session,
            &cadence,
            LaneSet::ALL,
            "écran de test".into(),
            anchor.t_ns,
            Some(anchor.utc),
            1_000,
        );
        assert_eq!(start.t_ns_ref, 7_000_000_000);
        assert_eq!(start.utc_ref.as_deref(), Some("2026-12-02T10:00:00.250Z"));
        assert_eq!(start.source, "materiel");
        assert_eq!(start.journal_max_bytes, 1_000);
        let mut rec = EmissionRecorder::new(120.0, LaneSet::ALL);
        rec.anchor_utc(anchor);
        let mut b2 = crate::runtime::emission::tests::broadcaster(&path, LaneSet::ALL);
        let f = b2.step().unwrap();
        // Première présentation 1,5 s après l'ancre : utc_start = utc_ref + 1,5 s exactement.
        rec.on_present(anchor.t_ns + 1_500_000_000, PresentKind::New, false, &f);
        let e = rec.emission(&meta, 0);
        assert_eq!(e.utc_start.as_deref(), Some("2026-12-02T10:00:01.750Z"));
        let sim_meta = EmissionMeta::for_session(
            session,
            120.0,
            EmissionSource::Simulation,
            crate::runtime::cadence::TxPlatform::PORTABLE,
        );
        let sim = StartLine::new(
            &sim_meta,
            session,
            &cadence,
            LaneSet::ALL,
            "aucun".into(),
            anchor.t_ns,
            None,
            1_000,
        );
        assert_eq!(sim.utc_ref, None);
        assert_eq!(
            (sim.source.as_str(), sim.nature.as_str()),
            ("simulation", "simulation, sans écran")
        );
        drop((b, b2));
        crate::runtime::emission::tests::cleanup(&path);
    }
}
