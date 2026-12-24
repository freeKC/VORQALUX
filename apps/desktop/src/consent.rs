//! Accord donné à l'avertissement de scintillement du parcours simple.
//!
//! Décision du propriétaire du 2026-12-13 (« zéro appui » avant l'émission, comme sous Android) :
//! l'avertissement est montré et validé (« J'ai compris ») UNE SEULE FOIS par poste, à la première
//! émission ; ensuite l'émission démarre après un court compte à rebours. L'accord est mémorisé
//! par un petit fichier texte dans le dossier de données local de l'utilisateur
//! (`%LOCALAPPDATA%\VORQALUX` sous Windows ; [`crate::folders`]), jamais dans le registre, sans
//! aucun réseau, et peut être revu et retiré dans « À propos ». Les outils experts gardent leur case à cocher à chaque émission.

use std::path::PathBuf;

/// Nom du fichier de l'accord, dans le dossier de données local.
pub const FILE_NAME: &str = "accord-scintillement.txt";

/// Contenu écrit (lisible par l'utilisateur ; seule sa présence compte).
const CONTENT: &str = "Avertissement de scintillement de VORQALUX accepté sur cet ordinateur \
(parcours simple). Supprimer ce fichier, ou « À propos > Retirer mon accord », le fera montrer de \
nouveau avant la prochaine émission.\n";

/// Accord mémorisé (ou seulement pour la session si aucun dossier de données n'est connu).
#[derive(Debug, Clone)]
pub struct Consent {
    path: Option<PathBuf>,
    accepted: bool,
}

impl Consent {
    /// Emplacement par défaut : [`FILE_NAME`] dans les données de l'application
    /// (`%LOCALAPPDATA%\VORQALUX\accord-scintillement.txt` sous Windows).
    pub fn default_path() -> Option<PathBuf> {
        crate::folders::current().data.map(|d| d.join(FILE_NAME))
    }

    /// Lit l'accord à `path` (présence du fichier).
    pub fn load(path: Option<PathBuf>) -> Consent {
        let accepted = path.as_ref().is_some_and(|p| p.is_file());
        Consent { path, accepted }
    }

    pub fn accepted(&self) -> bool {
        self.accepted
    }

    /// Accord donné : valable aussitôt ; mémorisé si le fichier peut être écrit.
    pub fn accept(&mut self) -> Result<(), String> {
        self.accepted = true;
        let Some(p) = &self.path else {
            return Err("dossier de données local inconnu : accord gardé pour la session".into());
        };
        if let Some(dir) = p.parent() {
            std::fs::create_dir_all(dir).map_err(|e| format!("{} : {e}", dir.display()))?;
        }
        std::fs::write(p, CONTENT).map_err(|e| format!("{} : {e}", p.display()))
    }

    /// Accord retiré : l'avertissement sera montré avant la prochaine émission.
    pub fn revoke(&mut self) -> Result<(), String> {
        self.accepted = false;
        match &self.path {
            Some(p) if p.exists() => {
                std::fs::remove_file(p).map_err(|e| format!("{} : {e}", p.display()))
            }
            _ => Ok(()),
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// Dossier de travail sous le répertoire cible (jamais le dossier de données réel).
    pub(crate) struct TmpDir(pub PathBuf);

    impl Drop for TmpDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    pub(crate) fn tmp(name: &str) -> TmpDir {
        let d = std::env::current_exe()
            .unwrap()
            .parent()
            .unwrap()
            .join(format!("vq-accord-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        TmpDir(d)
    }

    /// Première fois : pas d'accord ; accepté : mémorisé et relu ; retiré : effacé.
    #[test]
    fn consent_is_remembered_then_revoked() {
        let d = tmp("cycle");
        let path = d.0.join("VORQALUX").join(FILE_NAME);
        let mut c = Consent::load(Some(path.clone()));
        assert!(!c.accepted());
        c.accept().unwrap();
        assert!(c.accepted() && path.is_file());
        assert!(
            Consent::load(Some(path.clone())).accepted(),
            "relu au lancement suivant"
        );
        c.revoke().unwrap();
        assert!(!c.accepted() && !path.exists());
        assert!(!Consent::load(Some(path.clone())).accepted());
        c.revoke().unwrap();
        // Sans dossier de données : accord pour la session seulement.
        let mut s = Consent::load(None);
        assert!(s.accept().is_err());
        assert!(s.accepted());
    }
}
