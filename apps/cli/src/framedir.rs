//! Lecture d'un dossier d'images pour `decode-frames` et `analyze-frames` : soit des PNG
//! (`export-frames`, lus par `ReplaySource`), soit un enregistrement de l'enregistreur
//! d'images du récepteur Android (`crates/ffi/src/session/framedump.rs`) : PGM binaires `P5`
//! 8 bits et index `frames.jsonl` (une ligne par image : fichier, `frame_seq`, horodatage
//! capteur, pose, ISO, rotation, résultat de la démodulation sur le téléphone).
//!
//! Choix du format : `frames.jsonl` présent, ou des `*.pgm` sans aucun `*.png` → PGM ; sinon
//! PNG. Toutes les images sont rendues en plan 8 bits compact (`width × height` octets), avec
//! des métadonnées `FrameMeta` équivalentes à celles que construit le cœur natif Android
//! (`FrameInput::to_meta`) : horodatage capteur s'il est connu (sinon dérivé d'une cadence
//! DÉCLARÉE, ce qui est signalé), rotation, pose, ISO, durée d'image, aucun recadrage.
//!
//! Le contenu du dossier est une entrée externe : noms de fichiers de l'index limités à un nom
//! simple (aucun chemin), taille de l'index, dimensions et longueur des PGM vérifiées avant
//! toute allocation, aucune panique sur une donnée malformée.

use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use vq_phy::frame::{
    CaptureConfig, CodecKind, FrameError, FrameMeta, FrameRate, FrameSource, FrameTimestamp,
    ReplayConfig, ReplaySource, SampleRange, SourceKind, TimestampOrigin,
};

use crate::common::{CliError, IoCtx};

/// Nom de l'index écrit par l'enregistreur d'images du récepteur.
pub const DUMP_INDEX: &str = "frames.jsonl";
/// Côté maximal accepté d'une image (même borne que le cœur natif Android).
pub const MAX_DIMENSION: u32 = 16_384;
/// Taille maximale de l'index `frames.jsonl` (une ligne fait moins de 1 Kio, 10 000 images au
/// plus par enregistrement).
pub const MAX_INDEX_BYTES: u64 = 64 << 20;
/// Taille maximale d'une ligne de l'index.
const MAX_LINE_BYTES: usize = 64 << 10;

/// Format des images du dossier.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum FrameFormat {
    Png,
    Pgm,
}

impl FrameFormat {
    pub fn name(self) -> &'static str {
        match self {
            FrameFormat::Png => "png",
            FrameFormat::Pgm => "pgm",
        }
    }
}

/// Résultat de la démodulation sur le téléphone, tel qu'écrit dans `frames.jsonl`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct DumpDemod {
    #[serde(default)]
    pub status: Option<String>,
    #[serde(default)]
    pub markers_found: Option<u32>,
    #[serde(default)]
    pub markers_mask: Option<u32>,
    #[serde(default)]
    pub packets_valid: Option<[u32; 4]>,
    #[serde(default)]
    pub tiles_attempted: Option<[u32; 4]>,
    #[serde(default)]
    pub tiles_active: Option<[u32; 4]>,
    #[serde(default)]
    pub macro_cell_px: Option<f64>,
    #[serde(default)]
    pub proc_ms: Option<f64>,
}

/// Ligne de `frames.jsonl` (champs inconnus ignorés, champs absents à `None`).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct DumpRecord {
    #[serde(default)]
    pub index: Option<u64>,
    pub file: String,
    #[serde(default)]
    pub frame_seq: Option<u64>,
    #[serde(default)]
    pub session_ms: Option<u64>,
    #[serde(default)]
    pub width: Option<u32>,
    #[serde(default)]
    pub height: Option<u32>,
    #[serde(default)]
    pub rotation_deg: Option<u16>,
    #[serde(default)]
    pub sensor_timestamp_ns: Option<u64>,
    #[serde(default)]
    pub exposure_ns: Option<u64>,
    #[serde(default)]
    pub iso: Option<u32>,
    #[serde(default)]
    pub frame_duration_ns: Option<u64>,
    #[serde(default)]
    pub readout_skew_ns: Option<u64>,
    #[serde(default)]
    pub demod: Option<DumpDemod>,
}

/// Image chargée : plan 8 bits compact et métadonnées.
#[derive(Debug, Clone)]
pub struct Frame {
    /// Nom du fichier (dernier composant).
    pub name: String,
    /// Position dans l'ordre de lecture (0, 1, 2, …).
    pub position: u64,
    pub plane: Vec<u8>,
    pub meta: FrameMeta,
    /// Ligne de l'index (PGM avec `frames.jsonl` seulement).
    pub record: Option<DumpRecord>,
}

/// Élément suivant du dossier.
#[derive(Debug)]
pub enum Next {
    Frame(Box<Frame>),
    /// Fichier illisible ou incohérent : il consomme sa place, la lecture continue.
    Unreadable {
        name: String,
        position: u64,
        reason: String,
    },
    End,
}

/// Une entrée PGM à lire.
#[derive(Debug, Clone)]
struct PgmEntry {
    path: PathBuf,
    name: String,
    record: Option<DumpRecord>,
}

enum Kind {
    Png {
        source: ReplaySource,
        names: Vec<String>,
    },
    Pgm {
        entries: Vec<PgmEntry>,
    },
}

/// Dossier d'images ouvert.
pub struct FrameDir {
    kind: Kind,
    fps: f64,
    pos: u64,
    /// Lignes de l'index ignorées (JSON invalide, nom de fichier refusé), avec le motif.
    pub index_problems: Vec<String>,
    /// PGM présents dans le dossier mais absents de l'index (non lus).
    pub pgm_not_indexed: u64,
}

/// Rationnel au millième : 29,97 → 29970/1000.
pub fn frame_rate_of(fps: f64) -> Result<FrameRate, CliError> {
    if !(fps.is_finite() && fps > 0.0 && fps <= 10_000.0) {
        return Err(CliError::Usage(format!("cadence {fps} hors de ]0, 10000]")));
    }
    let num = (fps * 1000.0).round() as u32;
    FrameRate::new(num.max(1), 1000).ok_or_else(|| CliError::Usage("cadence nulle".into()))
}

fn has_ext(p: &Path, ext: &str) -> bool {
    p.extension().is_some_and(|e| e.eq_ignore_ascii_case(ext))
}

/// Nom de fichier simple : ni séparateur, ni composant spécial, extension `.pgm`.
fn safe_pgm_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 255
        && !name.contains(['/', '\\', ':', '\0'])
        && name != "."
        && name != ".."
        && has_ext(Path::new(name), "pgm")
}

/// Format détecté pour `dir` (sans rien lire d'autre que la liste des fichiers).
pub fn detect_format(dir: &Path) -> Result<FrameFormat, CliError> {
    if dir.join(DUMP_INDEX).is_file() {
        return Ok(FrameFormat::Pgm);
    }
    let (mut pgm, mut png) = (0u64, 0u64);
    for e in fs::read_dir(dir).ctx(format!("lecture de {}", dir.display()))? {
        let p = e.ctx(format!("lecture de {}", dir.display()))?.path();
        if has_ext(&p, "pgm") {
            pgm += 1;
        } else if has_ext(&p, "png") {
            png += 1;
        }
    }
    Ok(if pgm > 0 && png == 0 {
        FrameFormat::Pgm
    } else {
        FrameFormat::Png
    })
}

fn read_index(dir: &Path, problems: &mut Vec<String>) -> Result<Vec<PgmEntry>, CliError> {
    let path = dir.join(DUMP_INDEX);
    let len = fs::metadata(&path)
        .ctx(format!("lecture de {}", path.display()))?
        .len();
    if len > MAX_INDEX_BYTES {
        return Err(CliError::Other(format!(
            "{DUMP_INDEX} de {len} octets : au-delà de {MAX_INDEX_BYTES} octets"
        )));
    }
    let text = fs::read(&path).ctx(format!("lecture de {}", path.display()))?;
    let mut out = Vec::new();
    for (n, raw) in text.split(|&b| b == b'\n').enumerate() {
        let line = raw.strip_suffix(b"\r").unwrap_or(raw);
        if line.iter().all(u8::is_ascii_whitespace) {
            continue;
        }
        let lineno = n + 1;
        if line.len() > MAX_LINE_BYTES {
            problems.push(format!("ligne {lineno} : plus de {MAX_LINE_BYTES} octets"));
            continue;
        }
        let rec: DumpRecord = match serde_json::from_slice(line) {
            Ok(r) => r,
            Err(e) => {
                problems.push(format!("ligne {lineno} : JSON invalide ({e})"));
                continue;
            }
        };
        if !safe_pgm_name(&rec.file) {
            problems.push(format!(
                "ligne {lineno} : nom de fichier refusé ({:?}) : nom simple *.pgm attendu",
                rec.file
            ));
            continue;
        }
        out.push(PgmEntry {
            path: dir.join(&rec.file),
            name: rec.file.clone(),
            record: Some(rec),
        });
    }
    Ok(out)
}

fn list_pgm(dir: &Path) -> Result<Vec<PathBuf>, CliError> {
    let mut files = Vec::new();
    for e in fs::read_dir(dir).ctx(format!("lecture de {}", dir.display()))? {
        let e = e.ctx(format!("lecture de {}", dir.display()))?;
        let p = e.path();
        if has_ext(&p, "pgm") && e.file_type().is_ok_and(|t| t.is_file()) {
            files.push(p);
        }
    }
    files.sort();
    Ok(files)
}

fn file_name(p: &Path) -> String {
    p.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

impl FrameDir {
    /// Ouvre `dir`. `fps` : cadence déclarée, utilisée pour les PNG et pour les PGM sans
    /// horodatage capteur.
    pub fn open(dir: &Path, fps: f64) -> Result<FrameDir, CliError> {
        let rate = frame_rate_of(fps)?;
        let mut problems = Vec::new();
        let mut not_indexed = 0u64;
        let kind = match detect_format(dir)? {
            FrameFormat::Pgm => {
                let entries = if dir.join(DUMP_INDEX).is_file() {
                    let entries = read_index(dir, &mut problems)?;
                    let listed: std::collections::HashSet<&str> =
                        entries.iter().map(|e| e.name.as_str()).collect();
                    not_indexed = list_pgm(dir)?
                        .iter()
                        .filter(|p| !listed.contains(file_name(p).as_str()))
                        .count() as u64;
                    entries
                } else {
                    list_pgm(dir)?
                        .into_iter()
                        .map(|p| PgmEntry {
                            name: file_name(&p),
                            path: p,
                            record: None,
                        })
                        .collect()
                };
                Kind::Pgm { entries }
            }
            FrameFormat::Png => {
                let mut source = ReplaySource::open(dir, ReplayConfig::new(rate))?;
                let names = source.files().iter().map(|p| file_name(p)).collect();
                source.start(CaptureConfig::default())?;
                Kind::Png { source, names }
            }
        };
        Ok(FrameDir {
            kind,
            fps,
            pos: 0,
            index_problems: problems,
            pgm_not_indexed: not_indexed,
        })
    }

    pub fn format(&self) -> FrameFormat {
        match self.kind {
            Kind::Png { .. } => FrameFormat::Png,
            Kind::Pgm { .. } => FrameFormat::Pgm,
        }
    }

    /// Nombre d'images annoncées (fichiers PNG, ou lignes valides de l'index / PGM listés).
    pub fn len(&self) -> usize {
        match &self.kind {
            Kind::Png { names, .. } => names.len(),
            Kind::Pgm { entries } => entries.len(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Image suivante.
    pub fn next_frame(&mut self) -> Result<Next, CliError> {
        let position = self.pos;
        let Ok(i) = usize::try_from(position) else {
            return Ok(Next::End);
        };
        match &mut self.kind {
            Kind::Png { source, names } => {
                let name = names.get(i).cloned().unwrap_or_default();
                match source.next_frame() {
                    Ok(lease) => {
                        self.pos += 1;
                        let meta = lease.meta().clone();
                        let plane = compact8(lease.plane(), &meta)?;
                        Ok(Next::Frame(Box::new(Frame {
                            name,
                            position,
                            plane,
                            meta: packed_meta(&meta),
                            record: None,
                        })))
                    }
                    Err(FrameError::EndOfStream) => Ok(Next::End),
                    Err(e @ (FrameError::Decode { .. } | FrameError::InconsistentSize { .. })) => {
                        self.pos += 1;
                        Ok(Next::Unreadable {
                            name,
                            position,
                            reason: e.to_string(),
                        })
                    }
                    Err(e) => Err(e.into()),
                }
            }
            Kind::Pgm { entries } => {
                let Some(entry) = entries.get(i).cloned() else {
                    return Ok(Next::End);
                };
                self.pos += 1;
                match load_pgm_frame(&entry, position, self.fps) {
                    Ok(f) => Ok(Next::Frame(Box::new(f))),
                    Err(reason) => Ok(Next::Unreadable {
                        name: entry.name,
                        position,
                        reason,
                    }),
                }
            }
        }
    }
}

/// Plan compact 8 bits d'un bail (`pixel_stride`, `row_stride`, profondeur > 8 bits).
fn compact8(plane: &[u8], meta: &FrameMeta) -> Result<Vec<u8>, CliError> {
    let required = meta.required_len()?;
    if plane.len() < required {
        return Err(FrameError::BufferTooSmall {
            required,
            actual: plane.len(),
        }
        .into());
    }
    let (w, h) = (meta.width as usize, meta.height as usize);
    let (rs, ps) = (meta.row_stride as usize, meta.pixel_stride as usize);
    let bps = meta.bytes_per_sample().ok_or(FrameError::Overflow)? as usize;
    let shift = u32::from(meta.bit_depth.saturating_sub(8));
    let up = u32::from(8u8.saturating_sub(meta.bit_depth));
    let mut out = Vec::with_capacity(w.saturating_mul(h));
    for y in 0..h {
        for x in 0..w {
            // Positions validées par `required_len`.
            let i = y * rs + x * ps;
            let v = if bps == 2 {
                u32::from(plane[i]) | (u32::from(plane[i + 1]) << 8)
            } else {
                u32::from(plane[i])
            };
            out.push(if shift > 0 {
                (v >> shift).min(255) as u8
            } else {
                (v << up).min(255) as u8
            });
        }
    }
    Ok(out)
}

/// Mêmes métadonnées, plan compact 8 bits.
fn packed_meta(meta: &FrameMeta) -> FrameMeta {
    FrameMeta {
        row_stride: meta.width,
        pixel_stride: 1,
        bit_depth: 8,
        crop: None,
        ..meta.clone()
    }
}

/// En-tête PGM `P5` (commentaires `#` admis) : (largeur, hauteur, valeur max, début des pixels).
pub fn parse_pgm_header(bytes: &[u8]) -> Result<(u32, u32, u32, usize), String> {
    let mut fields: Vec<&str> = Vec::with_capacity(4);
    let mut pos = 0usize;
    while fields.len() < 4 {
        // Blancs et commentaires.
        loop {
            match bytes.get(pos) {
                Some(b) if b.is_ascii_whitespace() => pos += 1,
                Some(b'#') => {
                    while bytes.get(pos).is_some_and(|&b| b != b'\n') {
                        pos += 1;
                    }
                }
                Some(_) => break,
                None => return Err("en-tête PGM tronqué".into()),
            }
        }
        let start = pos;
        while bytes
            .get(pos)
            .is_some_and(|b| !b.is_ascii_whitespace() && *b != b'#')
        {
            pos += 1;
            if pos - start > 16 {
                return Err("champ d'en-tête PGM trop long".into());
            }
        }
        let field = std::str::from_utf8(&bytes[start..pos])
            .map_err(|_| "en-tête PGM non ASCII".to_string())?;
        fields.push(field);
    }
    // Exactement un blanc après la valeur maximale.
    if !bytes.get(pos).is_some_and(u8::is_ascii_whitespace) {
        return Err("en-tête PGM tronqué".into());
    }
    pos += 1;
    if fields[0] != "P5" {
        return Err(format!(
            "signature {:?} : PGM binaire P5 attendu",
            fields[0]
        ));
    }
    let num = |s: &str, what: &str| -> Result<u32, String> {
        s.parse::<u32>()
            .map_err(|_| format!("{what} {s:?} invalide dans l'en-tête PGM"))
    };
    let w = num(fields[1], "largeur")?;
    let h = num(fields[2], "hauteur")?;
    let maxval = num(fields[3], "valeur maximale")?;
    if w == 0 || h == 0 || w > MAX_DIMENSION || h > MAX_DIMENSION {
        return Err(format!(
            "image {w}x{h} : dimensions attendues dans 1..={MAX_DIMENSION}"
        ));
    }
    if maxval != 255 {
        return Err(format!(
            "valeur maximale {maxval} : seul le PGM 8 bits (255) est pris en charge"
        ));
    }
    Ok((w, h, maxval, pos))
}

/// Lit un PGM `P5` 8 bits : (largeur, hauteur, pixels). La longueur du fichier est comparée à
/// l'en-tête avant de lire les pixels.
pub fn read_pgm(path: &Path) -> Result<(u32, u32, Vec<u8>), String> {
    let mut f = fs::File::open(path).map_err(|e| format!("ouverture : {e}"))?;
    let file_len = f
        .metadata()
        .map_err(|e| format!("métadonnées : {e}"))?
        .len();
    let mut head = vec![0u8; 512];
    let n = read_up_to(&mut f, &mut head).map_err(|e| format!("lecture : {e}"))?;
    head.truncate(n);
    let (w, h, _, data_start) = parse_pgm_header(&head)?;
    let pixels = u64::from(w) * u64::from(h);
    let expected = data_start as u64 + pixels;
    if file_len != expected {
        return Err(format!(
            "fichier de {file_len} octets, {expected} attendus pour {w}x{h} (P5 8 bits)"
        ));
    }
    let pixels = usize::try_from(pixels).map_err(|_| "image trop grande".to_string())?;
    let mut data = Vec::with_capacity(pixels);
    data.extend_from_slice(head.get(data_start..).unwrap_or(&[]));
    if data.len() > pixels {
        return Err("en-tête PGM incohérent".into());
    }
    let rest = pixels - data.len();
    f.take(rest as u64)
        .read_to_end(&mut data)
        .map_err(|e| format!("lecture : {e}"))?;
    if data.len() != pixels {
        return Err(format!(
            "{} octets de pixels lus, {pixels} attendus",
            data.len()
        ));
    }
    Ok((w, h, data))
}

fn read_up_to(f: &mut fs::File, buf: &mut [u8]) -> std::io::Result<usize> {
    let mut n = 0;
    while n < buf.len() {
        match f.read(&mut buf[n..])? {
            0 => break,
            k => n += k,
        }
    }
    Ok(n)
}

fn load_pgm_frame(entry: &PgmEntry, position: u64, fps: f64) -> Result<Frame, String> {
    let (w, h, plane) = read_pgm(&entry.path)?;
    let rec = entry.record.as_ref();
    if let Some(r) = rec {
        if r.width.is_some_and(|rw| rw != w) || r.height.is_some_and(|rh| rh != h) {
            return Err(format!(
                "dimensions {w}x{h} différentes de l'index ({:?}x{:?})",
                r.width, r.height
            ));
        }
    }
    let rotation = rec.and_then(|r| r.rotation_deg).unwrap_or(0);
    if !matches!(rotation, 0 | 90 | 180 | 270) {
        return Err(format!(
            "rotation de {rotation} degrés invalide dans l'index"
        ));
    }
    let seq = rec.and_then(|r| r.frame_seq).unwrap_or(position);
    let timestamp = match rec.and_then(|r| r.sensor_timestamp_ns) {
        Some(ns) => Some(FrameTimestamp {
            ns,
            origin: TimestampOrigin::SourceMonotonic,
        }),
        None => Some(FrameTimestamp {
            ns: ((position as f64) * 1e9 / fps).round() as u64,
            origin: TimestampOrigin::DeclaredCadence,
        }),
    };
    let meta = FrameMeta {
        seq,
        timestamp,
        clock_id: None,
        width: w,
        height: h,
        row_stride: w,
        pixel_stride: 1,
        rotation_deg: rotation,
        mirror: false,
        crop: None,
        exposure_ns: rec.and_then(|r| r.exposure_ns),
        readout_skew_ns: rec.and_then(|r| r.readout_skew_ns),
        frame_duration_ns: rec.and_then(|r| r.frame_duration_ns),
        iso: rec.and_then(|r| r.iso),
        lens_position: None,
        source_kind: if rec.is_some() {
            SourceKind::PhoneCamera
        } else {
            SourceKind::Replay
        },
        range: SampleRange::Unknown,
        bit_depth: 8,
        codec_hint: Some(CodecKind::Raw),
    };
    meta.required_len().map_err(|e| e.to_string())?;
    Ok(Frame {
        name: entry.name.clone(),
        position,
        plane,
        meta,
        record: entry.record.clone(),
    })
}

/// Écrit un PGM `P5` 8 bits (outil des tests et des conversions PNG → PGM).
pub fn write_pgm(path: &Path, width: u32, height: u32, pixels: &[u8]) -> Result<(), CliError> {
    let n = (width as usize).saturating_mul(height as usize);
    if pixels.len() != n || width == 0 || height == 0 {
        return Err(CliError::Other(format!(
            "PGM {width}x{height} : {} octets fournis",
            pixels.len()
        )));
    }
    let mut bytes = format!("P5\n{width} {height}\n255\n").into_bytes();
    bytes.extend_from_slice(pixels);
    fs::write(path, bytes).ctx(format!("écriture de {}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pgm_header_accepts_comments_and_rejects_bad_input() {
        let (w, h, m, start) = parse_pgm_header(b"P5\n# commentaire\n3 2\n255\nabcdef").unwrap();
        assert_eq!((w, h, m, start), (3, 2, 255, 25));
        assert!(parse_pgm_header(b"P2\n3 2\n255\n").is_err());
        assert!(parse_pgm_header(b"P5\n3 2\n65535\n").is_err());
        assert!(parse_pgm_header(b"P5\n0 2\n255\n").is_err());
        assert!(parse_pgm_header(b"P5\n99999 2\n255\n").is_err());
        assert!(parse_pgm_header(b"P5\n3 2").is_err());
        assert!(parse_pgm_header(b"P5\n3 2\n255").is_err());
        assert!(parse_pgm_header(b"P5 99999999999999999999 2 255\n").is_err());
        assert!(parse_pgm_header(b"").is_err());
    }

    #[test]
    fn index_names_must_be_plain_pgm_names() {
        assert!(safe_pgm_name("frame_000001.pgm"));
        assert!(!safe_pgm_name("../frame.pgm"));
        assert!(!safe_pgm_name("sous/frame.pgm"));
        assert!(!safe_pgm_name("C:frame.pgm"));
        assert!(!safe_pgm_name("frame.png"));
        assert!(!safe_pgm_name(""));
    }
}
