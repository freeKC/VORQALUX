//! Générateur du corpus commun du croisement des liaisons (N3), pour les essais hors de Rust :
//!
//!   cargo run -p vorqalux-capi-rx --example corpus_n3 -- DOSSIER [--figer]
//!
//! Écrit les images de chaque cas dans DOSSIER, les joue en Rust et compare à la référence figée
//! (`crates/capi/testsupport/corpus_n3.txt`). `--figer` réécrit la référence : à relire dans le
//! diff, une empreinte qui change est un changement du décodage ou de l'émission.
//! Écrit aussi DOSSIER/contenu_livre.bin : les cas de la règle du contenu livré (ADR 0019 ; vecteurs
//! et corpus de `crates/rx/tests/contenu_livre/`), que l'essai JVM du SDK Kotlin rejoue. Chaque cas
//! porte la réponse de la fonction Rust du cœur, à laquelle `tests/contenu_livre_c.rs` compare déjà
//! celle de `vqrx_classify_delivered`, à l'octet.
//! Code de retour : 0 si tout concorde, 1 sinon, 2 sur erreur d'usage.

#[path = "../../testsupport/ccomp.rs"]
mod ccomp;
#[path = "../../testsupport/contenu_livre.rs"]
mod contenu_livre;
#[path = "../../testsupport/corpus_n3.rs"]
mod corpus_n3;

use std::path::Path;
use std::process::ExitCode;

/// Écrit les cas du contenu livré : `VQCLASS1`, nombre de cas, puis sept champs par cas
/// (identifiant, nom, octets, réponse JSON de la fonction Rust, sens attendu, texte ou adresse,
/// rendu à montrer ou hôte), chacun précédé de sa longueur. Entiers de 32 bits, poids fort en tête.
/// Sens, texte, adresse et hôte viennent des vecteurs, pas de la fonction. Rend le nombre de cas,
/// ou les écarts entre la fonction et les vecteurs.
fn write_delivered_cases(path: &Path) -> Result<usize, String> {
    let cases = contenu_livre::all_cases();
    let mut out = b"VQCLASS1".to_vec();
    out.extend((cases.len() as u32).to_be_bytes());
    let mut bad = Vec::new();
    for c in &cases {
        let json = facade::delivered::classify_delivered(&c.name, &c.bytes).to_json();
        bad.extend(contenu_livre::mismatch(c, &json));
        let (a, b) = match c.kind.as_str() {
            "text" => {
                let text = c.text.clone().unwrap_or_default();
                let display = facade::delivered::display_text(&text);
                (text, display)
            }
            "link" => (
                c.url.clone().unwrap_or_default(),
                c.host.clone().unwrap_or_default(),
            ),
            _ => (String::new(), String::new()),
        };
        for field in [
            c.id.as_bytes(),
            c.name.as_bytes(),
            &c.bytes,
            json.as_bytes(),
            c.kind.as_bytes(),
            a.as_bytes(),
            b.as_bytes(),
        ] {
            out.extend((field.len() as u32).to_be_bytes());
            out.extend_from_slice(field);
        }
    }
    if !bad.is_empty() {
        return Err(bad.join("\n"));
    }
    std::fs::write(path, out).map_err(|e| format!("{} : {e}", path.display()))?;
    Ok(cases.len())
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (dir, freeze) = match args.as_slice() {
        [d] if !d.starts_with('-') => (Path::new(d), false),
        [d, o] if !d.starts_with('-') && o == "--figer" => (Path::new(d), true),
        _ => {
            eprintln!("usage : corpus_n3 DOSSIER [--figer]");
            return ExitCode::from(2);
        }
    };
    std::fs::create_dir_all(dir).expect("dossier du corpus");
    let mut text = String::from(corpus_n3::REFERENCE_HEADER);
    let mut ok = true;
    for case in &corpus_n3::CASES {
        let frames = corpus_n3::generate(case, dir);
        let found = corpus_n3::play_in_rust(case, dir);
        let same = found == corpus_n3::reference_of(case);
        ok &= same;
        println!(
            "{} : {} ; {}",
            case.id,
            frames.display(),
            match (freeze, same) {
                (true, _) => "référence écrite",
                (false, true) => "égal à la référence",
                (false, false) => "DIFFÉRENT de la référence",
            }
        );
        if !same || freeze {
            print!("{found}");
        }
        text += &found;
    }
    if freeze {
        std::fs::write(corpus_n3::reference_path(), text).expect("référence");
        return ExitCode::SUCCESS;
    }
    let delivered = dir.join("contenu_livre.bin");
    match write_delivered_cases(&delivered) {
        Ok(n) => println!("contenu livré : {} ; {n} cas", delivered.display()),
        Err(e) => {
            println!("contenu livré : {e}");
            ok = false;
        }
    }
    if ok {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}
