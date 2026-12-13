//! Test de `ff1-labreplay ff1-blocs` (blocs conditionnés sur le motif émis), SIMULATION en
//! petit format (écran 1280 × 800, M = 8) : rafale fabriquée par le VRAI émetteur hors écran
//! (`vorqalux send --profile fast --offscreen … --store raw`, aucune fenêtre), filmée par une
//! caméra IDENTITÉ peu dégradée (niveau noir 40, gain 0,75, flou horizontal [1 2 1]/4 sur les
//! pixels, bruit de 1 à 4 codes), deux images par état. Sur un canal presque parfait, l'outil
//! doit retrouver les valeurs théoriques : 2 bits d'arrangement et 1 bit de classe par bloc
//! 2 × 2 {1, 3}, 1 bit par super-bloc {0, 4}, aucune information d'arrangement pour un
//! super-bloc, et l'identité exacte « information du mot, alphabet libre = somme des GMI par
//! cellule » (contrôle du polynôme des poids).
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

/// Générateur xorshift et bruit à peu près gaussien (somme de quatre uniformes, écart-type 1).
struct Rng(u64);

impl Rng {
    fn unif(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as f64 / (1u64 << 53) as f64 - 0.5
    }
    fn gauss(&mut self) -> f64 {
        (self.unif() + self.unif() + self.unif() + self.unif()) / (4.0f64 / 12.0).sqrt()
    }
}

#[test]
fn clean_channel_gives_theoretical_block_information() {
    let w = Work(Path::new(env!("CARGO_TARGET_TMPDIR")).join("ff1blocs_canal"));
    let _ = std::fs::remove_dir_all(&w.0);
    std::fs::create_dir_all(&w.0).unwrap();
    let dir = &w.0;
    let mut x = 0x9E37_79B9_7F4A_7C15u64 ^ 23;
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
            "20",
            "--max-raw-mb",
            "30",
            "--txlog",
            "tx_txlog.jsonl",
            "--initial-counter",
            "4294967280",
        ])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "émetteur : {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let (iw, ih) = (1280usize, 800usize);
    let layout =
        vq_fast::FrameLayout::with_module(1280, 800, 8, vq_fast::HeaderPlacement::Anchored)
            .unwrap();
    let d = layout.data;
    let raw = std::fs::read(dir.join("tx/states.raw")).unwrap();
    let cap = dir.join("cap");
    std::fs::create_dir_all(&cap).unwrap();
    let mut luma = Vec::new();
    let mut frames = String::new();
    let mut k = 0u64;
    let mut rng = Rng(0x0F1E_2D3C_4B5A_6978);
    for img in raw.chunks(iw * ih) {
        for _ in 0..2 {
            let mut deg = img.to_vec();
            for y in d.y0 as usize..d.y1 as usize {
                let row = &img[y * iw..(y + 1) * iw];
                for xx in d.x0 as usize..d.x1 as usize {
                    let b = (f64::from(row[xx - 1])
                        + 2.0 * f64::from(row[xx])
                        + f64::from(row[xx + 1]))
                        / 4.0;
                    let sigma = 1.0 + 3.0 * b / 255.0;
                    deg[y * iw + xx] = (40.0 + 0.75 * b + sigma * rng.gauss())
                        .round()
                        .clamp(0.0, 255.0) as u8;
                }
            }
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
            "ff1-blocs",
            "--capture",
            "cap",
            "--file",
            file.to_str().unwrap(),
            "--txlog",
            "tx_txlog.jsonl",
            "--out",
            "blocs",
            "--code",
            "1",
        ])
        .output()
        .unwrap();
    let summary = String::from_utf8_lossy(&o.stdout).to_string();
    assert!(
        o.status.success(),
        "ff1-blocs : {summary} {}",
        String::from_utf8_lossy(&o.stderr)
    );
    assert!(
        summary.contains("< 1000 cellules) 0 ;"),
        "aucun état ne doit être écarté : {summary}"
    );
    let out = dir.join("blocs");
    let llr = csv(&out.join("info_llr.csv"));
    let row = |size: &str, model: &str, set: &str| {
        llr.iter()
            .find(|r| {
                r["taille"] == size
                    && r["modele"] == model
                    && r["ensemble"] == set
                    && r["sous_ensemble"] == "tous"
            })
            .unwrap_or_else(|| panic!("{size} {model} {set} absent"))
            .clone()
    };
    // Identité exacte : alphabet libre, métrique produit des LLR = somme des GMI par cellule ; et
    // canal presque parfait.
    for size in ["2", "3", "4"] {
        for model in ["llr_produit", "llr_oracle8x5"] {
            let r = row(size, model, "libre");
            assert!(f(&r, "blocs") > 1000.0, "{r:?}");
            let (wd, free) = (f(&r, "mot_par_cellule"), f(&r, "binaire_libre_par_cellule"));
            assert!(
                (wd - free).abs() < 1e-5,
                "{size} {model} : {wd} contre {free}"
            );
            assert!(free > 0.9, "{size} {model} : {free}");
        }
    }
    // Piste (3), 2 × 2 {1, 3} : 1 bit de classe et 2 bits d'arrangement par bloc.
    for model in ["llr_oracle8x5", "llr_produit", "gauss_mot"] {
        let r = row("2", model, "piste3");
        assert!(f(&r, "blocs") > 1000.0, "{r:?}");
        let (cl, ar) = (
            f(&r, "classe_bits_par_bloc"),
            f(&r, "arrangement_bits_par_bloc"),
        );
        assert!((cl - 1.0).abs() < 0.03, "{model} classe {cl}");
        assert!((ar - 2.0).abs() < 0.1, "{model} arrangement {ar}");
    }
    // Super-blocs : un mot par classe, donc aucune information d'arrangement.
    for size in ["2", "3", "4"] {
        let r = row(size, "llr_oracle8x5", "super");
        if f(&r, "blocs") > 0.0 {
            assert!(f(&r, "arrangement_bits_par_bloc").abs() < 1e-9, "{r:?}");
        }
    }
    // Moyenne de bloc : classes séparées et moyennes croissantes avec le poids.
    let mi = csv(&out.join("info_moyenne.csv"));
    for set in ["piste3", "super"] {
        let r = mi
            .iter()
            .find(|r| r["taille"] == "2" && r["ensemble"] == set && r["variante"] == "global")
            .unwrap();
        assert!(f(r, "bits_par_bloc") > 0.97, "{r:?}");
    }
    let mom = csv(&out.join("moyennes_poids.csv"));
    for size in ["2", "3", "4"] {
        let means: Vec<f64> = mom
            .iter()
            .filter(|r| r["taille"] == size && f(r, "blocs") >= 50.0)
            .map(|r| f(r, "moyenne"))
            .collect();
        assert!(means.len() >= 3, "{size} : {means:?}");
        assert!(means.windows(2).all(|p| p[1] > p[0]), "{size} : {means:?}");
    }
    // Minoritaires : catégories peuplées, position de la minoritaire presque toujours juste.
    let mn = csv(&out.join("minoritaires.csv"));
    // Les isolées au sens strict sont rares sur une petite grille : non contrôlées.
    for r in mn.iter().filter(|r| !r["categorie"].starts_with("isolee")) {
        assert!(f(r, "cellules") > 1000.0, "{r:?}");
        assert!(f(r, "erreur_dure") < 0.02, "{r:?}");
    }
}
