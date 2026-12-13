//! T06 statique (DOSSIER §12, ARCHITECTURE §2) : aucune dépendance réseau dans l'arbre résolu
//! du workspace et aucun usage du module réseau de la bibliothèque standard (sockets TCP/UDP)
//! dans les sources Rust du workspace, ce fichier compris.
//!
//! Volet dynamique (session avec l'émetteur déconnecté de tous les réseaux, APK sans
//! permission INTERNET) : hors de portée d'un test automatique, NOT RUN ici.

mod common;

use std::path::{Path, PathBuf};

use common::repo_root;

/// Crates réseau évidentes (clients HTTP, piles TLS, runtimes d'E/S réseau, sockets).
const BANNED_CRATES: &[&str] = &[
    "reqwest",
    "hyper",
    "hyper-util",
    "h2",
    "h3",
    "ureq",
    "curl",
    "curl-sys",
    "isahc",
    "surf",
    "attohttpc",
    "socket2",
    "mio",
    "tokio",
    "async-std",
    "smol",
    "async-net",
    "quinn",
    "rustls",
    "native-tls",
    "openssl",
    "tungstenite",
    "tokio-tungstenite",
    "websocket",
    "tonic",
    "axum",
    "actix-web",
    "warp",
    "tiny_http",
    "rouille",
    "trust-dns-resolver",
    "hickory-resolver",
    "libp2p",
    "zmq",
];

/// Noms de paquets du Cargo.lock (arbre résolu de TOUT le workspace, toutes cibles).
fn locked_packages(lock: &str) -> Vec<String> {
    lock.lines()
        .filter_map(|l| l.strip_prefix("name = \""))
        .filter_map(|l| l.strip_suffix('"'))
        .map(str::to_owned)
        .collect()
}

#[test]
fn t06_dependency_tree_has_no_network_crate() {
    let lock = std::fs::read_to_string(repo_root().join("Cargo.lock")).expect("Cargo.lock");
    let pkgs = locked_packages(&lock);
    assert!(
        pkgs.len() > 20,
        "Cargo.lock illisible ({} paquets)",
        pkgs.len()
    );
    assert!(
        pkgs.iter().any(|p| p == "vorqalux-lab"),
        "la CLI doit figurer dans le verrou"
    );
    let found: Vec<&String> = pkgs
        .iter()
        .filter(|p| BANNED_CRATES.contains(&p.as_str()))
        .collect();
    assert!(found.is_empty(), "crates réseau dans l'arbre : {found:?}");
}

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    for e in rd.flatten() {
        let p = e.path();
        let name = e.file_name();
        let name = name.to_string_lossy();
        if p.is_dir() {
            // Sorties de compilation et dépendances vendues : hors code du workspace.
            if name == "target" || name.starts_with('.') || name == "node_modules" {
                continue;
            }
            rust_files(&p, out);
        } else if p.extension().is_some_and(|x| x == "rs") {
            out.push(p);
        }
    }
}

/// Code d'une ligne sans ses commentaires `//` ni le contenu de ses littéraux de chaîne et de
/// caractère : un autre test qui vérifie l'ABSENCE de ces motifs (`contains("…")`) ou une
/// documentation qui les cite ne sont pas des appels réseau. Les chaînes sur plusieurs lignes
/// et les chaînes brutes ne sont pas suivies : leur contenu reste analysé (faux positif
/// possible, jamais de faux négatif sur du code hors chaîne).
fn code_only(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut chars = line.chars().peekable();
    let mut in_str = false;
    while let Some(c) = chars.next() {
        if in_str {
            match c {
                '\\' => {
                    chars.next();
                }
                '"' => {
                    in_str = false;
                    out.push('"');
                }
                _ => {}
            }
            continue;
        }
        match c {
            '/' if chars.peek() == Some(&'/') => break,
            '"' => {
                in_str = true;
                out.push('"');
            }
            // Littéral de caractère ('"', '\'') ; une durée de vie ('a) est laissée telle quelle.
            '\'' => {
                let rest: String = chars.clone().take(12).collect();
                // Nombre de caractères du littéral après l'apostrophe ouvrante, fermante incluse.
                let len = if rest.starts_with('\\') {
                    // '\n', '\'', '\\', '\x41', '\u{…}' : le caractère échappé, puis la fermante.
                    rest.chars().skip(2).position(|x| x == '\'').map(|i| i + 3)
                } else if rest.chars().nth(1) == Some('\'') {
                    Some(2)
                } else {
                    None
                };
                match len {
                    Some(n) => {
                        for _ in 0..n {
                            chars.next();
                        }
                        out.push_str("' '");
                    }
                    None => out.push(c),
                }
            }
            _ => out.push(c),
        }
    }
    out
}

#[test]
fn code_only_keeps_code_and_drops_strings_and_comments() {
    let net = ["std", "::", "net"].concat();
    let tcp = ["Tcp", "Stream"].concat();
    let used = format!("    let s = {net}::{tcp}::connect(addr)?; // commentaire");
    assert!(code_only(&used).contains(&net) && code_only(&used).contains(&tcp));
    let use_line = format!("use {net}::{{{tcp}, IpAddr}};");
    assert!(code_only(&use_line).contains(&tcp));
    let checked = format!("assert!(!code.contains(\"{net}\"), \"{tcp} dans {{name}}\");");
    assert!(!code_only(&checked).contains(&net));
    assert!(!code_only(&checked).contains(&tcp));
    let doc = format!("/// aucun usage de `{net}`.");
    assert!(!code_only(&doc).contains(&net));
    let quote_char = format!("let q = '\"'; let x = {net}::Ipv4Addr::LOCALHOST;");
    assert!(code_only(&quote_char).contains(&net));
    let escaped = format!("let q = '\\''; let r = '\\\\'; let x = {net}::Ipv4Addr::LOCALHOST;");
    assert!(code_only(&escaped).contains(&net));
    let lifetime = format!("fn f<'a>(x: &'a {net}::IpAddr) {{}}");
    assert!(code_only(&lifetime).contains(&net));
}

#[test]
fn t06_sources_never_use_std_net() {
    let root = repo_root();
    let mut files = Vec::new();
    for sub in ["crates", "apps"] {
        rust_files(&root.join(sub), &mut files);
    }
    assert!(files.len() > 30, "{} fichiers seulement", files.len());
    // Motifs assemblés à l'exécution : ce fichier ne se détecte pas lui-même.
    let patterns: Vec<String> = [
        ["std", "::", "net"].concat(),
        ["Tcp", "Stream"].concat(),
        ["Tcp", "Listener"].concat(),
        ["Udp", "Socket"].concat(),
        ["ToSocket", "Addrs"].concat(),
        ["Unix", "Stream"].concat(),
    ]
    .into();
    let mut hits = Vec::new();
    for f in &files {
        let text = std::fs::read_to_string(f).unwrap_or_default();
        for (n, line) in text.lines().enumerate() {
            let code = code_only(line);
            if patterns.iter().any(|p| code.contains(p.as_str())) {
                hits.push(format!("{}:{}: {}", f.display(), n + 1, line.trim()));
            }
        }
    }
    assert!(
        hits.is_empty(),
        "appels réseau trouvés :\n{}",
        hits.join("\n")
    );
}

#[test]
fn t06_android_manifest_has_no_internet_permission_if_present() {
    let manifests = [
        "apps/android/app/src/main/AndroidManifest.xml",
        "apps/android/src/main/AndroidManifest.xml",
    ];
    for m in manifests {
        let p = repo_root().join(m);
        if let Ok(text) = std::fs::read_to_string(&p) {
            assert!(
                !text.contains("android.permission.INTERNET"),
                "{} déclare INTERNET",
                p.display()
            );
        }
    }
}
