//! Aides des essais de l'ABI C (incluses par `#[path]` dans les tests des deux bibliothèques) :
//! compilation d'un programme C avec l'en-tête `vorqalux.h`, localisation des bibliothèques
//! construites par cargo, lecture et écriture du format d'images « vqframes ».
//!
//! Compilateur : celui que la crate `cc` trouve pour la cible (MSVC sous Windows, par
//! `find-msvc-tools` ; `cc` ailleurs, ou celui que nomme la variable `CC`, par exemple
//! `CC=clang`). Le C++ est compilé par ce même pilote avec `-x c++` : la variable `CXX` n'est pas
//! lue. Le poste de développement est sous Windows (MSVC) ; l'appel GCC ou Clang (`-std=c11` ou
//! `-std=c++11`, `-Wall -Wextra -Werror`) et la lecture des symboles par `nm` ne passent que sur
//! un poste Linux ou macOS.

#![allow(dead_code)]

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::Command;

/// Dossier `crates/capi`.
pub fn capi_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("crates/capi")
        .to_path_buf()
}

/// Dossier de l'en-tête.
pub fn include_dir() -> PathBuf {
    capi_dir().join("include")
}

/// Triplet de la cible (celle des tests, donc celle des bibliothèques construites) ; `None` pour
/// une cible que ces essais ne connaissent pas (l'essai échoue, ou saute avec [`SKIP_ENV`]).
pub fn target() -> Option<&'static str> {
    let t = if cfg!(all(
        target_os = "windows",
        target_env = "msvc",
        target_arch = "x86_64"
    )) {
        "x86_64-pc-windows-msvc"
    } else if cfg!(all(
        target_os = "windows",
        target_env = "msvc",
        target_arch = "aarch64"
    )) {
        "aarch64-pc-windows-msvc"
    } else if cfg!(all(target_os = "linux", target_arch = "x86_64")) {
        "x86_64-unknown-linux-gnu"
    } else if cfg!(all(target_os = "linux", target_arch = "aarch64")) {
        "aarch64-unknown-linux-gnu"
    } else if cfg!(all(target_os = "macos", target_arch = "aarch64")) {
        // Mac à puce Apple : sans cette ligne, le programme C serait compilé pour x86_64 et lié
        // à une bibliothèque arm64 (R14 du premier intégrateur).
        "aarch64-apple-darwin"
    } else if cfg!(all(target_os = "macos", target_arch = "x86_64")) {
        "x86_64-apple-darwin"
    } else {
        return None;
    };
    Some(t)
}

/// Construit (ou retrouve à jour) la bibliothèque dynamique du paquet `package` par
/// `cargo build -p <package> --offline` (même cargo, même dossier de construction, profil de
/// développement) et rend ses fichiers : la bibliothèque et, sous Windows, sa bibliothèque
/// d'importation. `cargo test` ne construit pas une bibliothèque `cdylib` seule pour les essais
/// d'intégration : sans cet appel, un essai pourrait employer une bibliothèque périmée. Le verrou
/// du dossier de construction est libre pendant l'exécution des essais.
pub fn build_library(package: &str) -> (PathBuf, Option<PathBuf>) {
    let root = capi_dir().join("../..");
    let out = Command::new(env!("CARGO"))
        .current_dir(&root)
        .args([
            "build",
            "--offline",
            "--message-format=json-render-diagnostics",
            "-p",
            package,
        ])
        .output()
        .expect("lancement de cargo");
    assert!(
        out.status.success(),
        "cargo build -p {package} : {}\n{}",
        out.status,
        String::from_utf8_lossy(&out.stderr)
    );
    let mut lib = None;
    let mut imp = None;
    for line in String::from_utf8_lossy(&out.stdout).lines() {
        let Ok(v) = serde_json::from_str::<serde_json::Value>(line) else {
            continue;
        };
        if v["reason"] != "compiler-artifact"
            || !v["target"]["crate_types"]
                .as_array()
                .is_some_and(|k| k.iter().any(|t| t == "cdylib"))
            || !v["package_id"]
                .as_str()
                .is_some_and(|p| p.contains(&format!("#{package}@")))
        {
            continue;
        }
        for f in v["filenames"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|f| f.as_str())
        {
            if f.ends_with(".dll.lib") {
                imp = Some(PathBuf::from(f));
            } else if f.ends_with(".dll") || f.ends_with(".so") || f.ends_with(".dylib") {
                lib = Some(PathBuf::from(f));
            }
        }
    }
    let lib = lib
        .unwrap_or_else(|| panic!("aucune bibliothèque dynamique rendue par cargo pour {package}"));
    assert!(
        !cfg!(windows) || imp.is_some(),
        "bibliothèque d'importation absente"
    );
    (lib, imp)
}

/// Fichiers d'une bibliothèque C déjà construite (`base` : `vorqalux_rx` ou `vorqalux_tx`),
/// cherchés en remontant depuis l'exécutable du test (dossier de profil de cargo, ou son
/// sous-dossier `deps`), sans garantie de fraîcheur : préférer [`build_library`].
pub fn built_library(base: &str) -> Option<(PathBuf, Option<PathBuf>)> {
    let (dll, imp) = if cfg!(windows) {
        (format!("{base}.dll"), Some(format!("{base}.dll.lib")))
    } else if cfg!(target_os = "macos") {
        (format!("lib{base}.dylib"), None)
    } else {
        (format!("lib{base}.so"), None)
    };
    let exe = std::env::current_exe().ok()?;
    for dir in exe.ancestors().skip(1) {
        for d in [dir.to_path_buf(), dir.join("deps")] {
            let p = d.join(&dll);
            if p.is_file() {
                let i = imp.as_ref().map(|i| d.join(i));
                if i.as_ref().is_none_or(|i| i.is_file()) {
                    return Some((p, i));
                }
            }
        }
    }
    None
}

/// Variable d'environnement qui autorise un essai à SAUTER (NOT RUN, message) faute de
/// compilateur C ; sans elle, l'absence de compilateur fait ÉCHOUER l'essai (jamais vert en
/// silence, relecture MIG-10, R7).
pub const SKIP_ENV: &str = "VQ_CAPI_SANS_COMPILATEUR";

fn tool() -> Result<cc::Tool, String> {
    let t = target().ok_or_else(|| {
        format!(
            "cible {}-{} inconnue des essais C : ajouter son triplet à ccomp::target()",
            std::env::consts::ARCH,
            std::env::consts::OS
        )
    })?;
    cc::Build::new()
        .target(t)
        .host(t)
        .opt_level(0)
        .debug(false)
        .cargo_metadata(false)
        .try_get_compiler()
        .map_err(|e| format!("compilateur C introuvable : {e}"))
}

/// Vrai si l'essai doit sauter faute de compilateur C (et l'a dit : NOT RUN) ; faux si un
/// compilateur est là. Sans compilateur ni [`SKIP_ENV`] : échec franc.
pub fn skip_without_compiler(what: &str) -> bool {
    match tool() {
        Ok(_) => false,
        Err(e) if std::env::var_os(SKIP_ENV).is_some() => {
            eprintln!("NOT RUN ({what}) : {e} ; saut autorisé par {SKIP_ENV}");
            true
        }
        Err(e) => panic!("{what} : {e} (poser {SKIP_ENV}=1 pour sauter, NOT RUN)"),
    }
}

/// Symboles exportés d'une bibliothèque dynamique : `dumpbin /exports` sous MSVC,
/// `nm -D --defined-only` ailleurs (`.so`), `nm -gU` sous macOS (`.dylib`, souligné initial
/// retiré). `Err` si l'outil manque ou échoue (l'appelant dit NOT RUN ou échoue).
pub fn exported_symbols(lib: &Path) -> Result<Vec<String>, String> {
    let t = tool()?;
    if t.is_like_msvc() {
        dumpbin_exports(&t, lib)
    } else {
        nm_exports(lib)
    }
}

fn dumpbin_exports(t: &cc::Tool, lib: &Path) -> Result<Vec<String>, String> {
    let dumpbin = t.path().with_file_name("dumpbin.exe");
    let mut cmd = Command::new(&dumpbin);
    for (k, v) in t.get_envs() {
        cmd.env(k, v);
    }
    let out = cmd
        .arg("/nologo")
        .arg("/exports")
        .arg(lib)
        .output()
        .map_err(|e| format!("{} : {e}", dumpbin.display()))?;
    if !out.status.success() {
        return Err(format!("dumpbin : {}", out.status));
    }
    // Lignes « ordinal hint RVA nom » de la table des exports.
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    let mut names: Vec<String> = text
        .lines()
        .filter_map(|l| {
            let w: Vec<&str> = l.split_whitespace().collect();
            // « ordinal hint RVA nom » (suivi de « = nom » selon les versions de dumpbin).
            (w.len() >= 4
                && w[0].parse::<u32>().is_ok()
                && u32::from_str_radix(w[1], 16).is_ok()
                && w[2].len() == 8
                && u32::from_str_radix(w[2], 16).is_ok())
            .then(|| w[3].to_string())
        })
        .collect();
    names.sort();
    Ok(names)
}

/// Symboles que l'éditeur de liens (GNU ld, gold, lld, ld64) peut ajouter à la table dynamique
/// d'une bibliothèque partagée, hors de toute déclaration du code : jamais comparés (`dumpbin` ne
/// les montre pas sous Windows).
const LINKER_SYMBOLS: &[&str] = &[
    "_init",
    "_fini",
    "__bss_start",
    "_edata",
    "_end",
    "__end__",
    "_DYNAMIC",
    "_GLOBAL_OFFSET_TABLE_",
    "__data_start",
    "data_start",
    "__dso_handle",
    "_IO_stdin_used",
    "__TMC_END__",
    "_mh_dylib_header",
];

/// Lit la sortie de `nm` (`ADRESSE TYPE NOM`, version éventuelle après `@`) : symboles définis
/// et globaux, sans ceux de l'éditeur de liens ; `macos` retire le souligné initial des noms.
pub fn parse_nm(text: &str, macos: bool) -> Vec<String> {
    let mut names: Vec<String> = text
        .lines()
        .filter_map(|l| {
            let w: Vec<&str> = l.split_whitespace().collect();
            let (kind, name) = match w.as_slice() {
                [_, k, n, ..] if k.len() == 1 => (*k, *n),
                _ => return None,
            };
            // U : non défini ; minuscules : local ou faible non défini ; A : absolu (éditeur
            // de liens) ; N, I, - : débogage, indirection, entrées stab.
            let c = kind.chars().next()?;
            if !c.is_ascii_uppercase() || matches!(c, 'U' | 'A' | 'N' | 'I') {
                return None;
            }
            let name = name.split('@').next().unwrap_or(name);
            let name = if macos {
                name.strip_prefix('_').unwrap_or(name)
            } else {
                name
            };
            (!name.is_empty() && !LINKER_SYMBOLS.contains(&name)).then(|| name.to_string())
        })
        .collect();
    names.sort();
    names.dedup();
    names
}

fn nm_exports(lib: &Path) -> Result<Vec<String>, String> {
    let macos = cfg!(target_os = "macos");
    // NM : outil choisi par l'environnement (binutils d'une chaîne croisée, llvm-nm).
    let nm = std::env::var_os("NM").unwrap_or_else(|| "nm".into());
    let mut cmd = Command::new(&nm);
    if macos {
        cmd.arg("-gU");
    } else {
        cmd.arg("-D").arg("--defined-only");
    }
    let out = cmd.arg(lib).output().map_err(|e| {
        let nm = nm.to_string_lossy();
        if e.kind() == std::io::ErrorKind::NotFound {
            format!("{nm} introuvable (binutils ou outils de développement), symboles non lus")
        } else {
            format!("{nm} : {e}")
        }
    })?;
    if !out.status.success() {
        return Err(format!(
            "{} {} : {}\n{}",
            nm.to_string_lossy(),
            lib.display(),
            out.status,
            String::from_utf8_lossy(&out.stderr)
        ));
    }
    Ok(parse_nm(&String::from_utf8_lossy(&out.stdout), macos))
}

/// Compile `sources` en C (voir [`compile_as`]).
pub fn compile(
    sources: &[PathBuf],
    out_dir: &Path,
    name: &str,
    libs: &[PathBuf],
) -> Result<PathBuf, String> {
    compile_as(sources, out_dir, name, libs, false)
}

/// Compile `sources` (en C, ou en C++ si `cpp`) en l'exécutable `out_dir/name` (`.exe` sous
/// Windows), avec l'en-tête et les bibliothèques `libs` (bibliothèque d'importation sous Windows,
/// chemin du `.so` ailleurs). Avertissements traités en erreurs. Rend le chemin de l'exécutable,
/// ou la sortie du compilateur.
pub fn compile_as(
    sources: &[PathBuf],
    out_dir: &Path,
    name: &str,
    libs: &[PathBuf],
    cpp: bool,
) -> Result<PathBuf, String> {
    let tool = tool()?;
    let exe = out_dir.join(if cfg!(windows) {
        format!("{name}.exe")
    } else {
        name.to_string()
    });
    let mut cmd: Command = tool.to_command();
    if tool.is_like_msvc() {
        let obj = out_dir.join(format!("{name}-obj"));
        std::fs::create_dir_all(&obj).map_err(|e| e.to_string())?;
        if cpp {
            cmd.arg("/TP").arg("/EHsc");
        }
        cmd.arg("/nologo")
            .arg("/W4")
            .arg("/WX")
            .arg("/utf-8")
            .arg("/D_CRT_SECURE_NO_WARNINGS")
            .arg(format!("/I{}", include_dir().display()))
            .arg(format!("/Fo{}\\", obj.display()))
            .arg(format!("/Fe{}", exe.display()))
            .args(sources)
            .arg("/link")
            .args(libs);
    } else {
        if cpp {
            cmd.arg("-x").arg("c++").arg("-std=c++11");
        } else {
            cmd.arg("-std=c11");
        }
        cmd.arg("-Wall")
            .arg("-Wextra")
            .arg("-Werror")
            .arg("-I")
            .arg(include_dir())
            .arg("-o")
            .arg(&exe)
            .args(sources);
        if cpp {
            // `-x c++` vaut pour tous les fichiers qui suivent : la bibliothèque (`.so`) serait
            // lue comme un source C++.
            cmd.arg("-x").arg("none");
        }
        cmd.args(libs);
        for l in libs {
            if let Some(d) = l.parent() {
                cmd.arg(format!("-Wl,-rpath,{}", d.display()));
            }
        }
    }
    let out = cmd
        .output()
        .map_err(|e| format!("lancement du compilateur : {e}"))?;
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr);
        return Err(format!(
            "{}compilation de {name} : {}\n{}\n{stderr}",
            cpp_missing_hint(cpp, &stderr),
            out.status,
            String::from_utf8_lossy(&out.stdout)
        ));
    }
    Ok(exe)
}

/// Préfixe du message d'échec quand le pilote C est là mais pas le compilateur C++ (GCC sans
/// g++ : `cc1plus` introuvable) ; vide sinon. L'essai échoue quand même : aucun saut.
pub fn cpp_missing_hint(cpp: bool, stderr: &str) -> &'static str {
    if cpp && stderr.contains("cc1plus") {
        "compilateur C++ absent : installer g++ (cc1plus introuvable ; les essais compilent \
         l'en-tête aussi en C++11)\n"
    } else {
        ""
    }
}

/// Copie la bibliothèque dynamique à côté de l'exécutable (chargement sous Windows).
pub fn place_library(dll: &Path, out_dir: &Path) {
    let to = out_dir.join(dll.file_name().expect("nom"));
    std::fs::copy(dll, &to).expect("copie de la bibliothèque");
}

/// Écrit l'en-tête d'un fichier « vqframes » (largeur, hauteur).
pub fn vqframes_header(w: &mut impl Write, width: u32, height: u32) -> std::io::Result<()> {
    w.write_all(b"VQFRAMES")?;
    w.write_all(&width.to_le_bytes())?;
    w.write_all(&height.to_le_bytes())
}

/// Lit un fichier « vqframes » : largeur, hauteur, images.
pub fn read_vqframes(path: &Path) -> (u32, u32, Vec<Vec<u8>>) {
    let mut f = std::fs::File::open(path).expect("vqframes");
    let mut head = [0u8; 16];
    f.read_exact(&mut head).expect("en-tête vqframes");
    assert_eq!(&head[..8], b"VQFRAMES");
    let w = u32::from_le_bytes(head[8..12].try_into().unwrap());
    let h = u32::from_le_bytes(head[12..16].try_into().unwrap());
    let mut rest = Vec::new();
    f.read_to_end(&mut rest).unwrap();
    let n = (w * h) as usize;
    assert_eq!(rest.len() % n, 0, "images entières");
    (w, h, rest.chunks_exact(n).map(<[u8]>::to_vec).collect())
}
