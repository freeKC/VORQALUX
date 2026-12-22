//! Règle des dossiers d'essai (IND-I1-34, `crates/testsupport/dossier_essais.rs`).
//!
//! 1. La règle, par ses fonctions pures : l'environnement est une table injectée, jamais lue ni
//!    modifiée ; les essais tombent donc de la même façon que `VQ_TEST_TMP` soit posée ou non au
//!    lancement, et quel que soit l'ordre d'exécution.
//! 2. Le câblage sur l'environnement réel : l'exécutable de ces essais est relancé dans un
//!    processus FILS avec un environnement choisi ; celui du processus parent n'est pas touché.

#[path = "../../testsupport/dossier_essais.rs"]
mod dossier_essais;

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::Command;

use dossier_essais::{
    dossier_de_suite, dossier_de_suite_avec, dossier_de_volume, dossier_de_volume_avec, valeur,
    VARIABLE,
};

const PROPRE: &str = "VQ_ESSAIS_VOLUME_PROPRE";

/// Environnement injecté : `paires` (nom, valeur), rien d'autre.
fn env<'a>(paires: &'a [(&'a str, &'a str)]) -> impl Fn(&str) -> Option<OsString> + 'a {
    move |nom| {
        paires
            .iter()
            .find(|(n, _)| *n == nom)
            .map(|(_, v)| OsString::from(v))
    }
}

/// Dossier absolu sur toutes les plates-formes, jamais créé par ces essais purs.
fn absolu(nom: &str) -> PathBuf {
    std::env::temp_dir().join(nom)
}

fn texte(p: &Path) -> String {
    p.to_str().expect("chemin UTF-8").to_string()
}

/// Dossier effacé à la destruction, même quand l'essai échoue.
struct Efface(PathBuf);

impl Drop for Efface {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn variable_posee_absente_vide() {
    let b = absolu("vq-essais-base");
    let t = texte(&b);
    assert_eq!(valeur(&env(&[(VARIABLE, &t)]), VARIABLE), Ok(Some(b)));
    assert_eq!(valeur(&env(&[]), VARIABLE), Ok(None));
    assert_eq!(valeur(&env(&[(VARIABLE, "")]), VARIABLE), Ok(None));
}

#[test]
fn chemin_relatif_refuse() {
    let e = valeur(&env(&[(VARIABLE, "relatif/essais")]), VARIABLE).unwrap_err();
    assert!(e.starts_with(VARIABLE) && e.contains("relatif"), "{e}");
}

/// Le chemin en dur d'avant la règle : absolu sous Windows, relatif (donc refusé) ailleurs.
#[test]
fn chemin_de_lecteur_refuse_hors_windows() {
    let lecteur = ["D", ":/dev/VORQALUX/work"].concat();
    let r = valeur(&env(&[(VARIABLE, &lecteur)]), VARIABLE);
    if cfg!(windows) {
        assert_eq!(r, Ok(Some(PathBuf::from(&lecteur))));
    } else {
        assert!(r.is_err(), "{r:?}");
    }
}

#[test]
fn dossier_de_suite_sous_la_variable_sinon_temporaire_sans_sous_dossier() {
    let b = absolu("vq-essais-base");
    let t = texte(&b);
    let posee = [(VARIABLE, t.as_str())];
    assert_eq!(
        dossier_de_suite_avec(&env(&posee), "ffi-tests"),
        Ok(b.join("ffi-tests"))
    );
    // Sans variable (absente ou vide) : le dossier temporaire du système LUI-MÊME.
    assert_eq!(
        dossier_de_suite_avec(&env(&[]), "ffi-tests"),
        Ok(std::env::temp_dir())
    );
    assert_eq!(
        dossier_de_suite_avec(&env(&[(VARIABLE, "")]), "ffi-tests"),
        Ok(std::env::temp_dir())
    );
    assert!(dossier_de_suite_avec(&env(&[(VARIABLE, "rel")]), "ffi-tests").is_err());
}

#[test]
fn dossier_de_volume_variable_propre_puis_base_puis_construction() {
    let (p, b) = (absolu("vq-essais-propre"), absolu("vq-essais-base"));
    let (tp, tb) = (texte(&p), texte(&b));
    let repli = Path::new(env!("CARGO_TARGET_TMPDIR"));
    let les_deux = [(PROPRE, tp.as_str()), (VARIABLE, tb.as_str())];
    assert_eq!(
        dossier_de_volume_avec(&env(&les_deux), PROPRE, repli),
        Ok(p.clone())
    );
    let base_seule = [(PROPRE, ""), (VARIABLE, tb.as_str())];
    assert_eq!(
        dossier_de_volume_avec(&env(&base_seule), PROPRE, repli),
        Ok(b.clone())
    );
    // Ni l'une ni l'autre : le dossier de construction, jamais le dossier temporaire du système.
    assert_eq!(
        dossier_de_volume_avec(&env(&[(VARIABLE, "")]), PROPRE, repli),
        Ok(repli.to_path_buf())
    );
    // Valeur relative, de la variable propre comme de la base : échec avec le nom fautif.
    let e = dossier_de_volume_avec(&env(&[(PROPRE, "rel")]), PROPRE, repli).unwrap_err();
    assert!(e.starts_with(PROPRE), "{e}");
    let e = dossier_de_volume_avec(&env(&[(VARIABLE, "rel")]), PROPRE, repli).unwrap_err();
    assert!(e.starts_with(VARIABLE), "{e}");
}

/// Côté fils de [`cablage_sur_l_environnement`] : rapporte ce que rendent les fonctions qui
/// lisent l'environnement réel. Ignoré quand on lance la suite.
#[test]
#[ignore = "lancé par cablage_sur_l_environnement, dans un processus fils"]
fn enfant_rapporte_les_dossiers() {
    println!("SUITE={}", dossier_de_suite("suite-essai").display());
    let repli = Path::new(env!("CARGO_TARGET_TMPDIR"));
    println!("VOLUME={}", dossier_de_volume(PROPRE, repli).display());
}

/// Lance [`enfant_rapporte_les_dossiers`] dans un processus fils, avec `posees` dans son
/// environnement et sans [`VARIABLE`] ni [`PROPRE`] sinon ; rend (SUITE, VOLUME).
fn enfant(posees: &[(&str, &Path)]) -> (PathBuf, PathBuf) {
    let mut c = Command::new(std::env::current_exe().expect("exécutable d'essai"));
    c.args([
        "--exact",
        "enfant_rapporte_les_dossiers",
        "--ignored",
        "--nocapture",
        "--test-threads",
        "1",
    ])
    .env_remove(VARIABLE)
    .env_remove(PROPRE);
    for (n, v) in posees {
        c.env(n, v);
    }
    let out = c.output().expect("processus fils");
    let sortie = String::from_utf8_lossy(&out.stdout).into_owned();
    assert!(
        out.status.success(),
        "{sortie}{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let ligne = |cle: &str| {
        PathBuf::from(
            sortie
                .lines()
                .find_map(|l| l.split_once(cle).map(|(_, v)| v))
                .unwrap_or_else(|| panic!("{cle} absent : {sortie}")),
        )
    };
    (ligne("SUITE="), ligne("VOLUME="))
}

#[test]
fn cablage_sur_l_environnement() {
    let racine = Efface(absolu(&format!("vq-essais-cablage-{}", std::process::id())));
    let base = racine.0.join("base");
    let propre = racine.0.join("propre");
    std::fs::create_dir_all(&base).unwrap();
    let repli = PathBuf::from(env!("CARGO_TARGET_TMPDIR"));
    let tmp = std::env::temp_dir();

    let (suite, volume) = enfant(&[(VARIABLE, &base)]);
    assert_eq!(suite, base.join("suite-essai"));
    assert!(suite.is_dir(), "sous-dossier de la suite créé");
    assert_eq!(volume, base);

    let (suite, volume) = enfant(&[(PROPRE, &propre)]);
    assert_eq!(suite, tmp);
    assert_eq!(volume, propre);

    let (suite, volume) = enfant(&[]);
    assert_eq!(suite, tmp);
    assert_eq!(volume, repli);
}
