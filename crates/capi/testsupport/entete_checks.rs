//! Contrôle de l'en-tête écrit à la main (`crates/capi/include/vorqalux.h`) contre le code, commun
//! aux deux bibliothèques (inclus par `#[path]` dans leurs essais ; relecture MIG-10, C1, C2, R7) :
//! 1. fonctions du préfixe : mêmes noms et mêmes types que les points d'entrée `extern "C"` ;
//! 2. macros : mêmes valeurs que la table `vq_abi::status` et les constantes de `types.rs`, vues
//!    par le COMPILATEUR C (programme compilé et lancé) ;
//! 3. structures : mêmes champs dans le même ordre, mêmes `offsetof` et `sizeof` qu'en Rust,
//!    macros `*_INIT` qui posent `struct_size` et donnent une valeur à chaque champ, dans l'ordre
//!    (relu dans le texte : MSVC ne signale pas un champ oublié, GCC et Clang si) ;
//! 4. programme qui appelle CHAQUE fonction, compilé en C ET en C++ et lancé ;
//! 5. symboles réellement exportés par la bibliothèque construite (`dumpbin` sous MSVC, `nm`
//!    ailleurs) : exactement les fonctions de l'en-tête et les fonctions JNI du SDK ;
//! 6. fonctions JNI : mêmes noms ET mêmes types que les `external fun` du Kotlin ; pour
//!    `RxNative` (ABI 3.1), égales en outre à la liste FIGÉE des symboles et signatures JNI
//!    (`crates/capi/rx/jni_rxnative.txt`), qui ne change qu'à la main ;
//! 7. `VqStatus` du SDK Kotlin : exactement les codes de la table `vq_abi::status`.
//!
//! Sans compilateur C : échec, sauf si `VQ_CAPI_SANS_COMPILATEUR` autorise le saut (NOT RUN dit).

#![allow(dead_code)]

use std::collections::BTreeMap;
use std::path::PathBuf;

use crate::ccomp;
use crate::entete_parse::{header_functions, header_macros, header_structs, rust_functions};

/// Structure : nom C, taille Rust, champs (nom, décalage Rust) dans l'ordre.
pub type StructDesc = (&'static str, usize, Vec<(&'static str, usize)>);

/// Description d'une bibliothèque pour le contrôle.
pub struct Lib {
    /// `vqrx_` ou `vqtx_`.
    pub prefix: &'static str,
    /// `VQRX_` ou `VQTX_`.
    pub upper: &'static str,
    /// Préfixe de l'autre sens (aucun symbole ici).
    pub other: &'static str,
    /// Paquet cargo (construction de la bibliothèque).
    pub package: &'static str,
    /// Source de `exports.rs`.
    pub exports: &'static str,
    /// Source de `jni_sdk.rs`.
    pub jni: &'static str,
    /// Classe Kotlin interne (`RxNative`, `TxNative`).
    pub kotlin_class: &'static str,
    /// Constantes du sens et leurs valeurs.
    pub constants: &'static [(&'static str, u32)],
    /// Structures : nom C, taille Rust, champs (nom, décalage Rust) dans l'ordre.
    pub structs: Vec<StructDesc>,
    /// Majeur et mineur de l'ABI.
    pub abi: (u32, u32),
    /// Programme qui appelle toutes les fonctions (`testsupport/c/…`).
    pub call_all: &'static str,
    /// Nombre minimal de fonctions attendues.
    pub min_functions: usize,
    /// Liste figée des fonctions JNI (texte de `jni_rxnative.txt`), ou `None` si la classe n'en a
    /// pas (`TxNative`).
    pub frozen_jni: Option<&'static str>,
}

fn header_text() -> String {
    std::fs::read_to_string(ccomp::include_dir().join("vorqalux.h")).expect("vorqalux.h")
}

/// Contrôle 1 : Fonctions de l'en-tête = points d'entrée Rust (noms et types).
pub fn functions(lib: &Lib) {
    let header = header_functions(&header_text(), lib.prefix);
    let rust = rust_functions(lib.exports, lib.prefix);
    assert!(
        rust.len() >= lib.min_functions,
        "{} points d'entrée",
        rust.len()
    );
    assert_eq!(
        header.keys().collect::<Vec<_>>(),
        rust.keys().collect::<Vec<_>>(),
        "mêmes fonctions {} dans l'en-tête et dans exports.rs",
        lib.prefix
    );
    for (name, sig) in &rust {
        assert_eq!(&header[name], sig, "signature de {name}");
    }
    assert!(rust_functions(lib.exports, lib.other).is_empty());
}

fn expected_macros(lib: &Lib) -> Vec<(String, i64)> {
    let mut want: Vec<(String, i64)> = vq_abi::status::ALL
        .iter()
        .map(|&(n, v)| (n.to_string(), i64::from(v)))
        .collect();
    want.extend(
        lib.constants
            .iter()
            .map(|&(n, v)| (n.to_string(), i64::from(v))),
    );
    want.push(("VQ_ABI_MAJOR".into(), i64::from(lib.abi.0)));
    want.push(("VQ_ABI_MINOR".into(), i64::from(lib.abi.1)));
    want.push(("VQ_ABI_EXPERIMENTAL".into(), 1));
    want
}

/// Contrôle 2a : Macros lues dans le texte de l'en-tête.
pub fn macros(lib: &Lib) {
    let m = header_macros(&header_text());
    let want = expected_macros(lib);
    for (n, v) in &want {
        assert_eq!(m.get(n), Some(v), "macro {n}");
    }
    for n in m
        .keys()
        .filter(|n| n.starts_with(lib.upper) || n.starts_with("VQ_E_"))
    {
        assert!(
            want.iter().any(|(w, _)| w == n),
            "macro {n} inconnue du code"
        );
    }
}

/// Contrôle 3 : Champs des structures dans l'en-tête = champs Rust (mêmes noms, même ordre).
pub fn struct_fields(lib: &Lib) {
    let structs = header_structs(&header_text());
    for (name, _, fields) in &lib.structs {
        let rust: Vec<&str> = fields.iter().map(|(f, _)| *f).collect();
        let c = structs
            .get(*name)
            .unwrap_or_else(|| panic!("structure {name} absente de l'en-tête"));
        assert_eq!(c, &rust, "champs de {name} (ordre compris)");
    }
}

/// Écarts des macros `*_INIT` de `header` pour les structures `names` : une macro par structure
/// (`vqrx_offer` → `VQRX_OFFER_INIT`), autant d'éléments que de champs, `sizeof(nom)` en premier,
/// un élément entre accolades pour chaque tableau et pour lui seul. Une macro incomplète compile
/// sous MSVC mais déclenche `-Wmissing-field-initializers` (GCC, Clang, `-Wextra`) en C et en C++.
pub fn init_macro_problems(header: &str, names: &[&str]) -> Vec<String> {
    let decls = crate::entete_parse::header_struct_decls(header);
    let inits = crate::entete_parse::header_init_macros(header);
    let mut bad = Vec::new();
    for name in names {
        let macro_name = format!("{}_INIT", name.to_uppercase());
        let Some(fields) = decls.get(*name) else {
            bad.push(format!("structure {name} absente de l'en-tête"));
            continue;
        };
        let Some(items) = inits.get(&macro_name) else {
            bad.push(format!("{macro_name} absente de l'en-tête"));
            continue;
        };
        if items.len() != fields.len() {
            bad.push(format!(
                "{macro_name} : {} valeurs pour {} champs de {name}",
                items.len(),
                fields.len()
            ));
            continue;
        }
        if items[0].replace(' ', "") != format!("sizeof({name})") {
            bad.push(format!(
                "{macro_name} : premier élément {} au lieu de sizeof({name})",
                items[0]
            ));
        }
        for ((field, array), item) in fields.iter().zip(items) {
            if *array != item.starts_with('{') {
                bad.push(format!(
                    "{macro_name} : champ {field} ({}) initialisé par {item}",
                    if *array { "tableau" } else { "scalaire" }
                ));
            }
        }
    }
    bad
}

/// Contrôle 3 bis : Chaque macro `*_INIT` du sens initialise TOUS les champs de sa structure,
/// dans l'ordre, et aucune macro `*_INIT` du sens n'est sans structure.
pub fn init_macros(lib: &Lib) {
    let header = header_text();
    let names: Vec<&str> = lib.structs.iter().map(|(n, _, _)| *n).collect();
    let bad = init_macro_problems(&header, &names);
    assert!(bad.is_empty(), "macros *_INIT :\n{}", bad.join("\n"));
    for m in crate::entete_parse::header_init_macros(&header).keys() {
        if m.starts_with(lib.upper) {
            assert!(
                names
                    .iter()
                    .any(|n| format!("{}_INIT", n.to_uppercase()) == *m),
                "{m} sans structure contrôlée"
            );
        }
    }
}

/// Le contrôle des `*_INIT` repère une macro incomplète, un tableau sans accolades et une macro
/// absente (en-tête d'essai, pas celui du dépôt).
pub fn init_macro_check_catches_errors() {
    let header = "typedef struct a_s {\n  uint32_t struct_size;\n  uint8_t id[32];\n  \
                  uint64_t n;\n} a_s;\n#define A_S_INIT { sizeof(a_s) }\n\
                  typedef struct b_s {\n  uint32_t struct_size;\n  uint8_t id[32];\n} b_s;\n\
                  #define B_S_INIT { sizeof(b_s), 0 }\n\
                  typedef struct c_s {\n  uint32_t struct_size;\n} c_s;\n\
                  typedef struct d_s {\n  uint32_t struct_size;\n  uint8_t id[32];\n  \
                  uint64_t n;\n} d_s;\n#define D_S_INIT { sizeof(d_s), {0}, 0 }\n";
    let bad = init_macro_problems(header, &["a_s", "b_s", "c_s", "d_s"]);
    assert_eq!(bad.len(), 3, "{bad:?}");
    assert!(
        bad[0].contains("A_S_INIT : 1 valeurs pour 3 champs"),
        "{bad:?}"
    );
    assert!(bad[1].contains("B_S_INIT : champ id (tableau)"), "{bad:?}");
    assert!(bad[2].contains("C_S_INIT absente"), "{bad:?}");
}

/// Contrôle 2b, 3 : Valeurs, tailles, décalages et `*_INIT` vus par le compilateur C, en C et en C++.
pub fn c_compiler_view(lib: &Lib) {
    if ccomp::skip_without_compiler("valeurs et décalages de l'en-tête") {
        return;
    }
    let mut c = String::from(
        "#include <stdio.h>\n#include <stddef.h>\n#include \"vorqalux.h\"\nint main(void) {\n",
    );
    for (n, _) in expected_macros(lib) {
        c.push_str(&format!("  printf(\"{n} %lld\\n\", (long long)({n}));\n"));
    }
    for (n, size, fields) in &lib.structs {
        let _ = size;
        c.push_str(&format!(
            "  printf(\"sizeof_{n} %lld\\n\", (long long)sizeof({n}));\n"
        ));
        let init = format!("{}_INIT", n.to_uppercase());
        c.push_str(&format!(
            "  {{ {n} x = {init}; printf(\"init_{n} %lld\\n\", (long long)x.struct_size); }}\n"
        ));
        for (f, _) in fields {
            c.push_str(&format!(
                "  printf(\"offset_{n}.{f} %lld\\n\", (long long)offsetof({n}, {f}));\n"
            ));
        }
    }
    c.push_str("  return 0;\n}\n");
    let dir = tempfile::tempdir().unwrap();
    let src = dir.path().join("entete.c");
    std::fs::write(&src, c).unwrap();
    for cpp in [false, true] {
        let name = if cpp { "entete_cpp" } else { "entete_c" };
        let exe = ccomp::compile_as(std::slice::from_ref(&src), dir.path(), name, &[], cpp)
            .unwrap_or_else(|e| panic!("{e}"));
        let out = std::process::Command::new(&exe).output().unwrap();
        assert!(out.status.success());
        let seen: BTreeMap<String, i64> = String::from_utf8(out.stdout)
            .unwrap()
            .lines()
            .map(|l| {
                let (n, v) = l.split_once(' ').unwrap();
                (n.to_string(), v.parse().unwrap())
            })
            .collect();
        for (n, v) in expected_macros(lib) {
            assert_eq!(seen[&n], v, "{n} ({name})");
        }
        for (n, size, fields) in &lib.structs {
            assert_eq!(
                seen[&format!("sizeof_{n}")],
                *size as i64,
                "sizeof({n}) ({name})"
            );
            assert_eq!(
                seen[&format!("init_{n}")],
                *size as i64,
                "{n}_INIT ({name})"
            );
            for (f, off) in fields {
                assert_eq!(
                    seen[&format!("offset_{n}.{f}")],
                    *off as i64,
                    "offsetof({n}, {f}) ({name})"
                );
            }
        }
    }
}

/// Contrôle 4 : Programme qui appelle chaque fonction (lié à la bibliothèque construite), en C et en C++.
pub fn call_every_function(lib: &Lib) {
    let src = ccomp::capi_dir().join("testsupport/c").join(lib.call_all);
    let text = std::fs::read_to_string(&src).unwrap();
    for name in header_functions(&header_text(), lib.prefix).keys() {
        assert!(
            text.contains(&format!("{name}(")) || text.contains(&format!("{name},")),
            "{name} n'est pas appelée par {}",
            lib.call_all
        );
    }
    if ccomp::skip_without_compiler("programme qui appelle chaque fonction") {
        return;
    }
    let (dll, imp) = ccomp::build_library(lib.package);
    let libs: Vec<PathBuf> = match imp {
        Some(i) => vec![i],
        None => vec![dll.clone()],
    };
    let dir = tempfile::tempdir().unwrap();
    ccomp::place_library(&dll, dir.path());
    for cpp in [false, true] {
        let name = if cpp { "tout_cpp" } else { "tout_c" };
        let exe = ccomp::compile_as(std::slice::from_ref(&src), dir.path(), name, &libs, cpp)
            .unwrap_or_else(|e| panic!("{e}"));
        let store = dir.path().join(format!("magasin-{name}"));
        let out = std::process::Command::new(&exe)
            .arg(&store)
            .output()
            .unwrap();
        let stdout = String::from_utf8_lossy(&out.stdout);
        assert!(
            out.status.success() && stdout.contains("TOUT OK"),
            "{name} : {}\n{stdout}{}",
            out.status,
            String::from_utf8_lossy(&out.stderr)
        );
    }
}

/// Noms des fonctions JNI exportées par `jni_sdk.rs` (symboles complets).
fn jni_symbols(lib: &Lib) -> Vec<String> {
    lib.jni
        .split("extern \"system\" fn ")
        .skip(1)
        .map(|s| s.split(['<', '(']).next().unwrap().trim().to_string())
        .collect()
}

/// Contrôle 5 : Symboles exportés par la bibliothèque construite : fonctions de l'en-tête et JNI, rien
/// d'autre (aucun symbole commun avec l'autre sens, aucun `JNI_OnLoad`).
pub fn exported_symbols(lib: &Lib) {
    if ccomp::skip_without_compiler("symboles exportés") {
        return;
    }
    let (dll, _) = ccomp::build_library(lib.package);
    let got = match ccomp::exported_symbols(&dll) {
        Ok(g) => g,
        Err(e) if std::env::var_os(ccomp::SKIP_ENV).is_some() => {
            eprintln!("NOT RUN (symboles exportés) : {e}");
            return;
        }
        Err(e) => panic!(
            "symboles exportés : {e} (poser {}=1 pour sauter, NOT RUN)",
            ccomp::SKIP_ENV
        ),
    };
    let mut want: Vec<String> = header_functions(&header_text(), lib.prefix)
        .into_keys()
        .collect();
    want.extend(jni_symbols(lib));
    want.sort();
    assert_eq!(got, want, "symboles exportés de {}", dll.display());
}

/// Lecture de `nm` (Linux, macOS) sur des sorties types : seuls les symboles définis et globaux
/// du code restent, sans version ni symbole de l'éditeur de liens.
pub fn nm_reader_keeps_only_code_exports() {
    let linux = "0000000000012340 T vqrx_open\n\
                 0000000000012400 T Java_com_vorqalux_sdk_internal_RxNative_open@@VQ_3\n\
                 0000000000001000 T _init\n\
                 0000000000099000 B __bss_start\n\
                 0000000000099000 D _edata\n\
                 0000000000099100 B _end\n\
                 0000000000000000 A VQ_3\n\
                 0000000000012500 t local_helper\n\
                 \x20                w __gmon_start__\n\
                 \x20                U malloc@GLIBC_2.2.5\n";
    assert_eq!(
        ccomp::parse_nm(linux, false),
        vec![
            "Java_com_vorqalux_sdk_internal_RxNative_open".to_string(),
            "vqrx_open".to_string()
        ]
    );
    let macos = "0000000000003f50 T _vqtx_create\n0000000000003f90 T _vqtx_halt\n";
    assert_eq!(
        ccomp::parse_nm(macos, true),
        vec!["vqtx_create".to_string(), "vqtx_halt".to_string()]
    );
}

/// GCC sans g++ (`cc1plus` introuvable) : l'échec de la compilation C++ le dit en clair ; une
/// autre erreur, ou la compilation C, ne reçoit pas ce préfixe.
pub fn missing_cpp_compiler_is_named() {
    let gcc = "cc: fatal error: cannot execute 'cc1plus': execvp: No such file or directory";
    assert!(
        ccomp::cpp_missing_hint(true, gcc).starts_with("compilateur C++ absent : installer g++")
    );
    assert_eq!(ccomp::cpp_missing_hint(false, gcc), "");
    assert_eq!(ccomp::cpp_missing_hint(true, "error: expected ';'"), "");
}

/// Type JNI (côté Rust) d'un type Kotlin des déclarations `external fun`.
fn kotlin_to_jni(t: &str) -> String {
    match t.trim().trim_end_matches('?') {
        "" | "Unit" => "()",
        "Int" => "jint",
        "Long" => "jlong",
        "Double" => "jdouble",
        "String" => "JString",
        "ByteArray" => "JByteArray",
        "LongArray" => "JLongArray",
        "ByteBuffer" => "JByteBuffer",
        other => panic!("type Kotlin sans correspondance JNI : {other}"),
    }
    .to_string()
}

/// Type Rust d'un paramètre ou d'un retour JNI, sans durée de vie (`JString<'l>` → `JString`).
fn rust_jni_type(t: &str) -> String {
    let t = t.trim();
    t.split('<').next().unwrap().trim().to_string()
}

/// Contrôle 6 : Fonctions JNI : mêmes noms ET mêmes types que les `external fun` du Kotlin (les noms courts
/// JNI n'encodent pas les types : un écart serait un comportement indéfini, pas une erreur).
pub fn jni_signatures(lib: &Lib) {
    let kt = std::fs::read_to_string(ccomp::capi_dir().join(format!(
        "../../apps/android/sdk/src/main/java/com/vorqalux/sdk/internal/{}.kt",
        lib.kotlin_class
    )))
    .expect("classe Kotlin");
    // Déclarations en commentaire ignorées (relecture du 2026-12-21, m4).
    let kt = kotlin_without_comments(&kt);
    let mut kotlin = BTreeMap::new();
    for part in kt.split("external fun ").skip(1) {
        let name = part.split('(').next().unwrap().trim().to_string();
        let open = part.find('(').unwrap();
        let close = part.find(')').unwrap();
        let params: Vec<String> = part[open + 1..close]
            .split(',')
            .map(str::trim)
            .filter(|p| !p.is_empty())
            .map(|p| kotlin_to_jni(p.split_once(':').expect("nom: type").1))
            .collect();
        let after = part[close + 1..].trim_start();
        let ret = after
            .strip_prefix(':')
            .map(|r| r.lines().next().unwrap().trim())
            .unwrap_or("");
        kotlin.insert(name, (kotlin_to_jni(ret), params));
    }
    let prefix = format!("Java_com_vorqalux_sdk_internal_{}_", lib.kotlin_class);
    let mut rust = BTreeMap::new();
    for part in lib.jni.split("extern \"system\" fn ").skip(1) {
        let full = part.split(['<', '(']).next().unwrap().trim();
        let name = full
            .strip_prefix(&prefix)
            .unwrap_or_else(|| panic!("symbole hors de la classe : {full}"))
            .to_string();
        let open = part.find('(').unwrap();
        let mut depth = 0usize;
        let mut close = open;
        for (k, ch) in part[open..].char_indices() {
            match ch {
                '(' => depth += 1,
                ')' => {
                    depth -= 1;
                    if depth == 0 {
                        close = open + k;
                        break;
                    }
                }
                _ => {}
            }
        }
        // Deux premiers paramètres : environnement et classe.
        let params: Vec<String> = part[open + 1..close]
            .split(',')
            .map(str::trim)
            .filter(|p| !p.is_empty())
            .skip(2)
            .map(|p| rust_jni_type(p.split_once(':').expect("nom: type").1))
            .collect();
        let after = &part[close + 1..];
        let brace = after.find('{').unwrap();
        let ret = after[..brace]
            .trim()
            .strip_prefix("->")
            .map_or_else(|| "()".to_string(), rust_jni_type);
        rust.insert(name, (ret, params));
    }
    assert!(
        rust.len() >= lib.min_functions,
        "{} fonctions JNI",
        rust.len()
    );
    assert_eq!(
        kotlin.keys().collect::<Vec<_>>(),
        rust.keys().collect::<Vec<_>>(),
        "mêmes fonctions JNI"
    );
    for (name, sig) in &rust {
        assert_eq!(&kotlin[name], sig, "types JNI de {name}");
    }
    // Liste figée (ABI 3.1, précision du 2026-12-20 de l'ADR 0018) : l'accord du Kotlin et du
    // Rust ne suffit plus, un changement fait des deux côtés doit aussi changer la liste.
    if let Some(frozen) = lib.frozen_jni {
        let bad = frozen_jni_problems(&kt, frozen);
        assert!(
            bad.is_empty(),
            "fonctions JNI de {} différentes de la liste figée (changer la liste À LA MAIN, avec \
             le numéro d'ABI et le CHANGELOG.md) :\n{}",
            lib.kotlin_class,
            bad.join("\n")
        );
        let mut symbols = jni_symbols(lib);
        symbols.sort();
        let mut listed: Vec<String> = frozen_entries(frozen).into_iter().map(|(s, _)| s).collect();
        listed.sort();
        assert_eq!(symbols, listed, "symboles JNI du Rust = liste figée");
    }
}

/// Descripteur JVM d'un type Kotlin des déclarations `external fun` (signature JNI).
fn kotlin_to_descriptor(t: &str) -> String {
    match t.trim().trim_end_matches('?') {
        "" | "Unit" => "V",
        "Int" => "I",
        "Long" => "J",
        "Double" => "D",
        "String" => "Ljava/lang/String;",
        "ByteArray" => "[B",
        "LongArray" => "[J",
        "ByteBuffer" => "Ljava/nio/ByteBuffer;",
        other => panic!("type Kotlin sans descripteur JNI : {other}"),
    }
    .to_string()
}

/// Fonctions JNI déclarées par une classe Kotlin : symbole exporté
/// (`Java_<paquet>_<classe>_<nom>`, paquet et classe lus dans le texte) et signature JNI
/// (`(I[B)J`…), triées par symbole.
pub fn kotlin_jni_entries(kt: &str) -> Vec<(String, String)> {
    let kt = &kotlin_without_comments(kt);
    let package = kt
        .lines()
        .find_map(|l| l.trim().strip_prefix("package "))
        .expect("ligne package")
        .trim()
        .to_string();
    let class = kt
        .lines()
        .find_map(|l| {
            let l = l.trim_start();
            l.strip_prefix("internal object ")
                .or_else(|| l.strip_prefix("object "))
        })
        .expect("déclaration « object <Classe> »")
        .split(|c: char| !c.is_alphanumeric())
        .next()
        .unwrap()
        .to_string();
    let mut out = Vec::new();
    for part in kt.split("external fun ").skip(1) {
        let name = part.split('(').next().unwrap().trim();
        // Les noms courts JNI changent `_` en `_1` : aucun nom n'en a, la liste suppose donc
        // qu'il n'y en a pas.
        assert!(
            !name.contains('_') && !package.contains('_') && !class.contains('_'),
            "« _ » dans un nom JNI : à échapper"
        );
        let open = part.find('(').unwrap();
        let close = part.find(')').unwrap();
        let params: String = part[open + 1..close]
            .split(',')
            .map(str::trim)
            .filter(|p| !p.is_empty())
            .map(|p| kotlin_to_descriptor(p.split_once(':').expect("nom: type").1))
            .collect();
        let after = part[close + 1..].trim_start();
        let ret = after
            .strip_prefix(':')
            .map(|r| r.lines().next().unwrap().trim())
            .unwrap_or("");
        out.push((
            format!("Java_{}_{class}_{name}", package.replace('.', "_")),
            format!("({params}){}", kotlin_to_descriptor(ret)),
        ));
    }
    out.sort();
    out
}

/// Lignes de la liste figée : `symbole signature` (commentaires `#` et lignes vides ignorés),
/// triées par symbole.
pub fn frozen_entries(frozen: &str) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = frozen
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(|l| {
            let (s, sig) = l.split_once(' ').expect("« symbole signature »");
            (s.to_string(), sig.trim().to_string())
        })
        .collect();
    out.sort();
    out
}

/// Écarts entre les fonctions JNI déclarées par `kt` et la liste figée `frozen` : fonction
/// ajoutée, retirée, renommée (dont un changement de classe ou de paquet) ou de signature
/// changée.
pub fn frozen_jni_problems(kt: &str, frozen: &str) -> Vec<String> {
    let declared: BTreeMap<String, String> = kotlin_jni_entries(kt).into_iter().collect();
    let listed: BTreeMap<String, String> = frozen_entries(frozen).into_iter().collect();
    let mut bad = Vec::new();
    for (s, sig) in &declared {
        match listed.get(s) {
            None => bad.push(format!("déclarée, absente de la liste : {s} {sig}")),
            Some(l) if l != sig => bad.push(format!("signature changée : {s} {l} -> {sig}")),
            Some(_) => {}
        }
    }
    for (s, sig) in &listed {
        if !declared.contains_key(s) {
            bad.push(format!("listée, plus déclarée : {s} {sig}"));
        }
    }
    bad
}

/// Texte Kotlin sans ses commentaires (`//` jusqu'à la fin de la ligne, `/* … */` et KDoc, sans
/// imbrication) ; les chaînes entre guillemets sont gardées telles quelles. Les sauts de ligne
/// restent, pour que les lignes gardent leur place.
pub fn kotlin_without_comments(kt: &str) -> String {
    let mut out = String::with_capacity(kt.len());
    let mut chars = kt.chars().peekable();
    let mut in_string = false;
    while let Some(c) = chars.next() {
        if in_string {
            out.push(c);
            match c {
                '\\' => {
                    if let Some(n) = chars.next() {
                        out.push(n);
                    }
                }
                '"' => in_string = false,
                _ => {}
            }
            continue;
        }
        match (c, chars.peek()) {
            ('"', _) => {
                in_string = true;
                out.push(c);
            }
            ('/', Some('/')) => {
                for n in chars.by_ref() {
                    if n == '\n' {
                        out.push('\n');
                        break;
                    }
                }
            }
            ('/', Some('*')) => {
                chars.next();
                let mut prev = ' ';
                for n in chars.by_ref() {
                    if n == '\n' {
                        out.push('\n');
                    }
                    if prev == '*' && n == '/' {
                        break;
                    }
                    prev = n;
                }
            }
            _ => out.push(c),
        }
    }
    out
}

/// Le contrôle de la liste figée repère un type changé, une fonction ajoutée, une fonction
/// retirée et une classe renommée (texte Kotlin d'essai, pas celui du dépôt).
pub fn frozen_jni_check_catches_changes() {
    let kt = "package com.vorqalux.sdk.internal\n\ninternal object RxNative {\n    \
              @JvmStatic external fun nativeAbiVersion(): Int\n    \
              @JvmStatic external fun nativeOpen(\n        root: String,\n        \
              sha: ByteArray?,\n        budget: Long,\n    ): Long\n    \
              @JvmStatic external fun nativeSubmit(h: Long, plane: ByteBuffer): Int\n}\n";
    let frozen = "# essai\n\
                  Java_com_vorqalux_sdk_internal_RxNative_nativeAbiVersion ()I\n\
                  Java_com_vorqalux_sdk_internal_RxNative_nativeOpen (Ljava/lang/String;[BJ)J\n\
                  Java_com_vorqalux_sdk_internal_RxNative_nativeSubmit (JLjava/nio/ByteBuffer;)I\n";
    assert_eq!(frozen_jni_problems(kt, frozen), Vec::<String>::new());
    let changed = kt.replace("budget: Long", "budget: Int");
    let bad = frozen_jni_problems(&changed, frozen);
    assert_eq!(bad.len(), 1, "{bad:?}");
    assert!(bad[0].starts_with("signature changée"), "{bad:?}");
    let added = kt.replace("}\n", "    @JvmStatic external fun nativeNew(): Int\n}\n");
    let bad = frozen_jni_problems(&added, frozen);
    assert_eq!(bad.len(), 1, "{bad:?}");
    assert!(bad[0].contains("nativeNew"), "{bad:?}");
    let removed = kt.replace("    @JvmStatic external fun nativeAbiVersion(): Int\n", "");
    let bad = frozen_jni_problems(&removed, frozen);
    assert_eq!(bad.len(), 1, "{bad:?}");
    assert!(bad[0].starts_with("listée, plus déclarée"), "{bad:?}");
    let renamed = kt.replace("object RxNative", "object RxNative2");
    assert_eq!(frozen_jni_problems(&renamed, frozen).len(), 6);
    // Déclaration mise en commentaire, en ligne ou en bloc : elle ne compte plus.
    for commented in [
        kt.replace(
            "    @JvmStatic external fun nativeAbiVersion(): Int\n",
            "    // @JvmStatic external fun nativeAbiVersion(): Int\n",
        ),
        kt.replace(
            "    @JvmStatic external fun nativeAbiVersion(): Int\n",
            "    /* @JvmStatic external fun nativeAbiVersion(): Int */\n",
        ),
    ] {
        let bad = frozen_jni_problems(&commented, frozen);
        assert_eq!(bad.len(), 1, "{bad:?}");
        assert!(bad[0].starts_with("listée, plus déclarée"), "{bad:?}");
    }
    // Un « // » dans une chaîne n'est pas un commentaire.
    assert_eq!(
        kotlin_without_comments("val u = \"https://x\" // fin\nval v = 1 /* a\nb */ + 2\n"),
        "val u = \"https://x\" \nval v = 1 \n + 2\n"
    );
}

/// Contrôle 7 : `VqStatus` du SDK Kotlin (`Vorqalux.kt`) : exactement les codes de la table
/// unique `vq_abi::status::ALL` (`VQ_E_X` devient `E_X`, `VQ_X` devient `X`), mêmes valeurs, et
/// chaque code nommé dans la table `names` de `VqStatus.name`.
pub fn kotlin_status_table() {
    let kt = std::fs::read_to_string(
        ccomp::capi_dir().join("../../apps/android/sdk/src/main/java/com/vorqalux/sdk/Vorqalux.kt"),
    )
    .expect("Vorqalux.kt");
    let body = kt
        .split("object VqStatus {")
        .nth(1)
        .expect("object VqStatus")
        .split("\n}")
        .next()
        .unwrap();
    let mut kotlin = BTreeMap::new();
    for line in body.lines() {
        if let Some(rest) = line.trim().strip_prefix("const val ") {
            let (name, value) = rest.split_once('=').expect("const val X = n");
            let value: i32 = value.trim().parse().expect("valeur entière");
            kotlin.insert(name.trim().to_string(), value);
        }
    }
    let rust: BTreeMap<String, i32> = vq_abi::status::ALL
        .iter()
        .map(|(n, v)| (n.strip_prefix("VQ_").unwrap().to_string(), *v))
        .collect();
    assert_eq!(kotlin, rust, "VqStatus du SDK = table vq_abi::status");
    for name in rust.keys() {
        assert!(
            body.contains(&format!("{name} to \"{name}\"")),
            "{name} absent de VqStatus.name"
        );
    }
}
