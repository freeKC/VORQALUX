//! Jeu `vqlab-capture-1` (format de l'application de labo, `lab/docs/FORMAT.md` §7) : lecture
//! des images d'une plage et écriture d'un EXTRAIT valide (commande `excerpt`).
//!
//! Lecture alignée sur `vorqalux fast-decode` (`apps/cli/src/capture.rs`, non importé : le banc
//! ne dépend que des crates de bibliothèque) pour que l'ENTRÉE du récepteur soit la même :
//! rang = numéro de ligne non vide de `frames.jsonl` ; `index`, `sensor_timestamp_ns` et
//! `dropped_before` passés tels quels à `FrameInput` ; plan Y lu à `luma_offset`, ou à
//! `index × plan` si absent. Différence assumée : une ligne illisible ou un plan hors de
//! `luma.raw` arrête le banc avec une erreur (un banc ne doit pas mesurer un jeu abîmé).
//!
//! Extrait : `meta.json` recopié (champs inconnus conservés) avec `frame_count` mis à jour et
//! un champ `extrait` (plage source, empreinte du `frames.jsonl` source) ; lignes de
//! `frames.jsonl` recopiées à l'identique SAUF `luma_offset`, réécrit pour le nouveau
//! `luma.raw` ; `index`, horodatages et `dropped_before` inchangés : le récepteur voit
//! exactement les mêmes images, dans le même ordre, avec les mêmes champs.

use std::fs::{self, File};
use std::io::{BufRead, BufReader, BufWriter, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

use serde_json::{json, Value};

use crate::util::{sha256_hex, Range};

/// Identifiant du format.
pub const CAPTURE_FORMAT: &str = "vqlab-capture-1";

/// Côté maximal (pixels).
const MAX_SIDE: u64 = 16_384;

/// Métadonnées utiles.
#[derive(Clone, Debug)]
pub struct Meta {
    /// Largeur.
    pub width: usize,
    /// Hauteur.
    pub height: usize,
    /// `meta.json` complet.
    pub raw: Value,
}

/// Une image du jeu.
#[derive(Clone, Debug)]
pub struct Record {
    /// Rang (ligne non vide de `frames.jsonl`).
    pub rank: u64,
    /// Champ `index`.
    pub index: u64,
    /// Horodatage capteur (ns).
    pub ts: Option<i64>,
    /// Images perdues avant celle-ci.
    pub dropped_before: u64,
    /// Position du plan dans `luma.raw`.
    pub offset: u64,
    /// Ligne JSON d'origine.
    pub line: Value,
}

/// Lit `meta.json`.
pub fn read_meta(dir: &Path) -> Result<Meta, String> {
    let p = dir.join("meta.json");
    let text = fs::read_to_string(&p)
        .map_err(|e| format!("lecture de {} : {e} (jeu incomplet ?)", p.display()))?;
    let raw: Value =
        serde_json::from_str(&text).map_err(|e| format!("meta.json illisible : {e}"))?;
    let fmt = raw.get("format").and_then(Value::as_str).unwrap_or("");
    if fmt != CAPTURE_FORMAT {
        return Err(format!(
            "meta.json : format « {fmt} », « {CAPTURE_FORMAT} » attendu"
        ));
    }
    let dim = |k: &str| -> Result<usize, String> {
        match raw.get(k).and_then(Value::as_u64) {
            Some(v) if v > 0 && v <= MAX_SIDE => Ok(v as usize),
            _ => Err(format!("meta.json : « {k} » absent ou hors bornes")),
        }
    };
    Ok(Meta {
        width: dim("width")?,
        height: dim("height")?,
        raw,
    })
}

/// Enregistrements de la plage `range` (tous si `None`).
pub fn read_records(dir: &Path, meta: &Meta, range: Option<Range>) -> Result<Vec<Record>, String> {
    let p = dir.join("frames.jsonl");
    let f = File::open(&p).map_err(|e| format!("ouverture de {} : {e}", p.display()))?;
    let plane = (meta.width * meta.height) as u64;
    let mut out = Vec::new();
    let mut rank = 0u64;
    for line in BufReader::new(f).lines() {
        let line = line.map_err(|e| format!("lecture de frames.jsonl : {e}"))?;
        let t = line.trim();
        if t.is_empty() {
            continue;
        }
        let r = rank;
        rank += 1;
        if range.is_some_and(|g| !g.contains(r)) {
            if range.is_some_and(|g| g.end.is_some_and(|e| r >= e)) {
                break;
            }
            continue;
        }
        let j: Value = serde_json::from_str(t)
            .map_err(|e| format!("frames.jsonl, ligne {r} illisible : {e}"))?;
        let index = j
            .get("index")
            .and_then(Value::as_u64)
            .ok_or_else(|| format!("frames.jsonl, ligne {r} : champ index absent"))?;
        let offset = j
            .get("luma_offset")
            .and_then(Value::as_u64)
            .unwrap_or(index.saturating_mul(plane));
        out.push(Record {
            rank: r,
            index,
            ts: j.get("sensor_timestamp_ns").and_then(Value::as_i64),
            dropped_before: j.get("dropped_before").and_then(Value::as_u64).unwrap_or(0),
            offset,
            line: j,
        });
    }
    Ok(out)
}

/// Lecteur des plans Y.
pub struct Luma {
    file: File,
    len: u64,
    plane: usize,
}

impl Luma {
    /// Ouvre `luma.raw`.
    pub fn open(dir: &Path, meta: &Meta) -> Result<Luma, String> {
        let p = dir.join("luma.raw");
        let file = File::open(&p).map_err(|e| format!("ouverture de {} : {e}", p.display()))?;
        let len = file
            .metadata()
            .map_err(|e| format!("taille de {} : {e}", p.display()))?
            .len();
        Ok(Luma {
            file,
            len,
            plane: meta.width * meta.height,
        })
    }

    /// Taille d'un plan.
    pub fn plane(&self) -> usize {
        self.plane
    }

    /// Lit le plan de `rec` dans `buf`.
    pub fn read(&mut self, rec: &Record, buf: &mut Vec<u8>) -> Result<(), String> {
        let end = rec.offset.saturating_add(self.plane as u64);
        if end > self.len {
            return Err(format!(
                "image de rang {} : plan à l'octet {} au-delà de luma.raw ({} octets)",
                rec.rank, rec.offset, self.len
            ));
        }
        buf.resize(self.plane, 0);
        self.file
            .seek(SeekFrom::Start(rec.offset))
            .and_then(|_| self.file.read_exact(buf))
            .map_err(|e| format!("lecture de l'image de rang {} : {e}", rec.rank))
    }
}

/// Bilan d'un extrait.
#[derive(Clone, Debug)]
pub struct ExcerptReport {
    /// Dossier écrit.
    pub out: PathBuf,
    /// Images écrites.
    pub frames: u64,
    /// Octets de `luma.raw`.
    pub luma_bytes: u64,
    /// Premier et dernier `index`.
    pub first_index: u64,
    /// Dernier `index`.
    pub last_index: u64,
    /// Empreinte du `frames.jsonl` source.
    pub source_frames_sha256: String,
}

/// Écrit l'extrait des images `range` de `src` dans `out` (dossier neuf ou vide exigé).
pub fn write_excerpt(src: &Path, range: Range, out: &Path) -> Result<ExcerptReport, String> {
    let meta = read_meta(src)?;
    if out.exists()
        && fs::read_dir(out)
            .map_err(|e| format!("{} : {e}", out.display()))?
            .next()
            .is_some()
    {
        return Err(format!(
            "{} existe et n'est pas vide : dossier neuf exigé",
            out.display()
        ));
    }
    let recs = read_records(src, &meta, Some(range))?;
    if recs.is_empty() {
        return Err(format!("aucune image dans la plage {}", range.text()));
    }
    let src_frames =
        fs::read(src.join("frames.jsonl")).map_err(|e| format!("lecture de frames.jsonl : {e}"))?;
    fs::create_dir_all(out).map_err(|e| format!("création de {} : {e}", out.display()))?;
    let mut luma = Luma::open(src, &meta)?;
    let plane = luma.plane() as u64;
    let mut lw = BufWriter::with_capacity(
        1 << 20,
        File::create(out.join("luma.raw")).map_err(|e| format!("création de luma.raw : {e}"))?,
    );
    let mut fw = BufWriter::new(
        File::create(out.join("frames.jsonl"))
            .map_err(|e| format!("création de frames.jsonl : {e}"))?,
    );
    let mut buf = Vec::new();
    for (i, r) in recs.iter().enumerate() {
        luma.read(r, &mut buf)?;
        lw.write_all(&buf)
            .map_err(|e| format!("écriture de luma.raw : {e}"))?;
        let mut line = r.line.clone();
        if let Some(o) = line.as_object_mut() {
            o.insert("luma_offset".into(), json!(i as u64 * plane));
        }
        writeln!(fw, "{line}").map_err(|e| format!("écriture de frames.jsonl : {e}"))?;
    }
    lw.flush()
        .map_err(|e| format!("écriture de luma.raw : {e}"))?;
    fw.flush()
        .map_err(|e| format!("écriture de frames.jsonl : {e}"))?;
    let mut m = meta.raw.clone();
    let src_sha = sha256_hex(&src_frames);
    if let Some(o) = m.as_object_mut() {
        o.insert("frame_count".into(), json!(recs.len()));
        o.insert(
            "extrait".into(),
            json!({
                "outil": "vq_fast_bench excerpt",
                "plage_source": range.text(),
                "frames_jsonl_source_sha256": src_sha,
                "note": "images recopiées à l'identique ; seul luma_offset est réécrit",
            }),
        );
    }
    // meta.json en dernier (un jeu sans meta.json est incomplet), par renommage.
    let tmp = out.join("meta.json.tmp");
    fs::write(
        &tmp,
        serde_json::to_string_pretty(&m).map_err(|e| e.to_string())?,
    )
    .map_err(|e| format!("écriture de meta.json : {e}"))?;
    fs::rename(&tmp, out.join("meta.json")).map_err(|e| format!("meta.json : {e}"))?;
    Ok(ExcerptReport {
        out: out.to_path_buf(),
        frames: recs.len() as u64,
        luma_bytes: recs.len() as u64 * plane,
        first_index: recs[0].index,
        last_index: recs[recs.len() - 1].index,
        source_frames_sha256: src_sha,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(label: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("vq_fast_bench_{label}_{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn excerpt_keeps_fields_and_rewrites_offsets() {
        let src = tmp("src");
        let (w, h) = (4usize, 3usize);
        fs::write(
            src.join("meta.json"),
            r#"{"format":"vqlab-capture-1","width":4,"height":3,"frame_count":5,"fps_target":30.0,"autre":1}"#,
        )
        .unwrap();
        let mut lines = String::new();
        let mut luma = Vec::new();
        for i in 0..5u64 {
            lines.push_str(&format!(
                "{{\"index\":{i},\"sensor_timestamp_ns\":{},\"dropped_before\":{},\"luma_offset\":{}}}\n",
                1000 + 33 * i,
                i % 2,
                i * 12
            ));
            luma.extend(std::iter::repeat_n(i as u8, w * h));
        }
        fs::write(src.join("frames.jsonl"), lines).unwrap();
        fs::write(src.join("luma.raw"), &luma).unwrap();
        let out = tmp("out").join("x");
        let r = write_excerpt(&src, Range::parse("1..4").unwrap(), &out).unwrap();
        assert_eq!(r.frames, 3);
        let meta = read_meta(&out).unwrap();
        assert_eq!(meta.raw["frame_count"], 3);
        assert_eq!(meta.raw["autre"], 1);
        let recs = read_records(&out, &meta, None).unwrap();
        assert_eq!(
            recs.iter().map(|r| r.index).collect::<Vec<_>>(),
            vec![1, 2, 3]
        );
        assert_eq!(recs[1].ts, Some(1066));
        assert_eq!(recs[0].dropped_before, 1);
        let mut l = Luma::open(&out, &meta).unwrap();
        let mut b = Vec::new();
        l.read(&recs[2], &mut b).unwrap();
        assert!(b.iter().all(|&x| x == 3));
        // Dossier non vide : refusé.
        assert!(write_excerpt(&src, Range::parse("0..1").unwrap(), &out).is_err());
        let _ = fs::remove_dir_all(&src);
        let _ = fs::remove_dir_all(out.parent().unwrap());
    }
}
