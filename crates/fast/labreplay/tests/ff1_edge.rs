//! Test de `ff1-labreplay ff1-edge` (analyse spatiale référencée), SIMULATION en petit format
//! (écran 1280 × 800, M = 8) : rafale fabriquée par le VRAI émetteur hors écran (`vorqalux send
//! --profile fast --offscreen … --store raw`, aucune fenêtre), filmée par une caméra IDENTITÉ
//! dont le huitième gauche de la zone de données est dégradé de façon connue (niveau noir relevé
//! à 40, gain 0,75, flou horizontal [1 2 1]/4 sur les pixels). L'outil doit reproduire exactement
//! l'échantillonnage et l'égalisation du produit, retrouver la dégradation dans la seule colonne
//! de zones de gauche (niveau noir, diaphonie horizontale), un décalage optimal nul au centre, et
//! décoder tous les blocs du code affiché sous chaque étalonnage.
//!
//! Binaire du produit exigé : `vorqalux` (dossier `VQ_MAIN_BIN`, sinon
//! `<répertoire cible voisin>/main/release`) ; absent, le test ÉCHOUE avec un message.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

fn main_bin(name: &str) -> PathBuf {
    let dir = std::env::var_os("VQ_MAIN_BIN").map_or_else(
        || {
            Path::new(env!("CARGO_TARGET_TMPDIR"))
                .ancestors()
                .nth(2)
                .expect("répertoire cible")
                .join("main")
                .join("release")
        },
        PathBuf::from,
    );
    let p = dir.join(format!("{name}{}", std::env::consts::EXE_SUFFIX));
    assert!(
        p.exists(),
        "binaire du produit absent : {} (construire l'application vorqalux en release, ou VQ_MAIN_BIN)",
        p.display()
    );
    p
}

/// Dossier de travail supprimé à la fin (même en échec).
struct Work(PathBuf);

impl Drop for Work {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn csv(path: &Path) -> Vec<BTreeMap<String, String>> {
    let text = std::fs::read_to_string(path).unwrap();
    let mut lines = text.lines();
    let head: Vec<String> = lines
        .next()
        .unwrap()
        .split(',')
        .map(str::to_string)
        .collect();
    lines
        .filter(|l| !l.is_empty())
        .map(|l| {
            head.iter()
                .cloned()
                .zip(l.split(',').map(str::to_string))
                .collect()
        })
        .collect()
}

fn f(r: &BTreeMap<String, String>, k: &str) -> f64 {
    r[k].parse()
        .unwrap_or_else(|_| panic!("{k} : {:?}", r.get(k)))
}

#[test]
fn degraded_left_edge_is_found_where_it_was_put() {
    let w = Work(Path::new(env!("CARGO_TARGET_TMPDIR")).join("ff1edge_gauche"));
    let _ = std::fs::remove_dir_all(&w.0);
    std::fs::create_dir_all(&w.0).unwrap();
    let dir = &w.0;
    // Fichier pseudo-aléatoire et émission hors écran (code 1, 24 états).
    let mut x = 0x9E37_79B9_7F4A_7C15u64 ^ 5;
    let data: Vec<u8> = (0..150_000)
        .map(|_| {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            (x >> 24) as u8
        })
        .collect();
    let file = dir.join("source.bin");
    std::fs::write(&file, data).unwrap();
    let out = Command::new(main_bin("vorqalux"))
        .current_dir(dir)
        .args([
            "send",
            file.to_str().unwrap(),
            "--profile",
            "fast",
            "--code",
            "1",
            "--module",
            "8",
            "--offscreen",
            "tx",
            "--screen",
            "1280x800",
            "--store",
            "raw",
            "--states",
            "24",
            "--max-raw-mb",
            "30",
            "--txlog",
            "tx_txlog.jsonl",
            "--initial-counter",
            "4294967270",
        ])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "émetteur : {}",
        String::from_utf8_lossy(&out.stderr)
    );
    // Caméra identité, deux images par état, huitième gauche de la zone de données dégradé.
    let (iw, ih) = (1280usize, 800usize);
    let layout =
        vq_fast::FrameLayout::with_module(1280, 800, 8, vq_fast::HeaderPlacement::Anchored)
            .unwrap();
    let d = layout.data;
    let (xa, xb) = (d.x0 as usize, (d.x0 + d.w() / 8) as usize);
    let raw = std::fs::read(dir.join("tx/states.raw")).unwrap();
    let cap = dir.join("cap");
    std::fs::create_dir_all(&cap).unwrap();
    let mut luma = Vec::new();
    let mut frames = String::new();
    let mut k = 0u64;
    for img in raw.chunks(iw * ih) {
        let mut deg = img.to_vec();
        for y in 0..ih {
            let row = &img[y * iw..(y + 1) * iw];
            for xx in xa..xb {
                let b =
                    (f32::from(row[xx - 1]) + 2.0 * f32::from(row[xx]) + f32::from(row[xx + 1]))
                        / 4.0;
                deg[y * iw + xx] = (40.0 + 0.75 * b).round() as u8;
            }
        }
        for _ in 0..2 {
            luma.extend_from_slice(&deg);
            frames.push_str(&format!(
                "{{\"index\":{k},\"sensor_timestamp_ns\":{},\"luma_offset\":{},\"dropped_before\":0}}\n",
                k * 33_333_333,
                k * (iw * ih) as u64
            ));
            k += 1;
        }
    }
    std::fs::write(cap.join("luma.raw"), luma).unwrap();
    std::fs::write(cap.join("frames.jsonl"), frames).unwrap();
    std::fs::write(
        cap.join("meta.json"),
        format!("{{\"format\":\"vqlab-capture-1\",\"width\":{iw},\"height\":{ih},\"frame_count\":{k},\"fps_target\":30.0}}"),
    )
    .unwrap();
    let o = Command::new(env!("CARGO_BIN_EXE_ff1-labreplay"))
        .current_dir(dir)
        .args([
            "ff1-edge",
            "--capture",
            "cap",
            "--file",
            file.to_str().unwrap(),
            "--txlog",
            "tx_txlog.jsonl",
            "--out",
            "edge",
            "--fine",
            "8x5",
            "--shift-zones",
            "8x5",
            "--shift-max",
            "0.5",
            "--codes",
            "1",
            "--variants",
            "produit,aveugle:8x1,oracle:8x1,isi-aveugle-gauche+produit",
        ])
        .output()
        .unwrap();
    let summary = String::from_utf8_lossy(&o.stdout).to_string();
    assert!(
        o.status.success(),
        "ff1-edge : {summary} {}",
        String::from_utf8_lossy(&o.stderr)
    );
    // Reproduction exacte du produit, homographies identiques.
    assert!(
        summary.contains(": 0 cellules différentes sur"),
        "{summary}"
    );
    assert!(summary.contains("différente 0, absente 0"), "{summary}");
    let zones = csv(&dir.join("edge/zones_fines.csv"));
    assert_eq!(zones.len(), 40);
    for r in &zones {
        let zx: u32 = r["zx"].parse().unwrap();
        assert_eq!(f(r, "obs_ber"), 0.0, "{r:?}");
        assert!(f(r, "obs_cellules") > 1000.0, "{r:?}");
        let (black, xh) = (f(r, "noir_brut"), f(r, "diaphonie_h"));
        let (xg, xd) = (f(r, "diaphonie_gauche"), f(r, "diaphonie_droite"));
        if zx == 0 {
            // Noir 40 et diaphonie 0,125 / 0,75 ≈ 0,167 (échantillon au centre de la cellule) ;
            // flou [1 2 1]/4 symétrique : même diaphonie à gauche et à droite.
            assert!((black - 40.0).abs() < 4.0, "{r:?}");
            assert!((xh - 0.167).abs() < 0.03, "{r:?}");
            assert!(
                (xg - 0.167).abs() < 0.04 && (xd - 0.167).abs() < 0.04,
                "{r:?}"
            );
        } else {
            assert!(black.abs() < 2.0, "{r:?}");
            assert!(xh.abs() < 0.01, "{r:?}");
            assert!(xg.abs() < 0.01 && xd.abs() < 0.01, "{r:?}");
        }
    }
    for r in csv(&dir.join("edge/decalages.csv")) {
        let zx: u32 = r["zx"].parse().unwrap();
        if (2..6).contains(&zx) {
            assert_eq!(f(&r, "dx_med"), 0.0, "{r:?}");
            assert_eq!(f(&r, "dy_med"), 0.0, "{r:?}");
        }
    }
    let v = csv(&dir.join("edge/variantes.csv"));
    assert_eq!(v.len(), 4);
    for r in &v {
        assert!(f(r, "blocs") > 0.0, "{r:?}");
        assert_eq!(r["perdus"], "0", "{r:?}");
    }
    // Dispersion par tranche : 8 tranches par variante et par code, qui recomposent le total.
    let t = csv(&dir.join("edge/variantes_tranches.csv"));
    assert_eq!(t.len(), 4 * 8);
    for r in &v {
        let sum: f64 = t
            .iter()
            .filter(|x| x["variante"] == r["variante"])
            .map(|x| f(x, "blocs"))
            .sum();
        assert_eq!(sum, f(r, "blocs"), "{r:?}");
    }
    let cols = csv(&dir.join("edge/colonnes.csv"));
    assert_eq!(cols.len(), (d.w() / 2) as usize);
    let b = csv(&dir.join("edge/bords.csv"));
    assert!(
        b.iter()
            .any(|r| r["mesure"] == "regle_gauche" && r["bande"] == "toutes"),
        "{b:?}"
    );
}
