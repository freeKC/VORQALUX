//! Écrit les graines de toutes les cibles : `graines DOSSIER` crée `DOSSIER/CIBLE/graine-NN`.
//! Avec `--verifie`, n'écrit rien et contrôle que les fichiers présents sont ceux qu'il écrirait.

use std::path::PathBuf;
use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let verifie = args.iter().any(|a| a == "--verifie");
    let Some(dossier) = args.iter().find(|a| !a.starts_with("--")) else {
        eprintln!("usage : graines [--verifie] DOSSIER");
        return ExitCode::from(64);
    };
    let (mut fichiers, mut octets, mut ecarts) = (0, 0, 0);
    for c in vq_fuzz_cibles::CIBLES {
        let d = PathBuf::from(dossier).join(c.nom);
        if !verifie {
            std::fs::create_dir_all(&d).expect("création du dossier");
        }
        for (nom, contenu) in vq_fuzz_cibles::graines::graines(c.nom) {
            let p = d.join(nom);
            if verifie {
                if std::fs::read(&p).ok().as_deref() != Some(&contenu[..]) {
                    eprintln!("{} : absente ou différente", p.display());
                    ecarts += 1;
                }
            } else {
                std::fs::write(&p, &contenu).expect("écriture de la graine");
            }
            fichiers += 1;
            octets += contenu.len();
        }
    }
    println!("{fichiers} graines, {octets} octets, {ecarts} écart(s)");
    ExitCode::from(u8::from(ecarts > 0))
}
