//! Dossiers de l'utilisateur employés par l'application, par famille de système : règles PURES (les
//! variables d'environnement et les fichiers sont fournis par l'appelant), essayées pour les trois
//! familles sur n'importe quel système. Rien n'est créé ici.
//!
//! | Famille | Fichiers reçus | Données de l'application |
//! |---|---|---|
//! | Windows | `%USERPROFILE%\Downloads\VORQALUX` | `%LOCALAPPDATA%\VORQALUX` |
//! | macOS | `~/Downloads/VORQALUX` | `~/Library/Application Support/VORQALUX` |
//! | XDG (Linux) | dossier Téléchargements de l'utilisateur, `VORQALUX` | `$XDG_DATA_HOME/vorqalux`, sinon `~/.local/share/vorqalux` |
//!
//! Les données sont l'accord à l'avertissement de scintillement ([`crate::consent`]) et, sous
//! `reception`, le magasin des réceptions interrompues et le bilan ([`crate::recv`]). Les chemins de
//! Windows sont ceux de la version publiée, que le programme de désinstallation connaît
//! (`installer/vorqalux.iss`) : ne pas les changer.
//!
//! Hors Windows, un dossier personnel inconnu ne mène JAMAIS au dossier temporaire du système : il est
//! partagé entre les utilisateurs et vidé au redémarrage (une réception interrompue y serait lisible
//! par d'autres et perdue). Norme XDG : aucun repli, le dossier est dit inconnu et l'écran Recevoir
//! refuse de commencer (IND-I2-44) ; le dossier courant dépend de la façon dont l'application a été
//! lancée. macOS : encore un dossier relatif au dossier courant.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use crate::system;

/// Famille de systèmes : règles de dossiers et textes de l'interface.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
// Une seule est construite par système hors des essais.
#[cfg_attr(not(test), allow(dead_code))]
pub enum Family {
    Windows,
    MacOs,
    /// Norme XDG des bureaux libres (Linux et autres Unix).
    Xdg,
}

impl Family {
    /// Nom du système en sujet ou en complément d'une phrase de l'interface.
    pub fn subject(self) -> &'static str {
        match self {
            Family::Windows => "Windows",
            Family::MacOs => "macOS",
            Family::Xdg => "le système",
        }
    }
}

/// Dossiers par défaut de l'application.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Folders {
    /// Où les fichiers reçus sont écrits ; `None` si aucun dossier de l'utilisateur n'est connu.
    pub received: Option<PathBuf>,
    /// Données de l'application ; `None` si aucun dossier de l'utilisateur n'est connu.
    pub data: Option<PathBuf>,
    /// Données de la réception (magasin, bilan) : `reception` sous [`Folders::data`], sinon un repli,
    /// ou `None` s'il n'y en a pas.
    pub reception: Option<PathBuf>,
}

/// Dossiers du système courant, d'après son environnement.
pub fn current() -> Folders {
    folders(
        system::FAMILY,
        &|k| std::env::var_os(k),
        &|p| std::fs::read_to_string(p).ok(),
        &std::env::temp_dir(),
    )
}

/// Dossiers de la famille `family` : `env` lit une variable d'environnement, `read` un fichier texte
/// (réglages XDG de l'utilisateur), `temp` est le dossier temporaire du système (repli de Windows
/// seulement, comme dans la version publiée).
fn folders(
    family: Family,
    env: &dyn Fn(&str) -> Option<OsString>,
    read: &dyn Fn(&Path) -> Option<String>,
    temp: &Path,
) -> Folders {
    // La norme XDG veut des chemins absolus et dit d'ignorer les autres ; même prudence pour HOME.
    // `has_root` et non `is_absolute` : la règle se prouve ainsi sur n'importe quel système.
    let rooted = |k: &str| env(k).map(PathBuf::from).filter(|p| p.has_root());
    let (downloads, data) = match family {
        Family::Windows => (
            env("USERPROFILE")
                .or_else(|| env("HOME"))
                .map(|h| PathBuf::from(h).join("Downloads")),
            env("LOCALAPPDATA").map(|d| PathBuf::from(d).join("VORQALUX")),
        ),
        Family::MacOs => {
            let home = rooted("HOME");
            (
                home.as_ref().map(|h| h.join("Downloads")),
                home.map(|h| h.join("Library/Application Support/VORQALUX")),
            )
        }
        Family::Xdg => {
            let home = rooted("HOME");
            let config = rooted("XDG_CONFIG_HOME").or(home.as_ref().map(|h| h.join(".config")));
            let chosen = config
                .zip(home.as_ref())
                .and_then(|(c, h)| xdg_download_dir(&read(&c.join("user-dirs.dirs"))?, h));
            (
                chosen.or(home.as_ref().map(|h| h.join("Downloads"))),
                rooted("XDG_DATA_HOME")
                    .or(home.map(|h| h.join(".local/share")))
                    .map(|d| d.join("vorqalux")),
            )
        }
    };
    let (received_fallback, reception_fallback) = match family {
        Family::Windows => (
            Some(PathBuf::from("VORQALUX-recus")),
            Some(temp.join("vorqalux-reception")),
        ),
        Family::MacOs => (
            Some(PathBuf::from("VORQALUX-recus")),
            Some(PathBuf::from("VORQALUX-reception")),
        ),
        Family::Xdg => (None, None),
    };
    let reception = data.as_ref().map(|d| d.join("reception"));
    let reception = reception.or(reception_fallback);
    Folders {
        received: downloads.map(|d| d.join("VORQALUX")).or(received_fallback),
        data,
        reception,
    }
}

/// Dossier `XDG_DOWNLOAD_DIR` du fichier `user-dirs.dirs` (`text`) : seules formes admises par ce
/// format, `"$HOME/…"` et `"/…"`, entre guillemets. `None` s'il est absent, d'une autre forme, ou
/// égal au dossier personnel (façon de dire « aucun »).
fn xdg_download_dir(text: &str, home: &Path) -> Option<PathBuf> {
    let value = text.lines().rev().find_map(|l| {
        l.trim()
            .strip_prefix("XDG_DOWNLOAD_DIR=")?
            .strip_prefix('"')?
            .strip_suffix('"')
    })?;
    // Un caractère précédé d'une barre oblique inverse vaut lui-même.
    let mut plain = String::new();
    let mut chars = value.chars();
    while let Some(c) = chars.next() {
        plain.push(if c == '\\' { chars.next()? } else { c });
    }
    let dir = match plain.strip_prefix("$HOME") {
        Some("") => return None,
        Some(rest) => home.join(rest.strip_prefix('/')?),
        None if plain.starts_with('/') => PathBuf::from(&plain),
        None => return None,
    };
    // Comparaison par composants : `$HOME/` est le dossier personnel lui-même.
    (dir != home).then_some(dir)
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEMP: &str = "/temporaire";

    /// Dossiers de `family` avec les variables `vars` et, s'il est donné, le fichier
    /// `user-dirs.dirs` (chemin attendu, contenu).
    fn of(family: Family, vars: &[(&str, &str)], dirs: Option<(&str, &str)>) -> Folders {
        folders(
            family,
            &|k| {
                vars.iter()
                    .find(|(n, _)| *n == k)
                    .map(|(_, v)| OsString::from(v))
            },
            &|p| {
                let (path, text) = dirs?;
                (p == Path::new(path)).then(|| text.to_string())
            },
            Path::new(TEMP),
        )
    }

    /// Chemins de la version publiée, au caractère près : l'accord, le magasin et les fichiers reçus
    /// d'une 0.3.2 installée sont retrouvés, et le programme de désinstallation les connaît. Les
    /// replis aussi sont ceux d'avant.
    #[test]
    fn windows_folders_are_those_of_the_published_version() {
        let vars = [
            ("USERPROFILE", "/Users/essai"),
            ("LOCALAPPDATA", "/Users/essai/AppData/Local"),
            ("HOME", "/autre"),
        ];
        let f = of(Family::Windows, &vars, None);
        let local = PathBuf::from("/Users/essai/AppData/Local");
        let received = PathBuf::from("/Users/essai")
            .join("Downloads")
            .join("VORQALUX");
        assert_eq!(f.received, Some(received));
        assert_eq!(f.data, Some(local.join("VORQALUX")));
        let reception = local.join("VORQALUX").join("reception");
        assert_eq!(f.reception, Some(reception));
        // Sans USERPROFILE : HOME ; sans LOCALAPPDATA : dossier temporaire, accord non gardé.
        let f = of(Family::Windows, &[("HOME", "/autre")], None);
        let received = Path::new("/autre").join("Downloads/VORQALUX");
        assert_eq!(f.received, Some(received));
        assert_eq!(f.data, None);
        let reception = Path::new(TEMP).join("vorqalux-reception");
        assert_eq!(f.reception, Some(reception));
        assert_eq!(
            of(Family::Windows, &[], None).received,
            Some(PathBuf::from("VORQALUX-recus"))
        );
    }

    /// Sous Windows, les dossiers réels sont ceux que la version publiée calculait.
    #[cfg(windows)]
    #[test]
    fn current_folders_match_the_published_computation() {
        let f = current();
        let home = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME"));
        if let Some(h) = home {
            assert_eq!(
                f.received,
                Some(PathBuf::from(h).join("Downloads").join("VORQALUX"))
            );
        }
        if let Some(d) = std::env::var_os("LOCALAPPDATA") {
            let d = PathBuf::from(d).join("VORQALUX");
            assert_eq!(f.reception, Some(d.join("reception")));
            assert_eq!(f.data, Some(d));
        }
    }

    #[test]
    fn macos_folders() {
        let f = of(Family::MacOs, &[("HOME", "/Users/essai")], None);
        let received = Path::new("/Users/essai/Downloads/VORQALUX");
        assert_eq!(f.received.as_deref(), Some(received));
        let data = Path::new("/Users/essai/Library/Application Support/VORQALUX");
        assert_eq!(f.data.as_deref(), Some(data));
        assert_eq!(f.reception, Some(data.join("reception")));
        // Sans dossier personnel : repli inchangé, relatif au dossier courant.
        let f = of(Family::MacOs, &[], None);
        assert_eq!(f.received, Some(PathBuf::from("VORQALUX-recus")));
        assert_eq!(f.reception, Some(PathBuf::from("VORQALUX-reception")));
    }

    #[test]
    fn xdg_folders_follow_the_user_settings() {
        let home = ("HOME", "/home/essai");
        // Aucun réglage : valeurs par défaut de la norme.
        let f = of(Family::Xdg, &[home], None);
        let received = Path::new("/home/essai/Downloads/VORQALUX");
        assert_eq!(f.received.as_deref(), Some(received));
        assert_eq!(
            f.data.as_deref(),
            Some(Path::new("/home/essai/.local/share/vorqalux"))
        );
        // Dossier Téléchargements d'un bureau en français ; données déplacées.
        let dirs = "# commentaire\nXDG_DESKTOP_DIR=\"$HOME/Bureau\"\n\
                    XDG_DOWNLOAD_DIR=\"$HOME/Téléchargements\"\n";
        let f = of(
            Family::Xdg,
            &[home, ("XDG_DATA_HOME", "/donnees")],
            Some(("/home/essai/.config/user-dirs.dirs", dirs)),
        );
        assert_eq!(
            f.received.as_deref(),
            Some(Path::new("/home/essai/Téléchargements/VORQALUX"))
        );
        let reception = Path::new("/donnees/vorqalux/reception");
        assert_eq!(f.reception.as_deref(), Some(reception));
        // Réglages lus là où l'utilisateur les a mis ; variable relative ignorée.
        let f = of(
            Family::Xdg,
            &[
                home,
                ("XDG_CONFIG_HOME", "/reglages"),
                ("XDG_DATA_HOME", "relatif"),
            ],
            Some((
                "/reglages/user-dirs.dirs",
                "XDG_DOWNLOAD_DIR=\"/disque/recus\"",
            )),
        );
        let received = Path::new("/disque/recus/VORQALUX");
        assert_eq!(f.received.as_deref(), Some(received));
        assert_eq!(
            f.data.as_deref(),
            Some(Path::new("/home/essai/.local/share/vorqalux"))
        );
    }

    #[test]
    fn xdg_download_dir_reads_only_the_documented_forms() {
        let home = Path::new("/home/essai");
        let of = |v: &str| xdg_download_dir(&format!("XDG_DOWNLOAD_DIR={v}\n"), home);
        assert_eq!(of("\"$HOME/a b\""), Some(home.join("a b")));
        assert_eq!(of("\"$HOME/a\\\"b\""), Some(home.join("a\"b")));
        assert_eq!(of("\"/x/y\""), Some(PathBuf::from("/x/y")));
        for none in [
            "\"$HOME\"",
            "\"$HOME/\"",
            "\"$HOMER/x\"",
            "\"relatif\"",
            "$HOME/x",
            "\"$HOME/x",
            "\"\"",
            "",
        ] {
            assert_eq!(of(none), None, "{none}");
        }
        assert_eq!(xdg_download_dir("# XDG_DOWNLOAD_DIR=\"/x\"\n", home), None);
    }

    /// Défaut corrigé : hors Windows, les réceptions interrompues allaient dans le dossier
    /// temporaire du système. Jamais, même quand rien n'est connu de l'utilisateur.
    #[test]
    fn outside_windows_nothing_goes_to_the_temporary_folder() {
        let cases: [&[(&str, &str)]; 4] = [
            &[],
            &[("HOME", "/home/essai")],
            &[("HOME", "")],
            &[("HOME", "relatif"), ("LOCALAPPDATA", "/x")],
        ];
        for family in [Family::MacOs, Family::Xdg] {
            for vars in cases {
                let f = of(family, vars, None);
                for p in [&f.received, &f.data, &f.reception] {
                    assert!(
                        p.as_ref()
                            .is_none_or(|p| !p.starts_with(TEMP) && !p.as_os_str().is_empty()),
                        "{family:?} {vars:?} : {f:?}"
                    );
                }
            }
        }
    }

    /// Norme XDG, dossier personnel inconnu : dit inconnu, jamais un dossier relatif au dossier courant.
    #[test]
    fn an_unknown_home_is_said_and_never_replaced_under_xdg() {
        for vars in [&[][..], &[("HOME", "")], &[("HOME", "relatif")]] {
            let f = of(Family::Xdg, vars, None);
            assert_eq!((f.received, f.data, f.reception), (None, None, None));
        }
        // Données seules connues : les fichiers reçus n'ont toujours pas de place.
        let f = of(Family::Xdg, &[("XDG_DATA_HOME", "/donnees")], None);
        assert_eq!(f.received, None);
        let reception = Path::new("/donnees/vorqalux/reception");
        assert_eq!(f.reception.as_deref(), Some(reception));
    }
}
