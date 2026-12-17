//! Écritures disque hors du fil de capture : enregistrement d'un jeu `vqlab-capture-1`
//! (`--record`) et journal par image (`--journal`).
//!
//! Le fil de capture ne fait jamais d'E/S disque ni d'attente (règle du téléphone,
//! `SDK_ARCHITECTURE.md` § 9.1) : il confie chaque message à un fil d'écriture par une file
//! bornée, sans bloquer ; file pleine, l'image n'est pas enregistrée, elle est comptée, et ses
//! pertes s'ajoutent au `dropped_before` de la prochaine image enregistrée (cause « outil »).
//!
//! Jeu écrit (`research/lab/docs/FORMAT.md` § 7, relisible par `vorqalux-lab fast-decode --capture`) :
//! `frames.jsonl` (les dix champs du contrat, `sensor_timestamp_ns` = horodatage RETENU ou
//! `null`, jamais l'arrivée), `luma.raw` (plans Y compacts), `frames_webcam.jsonl` (hors contrat :
//! horodatage brut de la source, temps d'échantillon, arrivée, trous signalés, pertes par cause)
//! et `meta.json` en dernier (fichier temporaire puis renommage : sans lui, le jeu est incomplet).

use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{sync_channel, Receiver, SyncSender, TrySendError};
use std::thread::JoinHandle;

/// Profondeur de la file vers le fil d'écriture (images ou lignes).
const QUEUE: usize = 16;

/// Champs d'une image enregistrée.
#[derive(Debug, Clone, Copy, Default)]
pub struct RecordFields {
    /// Horodatage retenu (passé à la session) ou `None`.
    pub ts_ns: Option<i64>,
    /// Horodatage brut de la source.
    pub raw_ts_ns: Option<i64>,
    /// Temps d'échantillon de la plateforme.
    pub sample_time_ns: Option<i64>,
    /// Arrivée (ns, horloge monotone de l'hôte).
    pub arrival_ns: i64,
    /// Images perdues avant celle-ci du fait de la source (signalées ou déduites).
    pub dropped_source: u64,
    /// Trous signalés par la plateforme avant celle-ci.
    pub signalled_gaps: u64,
    /// Rang de l'image dans la capture (toutes images reçues).
    pub capture_rank: u64,
}

enum Msg {
    Frame(Vec<u8>, RecordFields, u64),
    Journal(String),
}

/// Bilan du fil d'écriture.
#[derive(Debug, Default)]
pub struct DiskReport {
    /// Images enregistrées.
    pub recorded: u64,
    /// Lignes de journal écrites.
    pub journal_lines: u64,
    /// Dossier du jeu enregistré.
    pub record_dir: Option<PathBuf>,
}

/// Fil d'écriture et sa file.
pub struct DiskWriter {
    tx: Option<SyncSender<Msg>>,
    handle: Option<JoinHandle<Result<DiskReport, String>>>,
    record: bool,
    /// Images non enregistrées, file pleine (cause « outil »).
    pub record_dropped: u64,
    pending_drop: u64,
    /// Lignes de journal non écrites, file pleine.
    pub journal_dropped: u64,
}

struct RecordFiles {
    dir: PathBuf,
    frames: BufWriter<File>,
    luma: BufWriter<File>,
    webcam: BufWriter<File>,
    count: u64,
    plane: u64,
}

fn create(p: &Path) -> Result<BufWriter<File>, String> {
    File::create(p)
        .map(|f| BufWriter::with_capacity(1 << 20, f))
        .map_err(|e| format!("{} : {e}", p.display()))
}

impl RecordFiles {
    fn open(dir: &Path, width: u32, height: u32) -> Result<RecordFiles, String> {
        if std::fs::read_dir(dir).is_ok_and(|mut d| d.next().is_some()) {
            return Err(format!(
                "--record {} : dossier non vide (jamais d'écrasement)",
                dir.display()
            ));
        }
        std::fs::create_dir_all(dir).map_err(|e| format!("{} : {e}", dir.display()))?;
        Ok(RecordFiles {
            dir: dir.to_path_buf(),
            frames: create(&dir.join("frames.jsonl"))?,
            luma: create(&dir.join("luma.raw"))?,
            webcam: create(&dir.join("frames_webcam.jsonl"))?,
            count: 0,
            plane: u64::from(width) * u64::from(height),
        })
    }

    fn push(&mut self, luma: &[u8], f: &RecordFields, tool_dropped: u64) -> Result<(), String> {
        let e = |x: std::io::Error| format!("enregistrement : {x}");
        self.luma.write_all(luma).map_err(e)?;
        let dropped = f.dropped_source + tool_dropped;
        let line = serde_json::json!({
            "index": self.count,
            "sensor_timestamp_ns": f.ts_ns,
            "exposure_ns": null,
            "iso": null,
            "frame_duration_ns": null,
            "rolling_shutter_skew_ns": null,
            "focus_distance": null,
            "luma_offset": self.count * self.plane,
            "chroma_offset": null,
            "dropped_before": dropped,
        });
        writeln!(self.frames, "{line}").map_err(e)?;
        let extra = serde_json::json!({
            "index": self.count,
            "capture_rank": f.capture_rank,
            "source_ts_ns": f.raw_ts_ns,
            "sample_time_ns": f.sample_time_ns,
            "arrival_ns": f.arrival_ns,
            "signalled_gaps": f.signalled_gaps,
            "dropped_source": f.dropped_source,
            "dropped_tool": tool_dropped,
        });
        writeln!(self.webcam, "{extra}").map_err(e)?;
        self.count += 1;
        Ok(())
    }

    fn finish(mut self, meta: &serde_json::Value) -> Result<PathBuf, String> {
        let e = |x: std::io::Error| format!("enregistrement : {x}");
        self.frames.flush().map_err(e)?;
        self.luma.flush().map_err(e)?;
        self.webcam.flush().map_err(e)?;
        let mut meta = meta.clone();
        if let Some(o) = meta.as_object_mut() {
            o.insert("frame_count".into(), self.count.into());
        }
        let tmp = self.dir.join("meta.json.tmp");
        let txt = serde_json::to_string_pretty(&meta).map_err(|x| x.to_string())?;
        std::fs::write(&tmp, txt).map_err(e)?;
        std::fs::rename(&tmp, self.dir.join("meta.json")).map_err(e)?;
        Ok(self.dir)
    }
}

impl DiskWriter {
    /// Démarre le fil d'écriture. `record` : dossier du jeu (absent ou vide) et dimensions ;
    /// `journal` : fichier JSONL du journal par image ; `meta` : `meta.json` du jeu, écrit à la
    /// fin (complété par `frame_count`). Rien à écrire : aucun fil.
    pub fn start(
        record: Option<(&Path, u32, u32)>,
        journal: Option<&Path>,
        meta: serde_json::Value,
    ) -> Result<DiskWriter, String> {
        let mut rec = match record {
            Some((d, w, h)) => Some(RecordFiles::open(d, w, h)?),
            None => None,
        };
        let mut jw = match journal {
            Some(p) => Some(create(p)?),
            None => None,
        };
        let has_record = rec.is_some();
        if rec.is_none() && jw.is_none() {
            return Ok(DiskWriter {
                tx: None,
                handle: None,
                record: false,
                record_dropped: 0,
                pending_drop: 0,
                journal_dropped: 0,
            });
        }
        let (tx, rx): (SyncSender<Msg>, Receiver<Msg>) = sync_channel(QUEUE);
        let handle = std::thread::Builder::new()
            .name("vq-webcam-disque".into())
            .spawn(move || {
                let mut rep = DiskReport::default();
                for m in rx {
                    match m {
                        Msg::Frame(luma, f, tool) => {
                            if let Some(r) = rec.as_mut() {
                                r.push(&luma, &f, tool)?;
                                rep.recorded += 1;
                            }
                        }
                        Msg::Journal(l) => {
                            if let Some(j) = jw.as_mut() {
                                writeln!(j, "{l}").map_err(|e| format!("journal : {e}"))?;
                                rep.journal_lines += 1;
                            }
                        }
                    }
                }
                if let Some(j) = jw.as_mut() {
                    j.flush().map_err(|e| format!("journal : {e}"))?;
                }
                if let Some(r) = rec {
                    rep.record_dir = Some(r.finish(&meta)?);
                }
                Ok(rep)
            })
            .map_err(|e| format!("fil d'écriture : {e}"))?;
        Ok(DiskWriter {
            tx: Some(tx),
            handle: Some(handle),
            record: has_record,
            record_dropped: 0,
            pending_drop: 0,
            journal_dropped: 0,
        })
    }

    /// Vrai si un jeu est enregistré.
    pub fn records(&self) -> bool {
        self.record
    }

    /// Confie une image à l'enregistrement (copie du plan) ; ne bloque jamais.
    pub fn record(&mut self, luma: &[u8], f: RecordFields) {
        if !self.record {
            return;
        }
        let Some(tx) = &self.tx else { return };
        match tx.try_send(Msg::Frame(luma.to_vec(), f, self.pending_drop)) {
            Ok(()) => self.pending_drop = 0,
            Err(TrySendError::Full(_)) | Err(TrySendError::Disconnected(_)) => {
                self.record_dropped += 1;
                // L'image manquante est une perte pour le jeu : elle et ses propres pertes
                // s'ajoutent à la prochaine image enregistrée.
                self.pending_drop += 1 + f.dropped_source;
            }
        }
    }

    /// Confie une ligne au journal ; ne bloque jamais.
    pub fn journal(&mut self, line: String) {
        let Some(tx) = &self.tx else { return };
        if tx.try_send(Msg::Journal(line)).is_err() {
            self.journal_dropped += 1;
        }
    }

    /// Ferme la file, attend la fin des écritures (`meta.json` en dernier).
    pub fn finish(mut self) -> Result<DiskReport, String> {
        drop(self.tx.take());
        match self.handle.take() {
            Some(h) => h
                .join()
                .map_err(|_| "fil d'écriture : panique".to_string())?,
            None => Ok(DiskReport::default()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::tests::tmp;
    use crate::sim::SimSource;
    use crate::source::FrameSource;
    use std::sync::atomic::AtomicBool;

    #[test]
    fn a_recorded_set_is_read_back_with_its_timestamps_and_losses() {
        let d = tmp("record");
        let mut w = DiskWriter::start(
            Some((&d, 3, 2)),
            None,
            serde_json::json!({"format": "vqlab-capture-1", "width": 3, "height": 2,
                               "chroma": false, "fps_target": 30}),
        )
        .unwrap();
        for k in 0..4u8 {
            w.record(
                &[k; 6],
                RecordFields {
                    ts_ns: (k != 1).then_some(i64::from(k) * 1000),
                    dropped_source: u64::from(k == 3) * 2,
                    capture_rank: u64::from(k),
                    ..RecordFields::default()
                },
            );
        }
        let rep = w.finish().unwrap();
        assert_eq!(rep.recorded, 4);
        let mut s = SimSource::open(&d, None).unwrap();
        let stop = AtomicBool::new(false);
        let mut buf = Vec::new();
        let mut got = Vec::new();
        while let Some(m) = s.next_frame(&mut buf, &stop).unwrap() {
            got.push((m.source_ts_ns, m.declared_dropped, buf[0]));
        }
        assert_eq!(
            got,
            vec![
                (Some(0), Some(0), 0),
                (None, Some(0), 1),
                (Some(2000), Some(0), 2),
                (Some(3000), Some(2), 3)
            ]
        );
        // Jamais d'écrasement.
        assert!(DiskWriter::start(Some((&d, 3, 2)), None, serde_json::json!({})).is_err());
        let _ = std::fs::remove_dir_all(&d);
    }
}
