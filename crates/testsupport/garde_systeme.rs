//! Garde textuelle des frontières avec le système (`docs/ARCHITECTURE.md` § 3.8) : aide d'essai de
//! `apps/desktop` et de `apps/webcam-rx`, incluse par `#[path]` sous `#[cfg(test)]`, sans crate ni
//! dépendance nouvelle.
//!
//! Elle lit les mots du code hors des modules d'essai et des commentaires, et relève ce qui choisit
//! un système ou lui parle directement ([`constats`]) ; dans les textes entre guillemets, elle ne
//! cherche que les variables d'environnement des dossiers. Ce n'est pas un analyseur de Rust : une
//! macro écrite pour la tromper, ou le nom d'un système dans une chaîne, lui échappe. Une réalisation
//! nouvelle (par exemple `v4l2`) n'est relevée que si l'essai la nomme : le lot qui l'ajoute ajoute
//! son nom. Elle arrête les écritures courantes ; la relecture garde le reste.

use std::path::Path;

/// Un fichier source : son nom et son code jusqu'au module d'essai.
pub struct Source {
    pub nom: String,
    pub code: String,
}

/// Fichiers de `src`. Échoue sur un sous-dossier ou sur du code placé après le module d'essai : la
/// garde ne les regarderait pas.
pub fn sources(src: &Path) -> Vec<Source> {
    let mut out = Vec::new();
    for entree in std::fs::read_dir(src).unwrap() {
        let chemin = entree.unwrap().path();
        assert!(chemin.is_file(), "sous-dossier non contrôlé : {chemin:?}");
        let nom = chemin.file_name().unwrap().to_string_lossy().into_owned();
        let texte = std::fs::read_to_string(&chemin).unwrap();
        let (code, essais) = texte
            .split_once("mod tests {")
            .unwrap_or((texte.as_str(), "\n}"));
        assert!(
            essais.lines().filter(|l| *l == "}").count() == 1 && essais.trim_end().ends_with("\n}"),
            "{nom} : code après le module d'essai"
        );
        out.push(Source {
            nom,
            code: code.to_string(),
        });
    }
    out
}

/// Caractères de `code` sans ses commentaires (chacun devient un blanc), avec pour chacun : est-il
/// dans une chaîne ? Connaît `//`, `/* */` imbriqués, les chaînes, les chaînes brutes et les
/// caractères entre apostrophes (à ne pas confondre avec une durée de vie).
fn lire(code: &str) -> Vec<(char, bool)> {
    let c: Vec<char> = code.chars().collect();
    let est = |k: usize, x: char| c.get(k) == Some(&x);
    let mut out: Vec<(char, bool)> = Vec::with_capacity(c.len());
    let mut i = 0;
    while i < c.len() {
        if est(i, '/') && est(i + 1, '/') {
            while i < c.len() && c[i] != '\n' {
                i += 1;
            }
            out.push((' ', false));
            continue;
        }
        if est(i, '/') && est(i + 1, '*') {
            let mut ouverts = 0;
            while i < c.len() {
                if est(i, '/') && est(i + 1, '*') {
                    ouverts += 1;
                    i += 2;
                } else if est(i, '*') && est(i + 1, '/') {
                    ouverts -= 1;
                    i += 2;
                    if ouverts == 0 {
                        break;
                    }
                } else {
                    i += 1;
                }
            }
            out.push((' ', false));
            continue;
        }
        // Chaîne brute : `r`, des dièses, un guillemet ; le même nombre de dièses la ferme.
        if c[i] == 'r' {
            let dieses = c[i + 1..].iter().take_while(|x| **x == '#').count();
            let prefixe = out.last().is_some_and(|(x, _)| matches!(x, 'b' | 'c'));
            let debut = if prefixe { out.len() - 1 } else { out.len() };
            let isole =
                debut == 0 || !(out[debut - 1].0.is_alphanumeric() || out[debut - 1].0 == '_');
            if isole && est(i + 1 + dieses, '"') {
                out.push(('"', false));
                i += 2 + dieses;
                while i < c.len()
                    && !(c[i] == '"'
                        && c[i + 1..].iter().take_while(|x| **x == '#').count() >= dieses)
                {
                    out.push((c[i], true));
                    i += 1;
                }
                i += 1 + dieses;
                out.push(('"', false));
                continue;
            }
        }
        if c[i] == '"' {
            out.push(('"', false));
            i += 1;
            while i < c.len() && c[i] != '"' {
                if c[i] == '\\' {
                    // Échappement : ni son signe ni son caractère ne sont un mot du texte.
                    out.push((' ', true));
                    i += 2;
                } else {
                    out.push((c[i], true));
                    i += 1;
                }
            }
            out.push(('"', false));
            i += 1;
            continue;
        }
        if c[i] == '\'' && (est(i + 1, '\\') || est(i + 2, '\'')) {
            i += if est(i + 1, '\\') { 3 } else { 2 };
            while i < c.len() && c[i] != '\'' {
                i += 1;
            }
            i += 1;
            out.push((' ', false));
            continue;
        }
        out.push((c[i], false));
        i += 1;
    }
    out
}

/// `code` sans ses commentaires, pour y chercher des mots (essai de `received.rs` ; `apps/webcam-rx`
/// ne s'en sert pas).
#[allow(dead_code)]
pub fn sans_commentaires(code: &str) -> String {
    lire(code).into_iter().map(|(x, _)| x).collect()
}

/// Mots de plateforme dans une condition de compilation.
const PLATEFORME: [&str; 6] = [
    "windows",
    "unix",
    "target_os",
    "target_family",
    "target_vendor",
    "target_env",
];

/// Mots relevés dans le code : bibliothèques du système, code non sûr, moteur graphique, nom du
/// système à l'exécution, dossier temporaire ou personnel, conditions par macro. S'y ajoute la
/// famille `objc2` (`objc2_app_kit`…).
const MOTS: [&str; 14] = [
    "windows_sys",
    "winapi",
    "libc",
    "rustix",
    "nix",
    "zbus",
    "unsafe",
    "unsafe_code",
    "Backends",
    "OS",
    "temp_dir",
    "home_dir",
    "cfg_if",
    "cfg_select",
];

/// Mots relevés dans les textes entre guillemets : variables des dossiers. S'y ajoutent les noms en
/// `XDG_`.
const VARIABLES: [&str; 7] = [
    "APPDATA",
    "LOCALAPPDATA",
    "USERPROFILE",
    "HOME",
    "TEMP",
    "TMP",
    "TMPDIR",
];

/// Mots relevés comme morceau d'un chemin Rust (`std::os`, `winit::platform`, crate `windows`,
/// `std::process::Command`).
const CHEMINS: [&str; 3] = ["os", "platform", "windows"];

/// Ce qui, dans `code`, choisit un système ou lui parle directement, dans l'ordre : chaque
/// condition de compilation de plateforme en entier et sans blancs, chaque mot des listes, et
/// chaque mention d'un des `modules` (réalisations d'une frontière), même sous un autre nom. Les
/// commentaires ne comptent pas, même en fin de ligne.
pub fn constats(code: &str, modules: &[&str]) -> Vec<String> {
    let (c, texte): (Vec<char>, Vec<bool>) = lire(code).into_iter().unzip();
    let est_mot = |k: usize| c.get(k).is_some_and(|x| x.is_alphanumeric() || *x == '_');
    let saute = |mut k: usize| {
        while c.get(k).is_some_and(|x| x.is_whitespace()) {
            k += 1;
        }
        k
    };
    let mut out = Vec::new();
    let mut i = 0;
    while i < c.len() {
        if !est_mot(i) {
            i += 1;
            continue;
        }
        let debut = i;
        while est_mot(i) {
            i += 1;
        }
        let mot: String = c[debut..i].iter().collect();
        if texte[debut] {
            if VARIABLES.contains(&mot.as_str()) || mot.starts_with("XDG_") {
                out.push(mot);
            }
            continue;
        }
        if mot == "cfg" || mot == "cfg_attr" {
            let mut k = saute(i);
            if c.get(k) == Some(&'!') {
                k = saute(k + 1);
            }
            if c.get(k) == Some(&'(') {
                let mut ouvertes = 0;
                while k < c.len() {
                    ouvertes += i32::from(c[k] == '(') - i32::from(c[k] == ')');
                    k += 1;
                    if ouvertes == 0 {
                        break;
                    }
                }
                let condition: String = c[debut..k].iter().collect();
                if condition
                    .split(|x: char| !x.is_alphanumeric() && x != '_')
                    .any(|m| PLATEFORME.contains(&m))
                {
                    out.push(condition.split_whitespace().collect());
                }
                i = k;
            }
            continue;
        }
        let avant: String = c[..debut]
            .iter()
            .rev()
            .filter(|x| !x.is_whitespace())
            .take(2)
            .collect();
        let suite = saute(i);
        let dans_un_chemin =
            avant == "::" || (c.get(suite) == Some(&':') && c.get(suite + 1) == Some(&':'));
        // Le `Command` de clap décrit la ligne de commande, il ne lance rien.
        let programme = mot == "Command"
            && (c[..debut].ends_with(&['p', 'r', 'o', 'c', 'e', 's', 's', ':', ':'])
                || (c[suite..].starts_with(&[':', ':', 'n', 'e', 'w'])
                    && !c[..debut].ends_with(&['c', 'l', 'a', 'p', ':', ':'])));
        if MOTS.contains(&mot.as_str())
            || mot == "objc2"
            || mot.starts_with("objc2_")
            || modules.contains(&mot.as_str())
            || (dans_un_chemin && CHEMINS.contains(&mot.as_str()))
            || programme
        {
            out.push(mot);
        }
    }
    out
}

/// La garde se garde elle-même : chaque écriture connue d'un choix de système est relevée, et le
/// code ordinaire des applications ne l'est pas. À appeler d'un essai.
pub fn controler_la_garde() {
    for l in [
        "#[cfg(windows)]",
        "#[cfg(not(windows))]",
        "#[cfg(unix)]",
        "#[cfg(not(unix))]",
        "#[cfg(target_family = \"windows\")]",
        "#[cfg(all(windows, feature = \"x\"))]",
        "#[cfg(any(\n    test,\n    target_os = \"linux\"\n))]",
        "#[cfg_attr(windows, allow(dead_code))]",
        "if cfg!(windows) {",
        "if cfg! ( unix ) {",
        "let s = std::env::consts::OS;",
        "use std::os::windows::fs::OpenOptionsExt;",
        "use std::{fs, os::unix::fs::symlink};",
        "use winit::platform::windows::MonitorHandleExtWindows;",
        "use winit::platform as p;",
        "use windows::core::Interface;",
        "use windows_sys as w;",
        "use crate::win32 as w;",
        "use crate::{plain, win32 as w};",
        "use crate::mf as c;",
        "use vq_webcam_rx::mf;",
        "let b = wgpu::Backends::VULKAN;",
        "let b = wgpu::Backends::PRIMARY;",
        "let d = std::env::var_os(\"APPDATA\");",
        "let d = std::env::var_os(\"HOME\");",
        "let d = std::env::var_os(\"XDG_DATA_HOME\");",
        "let d = std::env::var_os(\"TMPDIR\");",
        "let d = std::env::var(r#\"TEMP\"#);",
        "let d = std::env::var_os(\"TMP\");",
        "let d = std::env::temp_dir();",
        "let d = std::env::home_dir();",
        "use rustix::fs::flock;",
        "use nix::sys::signal;",
        "let c = zbus::Connection::session();",
        "use objc2::rc::Retained;",
        "use objc2_app_kit::NSPasteboard;",
        // Rien de ce qui précède ne cache la suite : chaîne, caractère, durée de vie, commentaire.
        "let u = \"http://a/\"; let d = std::env::temp_dir();",
        "let q = '\"'; let d = std::env::temp_dir();",
        "let q = '\\''; let d = std::env::temp_dir();",
        "fn f<'a>(x: &'a str) { std::env::temp_dir(); }",
        "let r = r#\"a\"b\"#; let d = std::env::temp_dir();",
        "let r = \"a\\\"b\"; let d = std::env::temp_dir();",
        "/* un /* deux */ trois */ let d = std::env::temp_dir();",
        "f(); // commentaire\nlet d = std::env::temp_dir();",
        "std::process::Command::new(\"explorer\")",
        "use std::process::Command;",
        "unsafe { f() }",
    ] {
        assert!(
            !constats(l, &["win32", "mf"]).is_empty(),
            "non relevé : {l}"
        );
    }
    for l in [
        "#[cfg(test)]",
        "#[cfg_attr(test, allow(dead_code))]",
        "platform: system::TX_PLATFORM,",
        "let windows = 3;",
        "commands.send(Command::Stop)",
        "use crate::broadcast::Command;",
        "std::env::var_os(\"VQ_NO_TOPMOST\")",
        "plain::HOME_SENDING",
        "\"Windows la réduira\"",
        "let x = 1; // lu dans HOME, écrit par win32 dans temp_dir",
        "let x = 1; /* unsafe, std::os */",
        "\"mode OS du système\"",
        "clap::Command::new(\"vorqalux\")",
        "let attempt = TEMPO;",
    ] {
        let vus = constats(l, &["win32", "mf"]);
        assert!(vus.is_empty(), "relevé à tort : {l} : {vus:?}");
    }
}
