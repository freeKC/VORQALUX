//! Lecture de `vorqalux.h` et des points d'entrée Rust, pour le contrôle de l'en-tête par les
//! deux bibliothèques (inclus par `#[path]` dans leurs tests) : fonctions d'un préfixe avec leurs
//! types (correspondance de types Rust → C fixe), macros entières. Analyse volontairement simple :
//! elle ne lit que la forme employée par l'en-tête du dépôt.

#![allow(dead_code)]

use std::collections::BTreeMap;

/// Retire les commentaires `/* … */` et `// …`.
fn strip_comments(s: &str) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some(i) = rest.find("/*") {
        out.push_str(&rest[..i]);
        let j = rest[i..].find("*/").expect("commentaire fermé");
        rest = &rest[i + j + 2..];
    }
    out.push_str(rest);
    out.lines()
        .map(|l| l.split("//").next().unwrap_or(""))
        .collect::<Vec<_>>()
        .join("\n")
}

fn squash(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Type C d'un paramètre déclaré (`const uint8_t *session_id` → `const uint8_t *`).
fn c_param_type(p: &str) -> String {
    let p = squash(&p.replace('*', " * "));
    if p == "void" {
        return String::new();
    }
    let mut words: Vec<&str> = p.split(' ').collect();
    // Le dernier mot est le nom, sauf pour un type seul.
    if words.len() > 1 && words.last() != Some(&"*") {
        words.pop();
    }
    normalize_c(&words.join(" "))
}

fn normalize_c(t: &str) -> String {
    squash(
        &t.replace("vqrx_receiver", "uint64_t")
            .replace("vqtx_sender", "uint64_t"),
    )
}

/// Type C d'un type Rust des points d'entrée.
fn rust_to_c(t: &str) -> String {
    let t = squash(t);
    let c = match t.as_str() {
        "u32" => "uint32_t",
        "u64" => "uint64_t",
        "i32" => "vq_status",
        "i64" => "int64_t",
        "usize" => "size_t",
        "f64" => "double",
        "*mut c_char" => "char *",
        "*const c_char" => "const char *",
        "*const u8" => "const uint8_t *",
        "*mut u8" => "uint8_t *",
        "*mut usize" => "size_t *",
        "*mut u64" => "uint64_t *",
        "*mut u32" => "uint32_t *",
        other => {
            if let Some(s) = other.strip_prefix("*const ") {
                return format!("const {} *", c_struct(s));
            }
            if let Some(s) = other.strip_prefix("*mut ") {
                return format!("{} *", c_struct(s));
            }
            panic!("type Rust sans correspondance C : {other}")
        }
    };
    c.to_string()
}

/// `VqrxConfig` → `vqrx_config`.
fn c_struct(rust: &str) -> String {
    let mut out = String::new();
    for (i, ch) in rust.chars().enumerate() {
        if ch.is_uppercase() {
            // Après le préfixe (`Vqrx`, `Vqtx`) : un souligné avant chaque majuscule.
            if i > 3 {
                out.push('_');
            }
            out.extend(ch.to_lowercase());
        } else {
            out.push(ch);
        }
    }
    out
}

/// Fonctions de l'en-tête de préfixe `prefix` : nom → (retour, types des paramètres).
pub fn header_functions(header: &str, prefix: &str) -> BTreeMap<String, (String, Vec<String>)> {
    // Sans les lignes du préprocesseur ; dans chaque instruction, ce qui suit la dernière
    // accolade (fin d'une structure qui la précède).
    let text: String = strip_comments(header)
        .lines()
        .filter(|l| !l.trim_start().starts_with('#'))
        .collect::<Vec<_>>()
        .join("\n");
    let mut out = BTreeMap::new();
    for stmt in text.split(';') {
        let stmt = stmt.rsplit('}').next().unwrap_or(stmt);
        let s = squash(stmt);
        let Some(open) = s.find('(') else { continue };
        let head = &s[..open];
        let mut words: Vec<&str> = head.split(' ').collect();
        let Some(name) = words.pop() else { continue };
        if !name.starts_with(prefix) || words.is_empty() || words[0] == "typedef" {
            continue;
        }
        let ret = normalize_c(&words.join(" "));
        let close = s.rfind(')').expect("parenthèse");
        let params: Vec<String> = s[open + 1..close]
            .split(',')
            .map(c_param_type)
            .filter(|p| !p.is_empty())
            .collect();
        out.insert(name.to_string(), (ret, params));
    }
    out
}

/// Points d'entrée `extern "C"` d'un source Rust : nom → (retour, types des paramètres en C).
pub fn rust_functions(src: &str, prefix: &str) -> BTreeMap<String, (String, Vec<String>)> {
    let mut out = BTreeMap::new();
    let mut rest = src;
    while let Some(i) = rest.find("extern \"C\" fn ") {
        rest = &rest[i + "extern \"C\" fn ".len()..];
        let open = rest.find('(').expect("(");
        let name = rest[..open].trim().to_string();
        let mut depth = 0usize;
        let mut close = open;
        for (k, ch) in rest[open..].char_indices() {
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
        let params: Vec<String> = rest[open + 1..close]
            .split(',')
            .map(str::trim)
            .filter(|p| !p.is_empty())
            .map(|p| rust_to_c(p.split_once(':').expect("nom: type").1))
            .collect();
        let after = &rest[close + 1..];
        let brace = after.find('{').expect("{");
        let ret = after[..brace]
            .trim()
            .strip_prefix("->")
            .map_or_else(|| "void".to_string(), |r| rust_to_c(r.trim()));
        if name.starts_with(prefix) {
            out.insert(name, (ret, params));
        }
    }
    out
}

/// Macros `#define NOM valeur` entières de l'en-tête (valeurs `(-3)`, `7`, `(1u << 2)`).
pub fn header_macros(header: &str) -> BTreeMap<String, i64> {
    let mut out = BTreeMap::new();
    for line in strip_comments(header).lines() {
        let l = squash(line);
        let Some(rest) = l.strip_prefix("#define ") else {
            continue;
        };
        let Some((name, value)) = rest.split_once(' ') else {
            continue;
        };
        let v = value.trim().trim_start_matches('(').trim_end_matches(')');
        let parsed = if let Some((a, b)) = v.split_once("<<") {
            let a: i64 = a.trim().trim_end_matches('u').parse().ok().unwrap_or(-1);
            b.trim().parse::<u32>().ok().map(|b| a << b)
        } else {
            v.parse::<i64>().ok()
        };
        if let Some(x) = parsed {
            out.insert(name.to_string(), x);
        }
    }
    out
}

/// Champs des structures `typedef struct NOM { … } NOM;` de l'en-tête, dans l'ordre.
pub fn header_structs(header: &str) -> BTreeMap<String, Vec<String>> {
    header_struct_decls(header)
        .into_iter()
        .map(|(n, f)| (n, f.into_iter().map(|(f, _)| f).collect()))
        .collect()
}

/// Champs des structures de l'en-tête, dans l'ordre : (nom, vrai si c'est un tableau).
pub fn header_struct_decls(header: &str) -> BTreeMap<String, Vec<(String, bool)>> {
    let text = strip_comments(header);
    let mut out = BTreeMap::new();
    let mut rest = text.as_str();
    while let Some(i) = rest.find("typedef struct ") {
        rest = &rest[i + "typedef struct ".len()..];
        let open = rest.find('{').expect("{");
        let name = rest[..open].trim().to_string();
        let close = rest.find('}').expect("}");
        let fields: Vec<(String, bool)> = rest[open + 1..close]
            .split(';')
            .map(squash)
            .filter(|d| !d.is_empty())
            .map(|d| {
                let array = d.contains('[');
                let d = d.split('[').next().unwrap();
                (d.rsplit([' ', '*']).next().unwrap().to_string(), array)
            })
            .collect();
        out.insert(name, fields);
        rest = &rest[close + 1..];
    }
    out
}

/// Macros `#define NOM_INIT { a, b, … }` de l'en-tête : nom → éléments de premier niveau de
/// l'initialiseur, dans l'ordre (`{0}` d'un tableau compte pour un élément). Une macro sur une
/// seule ligne, sans `\` de continuation : forme employée par l'en-tête du dépôt.
pub fn header_init_macros(header: &str) -> BTreeMap<String, Vec<String>> {
    let mut out = BTreeMap::new();
    for line in strip_comments(header).lines() {
        let l = squash(line);
        let Some(rest) = l.strip_prefix("#define ") else {
            continue;
        };
        let Some((name, value)) = rest.split_once(' ') else {
            continue;
        };
        if !name.ends_with("_INIT") {
            continue;
        }
        let v = value.trim();
        assert!(
            v.starts_with('{') && v.ends_with('}') && !v.ends_with('\\'),
            "{name} : initialiseur entre accolades sur une ligne attendu ({v})"
        );
        let inner = &v[1..v.len() - 1];
        let mut items = Vec::new();
        let (mut depth, mut start) = (0i32, 0usize);
        for (k, ch) in inner.char_indices() {
            match ch {
                '{' | '(' => depth += 1,
                '}' | ')' => depth -= 1,
                ',' if depth == 0 => {
                    items.push(inner[start..k].trim().to_string());
                    start = k + 1;
                }
                _ => {}
            }
        }
        assert_eq!(depth, 0, "{name} : accolades ou parenthèses déséquilibrées");
        let last = inner[start..].trim();
        if !last.is_empty() {
            items.push(last.to_string());
        }
        out.insert(name.to_string(), items);
    }
    out
}
