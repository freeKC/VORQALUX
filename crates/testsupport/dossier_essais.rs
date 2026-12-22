//! Dossiers où écrivent certains essais (IND-I1-34, demande R14 du premier intégrateur). Ce
//! fichier est le seul endroit qui en décide. Il est inclus par `#[path]` dans le code d'essai de
//! chaque crate qui s'en sert, sans dépendance nouvelle entre crates ni crate d'essai.
//!
//! Qui le lit, exactement : les aides communes des essais de `vq-ffi` (`tests/common/mod.rs`,
//! `tests/fast_common/mod.rs`), deux essais de `vorqalux-rx` (`runtime/fast/mod.rs`,
//! `runtime/framedump.rs` ; module déclaré sous `#[cfg(test)]` dans `src/lib.rs`), et les trois
//! essais de volume ignorés par défaut (`crates/content/tests/large.rs`,
//! `crates/rx/tests/volume.rs`, `apps/cli/tests/t09_volume.rs`). Les autres essais du dépôt
//! écrivent où ils l'ont toujours fait (dossier de construction ou dossier temporaire du système).
//!
//! Règle commune à toutes les variables lues ici : une valeur vide vaut une variable absente ; une
//! valeur relative fait échouer l'essai avec un message (hors Windows, un chemin de la forme
//! `D:/…` est relatif, et l'essai écrirait sous son dossier courant, dans l'arbre source).
//!
//! - Dossiers temporaires d'une suite ([`dossier_de_suite`]) : avec `VQ_TEST_TMP`, son
//!   sous-dossier propre à la suite (créé s'il manque) ; sans elle, le dossier temporaire du
//!   système lui-même. Aucun sous-dossier fixe n'y est créé : sur une machine à plusieurs comptes,
//!   un dossier `/tmp/<nom>` créé par l'un serait fermé en écriture aux autres. Les dossiers des
//!   suites ont un nom unique avec un préfixe qui nomme la suite (`vqffi-…`, `vqdump-…`).
//! - Dossier d'un essai de volume ([`dossier_de_volume`]) : sa variable propre, sinon
//!   `VQ_TEST_TMP`, sinon le dossier de construction (`CARGO_TARGET_TMPDIR`), jamais le dossier
//!   temporaire du système (souvent en mémoire hors Windows, trop petit pour 1 Gio et plus).
//!
//! Sur le poste de développement, `tools/env.sh` pose `VQ_TEST_TMP=D:/dev/VORQALUX/work` : les
//! suites écrivent dans `D:/dev/VORQALUX/work/ffi-tests`, les essais de volume dans
//! `D:/dev/VORQALUX/work`, comme avant cette règle.
//!
//! Les fonctions `…_avec` reçoivent la lecture de l'environnement en paramètre : la règle s'essaie
//! avec des valeurs injectées, sans lire ni modifier l'environnement du processus
//! (`crates/content/tests/dossier_essais.rs`).

#![allow(dead_code)]

use std::ffi::OsString;
use std::path::{Path, PathBuf};

/// Variable d'environnement du dossier de base commun.
pub const VARIABLE: &str = "VQ_TEST_TMP";

/// Lecture d'une variable d'environnement : `std::env::var_os` en vrai, une table dans les essais.
pub type Lire<'a> = &'a dyn Fn(&str) -> Option<OsString>;

/// Valeur de la variable `nom` comme dossier : `None` si elle est absente ou vide, le chemin s'il
/// est absolu (séparateurs rendus homogènes), le message d'échec s'il est relatif.
pub fn valeur(lire: Lire, nom: &str) -> Result<Option<PathBuf>, String> {
    let Some(v) = lire(nom).filter(|v| !v.is_empty()) else {
        return Ok(None);
    };
    let p = PathBuf::from(v);
    if p.is_absolute() {
        Ok(Some(p.components().collect()))
    } else {
        Err(format!(
            "{nom}={} : chemin relatif refusé (l'essai écrirait sous son dossier courant, dans \
             l'arbre source) ; donner un chemin absolu, ou retirer la variable",
            p.display()
        ))
    }
}

/// Dossier où la suite `suite` crée ses dossiers temporaires : `VQ_TEST_TMP/suite` si la variable
/// est posée, sinon le dossier temporaire du système lui-même (aucun sous-dossier partagé).
pub fn dossier_de_suite_avec(lire: Lire, suite: &str) -> Result<PathBuf, String> {
    Ok(match valeur(lire, VARIABLE)? {
        Some(base) => base.join(suite),
        None => std::env::temp_dir(),
    })
}

/// Dossier d'un essai de volume : la variable `propre`, sinon `VQ_TEST_TMP`, sinon `repli` (le
/// `CARGO_TARGET_TMPDIR` de l'essai).
pub fn dossier_de_volume_avec(lire: Lire, propre: &str, repli: &Path) -> Result<PathBuf, String> {
    for nom in [propre, VARIABLE] {
        if let Some(p) = valeur(lire, nom)? {
            return Ok(p);
        }
    }
    Ok(repli.to_path_buf())
}

fn lire_env(nom: &str) -> Option<OsString> {
    std::env::var_os(nom)
}

/// [`dossier_de_suite_avec`] sur l'environnement du processus (lu, jamais modifié), dossier créé
/// s'il manque ; échec franc sinon.
pub fn dossier_de_suite(suite: &str) -> PathBuf {
    let d = dossier_de_suite_avec(&lire_env, suite).unwrap_or_else(|e| panic!("{e}"));
    std::fs::create_dir_all(&d).unwrap_or_else(|e| panic!("dossier d'essai {} : {e}", d.display()));
    d
}

/// [`dossier_de_volume_avec`] sur l'environnement du processus ; échec franc sur une valeur
/// relative.
pub fn dossier_de_volume(propre: &str, repli: &Path) -> PathBuf {
    dossier_de_volume_avec(&lire_env, propre, repli).unwrap_or_else(|e| panic!("{e}"))
}
