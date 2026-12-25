//! Textes du parcours simple (accueil, Envoyer, Recevoir, À propos), en langage courant : deux
//! actions, aucun terme technique, aucun choix à faire. Les réglages, le vocabulaire et les
//! mesures restent derrière « Détails » et derrière « Outils experts » (écran « À propos »).
//!
//! Les libellés communs avec l'application Android sont repris tels quels (même mot pour la même
//! action sur les deux plates-formes). Le contrôle [`forbidden_words`] (tests) vérifie qu'aucun
//! écran du parcours simple, dessiné hors écran, n'emploie un mot de la liste [`FORBIDDEN`].

use crate::folders::Family;

/// Texte propre au système : `windows` sous Windows (celui de la version publiée), sinon `other`,
/// qui ne nomme aucun réglage particulier.
pub const fn by_system(windows: &'static str, other: &'static str) -> &'static str {
    match crate::system::FAMILY {
        Family::Windows => windows,
        Family::MacOs | Family::Xdg => other,
    }
}

// Libellés communs avec l'application Android.
pub const SEND: &str = "Envoyer";
pub const RECEIVE: &str = "Recevoir";
pub const CHOOSE_FILE: &str = "Choisir un fichier";
pub const PREPARING: &str = "Préparation…";
pub const START: &str = "Démarrer";
pub const STOP: &str = "Arrêter";
pub const AIM: &str = "Visez l'écran qui émet";
pub const SEARCHING: &str = "Recherche de l'écran…";
pub const RECEIVING: &str = "Réception…";
pub const RECEIVED: &str = "Fichier reçu";
pub const FINISH: &str = "Terminer";
pub const CANCEL: &str = "Annuler";
pub const DETAILS: &str = "Détails";
pub const RETRY: &str = "Réessayer";
pub const ABOUT: &str = "À propos";
pub const EXPERT_TOOLS: &str = "Outils experts";
pub const SIGNAL_LOST: &str = "Signal perdu : visez l'écran qui émet";
pub const MOVE_CLOSER: &str = "Rapprochez-vous de l'écran";
pub const FLICKER_SOON: &str = "L'écran va scintiller";
pub const UNDERSTOOD: &str = "J'ai compris";
pub const ACCEPT_QUESTION: &str = "Recevoir ce fichier ?";
pub const REFUSE: &str = "Refuser";

// Accueil.
pub const TAGLINE: &str =
    "Envoyez un fichier par la lumière, d'un écran vers une caméra, sans réseau.";
pub const SEND_HINT: &str =
    "Affiche un fichier sur cet écran pour que la caméra d'un autre appareil le reçoive.";
pub const RECEIVE_HINT: &str = "Utilise la caméra de cet ordinateur pour recevoir un fichier \
     affiché sur un autre écran.";
pub const HOME_SENDING: &str = "Émission en cours : Échap l'arrête.";

// Envoyer.
pub const DROP_HINT: &str = "ou déposez-le dans cette fenêtre";
/// Suite de `crate::system::file_dialog_missing`, écran Envoyer.
pub const DROP_INSTEAD: &str = "Déposez plutôt le fichier dans cette fenêtre.";
pub const FLICKER_WARNING: &str = "Attention : pendant l'émission, tout l'écran clignote \
     rapidement. Ce scintillement peut être dangereux pour les personnes photosensibles (risque \
     de crise d'épilepsie). Ne fixez pas l'écran.";
pub const FLICKER_ONCE: &str = "Cet avertissement n'est montré qu'une fois sur cet ordinateur ; \
     vous pouvez le revoir dans « À propos ».";
pub const CLICK_TO_START: &str = "Cliquez dans cette fenêtre pour lancer l'émission.";
pub const COUNTDOWN_INTERRUPTED: &str =
    "Compte à rebours interrompu : cette fenêtre n'est plus au premier plan.";
pub const WHERE_FULL_SCREEN: &str =
    "L'émission occupera tout l'écran sur lequel se trouve cette fenêtre.";
pub const WHERE_WINDOW: &str =
    "L'émission s'affichera dans une fenêtre, sur l'écran où se trouve cette fenêtre.";
/// L'application n'a pas pu obtenir que l'écran reste allumé (`crate::system::screen_may_sleep`).
pub const SCREEN_MAY_SLEEP: &str =
    "L'écran peut s'éteindre pendant l'émission : avant de démarrer, \
     désactivez sa mise en veille dans les réglages du système.";
pub const SENDING: &str = "Émission en cours";
pub const INSTRUCTION: &str = "Présentez cet écran à la caméra de l'autre appareil. Laissez \
     tourner jusqu'à ce que l'autre appareil affiche « Fichier reçu ».";
pub const ESC_HINT: &str = "Échap arrête aussi.";
pub const SEND_STOPPED: &str = "Émission arrêtée";
pub const SEND_AGAIN: &str = "Envoyer à nouveau";
pub const NO_RECEIPT: &str = "Cet ordinateur ne peut pas savoir si le fichier est arrivé : \
     vérifiez sur l'autre appareil.";
pub const SEND_PROBLEM: &str = "L'émission s'est interrompue à cause d'un problème.";
pub const NO_SCREEN: &str = "Aucun écran trouvé. Branchez un écran, puis cliquez sur Réessayer.";
pub const SCREEN_HDR: &str = by_system(SCREEN_HDR_WINDOWS, SCREEN_HDR_OTHER);
const SCREEN_HDR_WINDOWS: &str =
    "Cet écran est réglé en HDR (haute plage dynamique) : les couleurs \
     affichées ne seraient pas exactes. Désactivez « Utiliser HDR » dans Paramètres > Système > \
     Écran, puis cliquez sur Réessayer.";
const SCREEN_HDR_OTHER: &str = "Cet écran est réglé en HDR (haute plage dynamique) : les couleurs \
     affichées ne seraient pas exactes. Désactivez le HDR dans les réglages d'affichage du système, \
     puis cliquez sur Réessayer.";
pub const SCREEN_UNKNOWN: &str = "Les caractéristiques de cet écran n'ont pas pu être lues. \
     Déplacez cette fenêtre sur un autre écran ou redémarrez l'ordinateur, puis cliquez sur \
     Réessayer.";
pub const SCREEN_TOO_SMALL: &str = "Cet écran est trop petit pour envoyer un fichier. Déplacez \
     cette fenêtre sur un écran plus grand, puis cliquez sur Réessayer.";
pub const PREP_FAILED: &str = "Ce fichier n'a pas pu être lu. Vérifiez qu'il existe toujours et \
     qu'aucune autre application ne le bloque, puis choisissez-le de nouveau.";
pub const START_FAILED: &str = "L'émission n'a pas pu démarrer. Cliquez sur Réessayer ; si le \
     problème continue, redémarrez l'application.";
pub const RECEIVING_ELSEWHERE: &str =
    "Une réception est en cours : arrêtez-la avant d'envoyer un fichier.";

// Recevoir.
pub const CAMERA: &str = "Caméra";
pub const OPENING_CAMERA: &str = "Ouverture de la caméra…";
pub const STOPPING: &str = "Arrêt en cours…";
pub const RECEIVE_STOPPED: &str = "Réception arrêtée";
pub const OPEN_FOLDER: &str = "Ouvrir le dossier";
pub const FOLDER_NOT_OPENED: &str = "Le dossier n'a pas pu être ouvert. Son emplacement est écrit \
     ci-dessus.";
pub const SAVED_IN: &str = "Enregistré dans";
pub const RECEIVED_FOLDER: &str = "Les fichiers reçus sont rangés dans";
/// Aucun dossier personnel connu (`crate::folders`) : rien n'est reçu, la caméra n'est pas ouverte.
pub const NO_FOLDER: &str =
    "Votre dossier personnel est inconnu sur cet ordinateur : le fichier reçu \
     n'aurait nulle part où être rangé. Reconnectez-vous à votre session puis rouvrez VORQALUX, ou \
     choisissez les dossiers vous-même dans les outils experts (« À propos »).";
/// Service de l'écran Recevoir absent de ce système (`crate::system::unavailable`).
pub const CAMERA_RECEPTION: &str = "Réception par la caméra";
pub const NO_CAMERA: &str = by_system(NO_CAMERA_WINDOWS, NO_CAMERA_OTHER);
const NO_CAMERA_WINDOWS: &str =
    "Aucune caméra trouvée : branchez une caméra ou autorisez l'accès à \
     la caméra dans les paramètres de confidentialité de Windows.";
const NO_CAMERA_OTHER: &str = "Aucune caméra trouvée : branchez une caméra ou autorisez l'accès à \
     la caméra dans les réglages du système.";
pub const CAMERA_FAILED: &str = by_system(CAMERA_FAILED_WINDOWS, CAMERA_FAILED_OTHER);
const CAMERA_FAILED_WINDOWS: &str = "La réception n'a pas pu démarrer : la caméra est peut-être \
     utilisée par une autre application, ou son accès est refusé dans les paramètres de \
     confidentialité de Windows.";
const CAMERA_FAILED_OTHER: &str = "La réception n'a pas pu démarrer : la caméra est peut-être \
     utilisée par une autre application, ou son accès est refusé dans les réglages du système.";
pub const CAMERA_LOST: &str = "La caméra s'est arrêtée pendant la réception.";
pub const BAD_FILE: &str = "Le fichier reconstitué ne correspond pas à l'original : ne \
     l'utilisez pas. Cliquez sur Réessayer.";
pub const SENDING_ELSEWHERE: &str =
    "Une émission est en cours sur cet ordinateur : arrêtez-la avant de recevoir.";
pub const RECEIVE_IDLE: &str = "Cliquez sur Démarrer pour ouvrir la caméra.";
pub const REFUSED_WAITING: &str = "Fichier refusé : en attente d'un autre fichier.";
pub const ACCEPT_FAILED: &str = "Ce fichier ne peut pas être reçu sur cet ordinateur : la place \
     libre est peut-être insuffisante.";
pub const TOO_BRIGHT: &str =
    "Image trop claire : éloignez l'écran d'une lampe ou baissez sa luminosité";
pub const TOO_DARK: &str = "Image trop sombre : augmentez la luminosité de l'écran qui émet";
pub const PREVIEW_PRIVATE: &str = "L'image de la caméra n'est ni enregistrée ni envoyée.";

// Texte ou lien reçu (ADR 0019) : libellés de l'application Android (`PlainText.kt`), « cet
// ordinateur » au lieu de « ce téléphone ». Pas de « Partager » sous Windows : la phrase du texte
// long ne cite que « Copier ». Aucun expéditeur nommé, aucun avis sur le site.
pub const TEXT_RECEIVED: &str = "Texte reçu";
pub const LINK_RECEIVED: &str = "Lien reçu";
pub const COPY: &str = "Copier";
pub const COPY_ADDRESS: &str = "Copier l'adresse";
pub const OPEN_LINK: &str = "Ouvrir le lien";
/// Remplace le libellé du bouton de copie après une copie faite. Pas de coche : les polices de
/// l'application n'ont pas U+2714, dessiné comme un carré vide (vu sur l'image de l'écran).
pub const COPIED: &str = "Copié";
pub const COPY_FAILED: &str = "La copie n'a pas pu se faire.";
pub const TEXT_LONG: &str =
    "Le texte est long : seul le début est affiché. « Copier » prend le texte entier.";
pub const LINK_SITE: &str = "Site";
pub const LINK_ADDRESS: &str = "Adresse complète";
pub const LINK_CHECK: &str = "Vérifiez l'adresse avant d'ouvrir le lien.";
// Windows ne dit pas toujours pourquoi (aucun navigateur, accès refusé, règle d'entreprise) : le
// message n'affirme que l'échec.
pub const LINK_OPEN_FAILED: &str = "Le lien n'a pas pu être ouvert.";
pub const LINK_REFUSED: &str = "Ce lien ne peut pas être ouvert.";

/// « Une copie est aussi enregistrée : « partage.txt ». » (texte ou lien reçu : le fichier
/// reste enregistré comme avant).
pub fn also_saved(name: &str) -> String {
    format!("Une copie est aussi enregistrée : « {name} ».")
}

// À propos.
pub const ABOUT_TEXT: &str = "VORQALUX transmet un fichier par la lumière : un écran l'affiche, \
     une caméra le filme. Aucun réseau n'est utilisé, et l'appareil qui envoie ne reçoit jamais \
     de réponse.";
pub const EXPERT_TEXT: &str = "Réglages de recherche, pour les essais en laboratoire. Ils restent \
     actifs jusqu'à la fermeture de l'application.";
pub const EXPERT_TOGGLE: &str = "Activer les outils experts";
pub const EXPERT_ACTIVE: &str = "Outils experts actifs";
pub const CONSENT_GIVEN: &str = "Avertissement de scintillement accepté sur cet ordinateur.";
pub const CONSENT_MISSING: &str = "Avertissement de scintillement pas encore accepté : il sera \
     montré avant la première émission.";
pub const CONSENT_REVOKE: &str = "Retirer mon accord";

/// Grand bouton du parcours simple.
pub fn big_button(text: &str) -> egui::Button<'static> {
    egui::Button::new(egui::RichText::new(text).size(18.0).strong())
        .min_size(egui::Vec2::new(170.0, 40.0))
}

/// « Détails » : le détail technique, replié par défaut (rien n'en est dessiné tant qu'il est
/// fermé).
pub fn details(ui: &mut egui::Ui, salt: &str, add: impl FnOnce(&mut egui::Ui)) {
    egui::CollapsingHeader::new(DETAILS)
        .id_salt(("details", salt))
        .show(ui, add);
}

/// Version affichée par l'écran « À propos ».
pub fn version_line() -> String {
    format!("Version {}", env!("CARGO_PKG_VERSION"))
}

/// Taille d'un fichier en langage courant (unités décimales, comme l'Explorateur et les
/// téléphones les montrent le plus souvent : « 1,9 Mo »).
pub fn file_size(bytes: u64) -> String {
    let b = bytes as f64;
    let (v, unit) = if bytes < 1000 {
        return format!("{bytes} octets");
    } else if b < 1e6 {
        (b / 1e3, "ko")
    } else if b < 1e9 {
        (b / 1e6, "Mo")
    } else {
        (b / 1e9, "Go")
    };
    format!("{v:.1} {unit}").replace('.', ",")
}

/// Durée en langage courant. `up` : arrondie vers le haut (minimum), sinon au plus proche.
/// Moins d'une minute : par pas de 5 s (au moins 5 s) ; ensuite en minutes, puis heures.
pub fn duration(seconds: f64, up: bool) -> String {
    let s = seconds.max(0.0);
    let round = |x: f64| if up { x.ceil() } else { x.round() };
    if s < 60.0 {
        let v = (round(s / 5.0) * 5.0).clamp(5.0, 60.0) as u64;
        if v < 60 {
            return format!("{v} s");
        }
    }
    let m = round(s / 60.0).max(1.0) as u64;
    if m < 60 {
        format!("{m} min")
    } else {
        format!("{} h {:02} min", m / 60, m % 60)
    }
}

/// « Environ 2 min restantes » (temps restant estimé à la réception).
pub fn remaining(seconds: f64) -> String {
    let d = duration(seconds, false);
    if d == "1 min" {
        "Environ 1 min restante".into()
    } else {
        format!("Environ {d} restantes")
    }
}

/// « Durée estimée : au moins 3 min » (minimum à l'émission : l'émetteur ne sait rien de la
/// réception).
pub fn estimate(seconds: f64) -> String {
    format!("Durée estimée : au moins {}", duration(seconds, true))
}

/// « Démarrage dans 3 s » (compte à rebours avant l'émission).
pub fn countdown(seconds_left: u64) -> String {
    format!("Démarrage dans {seconds_left} s")
}

/// Nom d'un fichier tel que l'utilisateur l'a choisi (dernier élément du chemin).
pub fn file_name(path: &std::path::Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.display().to_string())
}

/// Mots interdits dans le parcours simple (hors « Détails » et « Outils experts »), en
/// minuscules. Une occurrence compte si elle commence un mot et n'est suivie que d'une marque
/// de pluriel ou de féminin (« états », « programmes », « expérimentale ») ; « HDR » est admis
/// seulement accompagné de son explication (« haute plage dynamique »).
#[cfg(test)]
pub const FORBIDDEN: &[&str] = &[
    "ff1",
    "ff1-h",
    "p0",
    "profil",
    "trame",
    "module",
    "programme",
    "type",
    "code",
    "tenue",
    "état",
    "bloc",
    "symbole",
    "chunk",
    "manifeste",
    "sha-256",
    "pose",
    "gain",
    "fil",
    "journal",
    "journaux",
    "débit brut",
    "net",
    "pixel",
    "expérimental",
    "expérimentaux",
    "hz",
];

/// Terminaisons admises après un mot interdit (pluriel, féminin).
#[cfg(test)]
const SUFFIXES: &[&str] = &["", "s", "e", "es", "x"];

/// Mots interdits présents dans `text` (vide si le texte est en langage courant).
#[cfg(test)]
pub fn forbidden_words(text: &str) -> Vec<String> {
    let lower = text.to_lowercase();
    let mut found = Vec::new();
    for &w in FORBIDDEN {
        for (i, _) in lower.match_indices(w) {
            let starts_word = lower[..i]
                .chars()
                .next_back()
                .is_none_or(|c| !c.is_alphanumeric());
            let rest: String = lower[i + w.len()..]
                .chars()
                .take_while(|c| c.is_alphanumeric())
                .collect();
            if starts_word && SUFFIXES.contains(&rest.as_str()) {
                found.push(format!("{w} (« {} »)", excerpt(text, &lower, i)));
            }
        }
    }
    if text.contains("HDR") && !lower.contains("haute plage dynamique") {
        found.push("HDR sans explication".into());
    }
    found
}

/// Extrait autour d'une occurrence (pour le message d'échec des tests).
#[cfg(test)]
fn excerpt(text: &str, lower: &str, at: usize) -> String {
    if lower.len() != text.len() {
        return text.chars().take(80).collect();
    }
    let start = (0..=at.saturating_sub(30))
        .rev()
        .find(|&k| text.is_char_boundary(k))
        .unwrap_or(0);
    let end = (at + 30..=text.len())
        .find(|&k| text.is_char_boundary(k))
        .unwrap_or(text.len());
    text[start..end].to_string()
}

/// Textes d'une image de l'interface dessinée hors écran (formes de texte), un par ligne.
#[cfg(test)]
pub fn shapes_text(out: &egui::FullOutput) -> Vec<String> {
    out.shapes
        .iter()
        .filter_map(|c| match &c.shape {
            egui::Shape::Text(t) => Some(t.galley.text().to_string()),
            _ => None,
        })
        .collect()
}

/// Échoue si un texte de l'image contient un mot interdit.
#[cfg(test)]
pub fn assert_plain(texts: &[String], screen: &str) {
    let bad: Vec<String> = texts
        .iter()
        .flat_map(|t| {
            forbidden_words(t)
                .into_iter()
                .map(move |w| format!("{w} dans « {t} »"))
        })
        .collect();
    assert!(bad.is_empty(), "écran {screen} : {bad:#?}");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn forbidden_words_are_found_and_plain_words_pass() {
        for t in [
            "Profil rapide FF1-H",
            "programme c2:3x4",
            "tenue 6 : 20 états/s",
            "Écran 3200 × 2000 à 120 Hz",
            "SHA-256 relu",
            "Blocs décodés",
            "Pose manuelle",
            "8 fils de rendu",
            "Journal de la réception",
            "débit brut 418,9 Kio/s (NET 380,1)",
            "codes expérimentaux",
            "HDR actif",
            "pixels physiques",
            "P0",
            "type c8:0",
            "manifeste lu",
            "symboles",
            "chunks vérifiés",
            "gain",
            "trame vue",
            "module 20",
        ] {
            assert!(!forbidden_words(t).is_empty(), "{t}");
        }
        for t in [
            SEND,
            RECEIVE,
            "Déposez un fichier",
            "Le fichier filmé",
            "Ne fixez pas l'écran",
            SCREEN_HDR,
            NO_CAMERA,
            INSTRUCTION,
            FLICKER_WARNING,
            ABOUT_TEXT,
            EXPERT_TEXT,
            "Internet",
            "décoder",
            "bloquer",
        ] {
            assert!(
                forbidden_words(t).is_empty(),
                "{t} : {:?}",
                forbidden_words(t)
            );
        }
    }

    /// Textes constants de ce module (parcours simple et partie « Outils experts » de l'écran
    /// À propos).
    fn all_texts() -> Vec<String> {
        let all = [
            SEND,
            RECEIVE,
            CHOOSE_FILE,
            PREPARING,
            START,
            STOP,
            AIM,
            SEARCHING,
            RECEIVING,
            RECEIVED,
            FINISH,
            CANCEL,
            DETAILS,
            RETRY,
            ABOUT,
            EXPERT_TOOLS,
            SIGNAL_LOST,
            MOVE_CLOSER,
            FLICKER_SOON,
            UNDERSTOOD,
            ACCEPT_QUESTION,
            REFUSE,
            REFUSED_WAITING,
            ACCEPT_FAILED,
            TOO_BRIGHT,
            TOO_DARK,
            PREVIEW_PRIVATE,
            FLICKER_ONCE,
            CLICK_TO_START,
            COUNTDOWN_INTERRUPTED,
            CONSENT_GIVEN,
            CONSENT_MISSING,
            CONSENT_REVOKE,
            TAGLINE,
            SEND_HINT,
            RECEIVE_HINT,
            HOME_SENDING,
            DROP_HINT,
            DROP_INSTEAD,
            FLICKER_WARNING,
            WHERE_FULL_SCREEN,
            WHERE_WINDOW,
            SCREEN_MAY_SLEEP,
            SENDING,
            INSTRUCTION,
            ESC_HINT,
            SEND_STOPPED,
            SEND_AGAIN,
            NO_RECEIPT,
            SEND_PROBLEM,
            NO_SCREEN,
            SCREEN_HDR,
            SCREEN_UNKNOWN,
            SCREEN_TOO_SMALL,
            PREP_FAILED,
            START_FAILED,
            RECEIVING_ELSEWHERE,
            SCREEN_HDR_WINDOWS,
            SCREEN_HDR_OTHER,
            NO_CAMERA_WINDOWS,
            NO_CAMERA_OTHER,
            CAMERA_FAILED_WINDOWS,
            CAMERA_FAILED_OTHER,
            CAMERA,
            OPENING_CAMERA,
            STOPPING,
            RECEIVE_STOPPED,
            OPEN_FOLDER,
            FOLDER_NOT_OPENED,
            SAVED_IN,
            RECEIVED_FOLDER,
            NO_FOLDER,
            CAMERA_RECEPTION,
            NO_CAMERA,
            CAMERA_FAILED,
            CAMERA_LOST,
            BAD_FILE,
            SENDING_ELSEWHERE,
            RECEIVE_IDLE,
            TEXT_RECEIVED,
            LINK_RECEIVED,
            COPY,
            COPY_ADDRESS,
            OPEN_LINK,
            COPIED,
            COPY_FAILED,
            TEXT_LONG,
            LINK_SITE,
            LINK_ADDRESS,
            LINK_CHECK,
            LINK_OPEN_FAILED,
            LINK_REFUSED,
            ABOUT_TEXT,
            EXPERT_TEXT,
            EXPERT_TOGGLE,
            EXPERT_ACTIVE,
        ];
        all.iter().map(|s| s.to_string()).collect()
    }

    /// Tous les textes de ce module sont en langage courant.
    #[test]
    fn every_plain_text_is_plain() {
        let texts = all_texts();
        assert_plain(&texts, "textes du module plain");
        for t in &texts {
            assert!(!t.contains("  "), "espaces doubles : {t}");
        }
        assert!(version_line().starts_with("Version "));
    }

    /// Les conseils qui dépendent du système nomment les réglages de Windows sous Windows, comme la
    /// version publiée, et n'en parlent pas ailleurs.
    #[test]
    fn advice_names_the_settings_of_the_right_system() {
        for (shown, windows, other) in [
            (SCREEN_HDR, SCREEN_HDR_WINDOWS, SCREEN_HDR_OTHER),
            (NO_CAMERA, NO_CAMERA_WINDOWS, NO_CAMERA_OTHER),
            (CAMERA_FAILED, CAMERA_FAILED_WINDOWS, CAMERA_FAILED_OTHER),
        ] {
            let on_windows = crate::system::FAMILY == Family::Windows;
            assert_eq!(shown, if on_windows { windows } else { other });
            assert!(!other.contains("Windows") && !other.contains("Paramètres"));
        }
        assert!(SCREEN_HDR_WINDOWS.contains("« Utiliser HDR » dans Paramètres > Système > Écran"));
        for t in [NO_CAMERA_WINDOWS, CAMERA_FAILED_WINDOWS] {
            assert!(
                t.ends_with("dans les paramètres de confidentialité de Windows."),
                "{t}"
            );
        }
    }

    /// Application publiée (installateur 0.3.0) : plus de « Prototype de recherche. » à l'écran
    /// À propos depuis la 0.3.1 (IND-I2-24), ni ailleurs dans les textes de ce module. Les
    /// écrans dessinés sont contrôlés par `gui::tests::simple_path_screens_use_plain_words`.
    #[test]
    fn published_application_is_not_presented_as_a_prototype() {
        let mut texts = all_texts();
        texts.push(version_line());
        for t in &texts {
            assert!(!t.to_lowercase().contains("prototype"), "{t}");
        }
    }

    #[test]
    fn durations_in_plain_words() {
        assert_eq!(estimate(66.07), "Durée estimée : au moins 2 min");
        assert_eq!(estimate(438.3), "Durée estimée : au moins 8 min");
        assert_eq!(estimate(41.0), "Durée estimée : au moins 45 s");
        assert_eq!(estimate(1.0), "Durée estimée : au moins 5 s");
        assert_eq!(estimate(59.0), "Durée estimée : au moins 1 min");
        assert_eq!(estimate(3_700.0), "Durée estimée : au moins 1 h 02 min");
        assert_eq!(remaining(41.0), "Environ 40 s restantes");
        assert_eq!(remaining(130.0), "Environ 2 min restantes");
        assert_eq!(remaining(70.0), "Environ 1 min restante");
        assert_eq!(remaining(0.4), "Environ 5 s restantes");
        assert_eq!(countdown(3), "Démarrage dans 3 s");
        let texts: Vec<String> = [estimate(100.0), remaining(100.0), countdown(2)].into();
        assert_plain(&texts, "durées");
    }

    #[test]
    fn sizes_and_names_in_plain_words() {
        assert_eq!(file_size(512), "512 octets");
        assert_eq!(file_size(48 * 1024), "49,2 ko");
        assert_eq!(file_size(1_900_000), "1,9 Mo");
        assert_eq!(file_size(3_200_000_000), "3,2 Go");
        assert_eq!(
            file_name(std::path::Path::new("dossier/photo.jpg")),
            "photo.jpg"
        );
    }
}
