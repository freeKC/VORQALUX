//! Jeu `vqlab-capture-1` présenté comme une [`FrameSource`] (politique tolérante de
//! [`CaptureReader`]) : une ligne illisible ou un `luma_offset` aberrant sont sautés et comptés,
//! un jeu tronqué finit proprement ([`FrameError::EndOfStream`]).
//!
//! Métadonnées : `seq` = champ `index` du jeu (il saute en cas de perte) ; horodatage = champ
//! `sensor_timestamp_ns` (horloge du capteur qui a enregistré, [`TimestampOrigin::SourceMonotonic`])
//! s'il est connu et positif, sinon `None` (aucun horodatage n'est inventé) ; pose, durée d'image,
//! obturateur déroulant, ISO et mise au point repris tels quels s'ils sont connus ; plan Y 8 bits
//! compact, plage inconnue, aucun codec. Les images perdues annoncées par le jeu
//! (`dropped_before`), absentes de [`FrameMeta`], se lisent par [`CaptureSource::last_record`].

use std::path::{Path, PathBuf};

use vq_frame::{
    ActualConfig, Capabilities, CaptureConfig, CodecKind, FrameError, FrameLease, FrameMeta,
    FrameRate, FrameSource, FrameTimestamp, Size, SourceKind, TimestampOrigin,
};

use crate::capture::{CaptureMeta, CaptureReader, FrameIssue, FrameRecord, ReplayError};

/// Source de rejeu d'un jeu `vqlab-capture-1`.
#[derive(Debug)]
pub struct CaptureSource {
    dir: PathBuf,
    reader: CaptureReader,
    buf: Vec<u8>,
    started: bool,
    consumed: bool,
    ended: bool,
    skipped_planes: u64,
    last: Option<FrameRecord>,
}

fn frame_error(dir: &Path, e: ReplayError) -> FrameError {
    match e {
        ReplayError::Io { source, .. } => FrameError::Io(source),
        other => FrameError::Decode {
            path: dir.display().to_string(),
            message: other.to_string(),
        },
    }
}

impl CaptureSource {
    /// Ouvre le jeu `dir` (mêmes contrôles et messages que [`CaptureReader::open`]).
    pub fn open(dir: &Path) -> Result<CaptureSource, ReplayError> {
        Ok(CaptureSource {
            dir: dir.to_path_buf(),
            reader: CaptureReader::open(dir)?,
            buf: Vec::new(),
            started: false,
            consumed: false,
            ended: false,
            skipped_planes: 0,
            last: None,
        })
    }

    /// Métadonnées du jeu.
    pub fn meta(&self) -> &CaptureMeta {
        &self.reader.meta
    }

    /// Lignes illisibles sautées depuis le dernier démarrage.
    pub fn bad_lines(&self) -> u64 {
        self.reader.bad_lines
    }

    /// Images sautées pour un `luma_offset` aberrant depuis le dernier démarrage.
    pub fn skipped_planes(&self) -> u64 {
        self.skipped_planes
    }

    /// Ligne de la dernière image rendue (champs absents de [`FrameMeta`] : `dropped_before`,
    /// rang, horodatage signé).
    pub fn last_record(&self) -> Option<&FrameRecord> {
        self.last.as_ref()
    }

    fn size(&self) -> Size {
        Size {
            width: self.reader.meta.width as u32,
            height: self.reader.meta.height as u32,
        }
    }

    /// Cadence visée du jeu au millième (`fps_target`), si elle est plausible.
    fn frame_rate(&self) -> Option<FrameRate> {
        let fps = self.reader.meta.fps_target?;
        if !(fps.is_finite() && fps > 0.0 && fps <= 10_000.0) {
            return None;
        }
        FrameRate::new(((fps * 1000.0).round() as u32).max(1), 1000)
    }

    fn meta_of(&self, rec: &FrameRecord) -> FrameMeta {
        let size = self.size();
        let mut m = FrameMeta::packed8(rec.index, size.width, size.height, SourceKind::Replay);
        m.timestamp = rec
            .sensor_timestamp_ns
            .and_then(|t| u64::try_from(t).ok())
            .map(|ns| FrameTimestamp {
                ns,
                origin: TimestampOrigin::SourceMonotonic,
            });
        let positive = |v: Option<i64>| v.and_then(|x| u64::try_from(x).ok());
        m.exposure_ns = positive(rec.exposure_ns);
        m.readout_skew_ns = positive(rec.rolling_shutter_skew_ns);
        m.frame_duration_ns = positive(rec.frame_duration_ns);
        m.iso = rec.iso.and_then(|x| u32::try_from(x).ok());
        m.lens_position = rec.focus_distance.map(|f| f as f32);
        m.codec_hint = Some(CodecKind::Raw);
        m
    }
}

impl FrameSource for CaptureSource {
    fn capabilities(&self) -> Capabilities {
        Capabilities {
            source_kind: SourceKind::Replay,
            sizes: vec![self.size()],
            frame_rates: self.frame_rate().into_iter().collect(),
            exposure_range_ns: None,
            iso_range: None,
            manual_focus: false,
            measured_timestamps: true,
            reports_exposure: true,
            reports_readout_skew: true,
            max_queue_depth: 1,
        }
    }

    fn start(&mut self, config: CaptureConfig) -> Result<ActualConfig, FrameError> {
        if config.exposure_ns.is_some() || config.iso.is_some() || config.focus.is_some() {
            return Err(FrameError::Unsupported(
                "le rejeu n'a pas de contrôle d'exposition, d'ISO ni de mise au point".into(),
            ));
        }
        let size = self.size();
        if config.size.is_some_and(|s| s != size) {
            return Err(FrameError::Unsupported(format!(
                "taille imposée par le jeu : {}x{}",
                size.width, size.height
            )));
        }
        if config.frame_rate.is_some() {
            return Err(FrameError::Unsupported(
                "cadence fixée par les horodatages du jeu".into(),
            ));
        }
        // Démarrer = rejouer depuis le début (le lecteur est en flux : on le rouvre).
        if self.consumed {
            self.reader = CaptureReader::open(&self.dir).map_err(|e| frame_error(&self.dir, e))?;
            self.consumed = false;
        }
        self.ended = false;
        self.skipped_planes = 0;
        self.last = None;
        self.started = true;
        Ok(ActualConfig {
            size,
            frame_rate: self.frame_rate(),
            exposure_ns: None,
            iso: None,
            queue_depth: 1,
        })
    }

    fn next_frame(&mut self) -> Result<FrameLease<'_>, FrameError> {
        if !self.started {
            return Err(FrameError::NotStarted);
        }
        loop {
            if self.ended {
                return Err(FrameError::EndOfStream);
            }
            self.consumed = true;
            let rec = match self.reader.next_record() {
                Err(e) => return Err(frame_error(&self.dir, e)),
                Ok(None) => {
                    self.ended = true;
                    continue;
                }
                // Ligne illisible : comptée par le lecteur, sautée.
                Ok(Some(Err(_))) => continue,
                Ok(Some(Ok(rec))) => rec,
            };
            match self.reader.read_luma(&rec, &mut self.buf) {
                Ok(()) => {
                    let meta = self.meta_of(&rec);
                    self.last = Some(rec);
                    let this: &CaptureSource = self;
                    return FrameLease::new(meta, &this.buf);
                }
                Err(FrameIssue::BadOffset { .. }) => self.skipped_planes += 1,
                Err(_) => self.ended = true,
            }
        }
    }

    fn stop(&mut self) {
        self.started = false;
        // Une source arrêtée ne garde pas d'image en mémoire.
        self.buf = Vec::new();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::capture::tests::tmp;
    use crate::capture::{CaptureWriter, FrameFields};

    #[test]
    fn replays_planes_and_metadata_skips_damage_and_restarts() {
        let d = tmp("source");
        let mut w = CaptureWriter::create(&d, 4, 2).unwrap();
        for k in 0..4u8 {
            let img = [k; 8];
            let f = FrameFields {
                sensor_timestamp_ns: (k != 2).then_some(1_000 + i64::from(k)),
                exposure_ns: Some(500),
                dropped_before: u64::from(k),
                ..FrameFields::default()
            };
            w.push(&f, |y| &img[y * 4..y * 4 + 4]).unwrap();
        }
        w.finish(30.0, "test").unwrap();
        // Ligne illisible (rang 2) et plan aberrant (rang 3, sauté) insérés, puis une ligne
        // au-delà de luma.raw à sa position séquentielle (fin propre).
        let text = std::fs::read_to_string(d.join("frames.jsonl")).unwrap();
        let l: Vec<&str> = text.lines().collect();
        let lines = [
            l[0],
            l[1],
            "pas du json",
            "{\"index\":3,\"luma_offset\":999999}",
            l[2],
            l[3],
            "{\"index\":9}",
        ];
        std::fs::write(d.join("frames.jsonl"), lines.join("\n") + "\n").unwrap();
        let mut s = CaptureSource::open(&d).unwrap();
        assert!(matches!(s.next_frame(), Err(FrameError::NotStarted)));
        assert!(s
            .start(CaptureConfig {
                iso: Some(100),
                ..CaptureConfig::default()
            })
            .is_err());
        let caps = s.capabilities();
        assert_eq!(
            caps.sizes,
            vec![Size {
                width: 4,
                height: 2
            }]
        );
        assert_eq!(
            caps.frame_rates,
            vec![FrameRate::new(30_000, 1000).unwrap()]
        );
        for pass in 0..2 {
            s.start(CaptureConfig::default()).unwrap();
            let mut seen = Vec::new();
            loop {
                let m = match s.next_frame() {
                    Ok(lease) => {
                        let m = lease.meta().clone();
                        assert!(lease.plane().iter().all(|&b| u64::from(b) == m.seq));
                        m
                    }
                    Err(FrameError::EndOfStream) => break,
                    Err(e) => panic!("{e}"),
                };
                seen.push((m.seq, m.timestamp.map(|t| t.ns), m.exposure_ns));
                let last = s.last_record().unwrap();
                assert_eq!(last.dropped_before, Some(last.index), "passe {pass}");
            }
            assert_eq!(
                seen,
                vec![
                    (0, Some(1000), Some(500)),
                    (1, Some(1001), Some(500)),
                    (2, None, Some(500)),
                    (3, Some(1003), Some(500)),
                ]
            );
            assert_eq!((s.bad_lines(), s.skipped_planes()), (1, 1));
            assert!(matches!(s.next_frame(), Err(FrameError::EndOfStream)));
        }
        s.stop();
        assert!(matches!(s.next_frame(), Err(FrameError::NotStarted)));
        std::fs::remove_dir_all(&d).unwrap();
    }
}
