//! Icône du fichier `vorqalux.exe` dans l'Explorateur (Windows, outillage MSVC) : le « V » du
//! kit graphique (`assets/brand/app-icon-dark.png`) réduit en 16, 24, 32, 48 et 64 pixels
//! (images 32 bits) et en 256 pixels (PNG), écrit en `.ico`, compilé en ressource par le
//! compilateur de ressources `rc.exe` du Windows SDK et lié au seul binaire.
//!
//! Repli SILENCIEUX : hors Windows MSVC, ou si `rc.exe` est introuvable ou échoue, ou si l'image
//! est illisible, le binaire est construit sans icône de fichier ; la construction n'échoue
//! jamais pour cela. Aucune dépendance nouvelle (png, déjà dépendance de l'application, en
//! dépendance de construction), aucun réseau, rien d'écrit hors de `OUT_DIR`.
//!
//! macOS : le cadre `UniformTypeIdentifiers`, que rfd lie, n'existe qu'à partir de macOS 11 ; lié
//! normalement, il empêche l'application de démarrer sous 10.15 (« Library not loaded »). Il est lié
//! faiblement : absent, il n'est pas chargé. rfd ne s'en sert que pour ENREGISTRER un fichier avec un
//! filtre, ce que l'application ne fait pas (essai `unsafe_isolated_and_no_network_api`).

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

#[allow(dead_code)]
#[path = "src/icon_pixels.rs"]
mod icon_pixels;

/// Côtés des images de l'icône (256 : PNG, les autres : images 32 bits non compressées).
const SIZES: [u32; 6] = [16, 24, 32, 48, 64, 256];

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=src/icon_pixels.rs");
    println!("cargo:rerun-if-changed=../../assets/brand/app-icon-dark.png");
    let var = |k: &str| std::env::var(k).unwrap_or_default();
    if var("CARGO_CFG_TARGET_OS") == "windows" && var("CARGO_CFG_TARGET_ENV") == "msvc" {
        // Repli silencieux : aucune sortie, aucune erreur.
        let _ = exe_icon();
    }
    if var("CARGO_CFG_TARGET_OS") == "macos" {
        println!("cargo:rustc-link-arg-bins=-Wl,-weak_framework,UniformTypeIdentifiers");
    }
}

/// Fichier `.ico` écrit, compilé en `.res` et passé à l'éditeur de liens du binaire.
fn exe_icon() -> Option<()> {
    let out = PathBuf::from(std::env::var_os("OUT_DIR")?);
    let manifest = PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR")?);
    let png = std::fs::read(manifest.join("../../assets/brand/app-icon-dark.png")).ok()?;
    let ico = ico_file(&png)?;
    std::fs::write(out.join("vorqalux.ico"), ico).ok()?;
    std::fs::write(out.join("vorqalux.rc"), "1 ICON \"vorqalux.ico\"\n").ok()?;
    let res = out.join("vorqalux.res");
    let _ = std::fs::remove_file(&res);
    let ok = Command::new(find_rc()?)
        .current_dir(&out)
        .args(["/nologo", "/fo", "vorqalux.res", "vorqalux.rc"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .ok()?
        .success();
    if !ok || !res.is_file() {
        return None;
    }
    println!("cargo:rustc-link-arg-bins={}", res.display());
    Some(())
}

/// `.ico` à plusieurs tailles depuis le PNG du kit.
fn ico_file(png: &[u8]) -> Option<Vec<u8>> {
    let (w, h, rgba) = icon_pixels::decode(png).ok()?;
    let images: Vec<Vec<u8>> = SIZES
        .iter()
        .map(|&n| {
            let px = icon_pixels::downscale(&rgba, w, h, n);
            if n >= 256 {
                png_image(&px, n)
            } else {
                Some(dib_image(&px, n))
            }
        })
        .collect::<Option<_>>()?;
    let mut ico = Vec::new();
    ico.extend(0u16.to_le_bytes());
    ico.extend(1u16.to_le_bytes());
    ico.extend((SIZES.len() as u16).to_le_bytes());
    let mut offset = 6 + 16 * SIZES.len();
    for (&n, data) in SIZES.iter().zip(&images) {
        let side = if n >= 256 { 0 } else { n as u8 };
        ico.extend([side, side, 0, 0]);
        ico.extend(1u16.to_le_bytes());
        ico.extend(32u16.to_le_bytes());
        ico.extend((data.len() as u32).to_le_bytes());
        ico.extend((offset as u32).to_le_bytes());
        offset += data.len();
    }
    for data in &images {
        ico.extend(data);
    }
    Some(ico)
}

/// Image PNG RGBA `n × n`.
fn png_image(rgba: &[u8], n: u32) -> Option<Vec<u8>> {
    let mut v = Vec::new();
    let mut enc = png::Encoder::new(&mut v, n, n);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    let mut wr = enc.write_header().ok()?;
    wr.write_image_data(rgba).ok()?;
    wr.finish().ok()?;
    Some(v)
}

/// Image 32 bits (BGRA, lignes de bas en haut) avec son masque ET (à zéro : la transparence
/// vient de l'opacité), au format des icônes Windows.
fn dib_image(rgba: &[u8], n: u32) -> Vec<u8> {
    let mask_row = n.div_ceil(32) * 4;
    let mut v = Vec::new();
    v.extend(40u32.to_le_bytes());
    v.extend((n as i32).to_le_bytes());
    v.extend((2 * n as i32).to_le_bytes());
    v.extend(1u16.to_le_bytes());
    v.extend(32u16.to_le_bytes());
    v.extend(0u32.to_le_bytes());
    v.extend((n * n * 4 + mask_row * n).to_le_bytes());
    v.extend([0u8; 16]);
    for y in (0..n as usize).rev() {
        for x in 0..n as usize {
            let p = &rgba[(y * n as usize + x) * 4..][..4];
            v.extend([p[2], p[1], p[0], p[3]]);
        }
    }
    v.extend(std::iter::repeat_n(0u8, (mask_row * n) as usize));
    v
}

/// `rc.exe` : dans le PATH (invite de l'outillage), sinon dans le Windows SDK installé au
/// dossier standard (`Windows Kits/10/bin/<version>/<architecture de l'hôte>/`), version la
/// plus récente d'abord.
fn find_rc() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("PATH") {
        for d in std::env::split_paths(&p) {
            let c = d.join("rc.exe");
            if c.is_file() {
                return Some(c);
            }
        }
    }
    let host = std::env::var("HOST").unwrap_or_default();
    let arch = if host.starts_with("aarch64") {
        "arm64"
    } else if host.starts_with("i686") || host.starts_with("i586") {
        "x86"
    } else {
        "x64"
    };
    for root in ["ProgramFiles(x86)", "ProgramFiles"] {
        let Some(r) = std::env::var_os(root) else {
            continue;
        };
        let bin = Path::new(&r).join("Windows Kits").join("10").join("bin");
        let Ok(dirs) = std::fs::read_dir(&bin) else {
            continue;
        };
        let mut versions: Vec<(Vec<u32>, PathBuf)> = dirs
            .filter_map(|e| e.ok())
            .filter_map(|e| {
                let name = e.file_name().to_string_lossy().into_owned();
                let v: Option<Vec<u32>> = name.split('.').map(|x| x.parse().ok()).collect();
                Some((v?, e.path()))
            })
            .collect();
        versions.sort();
        for (_, d) in versions.iter().rev() {
            let c = d.join(arch).join("rc.exe");
            if c.is_file() {
                return Some(c);
            }
        }
        let c = bin.join(arch).join("rc.exe");
        if c.is_file() {
            return Some(c);
        }
    }
    None
}
