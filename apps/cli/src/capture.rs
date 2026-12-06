//! Jeu de captures `vqlab-capture-1` (format de l'application de labo, `lab/docs/FORMAT.md` §7 et
//! `lab/docs/CAPTURE_ANDROID.md`) : lecture en flux, image par image, et écriture (caméra
//! synthétique de `fast-synth`). Lecteur PORTÉ de `crates/fast/labreplay` (`read_frames`,
//! `LumaReader`), sans aucune dépendance vers `lab/`.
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
//! Mémoire bornée quelle que soit la taille du jeu (un jeu réel fait plusieurs gigaoctets) : une
//! ligne de `frames.jsonl` à la fois (64 Kio au plus), un plan à la fois dans un tampon réutilisé.
//! Aucune entrée ne provoque de panique : dimensions hors bornes, `meta.json` absent ou mal formé
//! → erreur ; ligne illisible → ignorée et comptée ; `luma_offset` hors de `luma.raw` alors que la
//! position séquentielle de la ligne (rang × plan) y est encore → [`FrameIssue::BadOffset`], image
//! sautée, la lecture continue ; image au-delà de la fin de `luma.raw` à sa position séquentielle
//! (jeu tronqué) → [`FrameIssue::Truncated`], la lecture s'arrête proprement.

use std::fs::File;
use std::io::{BufRead, BufReader, BufWriter, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::common::{CliError, IoCtx};

/// Identifiant du format.
pub const CAPTURE_FORMAT: &str = "vqlab-capture-1";

/// Côté maximal d'une image (pixels) : bien au-delà des 4080 × 3060 du capteur visé.
pub const MAX_SIDE: usize = 16_384;

/// Taille maximale d'un plan (octets) : 128 Mio (dix fois le plus grand capteur visé,
/// 4080 × 3060).
pub const MAX_PLANE: usize = 128 << 20;

/// Longueur maximale d'une ligne de `frames.jsonl` (octets).
const MAX_LINE: usize = 64 << 10;

/// Champs utiles de `meta.json`.
#[derive(Debug, Clone, Serialize)]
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

/// Une ligne de `frames.jsonl`.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct FrameRecord {
    /// Rang de la ligne (0, 1, 2…).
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
    /// Position du plan Y dans `luma.raw`.
    pub luma_offset: Option<u64>,
    /// Images perdues avant celle-ci.
    pub dropped_before: Option<u64>,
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

fn opt_i64(j: &serde_json::Value, k: &str) -> Option<i64> {
    j.get(k).and_then(serde_json::Value::as_i64)
}

fn opt_u64(j: &serde_json::Value, k: &str) -> Option<u64> {
    j.get(k).and_then(serde_json::Value::as_u64)
}

/// Lit `meta.json` et contrôle les dimensions AVANT toute allocation.
pub fn read_meta(dir: &Path) -> Result<CaptureMeta, CliError> {
    let path = dir.join("meta.json");
    let mut text = String::new();
    File::open(&path)
        .ctx(format!(
            "ouverture de {} (un jeu sans meta.json est incomplet)",
            path.display()
        ))?
        .take(1 << 20)
        .read_to_string(&mut text)
        .ctx(format!("lecture de {}", path.display()))?;
    let j: serde_json::Value = serde_json::from_str(&text)
        .map_err(|e| CliError::Other(format!("meta.json illisible : {e}")))?;
    let format = j
        .get("format")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("")
        .to_string();
    if format != CAPTURE_FORMAT {
        return Err(CliError::Other(format!(
            "meta.json : format « {format} », « {CAPTURE_FORMAT} » attendu"
        )));
    }
    let dim = |k: &str| -> Result<usize, CliError> {
        let v = opt_u64(&j, k).ok_or_else(|| {
            CliError::Other(format!("meta.json : champ « {k} » absent ou invalide"))
        })?;
        if v == 0 || v > MAX_SIDE as u64 {
            return Err(CliError::Other(format!(
                "meta.json : {k} = {v} hors de 1..={MAX_SIDE} (dimensions incohérentes)"
            )));
        }
        Ok(v as usize)
    };
    let (width, height) = (dim("width")?, dim("height")?);
    if width * height > MAX_PLANE {
        return Err(CliError::Other(format!(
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

/// Lecteur en flux d'un jeu `vqlab-capture-1`.
pub struct CaptureReader {
    /// Répertoire du jeu.
    pub dir: PathBuf,
    /// Métadonnées.
    pub meta: CaptureMeta,
    lines: BufReader<File>,
    luma: File,
    luma_len: u64,
    plane: usize,
    rank: u64,
    line: Vec<u8>,
    /// Lignes illisibles rencontrées.
    pub bad_lines: u64,
    /// Lignes dont `index` diffère du rang.
    pub index_mismatches: u64,
    eof: bool,
}

impl std::fmt::Debug for CaptureReader {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CaptureReader")
            .field("dir", &self.dir)
            .field("meta", &self.meta)
            .field("rank", &self.rank)
            .finish_non_exhaustive()
    }
}

impl CaptureReader {
    /// Ouvre le jeu `dir` (meta.json, frames.jsonl, luma.raw).
    pub fn open(dir: &Path) -> Result<CaptureReader, CliError> {
        let meta = read_meta(dir)?;
        let fpath = dir.join("frames.jsonl");
        let lines =
            BufReader::new(File::open(&fpath).ctx(format!("ouverture de {}", fpath.display()))?);
        let lpath = dir.join("luma.raw");
        let luma = File::open(&lpath).ctx(format!("ouverture de {}", lpath.display()))?;
        let luma_len = luma
            .metadata()
            .ctx(format!("taille de {}", lpath.display()))?
            .len();
        Ok(CaptureReader {
            dir: dir.to_path_buf(),
            plane: meta.width * meta.height,
            meta,
            lines,
            luma,
            luma_len,
            rank: 0,
            line: Vec::with_capacity(512),
            bad_lines: 0,
            index_mismatches: 0,
            eof: false,
        })
    }

    /// Taille d'un plan Y (octets).
    pub fn plane_len(&self) -> usize {
        self.plane
    }

    /// Taille de `luma.raw`.
    pub fn luma_len(&self) -> u64 {
        self.luma_len
    }

    /// Ligne suivante (bornée à 64 Kio) ; `Ok(None)` en fin de fichier.
    fn next_line(&mut self) -> Result<Option<Result<(), String>>, CliError> {
        self.line.clear();
        let mut too_long = false;
        loop {
            let n = (&mut self.lines)
                .take((MAX_LINE + 1) as u64)
                .read_until(b'\n', &mut self.line)
                .ctx("lecture de frames.jsonl")?;
            if n == 0 {
                if self.line.is_empty() && !too_long {
                    return Ok(None);
                }
                break;
            }
            if self.line.last() == Some(&b'\n') {
                break;
            }
            if self.line.len() > MAX_LINE {
                // Ligne démesurée : on la consomme jusqu'à sa fin sans la garder.
                too_long = true;
                self.line.clear();
                continue;
            }
        }
        if too_long {
            return Ok(Some(Err(format!("ligne de plus de {MAX_LINE} octets"))));
        }
        Ok(Some(Ok(())))
    }

    /// Enregistrement suivant : `Ok(None)` en fin de fichier ; `Ok(Some(Err(_)))` pour une
    /// ligne illisible (comptée, la lecture peut continuer).
    pub fn next_record(&mut self) -> Result<Option<Result<FrameRecord, FrameIssue>>, CliError> {
        loop {
            if self.eof {
                return Ok(None);
            }
            let Some(r) = self.next_line()? else {
                self.eof = true;
                return Ok(None);
            };
            let rank = self.rank;
            if let Err(e) = r {
                self.rank += 1;
                self.bad_lines += 1;
                return Ok(Some(Err(FrameIssue::BadLine(format!(
                    "ligne {rank} : {e}"
                )))));
            }
            let text = String::from_utf8_lossy(&self.line);
            let text = text.trim();
            if text.is_empty() {
                continue;
            }
            self.rank += 1;
            let j: serde_json::Value = match serde_json::from_str(text) {
                Ok(j) => j,
                Err(e) => {
                    self.bad_lines += 1;
                    return Ok(Some(Err(FrameIssue::BadLine(format!(
                        "ligne {rank} : {e}"
                    )))));
                }
            };
            let Some(index) = opt_u64(&j, "index") else {
                self.bad_lines += 1;
                return Ok(Some(Err(FrameIssue::BadLine(format!(
                    "ligne {rank} : champ index absent ou invalide"
                )))));
            };
            if index != rank {
                self.index_mismatches += 1;
            }
            return Ok(Some(Ok(FrameRecord {
                rank,
                index,
                sensor_timestamp_ns: opt_i64(&j, "sensor_timestamp_ns"),
                exposure_ns: opt_i64(&j, "exposure_ns"),
                iso: opt_i64(&j, "iso"),
                frame_duration_ns: opt_i64(&j, "frame_duration_ns"),
                rolling_shutter_skew_ns: opt_i64(&j, "rolling_shutter_skew_ns"),
                luma_offset: opt_u64(&j, "luma_offset"),
                dropped_before: opt_u64(&j, "dropped_before"),
            })));
        }
    }

    /// Lit le plan Y de `rec` dans `buf` (redimensionné à la taille du plan, réutilisé).
    pub fn read_luma(&mut self, rec: &FrameRecord, buf: &mut Vec<u8>) -> Result<(), FrameIssue> {
        let plane = self.plane as u64;
        let offset = rec
            .luma_offset
            .or_else(|| rec.index.checked_mul(plane))
            .unwrap_or(u64::MAX);
        let end = offset.saturating_add(plane);
        if end > self.luma_len {
            // Vraie fin des données (troncature) seulement si la position séquentielle de la
            // ligne est elle aussi au-delà ; sinon la ligne est corrompue : image sautée.
            let seq_end = rec.rank.saturating_add(1).saturating_mul(plane);
            return Err(if seq_end <= self.luma_len {
                FrameIssue::BadOffset {
                    offset,
                    file_len: self.luma_len,
                }
            } else {
                FrameIssue::Truncated {
                    offset,
                    file_len: self.luma_len,
                }
            });
        }
        buf.resize(self.plane, 0);
        let r = self
            .luma
            .seek(SeekFrom::Start(offset))
            .and_then(|_| self.luma.read_exact(buf));
        r.map_err(|_| FrameIssue::Truncated {
            offset,
            file_len: self.luma_len,
        })
    }
}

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
    pub fn create(dir: &Path, width: usize, height: usize) -> Result<CaptureWriter, CliError> {
        if width == 0 || height == 0 || width > MAX_SIDE || height > MAX_SIDE {
            return Err(CliError::Usage(format!(
                "dimensions {width} × {height} hors bornes"
            )));
        }
        std::fs::create_dir_all(dir).ctx(format!("création de {}", dir.display()))?;
        let _ = std::fs::remove_file(dir.join("meta.json"));
        let f = |n: &str| -> Result<BufWriter<File>, CliError> {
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
    ) -> Result<(), CliError> {
        let plane = (self.width * self.height) as u64;
        for y in 0..self.height {
            let r = rows(y);
            if r.len() < self.width {
                return Err(CliError::Other(format!("rangée {y} trop courte")));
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
    pub fn finish(mut self, fps_target: f64, notes: &str) -> Result<PathBuf, CliError> {
        self.frames.flush().ctx("écriture de frames.jsonl")?;
        self.luma.flush().ctx("écriture de luma.raw")?;
        let meta = serde_json::json!({
            "format": CAPTURE_FORMAT,
            "device": "synthétique (vorqalux fast-synth)",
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
        std::fs::write(&tmp, serde_json::to_string_pretty(&meta)?).ctx("écriture de meta.json")?;
        let dst = self.dir.join("meta.json");
        std::fs::rename(&tmp, &dst).ctx("écriture de meta.json")?;
        Ok(self.dir)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(label: &str) -> PathBuf {
        // Sous le répertoire cible (pas le répertoire temporaire système, sur un disque plein).
        let d = std::env::current_exe()
            .unwrap()
            .parent()
            .unwrap()
            .join(format!("vq-capture-{label}-{}", std::process::id()));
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
}
