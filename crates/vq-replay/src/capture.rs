//! Jeu de captures `vqlab-capture-1` : briques de lecture, lecteur tolérant en flux
//! ([`CaptureReader`], déplacé de `apps/cli/src/capture.rs` à MIG-9f, lui-même PORTÉ de
//! `crates/fast/labreplay`) et écrivain ([`CaptureWriter`], caméra synthétique de
//! `vorqalux-lab fast-synth`), sans aucune dépendance vers `research/lab/`.
//!
//! Contenu d'un jeu :
//! - `meta.json` : `width`, `height`, `frame_count`… (écrit en DERNIER par l'application : un jeu
//!   sans `meta.json` est incomplet ; champs supplémentaires tolérés) ;
//! - `frames.jsonl` : une ligne par image enregistrée (`index`, `sensor_timestamp_ns`,
//!   `exposure_ns`, `iso`, `frame_duration_ns`, `rolling_shutter_skew_ns`, `focus_distance`,
//!   `luma_offset`, `chroma_offset`, `dropped_before`) ; `null` = inconnu ; `luma_offset` `null`
//!   = `index × taille du plan` ;
//! - `luma.raw` : plans Y de `width × height` octets concaténés, sans en-tête ni bourrage.
//!
//! [`CaptureReader`] (politique tolérante, celle de la CLI) : mémoire bornée quelle que soit la
//! taille du jeu (un jeu réel fait plusieurs gigaoctets) : une ligne de `frames.jsonl` à la fois
//! (64 Kio au plus), un plan à la fois dans un tampon réutilisé. Aucune entrée ne provoque de
//! panique : dimensions hors bornes, `meta.json` absent ou mal formé → erreur ; ligne illisible →
//! ignorée et comptée ; `luma_offset` hors de `luma.raw` alors que la position séquentielle de la
//! ligne (rang × plan) y est encore → [`FrameIssue::BadOffset`], image sautée, la lecture
//! continue ; image au-delà de la fin de `luma.raw` à sa position séquentielle (jeu tronqué) →
//! [`FrameIssue::Truncated`], la lecture s'arrête proprement.

use std::fs::File;
use std::io::{self, BufRead, BufReader, BufWriter, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

/// Identifiant du format.
pub const CAPTURE_FORMAT: &str = "vqlab-capture-1";

/// Côté maximal d'une image (pixels) : bien au-delà des 4080 × 3060 du capteur visé.
pub const MAX_SIDE: usize = 16_384;

/// Taille maximale d'un plan (octets) : 128 Mio (dix fois le plus grand capteur visé,
/// 4080 × 3060). Politique tolérante ([`read_meta`]) seulement.
pub const MAX_PLANE: usize = 128 << 20;

/// Longueur maximale d'une ligne de `frames.jsonl` (octets), [`BoundedLines`].
pub const MAX_LINE: usize = 64 << 10;

/// Octets de `meta.json` lus au plus par [`read_meta`].
pub const MAX_META_BYTES: u64 = 1 << 20;

/// Erreur du lecteur tolérant et de l'écrivain. Les variantes correspondent une à une aux
/// erreurs de la CLI (`CliError::Io`, `Other`, `Usage`, `Json`), qui les convertit sans changer
/// un caractère de ses messages.
#[derive(Debug)]
pub enum ReplayError {
    /// Erreur d'entrée/sortie, avec son contexte lisible.
    Io {
        /// Opération et fichier.
        context: String,
        /// Cause.
        source: io::Error,
    },
    /// Jeu refusé (meta.json illisible, format, dimensions, rangée trop courte…).
    Invalid(String),
    /// Paramètre refusé (dimensions de l'écrivain).
    Usage(String),
    /// Sérialisation JSON (`meta.json` de l'écrivain).
    Json(serde_json::Error),
}

impl std::fmt::Display for ReplayError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ReplayError::Io { context, source } => write!(f, "{context} : {source}"),
            ReplayError::Invalid(s) | ReplayError::Usage(s) => f.write_str(s),
            ReplayError::Json(e) => write!(f, "JSON : {e}"),
        }
    }
}

impl std::error::Error for ReplayError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            ReplayError::Io { source, .. } => Some(source),
            ReplayError::Json(e) => Some(e),
            _ => None,
        }
    }
}

/// Ajoute un contexte lisible à une erreur d'E/S.
trait IoCtx<T> {
    fn ctx(self, context: impl Into<String>) -> Result<T, ReplayError>;
}

impl<T> IoCtx<T> for io::Result<T> {
    fn ctx(self, context: impl Into<String>) -> Result<T, ReplayError> {
        self.map_err(|source| ReplayError::Io {
            context: context.into(),
            source,
        })
    }
}

fn opt_i64(j: &serde_json::Value, k: &str) -> Option<i64> {
    j.get(k).and_then(serde_json::Value::as_i64)
}

fn opt_u64(j: &serde_json::Value, k: &str) -> Option<u64> {
    j.get(k).and_then(serde_json::Value::as_u64)
}

// ---------------------------------------------------------------------------------------------
// meta.json

/// Champs utiles de `meta.json` (politique tolérante, [`read_meta`]).
#[derive(Debug, Clone)]
pub struct CaptureMeta {
    /// Largeur (pixels).
    pub width: usize,
    /// Hauteur (pixels).
    pub height: usize,
    /// Images annoncées (`null` si absent).
    pub frame_count: Option<u64>,
    /// Cadence visée (`fps_target`).
    pub fps_target: Option<f64>,
    /// Plan chroma présent (ignoré par la lecture : seul le plan Y sert).
    pub chroma: bool,
    /// Champ `format` lu.
    pub format: String,
}

/// Champ `format` de `meta.json` (chaîne vide s'il est absent ou n'est pas une chaîne).
pub fn meta_format(j: &serde_json::Value) -> &str {
    j.get("format")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("")
}

/// Dimension refusée par [`meta_dim`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DimError {
    /// Champ absent, `null` ou pas un entier positif.
    Missing,
    /// Valeur hors de `1..=MAX_SIDE`.
    OutOfRange(u64),
}

/// Dimension `k` (`width`, `height`) de `meta.json`, dans `1..=MAX_SIDE`.
pub fn meta_dim(j: &serde_json::Value, k: &str) -> Result<usize, DimError> {
    let v = opt_u64(j, k).ok_or(DimError::Missing)?;
    if v == 0 || v > MAX_SIDE as u64 {
        return Err(DimError::OutOfRange(v));
    }
    Ok(v as usize)
}

/// Lit `meta.json` et contrôle les dimensions AVANT toute allocation (politique tolérante :
/// [`MAX_META_BYTES`] lus au plus, plan borné à [`MAX_PLANE`]).
pub fn read_meta(dir: &Path) -> Result<CaptureMeta, ReplayError> {
    let path = dir.join("meta.json");
    let mut text = String::new();
    File::open(&path)
        .ctx(format!(
            "ouverture de {} (un jeu sans meta.json est incomplet)",
            path.display()
        ))?
        .take(MAX_META_BYTES)
        .read_to_string(&mut text)
        .ctx(format!("lecture de {}", path.display()))?;
    let j: serde_json::Value = serde_json::from_str(&text)
        .map_err(|e| ReplayError::Invalid(format!("meta.json illisible : {e}")))?;
    let format = meta_format(&j).to_string();
    if format != CAPTURE_FORMAT {
        return Err(ReplayError::Invalid(format!(
            "meta.json : format « {format} », « {CAPTURE_FORMAT} » attendu"
        )));
    }
    let dim = |k: &str| -> Result<usize, ReplayError> {
        meta_dim(&j, k).map_err(|e| {
            ReplayError::Invalid(match e {
                DimError::Missing => format!("meta.json : champ « {k} » absent ou invalide"),
                DimError::OutOfRange(v) => format!(
                    "meta.json : {k} = {v} hors de 1..={MAX_SIDE} (dimensions incohérentes)"
                ),
            })
        })
    };
    let (width, height) = (dim("width")?, dim("height")?);
    if width * height > MAX_PLANE {
        return Err(ReplayError::Invalid(format!(
            "meta.json : plan de {width} × {height} au-delà de {MAX_PLANE} octets"
        )));
    }
    Ok(CaptureMeta {
        width,
        height,
        frame_count: opt_u64(&j, "frame_count"),
        fps_target: j.get("fps_target").and_then(serde_json::Value::as_f64),
        chroma: j
            .get("chroma")
            .and_then(serde_json::Value::as_bool)
            .unwrap_or(false),
        format,
    })
}

// ---------------------------------------------------------------------------------------------
// frames.jsonl

/// Une ligne de `frames.jsonl`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct FrameRecord {
    /// Rang de la ligne (numéro de ligne non vide : 0, 1, 2…).
    pub rank: u64,
    /// Champ `index`.
    pub index: u64,
    /// Horodatage capteur (ns).
    pub sensor_timestamp_ns: Option<i64>,
    /// Pose (ns).
    pub exposure_ns: Option<i64>,
    /// ISO.
    pub iso: Option<i64>,
    /// Durée d'image (ns).
    pub frame_duration_ns: Option<i64>,
    /// Décalage de l'obturateur déroulant (ns).
    pub rolling_shutter_skew_ns: Option<i64>,
    /// Distance de mise au point (dioptries Camera2).
    pub focus_distance: Option<f64>,
    /// Position du plan Y dans `luma.raw`.
    pub luma_offset: Option<u64>,
    /// Images perdues avant celle-ci.
    pub dropped_before: Option<u64>,
}

impl FrameRecord {
    /// Champs de la ligne JSON `j` de rang `rank` ; `None` si `index` est absent ou n'est pas un
    /// entier positif. Champ absent, `null` ou d'un autre type → `None` (jamais 0).
    pub fn from_json(rank: u64, j: &serde_json::Value) -> Option<FrameRecord> {
        Some(FrameRecord {
            rank,
            index: opt_u64(j, "index")?,
            sensor_timestamp_ns: opt_i64(j, "sensor_timestamp_ns"),
            exposure_ns: opt_i64(j, "exposure_ns"),
            iso: opt_i64(j, "iso"),
            frame_duration_ns: opt_i64(j, "frame_duration_ns"),
            rolling_shutter_skew_ns: opt_i64(j, "rolling_shutter_skew_ns"),
            focus_distance: j.get("focus_distance").and_then(serde_json::Value::as_f64),
            luma_offset: opt_u64(j, "luma_offset"),
            dropped_before: opt_u64(j, "dropped_before"),
        })
    }
}

/// Ligne lue par [`BoundedLines`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Line<'a> {
    /// Ligne non vide (texte non trimé, fin de ligne comprise, UTF-8 « lossy »).
    Text {
        /// Rang de la ligne.
        rank: u64,
        /// Texte.
        text: &'a str,
    },
    /// Ligne de plus de [`MAX_LINE`] octets, consommée sans être gardée (elle compte un rang).
    TooLong {
        /// Rang de la ligne.
        rank: u64,
    },
}

/// Lignes de `frames.jsonl`, bornées à [`MAX_LINE`] octets, UTF-8 « lossy » (politique
/// tolérante). Les lignes vides (après trim) sont sautées sans prendre de rang ; une ligne
/// démesurée prend un rang. Après la fin du fichier, plus rien n'est lu.
#[derive(Debug)]
pub struct BoundedLines<R> {
    reader: R,
    buf: Vec<u8>,
    text: String,
    rank: u64,
    eof: bool,
}

impl<R: BufRead> BoundedLines<R> {
    /// Lignes de `reader`.
    pub fn new(reader: R) -> BoundedLines<R> {
        BoundedLines {
            reader,
            buf: Vec::with_capacity(512),
            text: String::new(),
            rank: 0,
            eof: false,
        }
    }

    /// Ligne non vide suivante ; `Ok(None)` en fin de fichier.
    pub fn next_line(&mut self) -> io::Result<Option<Line<'_>>> {
        loop {
            if self.eof {
                return Ok(None);
            }
            self.buf.clear();
            let mut too_long = false;
            loop {
                let n = (&mut self.reader)
                    .take((MAX_LINE + 1) as u64)
                    .read_until(b'\n', &mut self.buf)?;
                if n == 0 {
                    if self.buf.is_empty() && !too_long {
                        self.eof = true;
                        return Ok(None);
                    }
                    break;
                }
                if self.buf.last() == Some(&b'\n') {
                    break;
                }
                if self.buf.len() > MAX_LINE {
                    // Ligne démesurée : on la consomme jusqu'à sa fin sans la garder.
                    too_long = true;
                    self.buf.clear();
                    continue;
                }
            }
            let rank = self.rank;
            if too_long {
                self.rank += 1;
                return Ok(Some(Line::TooLong { rank }));
            }
            let text = String::from_utf8_lossy(&self.buf);
            if text.trim().is_empty() {
                continue;
            }
            self.rank += 1;
            self.text.clear();
            self.text.push_str(&text);
            return Ok(Some(Line::Text {
                rank,
                text: &self.text,
            }));
        }
    }
}

/// Lignes de `frames.jsonl` comme `BufRead::lines` (sans borne ; UTF-8 invalide = erreur
/// d'E/S ; `\n` et `\r\n` retirés), lignes vides (après trim) sautées sans prendre de rang
/// (politiques stricte et brute).
#[derive(Debug)]
pub struct Utf8Lines<R> {
    reader: R,
    text: String,
    rank: u64,
}

impl<R: BufRead> Utf8Lines<R> {
    /// Lignes de `reader`.
    pub fn new(reader: R) -> Utf8Lines<R> {
        Utf8Lines {
            reader,
            text: String::new(),
            rank: 0,
        }
    }

    /// (rang, texte non trimé) de la ligne non vide suivante ; `Ok(None)` en fin de fichier.
    pub fn next_line(&mut self) -> io::Result<Option<(u64, &str)>> {
        loop {
            self.text.clear();
            if self.reader.read_line(&mut self.text)? == 0 {
                return Ok(None);
            }
            if self.text.ends_with('\n') {
                self.text.pop();
                if self.text.ends_with('\r') {
                    self.text.pop();
                }
            }
            if self.text.trim().is_empty() {
                continue;
            }
            let rank = self.rank;
            self.rank += 1;
            return Ok(Some((rank, &self.text)));
        }
    }
}

// ---------------------------------------------------------------------------------------------
// luma.raw

/// Position du plan de `rec` dans `luma.raw` : `luma_offset`, sinon `index × plan` (saturé :
/// un produit hors de `u64` donne `u64::MAX`, toujours hors du fichier).
pub fn plane_offset(rec: &FrameRecord, plane: u64) -> u64 {
    rec.luma_offset
        .unwrap_or_else(|| rec.index.saturating_mul(plane))
}

/// Lit `plane` octets à la position `offset` de `r` dans `buf` (redimensionné, réutilisé) ;
/// aucun contrôle préalable : l'erreur est celle de `seek` ou de `read_exact`.
pub fn read_plane_at<R: Read + Seek>(
    r: &mut R,
    offset: u64,
    plane: usize,
    buf: &mut Vec<u8>,
) -> io::Result<()> {
    buf.resize(plane, 0);
    r.seek(SeekFrom::Start(offset))?;
    r.read_exact(buf)
}

/// `luma.raw` ouvert, sa taille et celle d'un plan.
#[derive(Debug)]
pub struct LumaFile {
    file: File,
    len: u64,
    plane: usize,
}

impl LumaFile {
    /// `file` (déjà ouvert par l'appelant, qui garde son message d'erreur d'ouverture) ;
    /// l'erreur est celle de la lecture de sa taille.
    pub fn new(file: File, plane: usize) -> io::Result<LumaFile> {
        let len = file.metadata()?.len();
        Ok(LumaFile { file, len, plane })
    }

    /// Taille de `luma.raw` (octets).
    pub fn file_len(&self) -> u64 {
        self.len
    }

    /// Taille d'un plan (octets).
    pub fn plane(&self) -> usize {
        self.plane
    }

    /// Vrai si le plan commençant à `offset` tient dans le fichier.
    pub fn fits(&self, offset: u64) -> bool {
        offset.saturating_add(self.plane as u64) <= self.len
    }

    /// Lit le plan commençant à `offset` dans `buf` ([`read_plane_at`]).
    pub fn read_at(&mut self, offset: u64, buf: &mut Vec<u8>) -> io::Result<()> {
        read_plane_at(&mut self.file, offset, self.plane, buf)
    }
}

/// Problème d'une image (la lecture continue ou s'arrête selon le cas).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FrameIssue {
    /// Ligne illisible (JSON, champ `index` absent, ligne trop longue) : ignorée.
    BadLine(String),
    /// `luma_offset` (ou `index × plan`) hors de `luma.raw` alors que la position séquentielle
    /// de la ligne (rang × plan) y est encore : ligne corrompue, image sautée, lecture poursuivie.
    BadOffset {
        /// Position demandée.
        offset: u64,
        /// Taille de `luma.raw`.
        file_len: u64,
    },
    /// Plan au-delà de la fin de `luma.raw` : jeu tronqué, fin de lecture.
    Truncated {
        /// Position demandée.
        offset: u64,
        /// Taille de `luma.raw`.
        file_len: u64,
    },
}

impl std::fmt::Display for FrameIssue {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            FrameIssue::BadLine(s) => write!(f, "ligne illisible : {s}"),
            FrameIssue::BadOffset { offset, file_len } => write!(
                f,
                "luma_offset aberrant : plan demandé à l'octet {offset}, luma.raw n'en a que \
                 {file_len} alors que la suite du jeu y est encore"
            ),
            FrameIssue::Truncated { offset, file_len } => write!(
                f,
                "jeu tronqué : plan demandé à l'octet {offset}, luma.raw n'en a que {file_len}"
            ),
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Lecteur tolérant (CLI)

/// Lecteur en flux d'un jeu `vqlab-capture-1`, politique tolérante (voir le module).
pub struct CaptureReader {
    /// Répertoire du jeu.
    pub dir: PathBuf,
    /// Métadonnées.
    pub meta: CaptureMeta,
    lines: BoundedLines<BufReader<File>>,
    luma: LumaFile,
    /// Lignes illisibles rencontrées.
    pub bad_lines: u64,
    /// Lignes dont `index` diffère du rang.
    pub index_mismatches: u64,
}

impl std::fmt::Debug for CaptureReader {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CaptureReader")
            .field("dir", &self.dir)
            .field("meta", &self.meta)
            .field("rank", &self.lines.rank)
            .finish_non_exhaustive()
    }
}

impl CaptureReader {
    /// Ouvre le jeu `dir` (meta.json, frames.jsonl, luma.raw).
    pub fn open(dir: &Path) -> Result<CaptureReader, ReplayError> {
        let meta = read_meta(dir)?;
        let fpath = dir.join("frames.jsonl");
        let lines =
            BufReader::new(File::open(&fpath).ctx(format!("ouverture de {}", fpath.display()))?);
        let lpath = dir.join("luma.raw");
        let luma = File::open(&lpath).ctx(format!("ouverture de {}", lpath.display()))?;
        let luma = LumaFile::new(luma, meta.width * meta.height)
            .ctx(format!("taille de {}", lpath.display()))?;
        Ok(CaptureReader {
            dir: dir.to_path_buf(),
            meta,
            lines: BoundedLines::new(lines),
            luma,
            bad_lines: 0,
            index_mismatches: 0,
        })
    }

    /// Taille d'un plan Y (octets).
    pub fn plane_len(&self) -> usize {
        self.luma.plane()
    }

    /// Taille de `luma.raw`.
    pub fn luma_len(&self) -> u64 {
        self.luma.file_len()
    }

    /// Enregistrement suivant : `Ok(None)` en fin de fichier ; `Ok(Some(Err(_)))` pour une
    /// ligne illisible (comptée, la lecture peut continuer).
    pub fn next_record(&mut self) -> Result<Option<Result<FrameRecord, FrameIssue>>, ReplayError> {
        let Some(line) = self.lines.next_line().ctx("lecture de frames.jsonl")? else {
            return Ok(None);
        };
        let (rank, text) = match line {
            Line::TooLong { rank } => {
                self.bad_lines += 1;
                return Ok(Some(Err(FrameIssue::BadLine(format!(
                    "ligne {rank} : ligne de plus de {MAX_LINE} octets"
                )))));
            }
            Line::Text { rank, text } => (rank, text.trim()),
        };
        let j: serde_json::Value = match serde_json::from_str(text) {
            Ok(j) => j,
            Err(e) => {
                self.bad_lines += 1;
                return Ok(Some(Err(FrameIssue::BadLine(format!(
                    "ligne {rank} : {e}"
                )))));
            }
        };
        let Some(rec) = FrameRecord::from_json(rank, &j) else {
            self.bad_lines += 1;
            return Ok(Some(Err(FrameIssue::BadLine(format!(
                "ligne {rank} : champ index absent ou invalide"
            )))));
        };
        if rec.index != rank {
            self.index_mismatches += 1;
        }
        Ok(Some(Ok(rec)))
    }

    /// Lit le plan Y de `rec` dans `buf` (redimensionné à la taille du plan, réutilisé).
    pub fn read_luma(&mut self, rec: &FrameRecord, buf: &mut Vec<u8>) -> Result<(), FrameIssue> {
        let plane = self.luma.plane() as u64;
        let file_len = self.luma.file_len();
        let offset = plane_offset(rec, plane);
        if !self.luma.fits(offset) {
            // Vraie fin des données (troncature) seulement si la position séquentielle de la
            // ligne est elle aussi au-delà ; sinon la ligne est corrompue : image sautée.
            let seq_end = rec.rank.saturating_add(1).saturating_mul(plane);
            return Err(if seq_end <= file_len {
                FrameIssue::BadOffset { offset, file_len }
            } else {
                FrameIssue::Truncated { offset, file_len }
            });
        }
        self.luma
            .read_at(offset, buf)
            .map_err(|_| FrameIssue::Truncated { offset, file_len })
    }
}

// ---------------------------------------------------------------------------------------------
// Écrivain (caméra synthétique de la CLI)

/// Écrivain d'un jeu `vqlab-capture-1` (caméra synthétique) : `frames.jsonl` et `luma.raw` en
/// flux, `meta.json` en dernier (fichier temporaire puis renommage, comme l'application).
pub struct CaptureWriter {
    dir: PathBuf,
    width: usize,
    height: usize,
    frames: BufWriter<File>,
    luma: BufWriter<File>,
    count: u64,
    bytes: u64,
}

impl std::fmt::Debug for CaptureWriter {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CaptureWriter")
            .field("dir", &self.dir)
            .field("count", &self.count)
            .finish_non_exhaustive()
    }
}

/// Champs d'une image à écrire.
#[derive(Debug, Clone, Copy, Default)]
pub struct FrameFields {
    /// Horodatage capteur (ns).
    pub sensor_timestamp_ns: Option<i64>,
    /// Pose (ns).
    pub exposure_ns: Option<i64>,
    /// Durée d'image (ns).
    pub frame_duration_ns: Option<i64>,
    /// Obturateur déroulant (ns).
    pub rolling_shutter_skew_ns: Option<i64>,
    /// Images perdues avant celle-ci.
    pub dropped_before: u64,
}

impl CaptureWriter {
    /// Crée le jeu `dir` (répertoire créé s'il manque ; `frames.jsonl` et `luma.raw` remplacés).
    pub fn create(dir: &Path, width: usize, height: usize) -> Result<CaptureWriter, ReplayError> {
        if width == 0 || height == 0 || width > MAX_SIDE || height > MAX_SIDE {
            return Err(ReplayError::Usage(format!(
                "dimensions {width} × {height} hors bornes"
            )));
        }
        std::fs::create_dir_all(dir).ctx(format!("création de {}", dir.display()))?;
        let _ = std::fs::remove_file(dir.join("meta.json"));
        let f = |n: &str| -> Result<BufWriter<File>, ReplayError> {
            let p = dir.join(n);
            Ok(BufWriter::with_capacity(
                1 << 20,
                File::create(&p).ctx(format!("création de {}", p.display()))?,
            ))
        };
        Ok(CaptureWriter {
            dir: dir.to_path_buf(),
            width,
            height,
            frames: f("frames.jsonl")?,
            luma: f("luma.raw")?,
            count: 0,
            bytes: 0,
        })
    }

    /// Images écrites.
    pub fn count(&self) -> u64 {
        self.count
    }

    /// Octets de `luma.raw` écrits.
    pub fn bytes(&self) -> u64 {
        self.bytes
    }

    /// Ajoute une image : `rows(y)` rend la rangée `y` (au moins `width` octets).
    pub fn push<'a>(
        &mut self,
        fields: &FrameFields,
        mut rows: impl FnMut(usize) -> &'a [u8],
    ) -> Result<(), ReplayError> {
        let plane = (self.width * self.height) as u64;
        for y in 0..self.height {
            let r = rows(y);
            if r.len() < self.width {
                return Err(ReplayError::Invalid(format!("rangée {y} trop courte")));
            }
            self.luma
                .write_all(&r[..self.width])
                .ctx("écriture de luma.raw")?;
        }
        let line = serde_json::json!({
            "index": self.count,
            "sensor_timestamp_ns": fields.sensor_timestamp_ns,
            "exposure_ns": fields.exposure_ns,
            "iso": serde_json::Value::Null,
            "frame_duration_ns": fields.frame_duration_ns,
            "rolling_shutter_skew_ns": fields.rolling_shutter_skew_ns,
            "focus_distance": serde_json::Value::Null,
            "luma_offset": self.count * plane,
            "chroma_offset": serde_json::Value::Null,
            "dropped_before": fields.dropped_before,
        });
        writeln!(self.frames, "{line}").ctx("écriture de frames.jsonl")?;
        self.count += 1;
        self.bytes += plane;
        Ok(())
    }

    /// Termine le jeu : vide les tampons puis écrit `meta.json` (champs `extra` ajoutés).
    pub fn finish(mut self, fps_target: f64, notes: &str) -> Result<PathBuf, ReplayError> {
        self.frames.flush().ctx("écriture de frames.jsonl")?;
        self.luma.flush().ctx("écriture de luma.raw")?;
        let meta = serde_json::json!({
            "format": CAPTURE_FORMAT,
            "device": "synthétique (vorqalux-lab fast-synth)",
            "camera_id": "synth",
            "width": self.width,
            "height": self.height,
            "chroma": false,
            "fps_target": fps_target,
            "exposure_ns_requested": serde_json::Value::Null,
            "iso_requested": serde_json::Value::Null,
            "focus_mode": "synthetic",
            "notes": notes,
            "frame_count": self.count,
        });
        let tmp = self.dir.join("meta.json.tmp");
        std::fs::write(
            &tmp,
            serde_json::to_string_pretty(&meta).map_err(ReplayError::Json)?,
        )
        .ctx("écriture de meta.json")?;
        let dst = self.dir.join("meta.json");
        std::fs::rename(&tmp, &dst).ctx("écriture de meta.json")?;
        Ok(self.dir)
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub(crate) fn tmp(label: &str) -> PathBuf {
        // Sous le répertoire cible (pas le répertoire temporaire système, sur un disque plein).
        let d = std::env::current_exe()
            .unwrap()
            .parent()
            .unwrap()
            .join(format!("vq-replay-{label}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    #[test]
    fn write_then_read_back_and_truncation_is_clean() {
        let d = tmp("rt");
        let mut w = CaptureWriter::create(&d, 4, 3).unwrap();
        let img: Vec<u8> = (0..12).collect();
        for k in 0..3u64 {
            let f = FrameFields {
                sensor_timestamp_ns: Some(1000 + k as i64),
                dropped_before: k,
                ..FrameFields::default()
            };
            w.push(&f, |y| &img[y * 4..y * 4 + 4]).unwrap();
        }
        w.finish(30.0, "test").unwrap();
        let mut r = CaptureReader::open(&d).unwrap();
        assert_eq!(
            (r.meta.width, r.meta.height, r.meta.frame_count),
            (4, 3, Some(3))
        );
        let mut buf = Vec::new();
        let mut n = 0;
        while let Some(rec) = r.next_record().unwrap() {
            let rec = rec.unwrap();
            assert_eq!(rec.dropped_before, Some(rec.rank));
            r.read_luma(&rec, &mut buf).unwrap();
            assert_eq!(buf, img);
            n += 1;
        }
        assert_eq!(n, 3);
        // Tronqué : 2,5 plans seulement, une ligne illisible, une ligne démesurée.
        let f = std::fs::OpenOptions::new()
            .write(true)
            .open(d.join("luma.raw"))
            .unwrap();
        f.set_len(30).unwrap();
        drop(f);
        let mut lines = std::fs::read_to_string(d.join("frames.jsonl")).unwrap();
        lines.push_str("{\"index\": \n");
        lines.push_str(&"x".repeat(MAX_LINE + 10));
        lines.push('\n');
        lines.push_str("{\"index\":3,\"luma_offset\":null}");
        std::fs::write(d.join("frames.jsonl"), lines).unwrap();
        let mut r = CaptureReader::open(&d).unwrap();
        let mut issues = Vec::new();
        let mut ok = 0;
        while let Some(rec) = r.next_record().unwrap() {
            match rec {
                Ok(rec) => match r.read_luma(&rec, &mut buf) {
                    Ok(()) => ok += 1,
                    Err(e) => issues.push(e),
                },
                Err(e) => issues.push(e),
            }
        }
        assert_eq!(ok, 2);
        assert!(matches!(
            issues[0],
            FrameIssue::Truncated {
                offset: 24,
                file_len: 30
            }
        ));
        assert_eq!(r.bad_lines, 2);
        assert!(matches!(issues.last(), Some(FrameIssue::Truncated { .. })));
        std::fs::remove_dir_all(&d).unwrap();
    }

    /// Chaque ligne lit SON plan : plans distincts (octet = rang), `luma_offset` non contigu
    /// (trous dans `luma.raw`), `luma_offset` null (= index × plan), et ligne corrompue au milieu
    /// (sautée, la suite est lue). Relecture adverse : un décalage d'une image n'était détecté
    /// qu'incidemment.
    #[test]
    fn each_line_reads_its_own_plane_with_holes_and_null_offsets() {
        let d = tmp("planes");
        std::fs::create_dir_all(&d).unwrap();
        let plane = 4 * 3;
        std::fs::write(
            d.join("meta.json"),
            r#"{"format":"vqlab-capture-1","width":4,"height":3,"frame_count":5}"#,
        )
        .unwrap();
        // luma.raw : 8 emplacements ; l'emplacement k est rempli de l'octet 100 + k.
        let mut raw = Vec::new();
        for k in 0..8u8 {
            raw.extend(std::iter::repeat_n(100 + k, plane));
        }
        std::fs::write(d.join("luma.raw"), &raw).unwrap();
        // (index, luma_offset) : contigu, trou (emplacement 3), null (index 2 → emplacement 2),
        // corrompu (au-delà de la fin), puis emplacement 7.
        let lines = [
            r#"{"index":0,"luma_offset":0}"#.to_string(),
            format!(r#"{{"index":1,"luma_offset":{}}}"#, 3 * plane),
            r#"{"index":2,"luma_offset":null}"#.to_string(),
            r#"{"index":3,"luma_offset":999999999}"#.to_string(),
            format!(r#"{{"index":4,"luma_offset":{}}}"#, 7 * plane),
        ];
        std::fs::write(d.join("frames.jsonl"), lines.join("\n") + "\n").unwrap();
        let mut r = CaptureReader::open(&d).unwrap();
        let mut buf = Vec::new();
        let mut got = Vec::new();
        while let Some(rec) = r.next_record().unwrap() {
            let rec = rec.unwrap();
            match r.read_luma(&rec, &mut buf) {
                Ok(()) => {
                    assert!(buf.iter().all(|&b| b == buf[0]));
                    got.push((rec.rank, buf[0]));
                }
                Err(FrameIssue::BadOffset { offset, .. }) => {
                    assert_eq!((rec.rank, offset), (3, 999_999_999));
                    got.push((rec.rank, 0));
                }
                Err(e) => panic!("{e}"),
            }
        }
        assert_eq!(got, vec![(0, 100), (1, 103), (2, 102), (3, 0), (4, 107)]);
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn inconsistent_meta_is_an_error() {
        let d = tmp("meta");
        std::fs::create_dir_all(&d).unwrap();
        for m in [
            r#"{"format":"vqlab-capture-1","width":0,"height":10}"#,
            r#"{"format":"vqlab-capture-1","width":100000,"height":10}"#,
            r#"{"format":"vqlab-capture-1","width":16384,"height":16384}"#,
            r#"{"format":"autre","width":10,"height":10}"#,
            r#"{"format":"vqlab-capture-1","width":null,"height":10}"#,
            "pas du json",
        ] {
            std::fs::write(d.join("meta.json"), m).unwrap();
            assert!(read_meta(&d).is_err(), "{m}");
        }
        std::fs::remove_file(d.join("meta.json")).unwrap();
        assert!(read_meta(&d).is_err());
        std::fs::remove_dir_all(&d).unwrap();
    }

    /// Les deux lecteurs de lignes donnent les mêmes rangs aux mêmes lignes non vides ; seules
    /// diffèrent les politiques : borne et UTF-8 « lossy » (tolérante), UTF-8 strict (autres).
    #[test]
    fn line_readers_share_ranks_and_keep_their_policies() {
        let text = b"{\"index\":0}\r\n\n   \n{\"index\":1} \x0c\n{\"index\":2}";
        let mut b = BoundedLines::new(&text[..]);
        let mut got = Vec::new();
        while let Some(l) = b.next_line().unwrap() {
            match l {
                Line::Text { rank, text } => got.push((rank, text.to_string())),
                Line::TooLong { rank } => panic!("ligne {rank}"),
            }
        }
        assert_eq!(
            got,
            vec![
                (0, "{\"index\":0}\r\n".to_string()),
                (1, "{\"index\":1} \x0c\n".to_string()),
                (2, "{\"index\":2}".to_string()),
            ]
        );
        assert!(b.next_line().unwrap().is_none());
        let mut u = Utf8Lines::new(&text[..]);
        let mut got = Vec::new();
        while let Some((rank, t)) = u.next_line().unwrap() {
            got.push((rank, t.to_string()));
        }
        assert_eq!(
            got,
            vec![
                (0, "{\"index\":0}".to_string()),
                (1, "{\"index\":1} \x0c".to_string()),
                (2, "{\"index\":2}".to_string()),
            ]
        );
        // UTF-8 invalide : remplacé (tolérante), erreur d'E/S (stricte et brute).
        let bad = b"{\"index\":0,\"x\":\"\xff\"}\n";
        let mut b = BoundedLines::new(&bad[..]);
        assert!(matches!(
            b.next_line().unwrap(),
            Some(Line::Text { rank: 0, .. })
        ));
        let mut u = Utf8Lines::new(&bad[..]);
        assert!(u.next_line().is_err());
        // Ligne démesurée : un rang, sans texte, puis la suite.
        let mut long = vec![b'x'; MAX_LINE + 5];
        long.extend_from_slice(b"\n{\"index\":1}\n");
        let mut b = BoundedLines::new(&long[..]);
        assert_eq!(b.next_line().unwrap(), Some(Line::TooLong { rank: 0 }));
        assert!(matches!(
            b.next_line().unwrap(),
            Some(Line::Text { rank: 1, .. })
        ));
    }

    #[test]
    fn records_offsets_and_dimensions() {
        let j: serde_json::Value = serde_json::from_str(
            r#"{"index":7,"sensor_timestamp_ns":-5,"iso":"x","focus_distance":2.5,"dropped_before":null}"#,
        )
        .unwrap();
        let r = FrameRecord::from_json(3, &j).unwrap();
        assert_eq!(
            (
                r.rank,
                r.index,
                r.sensor_timestamp_ns,
                r.iso,
                r.focus_distance
            ),
            (3, 7, Some(-5), None, Some(2.5))
        );
        assert_eq!((r.luma_offset, r.dropped_before), (None, None));
        assert_eq!(plane_offset(&r, 10), 70);
        let big = FrameRecord {
            index: u64::MAX / 2,
            ..FrameRecord::default()
        };
        assert_eq!(plane_offset(&big, 3), u64::MAX);
        let off = FrameRecord {
            luma_offset: Some(5),
            index: 9,
            ..FrameRecord::default()
        };
        assert_eq!(plane_offset(&off, 10), 5);
        assert!(FrameRecord::from_json(0, &serde_json::json!({"index": -1})).is_none());
        assert!(FrameRecord::from_json(0, &serde_json::json!([1])).is_none());
        let m = serde_json::json!({"format": CAPTURE_FORMAT, "width": 16384, "height": 0});
        assert_eq!(meta_format(&m), CAPTURE_FORMAT);
        assert_eq!(meta_format(&serde_json::json!({"format": 1})), "");
        assert_eq!(meta_dim(&m, "width"), Ok(16384));
        assert_eq!(meta_dim(&m, "height"), Err(DimError::OutOfRange(0)));
        assert_eq!(meta_dim(&m, "depth"), Err(DimError::Missing));
    }
}
