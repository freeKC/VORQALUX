//! Cas de la règle du contenu livré (ADR 0019) relus pour les essais de
//! `vqrx_classify_delivered` (ABI 3.1) : vecteurs écrits à la main
//! (`crates/rx/tests/contenu_livre/vecteurs.json`) et corpus engendré (`corpus.json`), les
//! mêmes que ceux de l'essai Rust de la règle (`crates/rx/tests/contenu_livre.rs`), lus de la
//! même façon (segments `utf8` ou `hex`, répétés).

#![allow(dead_code)]

use serde_json::Value;

const VECTEURS: &str = include_str!("../../rx/tests/contenu_livre/vecteurs.json");
const CORPUS: &str = include_str!("../../rx/tests/contenu_livre/corpus.json");

/// Un cas : identifiant, nom assaini, octets du fichier livré, sens attendu (`expected` du
/// fichier : `kind`, et `text` ou `url` et `host`).
pub struct Case {
    pub id: String,
    pub name: String,
    pub bytes: Vec<u8>,
    pub kind: String,
    pub text: Option<String>,
    pub url: Option<String>,
    pub host: Option<String>,
}

/// Octets d'une liste de segments `{"utf8"|"hex", "repeat"?}`.
fn segments(v: &Value) -> Vec<u8> {
    let mut out = Vec::new();
    for s in v.as_array().expect("liste de segments") {
        let one: Vec<u8> = if let Some(t) = s.get("utf8") {
            t.as_str().expect("utf8").as_bytes().to_vec()
        } else {
            let h = s["hex"].as_str().expect("utf8 ou hex");
            (0..h.len())
                .step_by(2)
                .map(|i| u8::from_str_radix(&h[i..i + 2], 16).expect("hex"))
                .collect()
        };
        let n = s.get("repeat").map_or(1, |r| r.as_u64().expect("repeat"));
        for _ in 0..n {
            out.extend_from_slice(&one);
        }
    }
    out
}

/// Chaîne donnée directement ou par segments.
fn chaine(v: &Value) -> Option<String> {
    match v {
        Value::Null => None,
        Value::String(s) => Some(s.clone()),
        _ => Some(String::from_utf8(segments(v)).expect("segments UTF-8")),
    }
}

fn cases_of(text: &str, format: &str) -> Vec<Case> {
    let v: Value = serde_json::from_str(text).expect("JSON des cas");
    assert_eq!(v["format"], format);
    v["classification"]
        .as_array()
        .expect("classification")
        .iter()
        .map(|c| {
            let e = &c["expected"];
            Case {
                id: c["id"].as_str().expect("id").to_string(),
                name: c["name"].as_str().expect("name").to_string(),
                bytes: segments(&c["content"]),
                kind: e["kind"].as_str().expect("kind").to_string(),
                text: chaine(&e["text"]),
                url: chaine(&e["url"]),
                host: chaine(&e["host"]),
            }
        })
        .collect()
}

/// Tous les cas : vecteurs écrits à la main, puis corpus engendré.
pub fn all_cases() -> Vec<Case> {
    let mut v = cases_of(VECTEURS, "vorqalux-contenu-livre-vecteurs-1");
    v.extend(cases_of(CORPUS, "vorqalux-contenu-livre-corpus-1"));
    v
}

/// Écarts entre la réponse JSON `got` d'un cas et ce que le cas attend.
pub fn mismatch(c: &Case, got: &str) -> Option<String> {
    let v: Value = match serde_json::from_str(got) {
        Ok(v) => v,
        Err(e) => return Some(format!("{} : JSON illisible ({e}) : {got}", c.id)),
    };
    let field = |k: &str| v[k].as_str().map(str::to_string);
    let ok = v["schema"] == "vorqalux-delivered-1"
        && v["kind"] == c.kind.as_str()
        && match c.kind.as_str() {
            "text" => field("text") == c.text,
            "link" => field("url") == c.url && field("host") == c.host,
            _ => true,
        };
    (!ok).then(|| {
        format!(
            "{} : attendu {} {:?}{:?}{:?}, obtenu {got}",
            c.id, c.kind, c.text, c.url, c.host
        )
    })
}
