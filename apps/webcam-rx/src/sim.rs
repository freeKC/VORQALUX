//! Source simulée : rejoue un jeu `vqlab-capture-1` (`meta.json`, `frames.jsonl`, `luma.raw` ;
//! `research/lab/docs/FORMAT.md` § 7) par la même interface que la webcam, à la cadence de ses
//! horodatages (accélérée ou ralentie par un facteur) ou au plus vite. Lecture en flux : une ligne
//! et un plan à la fois, le jeu n'est jamais chargé en mémoire. Le jeu n'est jamais modifié.
//!
//! Ce n'est PAS une capture : c'est un REJEU d'images enregistrées (jeu de la caméra synthétique :
//! SIMULATION).

use std::fs::File;
use std::io::{BufRead, BufReader, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use crate::source::{FrameMeta, FrameSource, SourceDesc};

/// Format attendu.
pub const CAPTURE_FORMAT: &str = "vqlab-capture-1";
/// Côté maximal admis (pixels).
const MAX_SIDE: u64 = 16_384;
/// Longueur maximale d'une ligne de `frames.jsonl`.
const MAX_LINE: u64 = 64 << 10;

/// Source simulée.
pub struct SimSource {
    desc: SourceDesc,
    frames: BufReader<File>,
    luma: File,
    luma_len: u64,
    plane: u64,
    period_ns: i64,
    speed: Option<f64>,
    t0: Option<(Instant, i64)>,
    start: Instant,
    rank: u64,
    line: String,
    bad_lines: u64,
    lateness_max_ms: f64,
}

fn meta_u64(j: &serde_json::Value, k: &str) -> Option<u64> {
    j.get(k).and_then(serde_json::Value::as_u64)
}

impl SimSource {
    /// Ouvre le jeu `dir` ; `speed` : facteur de cadence (`None` : au plus vite).
    pub fn open(dir: &Path, speed: Option<f64>) -> Result<SimSource, String> {
        let mp = dir.join("meta.json");
        let txt = std::fs::read_to_string(&mp).map_err(|e| {
            format!(
                "{} : {e} (sans meta.json, le jeu est incomplet)",
                mp.display()
            )
        })?;
        let meta: serde_json::Value =
            serde_json::from_str(&txt).map_err(|e| format!("{} : {e}", mp.display()))?;
        let format = meta.get("format").and_then(|v| v.as_str()).unwrap_or("");
        if format != CAPTURE_FORMAT {
            return Err(format!(
                "{} : format « {format} », {CAPTURE_FORMAT} attendu",
                mp.display()
            ));
        }
        let (w, h) = (meta_u64(&meta, "width"), meta_u64(&meta, "height"));
        let (Some(w), Some(h)) = (w, h) else {
            return Err(format!("{} : width et height attendus", mp.display()));
        };
        if !(2..=MAX_SIDE).contains(&w) || !(2..=MAX_SIDE).contains(&h) {
            return Err(format!("dimensions {w} × {h} hors bornes"));
        }
        let fps = meta
            .get("fps_target")
            .and_then(serde_json::Value::as_f64)
            .filter(|f| *f > 0.1 && *f < 1000.0);
        let open = |n: &str| -> Result<(File, PathBuf), String> {
            let p = dir.join(n);
            File::open(&p)
                .map(|f| (f, p.clone()))
                .map_err(|e| format!("{} : {e}", p.display()))
        };
        let (frames, _) = open("frames.jsonl")?;
        let (luma, lp) = open("luma.raw")?;
        let luma_len = luma
            .metadata()
            .map_err(|e| format!("{} : {e}", lp.display()))?
            .len();
        let desc = SourceDesc {
            kind: "simulee",
            capture_api: "source simulée (rejeu)",
            device: format!(
                "jeu {}",
                dir.file_name()
                    .map_or_else(|| dir.display().to_string(), |n| n.to_string_lossy().into())
            ),
            camera_id: "simulee".into(),
            width: w as u32,
            height: h as u32,
            fps_nominal: fps,
            native_subtype: CAPTURE_FORMAT.into(),
            output_subtype: "Y8".into(),
            conversion: "aucune (plans Y du jeu)".into(),
            timestamp_origin: "sensor_timestamp_ns du jeu".into(),
            extra: serde_json::json!({
                "nature": "REJEU d'un jeu enregistré par le chemin de la caméra (jeu de la caméra \
                           synthétique : SIMULATION) ; pas une capture",
                "cadence": speed.map_or("au plus vite".into(), |x| format!("×{x}")),
                "jeu_device": meta.get("device"),
                "jeu_notes": meta.get("notes"),
                "jeu_frame_count": meta.get("frame_count"),
            }),
        };
        Ok(SimSource {
            desc,
            frames: BufReader::new(frames),
            luma,
            luma_len,
            plane: w * h,
            period_ns: fps.map_or(33_333_333, |f| (1e9 / f) as i64),
            speed,
            t0: None,
            start: Instant::now(),
            rank: 0,
            line: String::new(),
            bad_lines: 0,
            lateness_max_ms: 0.0,
        })
    }

    /// Ligne suivante lisible de `frames.jsonl` (`None` : fin).
    fn next_line(&mut self) -> Result<Option<serde_json::Value>, String> {
        loop {
            self.line.clear();
            let n = (&mut self.frames)
                .take(MAX_LINE)
                .read_line(&mut self.line)
                .map_err(|e| format!("frames.jsonl : {e}"))?;
            if n == 0 {
                return Ok(None);
            }
            if self.line.trim().is_empty() {
                continue;
            }
            match serde_json::from_str::<serde_json::Value>(self.line.trim()) {
                Ok(v) if v.get("index").and_then(serde_json::Value::as_u64).is_some() => {
                    return Ok(Some(v))
                }
                _ => self.bad_lines += 1,
            }
        }
    }
}

impl FrameSource for SimSource {
    fn desc(&self) -> &SourceDesc {
        &self.desc
    }

    fn next_frame(
        &mut self,
        luma: &mut Vec<u8>,
        stop: &AtomicBool,
    ) -> Result<Option<FrameMeta>, String> {
        let Some(j) = self.next_line()? else {
            return Ok(None);
        };
        let index = j["index"].as_u64().unwrap_or(self.rank);
        let ts = j
            .get("sensor_timestamp_ns")
            .and_then(serde_json::Value::as_i64);
        let off = j
            .get("luma_offset")
            .and_then(serde_json::Value::as_u64)
            .unwrap_or(index * self.plane);
        let dropped = j
            .get("dropped_before")
            .and_then(serde_json::Value::as_u64)
            .unwrap_or(0);
        if off + self.plane > self.luma_len {
            // Jeu tronqué (ou position aberrante) : fin propre du rejeu.
            return Ok(None);
        }
        luma.resize(self.plane as usize, 0);
        self.luma
            .seek(SeekFrom::Start(off))
            .and_then(|_| self.luma.read_exact(luma))
            .map_err(|e| format!("luma.raw, image {index} : {e}"))?;
        // Cadence : l'image est livrée à l'instant de son horodatage relatif (rang × période si
        // l'horodatage manque), divisé par le facteur ; attente interrompue par l'arrêt.
        if let Some(x) = self.speed {
            let t = ts.unwrap_or(self.rank as i64 * self.period_ns);
            let (i0, ts0) = *self.t0.get_or_insert((Instant::now(), t));
            let due = i0 + Duration::from_secs_f64((t - ts0).max(0) as f64 * 1e-9 / x);
            loop {
                let now = Instant::now();
                if now >= due || stop.load(Ordering::Acquire) {
                    break;
                }
                std::thread::sleep((due - now).min(Duration::from_millis(50)));
            }
            let late = Instant::now().saturating_duration_since(due).as_secs_f64() * 1e3;
            self.lateness_max_ms = self.lateness_max_ms.max(late);
        }
        self.rank += 1;
        Ok(Some(FrameMeta {
            source_ts_ns: ts,
            sample_time_ns: None,
            arrival_ns: self.start.elapsed().as_nanos() as i64,
            host_latency_ns: None,
            signalled_gaps: 0,
            frame_number: Some(index),
            declared_dropped: Some(dropped),
        }))
    }

    fn finish(&mut self) -> serde_json::Value {
        serde_json::json!({
            "images_livrees": self.rank,
            "lignes_illisibles": self.bad_lines,
            "retard_de_livraison_max_ms": self.lateness_max_ms,
        })
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// Écrit un petit jeu `vqlab-capture-1` de `n` images `w × h` (Y = rang + x) dans `dir`.
    pub(crate) fn write_set(dir: &Path, w: usize, h: usize, n: usize, ts: &[Option<i64>]) {
        std::fs::create_dir_all(dir).unwrap();
        let mut lines = String::new();
        let mut raw = Vec::new();
        for k in 0..n {
            for p in 0..w * h {
                raw.push((k + p % w) as u8);
            }
            lines.push_str(
                &serde_json::json!({
                    "index": k, "sensor_timestamp_ns": ts.get(k).copied().flatten(),
                    "exposure_ns": null, "iso": null, "frame_duration_ns": null,
                    "rolling_shutter_skew_ns": null, "focus_distance": null,
                    "luma_offset": k * w * h, "chroma_offset": null,
                    "dropped_before": if k == 2 { 1 } else { 0 },
                })
                .to_string(),
            );
            lines.push('\n');
        }
        lines.push_str("ligne illisible\n");
        std::fs::write(dir.join("frames.jsonl"), lines).unwrap();
        std::fs::write(dir.join("luma.raw"), raw).unwrap();
        std::fs::write(
            dir.join("meta.json"),
            serde_json::json!({"format": CAPTURE_FORMAT, "width": w, "height": h,
                               "fps_target": 30, "frame_count": n})
            .to_string(),
        )
        .unwrap();
    }

    pub(crate) fn tmp(name: &str) -> PathBuf {
        let d =
            std::env::temp_dir().join(format!("vq-webcam-rx-test-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    #[test]
    fn the_simulated_source_replays_planes_timestamps_and_declared_losses() {
        let d = tmp("sim");
        write_set(&d, 4, 3, 3, &[Some(1000), None, Some(70_000_000)]);
        let mut s = SimSource::open(&d, None).unwrap();
        assert_eq!((s.desc().width, s.desc().height), (4, 3));
        let stop = AtomicBool::new(false);
        let mut buf = Vec::new();
        let mut got = Vec::new();
        while let Some(m) = s.next_frame(&mut buf, &stop).unwrap() {
            got.push((
                m.source_ts_ns,
                m.frame_number,
                m.declared_dropped,
                buf.clone(),
            ));
        }
        assert_eq!(got.len(), 3);
        assert_eq!(got[0].0, Some(1000));
        assert_eq!(got[1].0, None);
        assert_eq!(got[2].2, Some(1));
        assert_eq!(got[2].3, vec![2, 3, 4, 5, 2, 3, 4, 5, 2, 3, 4, 5]);
        assert_eq!(s.finish()["lignes_illisibles"], 1);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn an_incomplete_set_is_refused() {
        let d = tmp("incomplet");
        write_set(&d, 4, 3, 1, &[]);
        std::fs::remove_file(d.join("meta.json")).unwrap();
        assert!(SimSource::open(&d, None).is_err());
        let _ = std::fs::remove_dir_all(&d);
    }
}
