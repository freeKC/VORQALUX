//! Contrat « jeu de captures » `vqlab-capture-1` (FORMAT.md §7) : lecture et écriture.
//!
//! Répertoire :
//! - `meta.json` : description de la session de capture ;
//! - `frames.jsonl` : une ligne JSON par image (valeurs inconnues = `null`) ;
//! - `luma.raw` : plans Y 8 bits concaténés, `width × height` octets par image, sans bourrage ;
//! - `chroma.raw` (facultatif) : plans UV entrelacés (U, V), `(width/2) × (height/2) × 2` octets.
//!
//! Les champs supplémentaires sont tolérés (extensions de l'application de capture).

use std::fs::File;
use std::io::{BufRead, BufReader, BufWriter, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::error::{LabError, LabResult};

/// Identifiant de format des jeux de captures.
pub const CAPTURE_FORMAT: &str = "vqlab-capture-1";

/// `meta.json`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CaptureMeta {
    /// Doit valoir [`CAPTURE_FORMAT`].
    pub format: String,
    /// Appareil (modèle).
    pub device: Option<String>,
    /// Identifiant Camera2 de la caméra.
    pub camera_id: Option<String>,
    /// Largeur des plans Y.
    pub width: u32,
    /// Hauteur des plans Y.
    pub height: u32,
    /// Présence de `chroma.raw`.
    pub chroma: bool,
    /// Cadence demandée (images/s).
    pub fps_target: Option<f64>,
    /// Temps de pose demandé (ns ; `null` = automatique).
    pub exposure_ns_requested: Option<i64>,
    /// Sensibilité demandée (`null` = automatique).
    pub iso_requested: Option<i64>,
    /// Mode de mise au point.
    pub focus_mode: Option<String>,
    /// Notes libres (conditions de prise de vue, écran, distance…).
    pub notes: Option<String>,
    /// Nombre d'images.
    pub frame_count: u64,
}

/// Ligne de `frames.jsonl`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct FrameRecord {
    /// Rang de l'image dans le jeu (0..frame_count).
    pub index: u64,
    /// Horodatage capteur (ns, horloge propre à la caméra).
    pub sensor_timestamp_ns: Option<i64>,
    /// Pose effective (ns).
    pub exposure_ns: Option<i64>,
    /// Sensibilité effective.
    pub iso: Option<i64>,
    /// Durée d'image (ns).
    pub frame_duration_ns: Option<i64>,
    /// Décalage d'obturateur déroulant entre première et dernière ligne (ns).
    pub rolling_shutter_skew_ns: Option<i64>,
    /// Distance de mise au point (dioptries).
    pub focus_distance: Option<f64>,
    /// Décalage du plan Y dans `luma.raw` (octets).
    pub luma_offset: Option<u64>,
    /// Décalage du plan UV dans `chroma.raw` (octets).
    pub chroma_offset: Option<u64>,
    /// Images perdues depuis la précédente.
    pub dropped_before: Option<u64>,
}

/// Jeu de captures ouvert en lecture.
pub struct CaptureSet {
    /// Répertoire.
    pub dir: PathBuf,
    /// Métadonnées.
    pub meta: CaptureMeta,
    /// Images.
    pub frames: Vec<FrameRecord>,
    /// Anomalies non bloquantes du jeu (données en excès, jeu déclaré incomplet, avertissements
    /// de l'application de capture) : recopiées dans le rapport d'analyse.
    pub warnings: Vec<String>,
    luma: File,
    chroma: Option<File>,
}

impl CaptureSet {
    /// Ouvre et valide un jeu de captures.
    pub fn open(dir: &Path) -> LabResult<CaptureSet> {
        let meta_text = std::fs::read_to_string(dir.join("meta.json"))
            .map_err(|e| LabError::Capture(format!("meta.json : {e}")))?;
        let meta: CaptureMeta = serde_json::from_str(&meta_text)
            .map_err(|e| LabError::Capture(format!("meta.json : {e}")))?;
        if meta.format != CAPTURE_FORMAT {
            return Err(LabError::Capture(format!(
                "format « {} », attendu « {CAPTURE_FORMAT} »",
                meta.format
            )));
        }
        if meta.width < 16 || meta.height < 16 || meta.width > 16_384 || meta.height > 16_384 {
            return Err(LabError::Capture(format!(
                "dimensions {}×{} invalides",
                meta.width, meta.height
            )));
        }
        if meta.chroma && (meta.width % 2 != 0 || meta.height % 2 != 0) {
            return Err(LabError::Capture(
                "chroma 4:2:0 exige des dimensions paires".into(),
            ));
        }
        let f = File::open(dir.join("frames.jsonl"))
            .map_err(|e| LabError::Capture(format!("frames.jsonl : {e}")))?;
        let mut frames = Vec::new();
        for (n, line) in BufReader::new(f).lines().enumerate() {
            let line = line?;
            if line.trim().is_empty() {
                continue;
            }
            let r: FrameRecord = serde_json::from_str(&line)
                .map_err(|e| LabError::Capture(format!("frames.jsonl ligne {} : {e}", n + 1)))?;
            frames.push(r);
        }
        if frames.len() as u64 != meta.frame_count {
            return Err(LabError::Capture(format!(
                "frame_count = {} mais {} lignes dans frames.jsonl",
                meta.frame_count,
                frames.len()
            )));
        }
        let plane = meta.width as u64 * meta.height as u64;
        let luma = File::open(dir.join("luma.raw"))
            .map_err(|e| LabError::Capture(format!("luma.raw : {e}")))?;
        let luma_len = luma.metadata()?.len();
        let chroma = if meta.chroma {
            Some(
                File::open(dir.join("chroma.raw"))
                    .map_err(|e| LabError::Capture(format!("chroma.raw : {e}")))?,
            )
        } else {
            None
        };
        let chroma_len = match &chroma {
            Some(c) => c.metadata()?.len(),
            None => 0,
        };
        for (i, r) in frames.iter().enumerate() {
            if r.index != i as u64 {
                return Err(LabError::Capture(format!(
                    "ligne {} : index {} au lieu de {i}",
                    i + 1,
                    r.index
                )));
            }
            let off = r.luma_offset.unwrap_or(i as u64 * plane);
            if off.checked_add(plane).is_none_or(|end| end > luma_len) {
                return Err(LabError::Capture(format!("image {i} : luma.raw tronqué")));
            }
            if meta.chroma {
                let off = r.chroma_offset.unwrap_or(i as u64 * (plane / 2));
                if off
                    .checked_add(plane / 2)
                    .is_none_or(|end| end > chroma_len)
                {
                    return Err(LabError::Capture(format!("image {i} : chroma.raw tronqué")));
                }
            }
        }
        let mut warnings = Vec::new();
        // Décalages contigus (implicites ou écrits) : le fichier doit faire exactement
        // frame_count plans ; un excès trahit une image partielle écrite après une erreur.
        let contiguous = |plane: u64, get: fn(&FrameRecord) -> Option<u64>| {
            frames
                .iter()
                .enumerate()
                .all(|(i, r)| get(r).unwrap_or(i as u64 * plane) == i as u64 * plane)
        };
        let expected = meta.frame_count * plane;
        if contiguous(plane, |r| r.luma_offset) && luma_len != expected {
            warnings.push(format!(
                "luma.raw : {luma_len} octets pour {expected} attendus ({} images de {plane}                  octets) : données en excès (image partielle après une erreur d'écriture ?)",
                meta.frame_count
            ));
        }
        if meta.chroma
            && contiguous(plane / 2, |r| r.chroma_offset)
            && chroma_len != meta.frame_count * (plane / 2)
        {
            warnings.push(format!(
                "chroma.raw : {chroma_len} octets pour {} attendus",
                meta.frame_count * (plane / 2)
            ));
        }
        // Extensions de meta.json (champs tolérés) et stats.json de l'application (hors contrat).
        if let Ok(v) = serde_json::from_str::<serde_json::Value>(&meta_text) {
            if v.get("incomplete").and_then(|x| x.as_bool()) == Some(true) {
                warnings.push("meta.json : jeu déclaré incomplet (\"incomplete\": true)".into());
            }
            if v.get("settings_confirmed").and_then(|x| x.as_bool()) == Some(false) {
                warnings.push(
                    "meta.json : réglages manuels (pose, ISO) non confirmés par la caméra".into(),
                );
            }
        }
        if let Ok(text) = std::fs::read_to_string(dir.join("stats.json")) {
            if let Ok(v) = serde_json::from_str::<serde_json::Value>(&text) {
                if v.get("ok").and_then(|x| x.as_bool()) == Some(false) {
                    warnings.push(format!(
                        "stats.json : rafale en échec ({})",
                        v.get("error")
                            .map_or("sans détail".into(), |e| e.to_string())
                    ));
                }
                if v.get("settings_confirmed").and_then(|x| x.as_bool()) == Some(false) {
                    warnings.push(
                        "stats.json : réglages manuels (pose, ISO) non confirmés par la caméra"
                            .into(),
                    );
                }
                if let Some(w) = v.get("warnings").and_then(|x| x.as_array()) {
                    for x in w {
                        warnings.push(format!(
                            "stats.json : {}",
                            x.as_str().map_or(x.to_string(), str::to_string)
                        ));
                    }
                }
            }
        }
        Ok(CaptureSet {
            dir: dir.to_path_buf(),
            meta,
            frames,
            warnings,
            luma,
            chroma,
        })
    }

    /// Octets d'un plan Y.
    pub fn luma_len(&self) -> usize {
        self.meta.width as usize * self.meta.height as usize
    }

    /// Octets d'un plan UV.
    pub fn chroma_len(&self) -> usize {
        self.luma_len() / 2
    }

    /// Lit le plan Y de l'image `i` dans `buf` (redimensionné).
    pub fn read_luma(&mut self, i: usize, buf: &mut Vec<u8>) -> LabResult<()> {
        let n = self.luma_len();
        let off = self.frames[i].luma_offset.unwrap_or((i * n) as u64);
        buf.resize(n, 0);
        self.luma.seek(SeekFrom::Start(off))?;
        self.luma.read_exact(buf)?;
        Ok(())
    }

    /// Lit le plan UV de l'image `i` (faux si le jeu n'a pas de chroma).
    pub fn read_chroma(&mut self, i: usize, buf: &mut Vec<u8>) -> LabResult<bool> {
        let n = self.chroma_len();
        let Some(f) = self.chroma.as_mut() else {
            return Ok(false);
        };
        let off = self.frames[i].chroma_offset.unwrap_or((i * n) as u64);
        buf.resize(n, 0);
        f.seek(SeekFrom::Start(off))?;
        f.read_exact(buf)?;
        Ok(true)
    }
}

/// Écriture d'un jeu de captures (simulateur, tests, outils).
pub struct CaptureWriter {
    dir: PathBuf,
    meta: CaptureMeta,
    frames: BufWriter<File>,
    luma: BufWriter<File>,
    chroma: Option<BufWriter<File>>,
    luma_off: u64,
    chroma_off: u64,
    count: u64,
}

impl CaptureWriter {
    /// Crée le répertoire et les fichiers ; `meta.frame_count` est fixé à la fermeture.
    pub fn create(dir: &Path, meta: CaptureMeta) -> LabResult<CaptureWriter> {
        std::fs::create_dir_all(dir)?;
        let frames = BufWriter::new(File::create(dir.join("frames.jsonl"))?);
        let luma = BufWriter::new(File::create(dir.join("luma.raw"))?);
        let chroma = if meta.chroma {
            Some(BufWriter::new(File::create(dir.join("chroma.raw"))?))
        } else {
            None
        };
        Ok(CaptureWriter {
            dir: dir.to_path_buf(),
            meta,
            frames,
            luma,
            chroma,
            luma_off: 0,
            chroma_off: 0,
            count: 0,
        })
    }

    /// Ajoute une image ; `index`, `luma_offset` et `chroma_offset` sont fixés ici.
    pub fn push(
        &mut self,
        mut rec: FrameRecord,
        luma: &[u8],
        chroma: Option<&[u8]>,
    ) -> LabResult<()> {
        let plane = self.meta.width as usize * self.meta.height as usize;
        if luma.len() != plane {
            return Err(LabError::Capture(format!(
                "plan Y de {} octets, {plane} attendus",
                luma.len()
            )));
        }
        rec.index = self.count;
        rec.luma_offset = Some(self.luma_off);
        self.luma.write_all(luma)?;
        self.luma_off += plane as u64;
        match (&mut self.chroma, chroma) {
            (Some(w), Some(c)) if c.len() == plane / 2 => {
                rec.chroma_offset = Some(self.chroma_off);
                w.write_all(c)?;
                self.chroma_off += c.len() as u64;
            }
            (None, None) => rec.chroma_offset = None,
            _ => {
                return Err(LabError::Capture(
                    "plan UV absent ou de mauvaise taille".into(),
                ))
            }
        }
        serde_json::to_writer(&mut self.frames, &rec)?;
        self.frames.write_all(b"\n")?;
        self.count += 1;
        Ok(())
    }

    /// Termine l'écriture (`meta.json` en dernier : un jeu sans meta.json est incomplet).
    pub fn finish(mut self) -> LabResult<CaptureMeta> {
        self.frames.flush()?;
        self.luma.flush()?;
        if let Some(c) = self.chroma.as_mut() {
            c.flush()?;
        }
        self.meta.frame_count = self.count;
        let text = serde_json::to_string_pretty(&self.meta)?;
        std::fs::write(self.dir.join("meta.json"), text)?;
        Ok(self.meta)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("vqlab-test-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    fn meta(chroma: bool) -> CaptureMeta {
        CaptureMeta {
            format: CAPTURE_FORMAT.into(),
            device: Some("essai".into()),
            camera_id: None,
            width: 32,
            height: 16,
            chroma,
            fps_target: Some(30.0),
            exposure_ns_requested: None,
            iso_requested: None,
            focus_mode: None,
            notes: None,
            frame_count: 0,
        }
    }

    #[test]
    fn write_then_read() {
        let d = tmp("rw");
        let mut w = CaptureWriter::create(&d, meta(true)).unwrap();
        for i in 0..3u8 {
            let rec = FrameRecord {
                sensor_timestamp_ns: Some(1000 * i64::from(i)),
                dropped_before: Some(u64::from(i)),
                ..Default::default()
            };
            w.push(rec, &vec![i; 512], Some(&vec![100 + i; 256]))
                .unwrap();
        }
        let m = w.finish().unwrap();
        assert_eq!(m.frame_count, 3);
        let mut set = CaptureSet::open(&d).unwrap();
        let mut b = Vec::new();
        set.read_luma(2, &mut b).unwrap();
        assert!(b.iter().all(|&v| v == 2));
        assert!(set.read_chroma(1, &mut b).unwrap());
        assert!(b.iter().all(|&v| v == 101));
        assert_eq!(set.frames[2].sensor_timestamp_ns, Some(2000));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn contract_with_nulls_and_extensions() {
        let d = tmp("nulls");
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(
            d.join("meta.json"),
            r#"{"format":"vqlab-capture-1","device":"SM-S926B","camera_id":"0","width":32,
                "height":16,"chroma":false,"fps_target":30,"exposure_ns_requested":null,
                "iso_requested":null,"focus_mode":"auto","notes":"","frame_count":2,
                "extension_inconnue":{"a":1}}"#,
        )
        .unwrap();
        std::fs::write(
            d.join("frames.jsonl"),
            "{\"index\":0,\"sensor_timestamp_ns\":5,\"exposure_ns\":null,\"iso\":null,\"frame_duration_ns\":null,\"rolling_shutter_skew_ns\":null,\"focus_distance\":null,\"luma_offset\":0,\"chroma_offset\":null,\"dropped_before\":null}\n{\"index\":1,\"sensor_timestamp_ns\":null,\"exposure_ns\":10,\"iso\":100,\"frame_duration_ns\":33,\"rolling_shutter_skew_ns\":7,\"focus_distance\":1.5,\"luma_offset\":512,\"chroma_offset\":null,\"dropped_before\":0}\n",
        )
        .unwrap();
        std::fs::write(d.join("luma.raw"), vec![0u8; 1024]).unwrap();
        let set = CaptureSet::open(&d).unwrap();
        assert_eq!(set.frames[1].iso, Some(100));
        assert_eq!(set.frames[0].exposure_ns, None);
        assert!(set.warnings.is_empty(), "{:?}", set.warnings);
        // Tronqué : refus.
        std::fs::write(d.join("luma.raw"), vec![0u8; 1000]).unwrap();
        assert!(CaptureSet::open(&d).is_err());
        // Excès de données (image partielle) : accepté mais signalé.
        std::fs::write(d.join("luma.raw"), vec![0u8; 1024 + 100]).unwrap();
        let set = CaptureSet::open(&d).unwrap();
        assert_eq!(set.warnings.len(), 1, "{:?}", set.warnings);
        assert!(set.warnings[0].contains("excès"), "{:?}", set.warnings);
        // Mauvais format : refus.
        std::fs::write(d.join("luma.raw"), vec![0u8; 1024]).unwrap();
        let m = std::fs::read_to_string(d.join("meta.json")).unwrap();
        std::fs::write(d.join("meta.json"), m.replace("vqlab-capture-1", "autre")).unwrap();
        assert!(CaptureSet::open(&d).is_err());
        let _ = std::fs::remove_dir_all(&d);
    }
}
