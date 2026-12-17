//! Journal d'émission du profil rapide FF1 (`send --profile fast --txlog FICHIER.jsonl`, ADR
//! 0012 lot L5). Format `vorqalux-ff1-txlog-1`, une ligne JSON par enregistrement :
//!
//! * `{"type":"start", …}` : format, identification de l'émission (fichier, manifeste,
//!   étiquette, format FF1, code, tenue, ε, W, compteur initial), écran, ancre d'horloge ;
//! * `{"type":"first_present", …}` : première image remise à l'écran (VIDÉE sur disque dès son
//!   écriture, comme `lab-tx`, pour qu'un outil externe puisse attendre le début de
//!   l'émission avant de lancer la capture) ;
//! * `{"type":"state", …}` : une ligne par état RÉELLEMENT présenté, écrite quand il quitte
//!   l'écran ([`super::fast_present::StateRecord`] : compteur du bandeau, rang, instants,
//!   présentations et rafraîchissements tenus, prolongé ou non, durée de préparation) ;
//! * `{"type":"end", …}` : bilan final.
//!
//! Compatibilité avec `vqlab-txlog-1` (journal de `lab-tx`, `research/lab/docs/EMETTEUR.md` §7) : la
//! ligne `state` reprend les champs `seq`, `tour`, `hold`, `presents`, `underflow_presents`,
//! `missed_est`, `missed_at_boundary`, `refreshes_est`, `prolonged`, `prolonged_uncertain`,
//! `truncated`, `first_present`, `last_present`, `render_ms` et `upload_ms`, de même sens.
//! Écarts : `state` (numéro d'état de la condition) devient `counter` (compteur du bandeau) ;
//! pas de `cond` ; les instants sont en nanosecondes de l'horloge monotone (`t_first_ns`,
//! `t_last_ns`, `t_ready_ns`, base `QueryPerformanceCounter`) au lieu de ticks QPC
//! (`qpc_first`…) ; pas de lignes `present` (une par rafraîchissement) ni de statistiques DXGI
//! (wgpu ne les expose pas, même limite que le journal P0) ; champs propres à FF1 :
//! `window`, `lead_ms`, `prep_ms`, `symbols_ms`, composition des blocs, `sha256` (hors écran).
//!
//! L'écriture se fait sur un fil dédié : le fil de présentation sérialise la ligne (≈ 1 Ko,
//! 15 à 20 fois par seconde) puis la dépose sans attente dans une file bornée ; file pleine :
//! ligne perdue et comptée. Taille bornée (`--txlog-max-mb`) : au-delà, les lignes `state` sont
//! comptées (`truncated_lines`) au lieu d'être écrites ; `end` est toujours écrite.
//! Instrument local : aucun réseau.

use std::io::{self, BufWriter, Write};
use std::path::Path;
use std::sync::mpsc::{self, Receiver, SyncSender, TrySendError};
use std::thread::JoinHandle;

use serde::Serialize;

/// Identifiant de format.
pub const FF1_TXLOG_FORMAT: &str = "vorqalux-ff1-txlog-1";

/// Capacité de la file (lignes).
const CAPACITY: usize = 1024;

/// Bilan du journal.
#[derive(Debug, Clone, Default, Serialize, PartialEq, Eq)]
pub struct Ff1TxLogSummary {
    pub path: String,
    pub format: &'static str,
    pub lines_written: u64,
    pub bytes_written: u64,
    /// Lignes perdues (file pleine).
    pub dropped_lines: u64,
    /// Lignes non écrites faute de place (borne `max_bytes`).
    pub truncated_lines: u64,
    pub max_bytes: u64,
    pub error: Option<String>,
}

enum Msg {
    Line(String, bool),
    End(String),
}

#[derive(Default)]
struct WriterOut {
    lines: u64,
    bytes: u64,
    truncated: u64,
    error: Option<String>,
}

/// Journal ouvert.
pub struct Ff1TxLog {
    tx: Option<SyncSender<Msg>>,
    handle: Option<JoinHandle<WriterOut>>,
    dropped: u64,
    path: String,
    max_bytes: u64,
}

impl Ff1TxLog {
    /// Crée (ou écrase) le fichier, écrit et VIDE la ligne `start` avant de rendre la main.
    pub fn create<S: Serialize>(path: &Path, max_bytes: u64, start: &S) -> io::Result<Ff1TxLog> {
        let file = std::fs::File::create(path)?;
        Ff1TxLog::spawn(file, path.display().to_string(), max_bytes, start)
    }

    /// Journal sur un écrivain quelconque (tests).
    pub fn spawn<W: Write + Send + 'static, S: Serialize>(
        w: W,
        path: String,
        max_bytes: u64,
        start: &S,
    ) -> io::Result<Ff1TxLog> {
        let first = serde_json::to_string(start).map_err(io::Error::other)?;
        let mut w = BufWriter::with_capacity(1 << 16, w);
        w.write_all(first.as_bytes())?;
        w.write_all(b"\n")?;
        w.flush()?;
        let start_bytes = first.len() as u64 + 1;
        let (tx, rx) = mpsc::sync_channel::<Msg>(CAPACITY);
        let handle = std::thread::Builder::new()
            .name("vq-ff1-txlog".into())
            .spawn(move || write_loop(w, &rx, start_bytes, max_bytes))?;
        Ok(Ff1TxLog {
            tx: Some(tx),
            handle: Some(handle),
            dropped: 0,
            path,
            max_bytes,
        })
    }

    /// Dépose une ligne sans attendre ; `flush` : vider sur disque dès l'écriture.
    pub fn line<S: Serialize>(&mut self, v: &S, flush: bool) {
        let Some(tx) = &self.tx else { return };
        let Ok(s) = serde_json::to_string(v) else {
            self.dropped += 1;
            return;
        };
        match tx.try_send(Msg::Line(s, flush)) {
            Ok(()) => {}
            Err(TrySendError::Full(_)) | Err(TrySendError::Disconnected(_)) => self.dropped += 1,
        }
    }

    /// Écrit la ligne `end` (toujours, même au-delà de la borne) et ferme le journal.
    pub fn finish<S: Serialize>(mut self, end: &S) -> Ff1TxLogSummary {
        let mut out = WriterOut::default();
        if let Some(tx) = self.tx.take() {
            match serde_json::to_string(end) {
                // Envoi bloquant : la ligne de fin ne doit pas être perdue.
                Ok(s) => {
                    let _ = tx.send(Msg::End(s));
                }
                Err(e) => out.error = Some(e.to_string()),
            }
        }
        if let Some(h) = self.handle.take() {
            match h.join() {
                Ok(o) => {
                    out.lines = o.lines;
                    out.bytes = o.bytes;
                    out.truncated = o.truncated;
                    out.error = out.error.or(o.error);
                }
                Err(_) => out.error = Some("fil du journal interrompu".into()),
            }
        }
        Ff1TxLogSummary {
            path: self.path.clone(),
            format: FF1_TXLOG_FORMAT,
            lines_written: out.lines,
            bytes_written: out.bytes,
            dropped_lines: self.dropped,
            truncated_lines: out.truncated,
            max_bytes: self.max_bytes,
            error: out.error,
        }
    }
}

impl Drop for Ff1TxLog {
    fn drop(&mut self) {
        drop(self.tx.take());
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
    }
}

fn write_loop<W: Write>(
    mut w: BufWriter<W>,
    rx: &Receiver<Msg>,
    start_bytes: u64,
    max_bytes: u64,
) -> WriterOut {
    let mut o = WriterOut {
        lines: 1,
        bytes: start_bytes,
        ..WriterOut::default()
    };
    fn put<W: Write>(w: &mut BufWriter<W>, s: &str, o: &mut WriterOut) -> io::Result<()> {
        w.write_all(s.as_bytes())?;
        w.write_all(b"\n")?;
        o.lines += 1;
        o.bytes += s.len() as u64 + 1;
        Ok(())
    }
    for msg in rx {
        let r = match msg {
            Msg::Line(s, flush) => {
                if o.bytes + s.len() as u64 + 1 > max_bytes {
                    o.truncated += 1;
                    Ok(())
                } else {
                    put(&mut w, &s, &mut o).and_then(|()| if flush { w.flush() } else { Ok(()) })
                }
            }
            Msg::End(s) => put(&mut w, &s, &mut o),
        };
        if let Err(e) = r {
            o.error.get_or_insert(e.to_string());
        }
    }
    if let Err(e) = w.flush() {
        o.error.get_or_insert(e.to_string());
    }
    o
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    #[derive(Clone, Default)]
    struct Shared(Arc<Mutex<Vec<u8>>>);
    impl Write for Shared {
        fn write(&mut self, b: &[u8]) -> io::Result<usize> {
            self.0.lock().unwrap().extend_from_slice(b);
            Ok(b.len())
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn start_is_written_immediately_and_end_always() {
        let buf = Shared::default();
        let start = serde_json::json!({"type": "start", "format": FF1_TXLOG_FORMAT});
        let mut log = Ff1TxLog::spawn(buf.clone(), "mem".into(), 400, &start).unwrap();
        // Ligne `start` visible avant toute autre écriture.
        let text = String::from_utf8(buf.0.lock().unwrap().clone()).unwrap();
        assert!(
            text.contains("\"type\":\"start\"") && text.ends_with('\n'),
            "{text}"
        );
        for i in 0..20 {
            log.line(
                &serde_json::json!({"type": "state", "seq": i, "pad": "x".repeat(40)}),
                false,
            );
        }
        let s = log.finish(&serde_json::json!({"type": "end"}));
        let text = String::from_utf8(buf.0.lock().unwrap().clone()).unwrap();
        let lines: Vec<serde_json::Value> = text
            .lines()
            .map(|l| serde_json::from_str(l).unwrap())
            .collect();
        assert_eq!(lines.first().unwrap()["type"], "start");
        assert_eq!(lines.last().unwrap()["type"], "end");
        let states = lines.iter().filter(|l| l["type"] == "state").count() as u64;
        assert!(states > 0 && states < 20, "{states}");
        assert_eq!(s.truncated_lines, 20 - states);
        assert_eq!(s.lines_written, states + 2);
        assert_eq!(s.bytes_written, text.len() as u64);
        assert_eq!(s.dropped_lines, 0);
        assert!(s.error.is_none());
    }
}
