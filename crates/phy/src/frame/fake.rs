//! Source factice pour les tests : rejoue des images détenues, sans aucun matériel.
//!
//! Réservée aux tests (RECHERCHE_V3 §10.2) : elle ne doit jamais servir à injecter une
//! progression artificielle dans un chemin produit.

use std::cell::Cell;

use super::{
    ActualConfig, Capabilities, CaptureConfig, FrameError, FrameLease, FrameSource, OwnedFrame,
    Size, SourceKind,
};

/// Source qui distribue une liste d'images validées, puis `EndOfStream`.
#[derive(Debug)]
pub struct FakeSource {
    frames: Vec<OwnedFrame>,
    next: usize,
    started: bool,
    released: Cell<u64>,
}

impl FakeSource {
    /// Source sur `frames` (déjà validées par [`OwnedFrame::new`]).
    pub fn new(frames: Vec<OwnedFrame>) -> FakeSource {
        FakeSource {
            frames,
            next: 0,
            started: false,
            released: Cell::new(0),
        }
    }

    /// Nombre de baux rendus (détruits) depuis la création.
    pub fn released(&self) -> u64 {
        self.released.get()
    }
}

impl FrameSource for FakeSource {
    fn capabilities(&self) -> Capabilities {
        Capabilities {
            source_kind: SourceKind::Synthetic,
            sizes: self
                .frames
                .first()
                .map(|f| {
                    vec![Size {
                        width: f.meta().width,
                        height: f.meta().height,
                    }]
                })
                .unwrap_or_default(),
            frame_rates: Vec::new(),
            exposure_range_ns: None,
            iso_range: None,
            manual_focus: false,
            measured_timestamps: false,
            reports_exposure: false,
            reports_readout_skew: false,
            max_queue_depth: 1,
        }
    }

    fn start(&mut self, config: CaptureConfig) -> Result<ActualConfig, FrameError> {
        if config.exposure_ns.is_some()
            || config.iso.is_some()
            || config.focus.is_some()
            || config.frame_rate.is_some()
        {
            return Err(FrameError::Unsupported(
                "FakeSource n'a aucun contrôle de capture".into(),
            ));
        }
        let first = self.frames.first().ok_or(FrameError::NoFrames)?;
        let size = Size {
            width: first.meta().width,
            height: first.meta().height,
        };
        if config.size.is_some_and(|s| s != size) {
            return Err(FrameError::Unsupported(
                "taille imposée par les images fournies".into(),
            ));
        }
        self.next = 0;
        self.started = true;
        Ok(ActualConfig {
            size,
            frame_rate: None,
            exposure_ns: None,
            iso: None,
            queue_depth: 1,
        })
    }

    fn next_frame(&mut self) -> Result<FrameLease<'_>, FrameError> {
        if !self.started {
            return Err(FrameError::NotStarted);
        }
        let index = self.next;
        if index >= self.frames.len() {
            return Err(FrameError::EndOfStream);
        }
        // On avance avant d'emprunter : le bail tient ensuite `self` en lecture seule, et le
        // compteur de libérations vit dans une `Cell` pour être incrémenté depuis le rappel.
        self.next = index + 1;
        let this: &FakeSource = self;
        let frame = &this.frames[index];
        let released = &this.released;
        FrameLease::with_release(frame.meta().clone(), frame.data(), move || {
            released.set(released.get() + 1)
        })
    }

    fn stop(&mut self) {
        self.started = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frame::{FrameMeta, FrameTimestamp, TimestampOrigin};

    fn frame(seq: u64, value: u8) -> OwnedFrame {
        let mut meta = FrameMeta::packed8(seq, 3, 2, SourceKind::Synthetic);
        meta.row_stride = 4; // une colonne de bourrage
        if seq == 1 {
            meta.timestamp = Some(FrameTimestamp {
                ns: 1234,
                origin: TimestampOrigin::SourceMonotonic,
            });
            meta.exposure_ns = Some(8_333_333);
        }
        OwnedFrame::new(meta, vec![value; 7]).unwrap()
    }

    #[test]
    fn leases_are_released_and_sequence_ends() {
        let mut src = FakeSource::new(vec![frame(0, 10), frame(1, 20)]);
        assert!(matches!(src.next_frame(), Err(FrameError::NotStarted)));
        let cfg = CaptureConfig {
            iso: Some(100),
            ..Default::default()
        };
        assert!(matches!(src.start(cfg), Err(FrameError::Unsupported(_))));
        let actual = src.start(CaptureConfig::default()).unwrap();
        assert_eq!(
            actual.size,
            Size {
                width: 3,
                height: 2
            }
        );
        assert_eq!(actual.frame_rate, None);
        {
            let l = src.next_frame().unwrap();
            assert_eq!(l.sample(2, 1), Some(10));
            // Métadonnées absentes : None.
            assert_eq!(l.meta().timestamp, None);
            assert_eq!(l.meta().exposure_ns, None);
        }
        assert_eq!(src.released(), 1);
        {
            let l = src.next_frame().unwrap();
            assert_eq!(l.meta().timestamp_ns(), Some(1234));
            assert_eq!(l.meta().exposure_ns, Some(8_333_333));
            let owned = l.to_owned_frame();
            assert_eq!(owned.data(), &[20u8; 7]);
        }
        assert_eq!(src.released(), 2);
        assert!(matches!(src.next_frame(), Err(FrameError::EndOfStream)));
    }

    #[test]
    fn owned_frame_validates() {
        let meta = FrameMeta::packed8(0, 4, 4, SourceKind::Synthetic);
        assert!(OwnedFrame::new(meta.clone(), vec![0; 15]).is_err());
        assert!(OwnedFrame::new(meta, vec![0; 16]).is_ok());
        let mut empty = FakeSource::new(Vec::new());
        assert!(matches!(
            empty.start(CaptureConfig::default()),
            Err(FrameError::NoFrames)
        ));
        assert!(empty.capabilities().sizes.is_empty());
    }
}
