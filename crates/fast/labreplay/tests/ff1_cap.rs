//! Test de `ff1-labreplay ff1-cap` (modèle de canal mesuré), SIMULATION en petit format (écran
//! 1280 × 800, M = 8) : rafale fabriquée par le VRAI émetteur hors écran (`vorqalux send
//! --profile fast --offscreen … --store raw`, aucune fenêtre), filmée par une caméra IDENTITÉ dont
//! la zone de données est dégradée de façon connue : niveau noir 40, gain 0,75, flou horizontal
//! [1 2 1]/4 sur les pixels, bruit indépendant d'une image à l'autre dont l'écart-type croît avec
//! le niveau (1 code au noir, 4 au blanc). Deux images par état. L'outil doit retrouver : les
//! niveaux et la diaphonie horizontale (voisines gauche et droite), une diaphonie verticale nulle,
//! le bruit temporel par niveau (paires d'images d'un même état), et, dans la mesure temporelle,
//! le seul état affiché dans chaque image (poids des états voisins nuls).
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
fn known_channel_is_measured() {
    let w = Work(Path::new(env!("CARGO_TARGET_TMPDIR")).join("ff1cap_canal"));
    let _ = std::fs::remove_dir_all(&w.0);
    std::fs::create_dir_all(&w.0).unwrap();
    let dir = &w.0;
    let mut x = 0x9E37_79B9_7F4A_7C15u64 ^ 11;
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
            "16",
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
    let mut rng = Rng(0x1234_5678_9ABC_DEF1);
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
            "ff1-cap",
            "--capture",
            "cap",
            "--file",
            file.to_str().unwrap(),
            "--txlog",
            "tx_txlog.jsonl",
            "--out",
            "capa",
        ])
        .output()
        .unwrap();
    let summary = String::from_utf8_lossy(&o.stdout).to_string();
    assert!(
        o.status.success(),
        "ff1-cap : {summary} {}",
        String::from_utf8_lossy(&o.stderr)
    );
    assert!(summary.contains("différente 0, absente 0"), "{summary}");
    let out = dir.join("capa");
    // Régression par niveau (ensemble de l'écran) : v = 40 + 0,75 · 255 · (b_g + 6 b + b_d) / 8.
    let canal = csv(&out.join("canal.csv"));
    let side = 0.75 * 255.0 / 8.0;
    for r in canal.iter().filter(|r| r["zx"] == "tout") {
        let b = f(r, "bit");
        let lvl = 40.0 + b * 0.75 * 255.0 * 6.0 / 8.0;
        assert!((f(r, "beta_niveau") - lvl).abs() < 1.5, "{r:?}");
        for k in ["beta_gauche", "beta_droite"] {
            assert!((f(r, k) - side).abs() < 1.0, "{k} {r:?}");
        }
        for k in ["beta_haut", "beta_bas", "beta_diagonales", "beta_distance2"] {
            assert!(f(r, k).abs() < 0.5, "{k} {r:?}");
        }
    }
    // Bruit temporel par niveau : moyenne de 4 pixels (2 × 2) au centre de la cellule.
    // Noir entouré de noir : σ_pixel 1 ; blanc entouré de blanc : σ_pixel 4.
    let classes = csv(&out.join("classes.csv"));
    let get = |b: &str, n4: &str| {
        classes
            .iter()
            .find(|r| r["zx"] == "tout" && r["bit"] == b && r["n4"] == n4)
            .unwrap()
            .clone()
    };
    let (dark, bright) = (get("0", "0"), get("1", "4"));
    let q = 1.0 / 12.0;
    let exp_dark = ((1.0 + q) / 4.0f64).sqrt();
    let exp_bright = ((16.0 + q) / 4.0f64).sqrt();
    let (sd, sb) = (f(&dark, "sigma_temporel"), f(&bright, "sigma_temporel"));
    assert!(f(&dark, "paires") > 1000.0, "{dark:?}");
    assert!((sd / exp_dark - 1.0).abs() < 0.25, "noir {sd} / {exp_dark}");
    assert!(
        (sb / exp_bright - 1.0).abs() < 0.25,
        "blanc {sb} / {exp_bright}"
    );
    // Mesure temporelle : seul l'état de l'observation pèse.
    let temps = csv(&out.join("temps_bandes.csv"));
    assert!(temps.len() > 100, "{}", temps.len());
    let center = 0.75 * 255.0 * 6.0 / 8.0;
    for r in &temps {
        if f(r, "cellules") < 500.0 {
            continue;
        }
        assert!((f(r, "alpha_0") - center).abs() < 3.0, "{r:?}");
        for k in ["alpha_m1", "alpha_p1", "alpha_p2"] {
            assert!(f(r, k).abs() < 2.0, "{k} {r:?}");
        }
    }
    // Contrôle des paires : les deux images d'un état ne diffèrent que par le bruit (aucun
    // mélange d'états dans cette simulation), donc aucun écart moyen.
    let pctl = csv(&out.join("paires_controle.csv"));
    for r in pctl.iter().filter(|r| r["categorie"] == "toutes") {
        assert!(f(r, "paires") > 1000.0, "{r:?}");
        assert!(f(r, "d_moyen").abs() < 0.5, "{r:?}");
    }
    // Seconde passe avec la table des motifs : la caméra simulée n'a AUCUNE part propre à la
    // cellule (flou et gain identiques partout, bruit indépendant) ; la validation croisée ne
    // doit donc rien retirer (à la dispersion d'estimation près).
    let o2 = Command::new(env!("CARGO_BIN_EXE_ff1-labreplay"))
        .current_dir(dir)
        .args([
            "ff1-cap",
            "--capture",
            "cap",
            "--file",
            file.to_str().unwrap(),
            "--txlog",
            "tx_txlog.jsonl",
            "--out",
            "capa2",
            "--table",
            "capa/motifs.csv",
        ])
        .output()
        .unwrap();
    assert!(
        o2.status.success(),
        "ff1-cap --table : {}",
        String::from_utf8_lossy(&o2.stderr)
    );
    let vc = csv(&dir.join("capa2").join("validation_croisee.csv"));
    let tout: Vec<_> = vc.iter().filter(|r| r["zx"] == "tout").collect();
    assert_eq!(tout.len(), 2, "{vc:?}");
    for r in tout {
        assert!(f(r, "n_test") > 1000.0, "{r:?}");
        assert!(f(r, "part_cellule_variance").abs() < 0.15, "{r:?}");
    }
}
