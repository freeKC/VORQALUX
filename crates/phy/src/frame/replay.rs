//! Rejeu d'une séquence de PNG en niveaux de gris (classe C de RECHERCHE_V3 §10.1).
//!
//! Les fichiers `*.png` d'un dossier sont lus dans l'ordre lexicographique de leur chemin
//! (nommer `frame_000001.png`, … pour un ordre numérique). L'horodatage est **dérivé** d'une
//! cadence déclarée : `seq × période`, marqué [`TimestampOrigin::DeclaredCadence`] pour ne pas
//! être confondu avec une mesure. Toutes les métadonnées de capture (exposition, ISO, rolling
//! shutter, mise au point) sont inconnues : `None`.
//!
//! Seuls les PNG `Grayscale` 8 ou 16 bits sont acceptés ; les PNG couleur ou à palette sont
//! refusés plutôt que convertis silencieusement (la conversion couleur → luminance dépend de
//! l'espace colorimétrique, que le récepteur doit maîtriser). Les échantillons 16 bits sont
//! rendus en petit-boutiste, convention de [`super::FrameLease`].

use std::fs::File;
use std::io::BufReader;
use std::path::{Path, PathBuf};

use super::{
    ActualConfig, Capabilities, CaptureConfig, CodecKind, FrameError, FrameLease, FrameMeta,
    FrameRate, FrameSource, FrameTimestamp, SampleRange, Size, SourceKind, TimestampOrigin,
};

/// Paramètres de rejeu.
#[derive(Clone, Debug, PartialEq)]
pub struct ReplayConfig {
    /// Cadence déclarée, source des horodatages dérivés.
    pub frame_rate: FrameRate,
    /// Plage déclarée des échantillons ; `Full` par défaut car un PNG code 0..2^n−1 du noir au
    /// blanc. Mettre `Unknown` si les PNG viennent d'un décodage vidéo de plage incertaine.
    pub range: SampleRange,
    /// Recommencer au début après la dernière image (les `seq` continuent de croître).
    pub looping: bool,
    /// Côté maximal accepté, vérifié sur l'en-tête avant toute allocation.
    pub max_dimension: u32,
    /// Plafond mémoire du décodeur PNG.
    pub max_decode_bytes: usize,
}

impl ReplayConfig {
    /// Configuration par défaut à la cadence `frame_rate`.
    pub fn new(frame_rate: FrameRate) -> ReplayConfig {
        ReplayConfig {
            frame_rate,
            range: SampleRange::Full,
            looping: false,
            max_dimension: 16_384,
            max_decode_bytes: 256 * 1024 * 1024,
        }
    }
}

/// Source de rejeu PNG.
#[derive(Debug)]
pub struct ReplaySource {
    files: Vec<PathBuf>,
    config: ReplayConfig,
    size: Size,
    bit_depth: u8,
    next: usize,
    seq: u64,
    started: bool,
    buf: Vec<u8>,
}

struct Header {
    size: Size,
    bit_depth: u8,
}

fn decode_error(path: &Path, message: impl std::fmt::Display) -> FrameError {
    FrameError::Decode {
        path: path.display().to_string(),
        message: message.to_string(),
    }
}

fn open_reader(
    path: &Path,
    config: &ReplayConfig,
) -> Result<(png::Reader<BufReader<File>>, Header), FrameError> {
    let file = File::open(path)?;
    let mut decoder = png::Decoder::new(BufReader::new(file));
    decoder.set_limits(png::Limits {
        bytes: config.max_decode_bytes,
    });
    let reader = decoder.read_info().map_err(|e| decode_error(path, e))?;
    let info = reader.info();
    if info.color_type != png::ColorType::Grayscale {
        return Err(decode_error(
            path,
            format!(
                "type de couleur {:?} refusé (Grayscale attendu)",
                info.color_type
            ),
        ));
    }
    let bit_depth = match info.bit_depth {
        png::BitDepth::Eight => 8,
        png::BitDepth::Sixteen => 16,
        other => {
            return Err(decode_error(
                path,
                format!("profondeur {other:?} refusée (8 ou 16 bits)"),
            ))
        }
    };
    if info.width == 0
        || info.height == 0
        || info.width > config.max_dimension
        || info.height > config.max_dimension
    {
        return Err(decode_error(
            path,
            format!("dimensions {}x{} hors limites", info.width, info.height),
        ));
    }
    let size = Size {
        width: info.width,
        height: info.height,
    };
    Ok((reader, Header { size, bit_depth }))
}

impl ReplaySource {
    /// Ouvre le dossier `dir` ; lit l'en-tête de la première image pour connaître la taille.
    pub fn open(dir: &Path, config: ReplayConfig) -> Result<ReplaySource, FrameError> {
        let mut files = Vec::new();
        for entry in std::fs::read_dir(dir)? {
            let entry = entry?;
            let path = entry.path();
            let is_png = path
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("png"));
            if is_png && entry.file_type()?.is_file() {
                files.push(path);
            }
        }
        files.sort();
        let first = files.first().ok_or(FrameError::NoFrames)?;
        let (_, header) = open_reader(first, &config)?;
        Ok(ReplaySource {
            files,
            config,
            size: header.size,
            bit_depth: header.bit_depth,
            next: 0,
            seq: 0,
            started: false,
            buf: Vec::new(),
        })
    }

    /// Nombre de fichiers de la séquence.
    pub fn len(&self) -> usize {
        self.files.len()
    }

    /// Vrai si la séquence est vide (impossible après `open`, présent pour la cohérence).
    pub fn is_empty(&self) -> bool {
        self.files.is_empty()
    }

    /// Fichiers dans l'ordre de rejeu.
    pub fn files(&self) -> &[PathBuf] {
        &self.files
    }

    fn decode_into_buf(&mut self, path: &Path) -> Result<(), FrameError> {
        let (mut reader, header) = open_reader(path, &self.config)?;
        if header.size != self.size || header.bit_depth != self.bit_depth {
            return Err(FrameError::InconsistentSize {
                width: header.size.width,
                height: header.size.height,
                expected_w: self.size.width,
                expected_h: self.size.height,
            });
        }
        let len = reader.output_buffer_size().ok_or(FrameError::Overflow)?;
        self.buf.clear();
        self.buf.resize(len, 0);
        let out = reader
            .next_frame(&mut self.buf)
            .map_err(|e| decode_error(path, e))?;
        self.buf.truncate(out.buffer_size());
        if self.bit_depth == 16 {
            // png fournit du gros-boutiste ; le contrat FrameLease est petit-boutiste.
            for pair in self.buf.chunks_exact_mut(2) {
                pair.swap(0, 1);
            }
        }
        Ok(())
    }
}

impl FrameSource for ReplaySource {
    fn capabilities(&self) -> Capabilities {
        Capabilities {
            source_kind: SourceKind::Replay,
            sizes: vec![self.size],
            frame_rates: vec![self.config.frame_rate],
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
        if config.exposure_ns.is_some() || config.iso.is_some() || config.focus.is_some() {
            return Err(FrameError::Unsupported(
                "le rejeu n'a pas de contrôle d'exposition, d'ISO ni de mise au point".into(),
            ));
        }
        if config.size.is_some_and(|s| s != self.size) {
            return Err(FrameError::Unsupported(format!(
                "taille imposée par les fichiers : {}x{}",
                self.size.width, self.size.height
            )));
        }
        if config
            .frame_rate
            .is_some_and(|r| r != self.config.frame_rate)
        {
            return Err(FrameError::Unsupported(
                "cadence fixée par ReplayConfig".into(),
            ));
        }
        // Démarrer = rejouer depuis le début.
        self.next = 0;
        self.seq = 0;
        self.started = true;
        Ok(ActualConfig {
            size: self.size,
            frame_rate: Some(self.config.frame_rate),
            exposure_ns: None,
            iso: None,
            queue_depth: 1,
        })
    }

    fn next_frame(&mut self) -> Result<FrameLease<'_>, FrameError> {
        if !self.started {
            return Err(FrameError::NotStarted);
        }
        if self.next >= self.files.len() {
            if !self.config.looping {
                return Err(FrameError::EndOfStream);
            }
            self.next = 0;
        }
        // Un fichier illisible consomme quand même son créneau temporel : la séquence suivante
        // garde des horodatages cohérents avec la cadence déclarée.
        let path = self.files[self.next].clone();
        let seq = self.seq;
        self.next += 1;
        self.seq = self.seq.checked_add(1).ok_or(FrameError::Overflow)?;
        self.decode_into_buf(&path)?;
        let ns = self
            .config
            .frame_rate
            .timestamp_ns(seq)
            .ok_or(FrameError::Overflow)?;
        let bps = u32::from(self.bit_depth / 8);
        let mut meta =
            FrameMeta::packed8(seq, self.size.width, self.size.height, SourceKind::Replay);
        meta.timestamp = Some(FrameTimestamp {
            ns,
            origin: TimestampOrigin::DeclaredCadence,
        });
        meta.bit_depth = self.bit_depth;
        meta.pixel_stride = bps;
        meta.row_stride = self
            .size
            .width
            .checked_mul(bps)
            .ok_or(FrameError::Overflow)?;
        meta.range = self.config.range;
        meta.codec_hint = Some(CodecKind::Png);
        let this: &ReplaySource = self;
        FrameLease::new(meta, &this.buf)
    }

    fn stop(&mut self) {
        self.started = false;
        // Libère le tampon de décodage : une source arrêtée ne garde pas d'image en mémoire.
        self.buf = Vec::new();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::BufWriter;

    struct TempDir(PathBuf);

    impl TempDir {
        fn new(name: &str) -> TempDir {
            let p = std::env::temp_dir().join(format!("vq-phy-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&p);
            std::fs::create_dir_all(&p).unwrap();
            TempDir(p)
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn write_png(
        path: &Path,
        w: u32,
        h: u32,
        color: png::ColorType,
        depth: png::BitDepth,
        data: &[u8],
    ) {
        let file = File::create(path).unwrap();
        let mut enc = png::Encoder::new(BufWriter::new(file), w, h);
        enc.set_color(color);
        enc.set_depth(depth);
        let mut writer = enc.write_header().unwrap();
        writer.write_image_data(data).unwrap();
        writer.finish().unwrap();
    }

    fn gray(path: &Path, w: u32, h: u32, base: u8) {
        let data: Vec<u8> = (0..w * h).map(|i| base.wrapping_add(i as u8)).collect();
        write_png(
            path,
            w,
            h,
            png::ColorType::Grayscale,
            png::BitDepth::Eight,
            &data,
        );
    }

    #[test]
    fn replays_in_order_with_derived_timestamps() {
        let dir = TempDir::new("order");
        gray(&dir.0.join("f_002.png"), 5, 3, 20);
        gray(&dir.0.join("f_000.png"), 5, 3, 0);
        gray(&dir.0.join("f_001.PNG"), 5, 3, 10);
        std::fs::write(dir.0.join("notes.txt"), b"ignore").unwrap();
        let rate = FrameRate::new(30, 1).unwrap();
        let mut src = ReplaySource::open(&dir.0, ReplayConfig::new(rate)).unwrap();
        assert_eq!(src.len(), 3);
        assert!(matches!(src.next_frame(), Err(FrameError::NotStarted)));
        let actual = src.start(CaptureConfig::default()).unwrap();
        assert_eq!(
            actual.size,
            Size {
                width: 5,
                height: 3
            }
        );
        assert_eq!(actual.exposure_ns, None);
        for (i, base) in [0u8, 10, 20].iter().enumerate() {
            let lease = src.next_frame().unwrap();
            let m = lease.meta();
            assert_eq!(m.seq, i as u64);
            assert_eq!(
                m.timestamp,
                Some(FrameTimestamp {
                    ns: rate.timestamp_ns(i as u64).unwrap(),
                    origin: TimestampOrigin::DeclaredCadence
                })
            );
            assert_eq!(
                (m.width, m.height, m.row_stride, m.pixel_stride, m.bit_depth),
                (5, 3, 5, 1, 8)
            );
            // Métadonnées absentes : None, jamais 0.
            assert_eq!(m.exposure_ns, None);
            assert_eq!(m.readout_skew_ns, None);
            assert_eq!(m.frame_duration_ns, None);
            assert_eq!(m.iso, None);
            assert_eq!(m.lens_position, None);
            assert_eq!(m.clock_id, None);
            assert_eq!(m.source_kind, SourceKind::Replay);
            assert_eq!(m.codec_hint, Some(CodecKind::Png));
            assert_eq!(lease.sample(0, 0), Some(u16::from(*base)));
            assert_eq!(lease.sample(4, 2), Some(u16::from(base + 14)));
        }
        assert!(matches!(src.next_frame(), Err(FrameError::EndOfStream)));
        // Redémarrage = rejeu depuis le début.
        src.stop();
        src.start(CaptureConfig::default()).unwrap();
        assert_eq!(src.next_frame().unwrap().meta().seq, 0);
    }

    #[test]
    fn looping_keeps_seq_increasing() {
        let dir = TempDir::new("loop");
        gray(&dir.0.join("a.png"), 2, 2, 0);
        gray(&dir.0.join("b.png"), 2, 2, 100);
        let mut cfg = ReplayConfig::new(FrameRate::new(60, 1).unwrap());
        cfg.looping = true;
        let mut src = ReplaySource::open(&dir.0, cfg).unwrap();
        src.start(CaptureConfig::default()).unwrap();
        let mut seqs = Vec::new();
        for _ in 0..5 {
            let l = src.next_frame().unwrap();
            seqs.push((l.meta().seq, l.sample(0, 0).unwrap()));
        }
        assert_eq!(seqs, vec![(0, 0), (1, 100), (2, 0), (3, 100), (4, 0)]);
    }

    #[test]
    fn rejects_inconsistent_and_non_gray() {
        let dir = TempDir::new("bad");
        gray(&dir.0.join("0.png"), 4, 4, 0);
        gray(&dir.0.join("1.png"), 5, 4, 0);
        write_png(
            &dir.0.join("2.png"),
            4,
            4,
            png::ColorType::Rgb,
            png::BitDepth::Eight,
            &[0u8; 48],
        );
        std::fs::write(dir.0.join("3.png"), b"pas un png").unwrap();
        gray(&dir.0.join("4.png"), 4, 4, 7);
        let mut src =
            ReplaySource::open(&dir.0, ReplayConfig::new(FrameRate::new(10, 1).unwrap())).unwrap();
        src.start(CaptureConfig::default()).unwrap();
        assert!(src.next_frame().is_ok());
        assert!(matches!(
            src.next_frame(),
            Err(FrameError::InconsistentSize { width: 5, .. })
        ));
        assert!(matches!(src.next_frame(), Err(FrameError::Decode { .. })));
        assert!(matches!(src.next_frame(), Err(FrameError::Decode { .. })));
        // Le fichier valide suivant garde le créneau temporel de son rang.
        let l = src.next_frame().unwrap();
        assert_eq!(l.meta().seq, 4);
        assert_eq!(l.meta().timestamp_ns(), Some(400_000_000));
    }

    #[test]
    fn sixteen_bit_and_unsupported_controls() {
        let dir = TempDir::new("16");
        // 2 x 1 pixels 16 bits gros-boutistes : 0x0102, 0xfffe.
        write_png(
            &dir.0.join("x.png"),
            2,
            1,
            png::ColorType::Grayscale,
            png::BitDepth::Sixteen,
            &[1, 2, 0xff, 0xfe],
        );
        let mut src = ReplaySource::open(
            &dir.0,
            ReplayConfig::new(FrameRate::new(30000, 1001).unwrap()),
        )
        .unwrap();
        let cfg = CaptureConfig {
            exposure_ns: Some(1_000_000),
            ..Default::default()
        };
        assert!(matches!(src.start(cfg), Err(FrameError::Unsupported(_))));
        let cfg = CaptureConfig {
            size: Some(Size {
                width: 3,
                height: 1,
            }),
            ..Default::default()
        };
        assert!(matches!(src.start(cfg), Err(FrameError::Unsupported(_))));
        src.start(CaptureConfig::default()).unwrap();
        let l = src.next_frame().unwrap();
        assert_eq!(
            (
                l.meta().bit_depth,
                l.meta().pixel_stride,
                l.meta().row_stride
            ),
            (16, 2, 4)
        );
        assert_eq!(l.sample(0, 0), Some(0x0102));
        assert_eq!(l.sample(1, 0), Some(0xfffe));
    }

    #[test]
    fn empty_dir_and_size_limit() {
        let dir = TempDir::new("empty");
        assert!(matches!(
            ReplaySource::open(&dir.0, ReplayConfig::new(FrameRate::new(1, 1).unwrap())),
            Err(FrameError::NoFrames)
        ));
        gray(&dir.0.join("big.png"), 64, 2, 0);
        let mut cfg = ReplayConfig::new(FrameRate::new(1, 1).unwrap());
        cfg.max_dimension = 32;
        assert!(matches!(
            ReplaySource::open(&dir.0, cfg),
            Err(FrameError::Decode { .. })
        ));
    }
}
