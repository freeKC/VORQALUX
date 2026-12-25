//! Texte ou lien reçu (ADR 0019, `IND-I2-20`) : écran de fin « Texte reçu » / « Lien reçu » du
//! parcours simple de l'écran Recevoir.
//!
//! * Reconnaissance : à la fin de la réception, dans le fil de réception, par la règle unique
//!   du cœur ([`vorqalux_rx::delivered::classify_delivered`]) et seulement pour un fichier reçu
//!   CONFORME (SHA-256 relu égal au manifeste, et au SHA-256 attendu s'il est donné) : le fichier
//!   livré est relu en entier (au plus [`READ_MAX`] octets), le SHA-256 de CES OCTETS, en mémoire,
//!   est comparé au manifeste, puis ces mêmes octets sont passés au cœur avec le nom assaini du
//!   manifeste ([`of_outcome`]) : le fichier n'est ouvert qu'une fois, et ce qui est montré est ce
//!   dont l'empreinte a été contrôlée, sur tout système. Sous Windows, aucune autre application ne
//!   peut de plus l'ouvrir en écriture, le supprimer ni le renommer pendant ce temps. Aucune
//!   seconde implémentation de la règle ici : l'application n'ajoute que
//!   des règles d'ÉCRAN, les mêmes que l'application Android (texte vide ou blanc montré comme un
//!   fichier : [`is_blank_text`] ; au plus [`DISPLAY_MAX`] caractères du rendu montrés :
//!   [`shown`]).
//! * Rien sans geste : les effets du système (presse-papiers, navigateur) sont injectés
//!   ([`Gestures`]) et appelés seulement par [`perform`], lui-même appelé seulement quand un
//!   bouton de [`body`] vient d'être cliqué. « Ouvrir le lien » rappelle le cœur DANS le geste
//!   ([`recheck`]) et ne passe au système que l'adresse qu'il rend ([`CheckedUrl`], qui ne se
//!   construit pas autrement), si elle est identique à l'adresse montrée et son hôte à l'hôte
//!   montré (en minuscules des deux côtés, par la fonction du cœur [`display_host`]). Un clic, ou
//!   un appui sur Entrée ou Espace quand le bouton a le focus, vaut un geste ; une touche
//!   maintenue ne compte qu'une fois, un même bouton n'agit pas deux fois en moins de
//!   [`MIN_GAP_S`], et les boutons sont inactifs pendant [`ARM_DELAY_S`] à l'apparition de
//!   l'écran ([`EndScreen`]). Le navigateur est lancé par `ShellExecuteW` (verbe `open`,
//!   l'adresse seule, aucun paramètre, aucun interpréteur de commandes :
//!   [`crate::system::open_web_address`]). Linux et macOS : outil d'ouverture du système, l'adresse
//!   seule, sans interpréteur de commandes non plus.
//! * Le fichier `.txt` reste enregistré comme avant, au même endroit (ADR 0019, Q2) ; un
//!   contenu « fichier » garde l'écran de fin habituel, inchangé.
//! * Aucun expéditeur n'est nommé (n'importe quel écran visé par la caméra peut être la
//!   source) ; aucun avis n'est donné sur le site ; aucun aperçu, aucune requête réseau.

use std::path::Path;
use std::time::Duration;

use egui::RichText;
use vorqalux_rx::delivered::{
    classify_delivered, display_host, display_text, parse_link, Delivered, DISPLAY_KEPT_FORMAT,
    MAX_TEXT_BYTES,
};
use vq_webcam_rx::rx::RunOutcome;

use crate::brand;
use crate::plain::{self, big_button};

/// Octets du fichier livré relus au plus : 64 Kio + 1. Ce n'est pas la règle (le cœur décide
/// seul, et répond « fichier » au-delà de sa borne) ; un fichier plus grand n'est pas relu et
/// reste un fichier, comme le cœur le dirait.
pub const READ_MAX: u64 = MAX_TEXT_BYTES as u64 + 1;

/// Règle d'écran (ADR 0019, réalisation Android, reprise ici) : au plus 8 192 caractères
/// (comptés en unités UTF-16, comme sous Android, sans couper un caractère) du rendu du cœur
/// sont MONTRÉS ; « Copier » prend toujours le texte reçu entier.
pub const DISPLAY_MAX: usize = 8_192;

/// Délai (secondes) après l'apparition de l'écran pendant lequel ses boutons d'action sont
/// inactifs : un clic destiné à l'écran précédent (« Recevoir », cliqué deux fois) ne copie ni
/// n'ouvre rien.
pub const ARM_DELAY_S: f64 = 0.5;

/// Écart minimal (secondes) entre la fin d'un geste et le geste suivant sur un même bouton : un
/// double clic ou deux appuis rapprochés n'ouvrent pas deux onglets, même si le système met
/// longtemps à prendre l'adresse (navigateur fermé).
pub const MIN_GAP_S: f64 = 1.0;

/// Durée (secondes) pendant laquelle un bouton de copie dit « Copié », comptée depuis la fin du
/// geste (constat de la séance du 2026-12-22 : une ligne sous le bouton n'avait pas été vue).
pub const COPIED_S: f64 = 2.0;

/// Ce que l'écran de fin montre pour un fichier reçu et vérifié.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Content {
    /// Écran de fin habituel (fichier ordinaire, texte vide ou blanc, ou rien de reconnu).
    #[default]
    File,
    /// « Texte reçu ».
    Text {
        /// Texte reçu tel quel (marque d'ordre des octets retirée par le cœur) : c'est lui que
        /// « Copier » prend.
        text: String,
        /// Partie montrée du rendu du cœur ([`display_text`]), bornée par [`shown`].
        shown: String,
        /// Vrai si le rendu a été coupé.
        cut: bool,
    },
    /// « Lien reçu » : adresse et hôte tels que le cœur les rend.
    Link { url: String, host: String },
}

impl Content {
    /// Contenu montré pour une réponse du cœur (règles d'écran seulement).
    pub fn from_core(d: Delivered) -> Content {
        match d {
            Delivered::Text { text } if !is_blank_text(&text) => {
                let (shown, cut) = shown(&display_text(&text), DISPLAY_MAX);
                Content::Text { text, shown, cut }
            }
            Delivered::Link(l) => Content::Link {
                url: l.url,
                host: l.host,
            },
            _ => Content::File,
        }
    }

    /// Écran de fin habituel.
    pub fn is_file(&self) -> bool {
        matches!(self, Content::File)
    }
}

/// Contenu d'une réception terminée : texte ou lien SEULEMENT pour un fichier livré conforme
/// (`manifest_ok`, et `expected_ok` jamais faux), relu et revérifié ([`of_verified_file`]) ;
/// sinon [`Content::File`], sans rien lire.
pub fn of_outcome(o: &RunOutcome) -> Content {
    match &o.file {
        Some(f) if f.manifest_ok && f.expected_ok != Some(false) => {
            of_verified_file(&f.safe_name, &f.path, f.size, &f.manifest_sha256)
        }
        _ => Content::File,
    }
}

/// Relit le fichier livré `path` (nom assaini `name`, `size` octets annoncés) et le passe au
/// cœur si ses octets ont exactement le SHA-256 `manifest_sha256` ; sinon [`Content::File`].
/// Sous Windows, le fichier est tenu ouvert sans partage en écriture ni en suppression (donc ni
/// renommé ni remplacé) pendant la lecture et le calcul : si une autre application l'a déjà ouvert
/// en écriture, l'ouverture échoue et c'est un fichier.
pub fn of_verified_file(name: &str, path: &Path, size: u64, manifest_sha256: &str) -> Content {
    of_verified_file_with(name, path, size, manifest_sha256, || ())
}

/// [`of_verified_file`] ; `between` est appelée entre la lecture des octets et le calcul de leur
/// SHA-256 (essais : tentative de remplacer le fichier à ce moment).
fn of_verified_file_with(
    name: &str,
    path: &Path,
    size: u64,
    manifest_sha256: &str,
    between: impl FnOnce(),
) -> Content {
    if size > READ_MAX {
        return Content::File;
    }
    match read_verified(path, size, manifest_sha256, between) {
        Some(bytes) => Content::from_core(classify_delivered(name, &bytes)),
        None => Content::File,
    }
}

/// Octets de `path` dont le SHA-256 est `manifest_sha256`. L'empreinte est calculée sur les octets
/// LUS, jamais sur une seconde ouverture du chemin : le chemin peut désigner un autre fichier d'un
/// instant à l'autre (fichier remplacé, là où rien ne l'empêche ; dossier du chemin qui est un lien
/// ou une jonction, redirigé, même sous Windows). `file` vit jusqu'au retour : sous Windows, le
/// fichier reste inchangé pendant ce temps.
fn read_verified(
    path: &Path,
    size: u64,
    manifest_sha256: &str,
    between: impl FnOnce(),
) -> Option<Vec<u8>> {
    use std::io::Read;
    let file = crate::system::open_without_writers(path).ok()?;
    let mut bytes = Vec::with_capacity(size as usize);
    (&file).take(READ_MAX).read_to_end(&mut bytes).ok()?;
    if bytes.len() as u64 != size {
        return None;
    }
    between();
    (sha256_hex(&bytes) == manifest_sha256).then_some(bytes)
}

/// SHA-256 de `bytes`, en hexadécimal minuscule comme dans le manifeste lu par la façade.
fn sha256_hex(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// Règle d'écran (ADR 0019, réalisation Android, pour tous les écrans) : un texte vide, ou fait
/// seulement de blancs (catégories Unicode Zs, Zl et Zp, U+0009 à U+000D, U+001C à U+001F) et
/// des trois caractères de format que le rendu garde (U+200C, U+200D, U+00AD), n'a rien à
/// montrer : il est présenté comme un fichier ordinaire. (`char::is_whitespace` de Rust est
/// exactement Zs, Zl, Zp, U+0009 à U+000D et U+0085 ; U+0085 en est retiré pour suivre la règle
/// et l'application Android.)
pub fn is_blank_text(text: &str) -> bool {
    text.chars().all(|c| {
        (c.is_whitespace() && c != '\u{85}')
            || ('\u{1C}'..='\u{1F}').contains(&c)
            || DISPLAY_KEPT_FORMAT.contains(&c)
    })
}

/// Partie MONTRÉE d'un rendu `display` : au plus `max` unités UTF-16, sans couper un
/// caractère ; second membre vrai si le texte a été coupé.
pub fn shown(display: &str, max: usize) -> (String, bool) {
    let mut units = 0usize;
    for (i, c) in display.char_indices() {
        units += c.len_utf16();
        if units > max {
            return (display[..i].to_string(), true);
        }
    }
    (display.to_string(), false)
}

/// Adresse que le cœur vient de revalider : seule forme acceptée par [`Gestures::open`]. Ne se
/// construit que par [`recheck`].
#[derive(Debug, PartialEq, Eq)]
pub struct CheckedUrl(String);

impl CheckedUrl {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Garde du geste « Ouvrir le lien », appelée DANS le geste : l'adresse montrée `url` repasse
/// par la règle du cœur ([`parse_link`]) ; elle n'est rendue que si le cœur y voit un lien, si
/// l'adresse qu'il rend est identique, à l'octet, à l'adresse montrée, et son hôte à l'hôte
/// montré `host`, tous deux en minuscules par la même fonction du cœur ([`display_host`], que
/// [`parse_link`] applique déjà au sien).
pub fn recheck(url: &str, host: &str) -> Option<CheckedUrl> {
    let l = parse_link(url)?;
    (l.url == url && l.host == display_host(host)).then_some(CheckedUrl(l.url))
}

/// Effets du système de l'écran de fin d'un texte ou d'un lien ([`SystemGestures`] dans
/// l'application, un espion dans les essais) : jamais appelés hors de [`perform`].
pub trait Gestures: Send {
    /// Met `text` dans le presse-papiers ; `Err`, avec la cause, si le système refuse.
    fn copy(&mut self, text: &str) -> Result<(), String>;
    /// Ouvre l'adresse revalidée dans le navigateur ; `Err`, avec la cause, si le système ne la prend
    /// pas.
    fn open(&mut self, url: &CheckedUrl) -> Result<(), String>;
}

/// Effets réels : presse-papiers (sous Windows, propriétaire : la fenêtre de l'application) et
/// navigateur par défaut ([`crate::system`]).
#[derive(Debug, Default)]
pub struct SystemGestures {
    /// Fenêtre de l'application ([`crate::system::window_id`] : `HWND` sous Windows), si elle est
    /// connue.
    pub window: Option<isize>,
}

/// Dans une construction d'essai, les effets réels sont remplacés par une panique : aucun essai
/// (ni aucune mutation essayée) ne peut ouvrir un navigateur ni écrire dans le presse-papiers du
/// poste ; un appel imprévu fait échouer l'essai.
impl Gestures for SystemGestures {
    fn copy(&mut self, text: &str) -> Result<(), String> {
        #[cfg(test)]
        {
            let _ = (self.window, text);
            panic!("essai : presse-papiers réel appelé");
        }
        #[cfg(not(test))]
        crate::system::set_clipboard_text(self.window, text)
    }

    fn open(&mut self, url: &CheckedUrl) -> Result<(), String> {
        #[cfg(test)]
        {
            let _ = url;
            panic!("essai : navigateur réel appelé");
        }
        #[cfg(not(test))]
        crate::system::open_web_address(url.as_str())
    }
}

/// Bouton de l'écran de fin d'un texte ou d'un lien.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    CopyText,
    OpenLink,
    CopyLink,
}

impl Action {
    pub fn label(self) -> &'static str {
        match self {
            Action::CopyText => plain::COPY,
            Action::OpenLink => plain::OPEN_LINK,
            Action::CopyLink => plain::COPY_ADDRESS,
        }
    }

    /// Bouton principal (grand) ou secondaire.
    pub fn primary(self) -> bool {
        matches!(self, Action::CopyText | Action::OpenLink)
    }
}

/// Boutons montrés, dans l'ordre ; aucun pour un fichier.
pub fn actions(c: &Content) -> &'static [Action] {
    match c {
        Content::Text { .. } => &[Action::CopyText],
        Content::Link { .. } => &[Action::OpenLink, Action::CopyLink],
        Content::File => &[],
    }
}

/// Suite d'un geste : copie faite, ou message à montrer.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Tap {
    pub copied: bool,
    pub problem: Option<&'static str>,
    /// Cause du message, là où l'écran la montre ([`crate::system::shown_cause`]).
    pub cause: Option<String>,
}

impl Tap {
    fn failed(problem: &'static str, cause: &str) -> Tap {
        Tap {
            copied: false,
            problem: Some(problem),
            cause: crate::system::shown_cause(cause).map(String::from),
        }
    }
}

fn copy_result(r: Result<(), String>) -> Tap {
    match r {
        Ok(()) => Tap {
            copied: true,
            ..Tap::default()
        },
        Err(e) => Tap::failed(plain::COPY_FAILED, &e),
    }
}

/// Le geste `a` sur `c` : au plus un appel à `g`, avec le texte reçu tel quel, l'adresse du
/// cœur, ou l'adresse revalidée par [`recheck`]. À n'appeler que dans le gestionnaire d'un
/// bouton qui vient d'être cliqué.
pub fn perform(a: Action, c: &Content, g: &mut dyn Gestures) -> Tap {
    match (a, c) {
        (Action::CopyText, Content::Text { text, .. }) => copy_result(g.copy(text)),
        (Action::CopyLink, Content::Link { url, .. }) => copy_result(g.copy(url)),
        (Action::OpenLink, Content::Link { url, host }) => match recheck(url, host) {
            None => Tap {
                problem: Some(plain::LINK_REFUSED),
                ..Tap::default()
            },
            Some(u) => match g.open(&u) {
                Ok(()) => Tap::default(),
                Err(e) => Tap::failed(plain::LINK_OPEN_FAILED, &e),
            },
        },
        _ => Tap::default(),
    }
}

/// État de l'écran de fin d'un texte ou d'un lien, d'une image à l'autre. L'horloge est celle
/// d'egui (`RawInput::time`), donnée par la fenêtre dans l'application et par l'essai ailleurs.
#[derive(Clone, Debug, Default)]
pub struct EndScreen {
    /// Bouton de la dernière copie faite : il dit « Copié » pendant [`COPIED_S`]. Seule une autre
    /// copie le change : ouvrir le lien juste après n'efface pas la confirmation.
    copied: Option<Action>,
    /// Message d'échec du dernier geste, gardé jusqu'au geste suivant.
    problem: Option<&'static str>,
    /// Cause de ce message, là où l'écran la montre.
    cause: Option<String>,
    /// Numéro du dernier passage egui où l'écran a été dessiné.
    drawn: Option<u64>,
    /// Heure du dernier dessin de l'écran (secondes).
    now: f64,
    /// Instant de l'apparition de l'écran (secondes).
    shown_at: f64,
    /// Instant de la fin du dernier geste accepté, par bouton (secondes) ; tant que `acting` est
    /// posé, instant de l'image du geste.
    accepted: [Option<f64>; 3],
    /// Instant de l'image d'un geste dont la fin n'est pas encore connue. L'horloge est celle du
    /// début de l'image et l'appel au système bloque le dessin : la fin du geste se lit à la
    /// première image de cet écran d'après (jamais trop tôt).
    acting: Option<f64>,
}

impl EndScreen {
    /// Oublie la suite du dernier geste (nouvelle réception, « Terminer »).
    pub fn forget(&mut self) {
        self.copied = None;
        self.problem = None;
        self.cause = None;
    }

    /// Retient la suite `t` du geste `a`.
    fn follow(&mut self, a: Action, t: Tap) {
        if t.copied {
            self.copied = Some(a);
        } else if self.copied == Some(a) {
            self.copied = None;
        }
        (self.problem, self.cause) = (t.problem, t.cause);
    }

    /// Secondes pendant lesquelles le bouton de `a` dit encore « Copié » ; `None` : son libellé.
    /// La durée part de la fin du geste, lue à l'image d'après (voir `acting`) : un
    /// presse-papiers lent ne la raccourcit pas.
    fn copied_left(&self, a: Action, now: f64) -> Option<f64> {
        let end = self.accepted[a as usize].filter(|_| self.copied == Some(a))?;
        Some(end + COPIED_S - now).filter(|&left| left > 0.0)
    }

    /// À appeler une fois par dessin de l'écran : vrai si les boutons d'action sont actifs,
    /// c'est-à-dire si l'écran est montré sans interruption depuis [`ARM_DELAY_S`]. Sinon,
    /// demande une nouvelle image à la fin du délai. L'écran « apparaît » quand il n'était pas
    /// dessiné au passage précédent.
    fn armed(&mut self, ctx: &egui::Context) -> bool {
        let (pass, now) = (ctx.cumulative_pass_nr(), ctx.input(|i| i.time));
        if self.drawn.is_none_or(|p| p + 1 != pass) {
            self.shown_at = now;
        }
        (self.drawn, self.now) = (Some(pass), now);
        // `now > t` : egui peut dessiner deux fois la même image, à la même heure.
        if let Some(t) = self.acting.filter(|&t| now > t) {
            for end in self.accepted.iter_mut().filter(|a| **a == Some(t)) {
                *end = Some(now);
            }
            self.acting = None;
        }
        // Redessiner à l'échéance : le libellé revient sans attendre un mouvement de souris.
        if let Some(left) = self.copied.and_then(|a| self.copied_left(a, now)) {
            ctx.request_repaint_after(Duration::from_secs_f64(left));
        }
        let left = self.shown_at + ARM_DELAY_S - now;
        if left > 0.0 {
            ctx.request_repaint_after(Duration::from_secs_f64(left));
        }
        left <= 0.0
    }

    /// Vrai si la réponse `r` du bouton de l'action `a` est un geste à suivre : un clic, ou un
    /// appui neuf sur Entrée ou Espace (egui rend aussi « cliqué » à chaque répétition d'une
    /// touche maintenue), au moins [`MIN_GAP_S`] après la FIN du geste précédent sur ce bouton :
    /// un clic resté en file pendant un appel lent ne compte pas.
    fn accepts(&mut self, a: Action, r: &egui::Response) -> bool {
        if !r.clicked() {
            return false;
        }
        let (now, new_press) = r.ctx.input(|i| {
            let new_press = i.events.iter().any(|e| {
                matches!(
                    e,
                    egui::Event::Key {
                        key: egui::Key::Enter | egui::Key::Space,
                        pressed: true,
                        repeat: false,
                        ..
                    }
                )
            });
            (i.time, new_press)
        });
        let last = &mut self.accepted[a as usize];
        if !(r.clicked_by(egui::PointerButton::Primary) || new_press)
            || last.is_some_and(|t| now - t < MIN_GAP_S)
        {
            return false;
        }
        *last = Some(now);
        self.acting = Some(now);
        true
    }
}

/// Haut de l'écran de fin d'un texte ou d'un lien (la ligne du fichier enregistré, « Ouvrir le
/// dossier » et « Terminer » viennent après, dans `recv.rs`) :
///
/// * texte : « Texte reçu », la partie montrée du rendu du cœur dans un cadre défilant en
///   lecture seule (non sélectionnable : la copie passe par le bouton et prend le texte reçu),
///   la phrase du texte long s'il est coupé, « Copier » ;
/// * lien : « Lien reçu », « Site » puis l'hôte seul sur sa ligne (en minuscules : un I
///   majuscule se lirait comme un l), « Adresse complète » puis
///   l'adresse rendue par le cœur, entière, la consigne de vérifier l'adresse, « Ouvrir le
///   lien » et « Copier l'adresse ».
///
/// Une copie faite se dit dans le bouton lui-même, qui passe en vert clair avec « Copié » pendant
/// [`COPIED_S`] (même taille : rien ne bouge). Un échec se dit dans un bandeau plein sous les
/// boutons, jusqu'au geste suivant. Un lien ouvert ne dit rien : le navigateur le montre.
///
/// Les effets ne partent que par [`perform`], appelé seulement pour un geste que
/// [`EndScreen::accepts`] retient ; aucun bouton ne prend le focus de lui-même.
pub fn body(ui: &mut egui::Ui, c: &Content, g: &mut dyn Gestures, end: &mut EndScreen) {
    let title = |ui: &mut egui::Ui, t: &str| {
        ui.label(
            RichText::new(t)
                .strong()
                .size(24.0)
                .color(brand::VERIFIED_TEXT),
        );
    };
    let card = egui::Frame::new()
        .fill(egui::Color32::from_rgb(0x0E, 0x26, 0x3A))
        .stroke(egui::Stroke::new(
            1.0,
            brand::MUTED_DARK.gamma_multiply(0.4),
        ))
        .corner_radius(8u8)
        .inner_margin(12);
    let width = ui.available_width().min(680.0);
    match c {
        Content::File => return,
        Content::Text { shown, cut, .. } => {
            title(ui, plain::TEXT_RECEIVED);
            card.show(ui, |ui| {
                ui.set_width(width - 26.0);
                egui::ScrollArea::vertical()
                    .id_salt("vq-texte-recu")
                    .max_height(320.0)
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        ui.add(
                            egui::Label::new(
                                RichText::new(shown.as_str())
                                    .size(16.0)
                                    .color(egui::Color32::WHITE),
                            )
                            .selectable(false)
                            .wrap(),
                        );
                    });
            });
            if *cut {
                ui.label(RichText::new(plain::TEXT_LONG).color(brand::MUTED_DARK));
            }
        }
        Content::Link { url, host } => {
            title(ui, plain::LINK_RECEIVED);
            ui.label(RichText::new(plain::LINK_SITE).color(brand::MUTED_DARK));
            // Hôte seul sur sa ligne, en entier.
            ui.add(
                egui::Label::new(
                    RichText::new(display_host(host))
                        .strong()
                        .size(22.0)
                        .color(egui::Color32::WHITE),
                )
                .selectable(false)
                .wrap(),
            );
            ui.add_space(4.0);
            ui.label(RichText::new(plain::LINK_ADDRESS).color(brand::MUTED_DARK));
            card.show(ui, |ui| {
                ui.set_width(width - 26.0);
                ui.add(
                    egui::Label::new(
                        RichText::new(url.as_str())
                            .monospace()
                            .size(15.0)
                            .color(egui::Color32::WHITE),
                    )
                    .selectable(false)
                    .wrap(),
                );
            });
            ui.label(RichText::new(plain::LINK_CHECK).color(brand::MUTED_DARK));
        }
    }
    ui.add_space(6.0);
    let armed = end.armed(ui.ctx());
    let now = end.now;
    // Identifiants propres à cet écran : un bouton d'un autre écran, enfoncé ou qui avait le
    // focus au même endroit, ne passe ni son appui ni son focus à ceux-ci.
    ui.push_id("vq-recu-actions", |ui| {
        ui.horizontal_wrapped(|ui| {
            for &a in actions(c) {
                let button = if end.copied_left(a, now).is_some() {
                    copied_button()
                } else if a.primary() {
                    big_button(a.label())
                } else {
                    egui::Button::new(RichText::new(a.label()).size(16.0))
                        .min_size(egui::Vec2::new(170.0, 40.0))
                };
                let r = ui.add_enabled(armed, button);
                if end.accepts(a, &r) {
                    let t = perform(a, c, g);
                    end.follow(a, t);
                }
            }
        });
    });
    if let Some(p) = end.problem {
        egui::Frame::new()
            .fill(brand::ERROR)
            .corner_radius(4u8)
            .inner_margin(egui::Margin::symmetric(14, 9))
            .show(ui, |ui| {
                ui.label(
                    RichText::new(p)
                        .size(18.0)
                        .strong()
                        .color(brand::DEEP_SPACE),
                );
                if let Some(c) = &end.cause {
                    ui.label(RichText::new(c).size(15.0).color(brand::DEEP_SPACE));
                }
            });
    }
}

/// Bouton de copie juste après une copie faite : taille des autres boutons, fond vert clair.
fn copied_button() -> egui::Button<'static> {
    egui::Button::new(
        RichText::new(plain::COPIED)
            .size(18.0)
            .strong()
            .color(brand::DEEP_SPACE),
    )
    .fill(brand::VERIFIED_TEXT)
    .min_size(egui::Vec2::new(170.0, 40.0))
}

/// Espion des essais : note chaque appel (`copy` ou `open`, et sa chaîne), n'ouvre rien et ne
/// touche pas au presse-papiers du poste ; `ok` : réussite, ou échec de cause [`Spy::CAUSE`].
#[cfg(test)]
#[derive(Clone)]
pub struct Spy {
    pub calls: std::sync::Arc<std::sync::Mutex<Vec<(&'static str, String)>>>,
    pub ok: bool,
}

#[cfg(test)]
impl Spy {
    pub const CAUSE: &'static str = "cause d'essai";

    fn answer(&self) -> Result<(), String> {
        self.ok.then_some(()).ok_or_else(|| Spy::CAUSE.into())
    }

    pub fn new(ok: bool) -> Spy {
        Spy {
            calls: Default::default(),
            ok,
        }
    }

    pub fn calls(&self) -> Vec<(&'static str, String)> {
        self.calls.lock().unwrap().clone()
    }
}

#[cfg(test)]
impl Gestures for Spy {
    fn copy(&mut self, text: &str) -> Result<(), String> {
        self.calls.lock().unwrap().push(("copy", text.to_string()));
        self.answer()
    }

    fn open(&mut self, url: &CheckedUrl) -> Result<(), String> {
        self.calls
            .lock()
            .unwrap()
            .push(("open", url.as_str().to_string()));
        self.answer()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    /// Dossier d'essai à côté de l'exécutable d'essai (jamais dans le dépôt), retiré à la fin.
    struct Work(PathBuf);

    impl Drop for Work {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn work(name: &str) -> Work {
        let d = std::env::current_exe()
            .unwrap()
            .parent()
            .unwrap()
            .join(format!("vq-recu-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        Work(d)
    }

    fn sha(path: &Path) -> String {
        vorqalux_rx::runtime::fast::sha256_file(path).unwrap()
    }

    fn link(url: &str, host: &str) -> Content {
        Content::Link {
            url: url.into(),
            host: host.into(),
        }
    }

    /// Fichier reçu conforme dont le contenu est une adresse, puis toutes les façons de ne PAS
    /// être revérifié : seul le premier cas donne un lien. Le nom examiné est le nom assaini
    /// du manifeste, pas celui de la copie (`partage (1).txt` quand `partage.txt` existait).
    #[test]
    fn only_a_verified_delivered_file_is_read_and_classified() {
        let w = work("verifie");
        let p = w.0.join("partage (1).txt");
        std::fs::write(&p, b"https://example.com/page?q=1#haut\n").unwrap();
        let (size, good) = (std::fs::metadata(&p).unwrap().len(), sha(&p));
        let expect = link("https://example.com/page?q=1#haut", "example.com");
        assert_eq!(of_verified_file("partage.txt", &p, size, &good), expect);
        // Autre SHA-256 que celui des octets relus.
        let bad = "0".repeat(64);
        assert_eq!(
            of_verified_file("partage.txt", &p, size, &bad),
            Content::File
        );
        // Taille annoncée différente de celle relue.
        assert_eq!(
            of_verified_file("partage.txt", &p, size + 1, &good),
            Content::File
        );
        assert_eq!(
            of_verified_file("partage.txt", &p, size - 1, &good),
            Content::File
        );
        // Fichier disparu.
        let gone = w.0.join("absent.txt");
        assert_eq!(
            of_verified_file("absent.txt", &gone, size, &good),
            Content::File
        );
        // Le nom décide (règle du cœur) : même contenu, nom sans `.txt`.
        assert_eq!(
            of_verified_file("partage.bin", &p, size, &good),
            Content::File
        );
        // Sous Windows, une autre application tient le fichier ouvert en écriture : pas de
        // lecture, fichier.
        if cfg!(windows) {
            let _writer = std::fs::OpenOptions::new().append(true).open(&p).unwrap();
            assert_eq!(
                of_verified_file("partage.txt", &p, size, &good),
                Content::File
            );
        }
        assert_eq!(of_verified_file("partage.txt", &p, size, &good), expect);

        // Issue d'une réception : seulement si conforme au manifeste et à l'attendu.
        let outcome = |manifest_ok: bool, expected_ok: Option<bool>| RunOutcome {
            code: 0,
            verdict: String::new(),
            stop_reason: String::new(),
            file: Some(vq_webcam_rx::rx::Delivered {
                path: p.clone(),
                safe_name: "partage.txt".into(),
                size,
                sha256: good.clone(),
                manifest_sha256: good.clone(),
                manifest_ok,
                expected_ok,
            }),
            bilan: PathBuf::new(),
            capture_error: None,
            time_to_file_s: None,
            ruler_purity: 0.7,
            images: 0,
            lost: 0,
            fps_measured: None,
            status: "PASS".into(),
        };
        assert_eq!(of_outcome(&outcome(true, None)), expect);
        assert_eq!(of_outcome(&outcome(true, Some(true))), expect);
        assert_eq!(of_outcome(&outcome(false, None)), Content::File);
        assert_eq!(of_outcome(&outcome(true, Some(false))), Content::File);
        let mut none = outcome(true, None);
        none.file = None;
        assert_eq!(of_outcome(&none), Content::File);
    }

    /// Empreinte en mémoire : même texte que celle que la façade relit sur le disque.
    #[test]
    fn hash_of_the_bytes_read_matches_the_file_hash() {
        let w = work("empreinte");
        let p = w.0.join("a.bin");
        for data in [&b""[..], b"abc", &[0u8, 255, 16, 1][..]] {
            std::fs::write(&p, data).unwrap();
            assert_eq!(sha256_hex(data), sha(&p));
        }
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    /// Lien de dossier `link` vers `target`, sans droits particuliers : jonction sous Windows
    /// (`mklink /J`), lien symbolique ailleurs.
    fn link_folder(link: &Path, target: &Path) {
        #[cfg(windows)]
        {
            // `mklink` prendrait une barre oblique pour le début d'une option.
            let native = |p: &Path| p.to_string_lossy().replace('/', "\\");
            let out = std::process::Command::new("cmd")
                .args(["/C", "mklink", "/J"])
                .args([native(link), native(target)])
                .output()
                .unwrap();
            assert!(out.status.success(), "mklink /J : {out:?}");
        }
        #[cfg(not(windows))]
        std::os::unix::fs::symlink(target, link).unwrap();
    }

    fn unlink_folder(link: &Path) {
        // Sous Windows, `remove_dir` retire la jonction sans toucher à sa cible.
        if cfg!(windows) {
            std::fs::remove_dir(link).unwrap();
        } else {
            std::fs::remove_file(link).unwrap();
        }
    }

    /// Le chemin désigne un AUTRE fichier entre la lecture et le calcul de l'empreinte : le dossier
    /// de réception est un lien, redirigé à ce moment, ce que l'ouverture exclusive de Windows
    /// n'empêche pas (elle tient le fichier, pas le lien). Les octets lus n'ont pas l'empreinte du
    /// manifeste ; le fichier que le chemin désigne ensuite l'a. Rien n'est montré comme lien.
    #[test]
    fn a_path_redirected_between_reading_and_hashing_is_never_classified() {
        let w = work("redirige");
        let (a, b, l) = (w.0.join("a"), w.0.join("b"), w.0.join("recus"));
        for d in [&a, &b] {
            std::fs::create_dir_all(d).unwrap();
        }
        let good = b"https://example.com/";
        let bad = b"https://autre.test/x";
        assert_eq!(good.len(), bad.len());
        std::fs::write(a.join("lien.txt"), bad).unwrap();
        std::fs::write(b.join("lien.txt"), good).unwrap();
        link_folder(&l, &a);
        let (size, sum) = (good.len() as u64, sha(&b.join("lien.txt")));
        let p = l.join("lien.txt");
        let mut redirected = false;
        let c = of_verified_file_with("lien.txt", &p, size, &sum, || {
            unlink_folder(&l);
            link_folder(&l, &b);
            redirected = std::fs::read(&p).unwrap() == good;
        });
        assert!(redirected, "le chemin désigne bien l'autre fichier");
        assert_eq!(c, Content::File);
        // Sans redirection, ce même chemin donne le lien.
        let expect = link("https://example.com/", "example.com");
        assert_eq!(of_verified_file("lien.txt", &p, size, &sum), expect);
        unlink_folder(&l);
    }

    /// Les octets classés sont ceux dont l'empreinte a été comparée : entre la lecture et le
    /// calcul de l'empreinte, aucune façon de remplacer le fichier ne passe (écriture,
    /// suppression, renommage du fichier, autre fichier renommé à sa place, renommage du
    /// dossier) ; un fichier remplacé AVANT l'ouverture n'a pas la bonne empreinte et reste un
    /// fichier. Rien n'est tenu ouvert ensuite.
    #[cfg(windows)]
    #[test]
    fn a_file_replaced_between_reading_and_hashing_is_never_classified() {
        let w = work("remplace");
        let dir = w.0.join("recus");
        std::fs::create_dir_all(&dir).unwrap();
        let (p, other) = (dir.join("lien.txt"), dir.join("autre.txt"));
        let good = b"https://example.com/";
        // Même taille : seule l'empreinte les distingue.
        let bad = b"https://autre.test/x";
        assert_eq!(good.len(), bad.len());
        std::fs::write(&p, good).unwrap();
        std::fs::write(&other, bad).unwrap();
        let (size, sum) = (good.len() as u64, sha(&p));
        let expect = link("https://example.com/", "example.com");
        let mut tried = Vec::new();
        let c = of_verified_file_with("lien.txt", &p, size, &sum, || {
            tried = vec![
                ("écriture", std::fs::write(&p, bad).is_ok()),
                ("suppression", std::fs::remove_file(&p).is_ok()),
                (
                    "renommage",
                    std::fs::rename(&p, dir.join("parti.txt")).is_ok(),
                ),
                ("remplacement", std::fs::rename(&other, &p).is_ok()),
                (
                    "renommage du dossier",
                    std::fs::rename(&dir, w.0.join("ailleurs")).is_ok(),
                ),
            ];
        });
        assert_eq!(tried.len(), 5, "fermeture appelée");
        assert!(tried.iter().all(|(_, done)| !done), "{tried:?}");
        assert_eq!(c, expect);
        // Verrou rendu : le fichier se remplace de nouveau, et le remplaçant n'est pas classé.
        std::fs::rename(&other, &p).unwrap();
        assert_eq!(of_verified_file("lien.txt", &p, size, &sum), Content::File);
    }

    /// Bornes : un `.txt` de 64 Kio est un texte ; au-delà (64 Kio + 1, puis plus que la borne
    /// de lecture), c'est un fichier, sans lecture au-delà de la borne.
    #[test]
    fn size_bounds_follow_the_core() {
        let w = work("bornes");
        for (n, text) in [
            (MAX_TEXT_BYTES, true),
            (MAX_TEXT_BYTES + 1, false),
            (MAX_TEXT_BYTES + 4096, false),
        ] {
            let p = w.0.join(format!("long-{n}.txt"));
            std::fs::write(&p, "a".repeat(n)).unwrap();
            let c = of_verified_file("long.txt", &p, n as u64, &sha(&p));
            assert_eq!(matches!(c, Content::Text { .. }), text, "{n} octets");
            assert_eq!(c.is_file(), !text, "{n} octets");
        }
    }

    /// Un contenu « fichier » reste un fichier ; un texte vide ou fait de blancs (et des trois
    /// caractères de format que le rendu garde) est montré comme un fichier (règle d'écran
    /// d'Android) ; un texte avec un seul caractère visible est un texte.
    #[test]
    fn files_stay_files_and_blank_texts_are_files() {
        let core = |name: &str, bytes: &[u8]| Content::from_core(classify_delivered(name, bytes));
        assert_eq!(core("photo.jpg", b"https://example.com/"), Content::File);
        assert_eq!(core("photo.jpg", &[0xFF, 0xD8, 0xFF]), Content::File);
        assert_eq!(
            core("note.txt", &[0xC3, 0x28]),
            Content::File,
            "UTF-8 invalide"
        );
        for blank in [
            "",
            " ",
            "\t\r\n\x0B\x0C",
            "\u{1C}\u{1D}\u{1E}\u{1F}",
            "\u{A0}\u{2007}\u{202F}\u{3000}",
            "\u{2028}\u{2029}",
            "\u{200C}\u{200D}\u{AD}",
            " \u{200D} \n",
        ] {
            assert!(is_blank_text(blank), "{blank:?}");
            assert_eq!(
                core("partage.txt", blank.as_bytes()),
                Content::File,
                "{blank:?}"
            );
        }
        for not_blank in ["a", " . ", "\u{85}", "\u{200B}", "\u{202E}", "\u{FEFF}x"] {
            assert!(!is_blank_text(not_blank), "{not_blank:?}");
            assert!(
                matches!(
                    core("partage.txt", not_blank.as_bytes()),
                    Content::Text { .. }
                ),
                "{not_blank:?}"
            );
        }
        // Marque d'ordre des octets seule : retirée par le cœur, texte vide, donc fichier.
        assert_eq!(core("partage.txt", b"\xEF\xBB\xBF"), Content::File);
    }

    /// Affichage : rendu du cœur (caractère de sens d'écriture rendu visible), texte reçu gardé
    /// tel quel pour la copie ; borne de 8 192 unités UTF-16 sans couper un caractère.
    #[test]
    fn text_is_shown_through_the_core_and_bounded() {
        let raw = "Bonjour\u{202E}fdp.exe\r\nsuite\u{E0041}";
        match Content::from_core(classify_delivered("note.txt", raw.as_bytes())) {
            Content::Text { text, shown, cut } => {
                assert_eq!(text, raw);
                assert_eq!(shown, display_text(raw));
                assert!(shown.contains('\u{FFFD}') && !shown.contains('\u{202E}'));
                assert!(!shown.contains('\u{E0041}'));
                assert!(!cut);
            }
            c => panic!("{c:?}"),
        }
        assert_eq!(shown("abc", 3), ("abc".to_string(), false));
        assert_eq!(shown("abcd", 3), ("abc".to_string(), true));
        // Émoji (deux unités UTF-16) jamais coupé en deux.
        assert_eq!(shown("ab😀", 3), ("ab".to_string(), true));
        assert_eq!(shown("ab😀", 4), ("ab😀".to_string(), false));
        let long = "é".repeat(20_000);
        match Content::from_core(classify_delivered("long.txt", long.as_bytes())) {
            Content::Text { text, shown, cut } => {
                assert!(cut);
                assert_eq!(shown.chars().count(), DISPLAY_MAX);
                assert_eq!(text, long, "« Copier » prend le texte entier");
                let mut spy = Spy::new(true);
                let c = Content::Text {
                    text: text.clone(),
                    shown,
                    cut,
                };
                let t = perform(Action::CopyText, &c, &mut spy);
                assert!(t.copied && t.problem.is_none());
                assert_eq!(spy.calls(), vec![("copy", long.clone())]);
            }
            c => panic!("{c:?}"),
        }
        let emojis = "😀".repeat(10_000);
        match Content::from_core(classify_delivered("e.txt", emojis.as_bytes())) {
            Content::Text { shown, cut, .. } => {
                assert!(cut);
                assert_eq!(shown.encode_utf16().count(), DISPLAY_MAX);
                assert_eq!(shown.chars().count(), DISPLAY_MAX / 2);
            }
            c => panic!("{c:?}"),
        }
    }

    /// « Ouvrir le lien » : le cœur revalide l'adresse dans le geste ; un seul lancement par
    /// geste, avec l'adresse rendue par le cœur ; une adresse ou un hôte qui ne sont pas ceux du
    /// cœur ne partent jamais ; un refus du système donne un message, pas un second essai.
    #[test]
    fn open_link_rechecks_and_launches_once_per_gesture() {
        let raw = "  HTTPS://Example.COM:8443/a?b=c&d=%41#x \n";
        let c = Content::from_core(classify_delivered("partage.txt", raw.as_bytes()));
        assert_eq!(
            c,
            link("https://Example.COM:8443/a?b=c&d=%41#x", "example.com")
        );
        let mut spy = Spy::new(true);
        assert!(spy.calls().is_empty());
        assert_eq!(perform(Action::OpenLink, &c, &mut spy), Tap::default());
        let want = ("open", "https://Example.COM:8443/a?b=c&d=%41#x".to_string());
        assert_eq!(spy.calls(), vec![want.clone()]);
        perform(Action::OpenLink, &c, &mut spy);
        assert_eq!(
            spy.calls(),
            vec![want.clone(), want],
            "un lancement par geste"
        );

        // L'hôte se compare en minuscules des deux côtés ; l'adresse, à l'octet.
        assert_eq!(
            recheck("https://Example.COM/A", "EXAMPLE.com").unwrap().0,
            "https://Example.COM/A"
        );
        for forged in [
            link("javascript:alert(1)", "alert(1)"),
            link("file:///etc/passwd", ""),
            link("http://0x7f.1/", "0x7f.1"),
            link("http://[::ffff:c000:201]/", "[::ffff:c000:201]"),
            // Partie utilisateur avant l'hôte ; écrite en deux morceaux pour que la source ne
            // contienne pas une chaîne à forme d'adresse de courrier.
            link(
                &["https://banque.example", "@autre.example/"].concat(),
                "banque.example",
            ),
            link("https://example.com/ autre", "example.com"),
            link(" https://example.com/", "example.com"),
            link("HTTPS://example.com/", "example.com"),
            link("https://example.com/", "autre.example"),
            link("https://example.com/", ""),
        ] {
            let mut spy = Spy::new(true);
            let t = perform(Action::OpenLink, &forged, &mut spy);
            assert_eq!(t.problem, Some(plain::LINK_REFUSED), "{forged:?}");
            assert!(spy.calls().is_empty(), "{forged:?} : {:?}", spy.calls());
        }
        let mut refusing = Spy::new(false);
        let t = perform(Action::OpenLink, &c, &mut refusing);
        assert_eq!(t.problem, Some(plain::LINK_OPEN_FAILED));
        assert_eq!(refusing.calls().len(), 1);
        // « Copier l'adresse » copie l'adresse du cœur ; échec de la copie : message.
        let mut spy = Spy::new(true);
        let t = perform(Action::CopyLink, &c, &mut spy);
        assert!(t.copied);
        assert_eq!(
            spy.calls(),
            vec![("copy", "https://Example.COM:8443/a?b=c&d=%41#x".to_string())]
        );
        let t = perform(Action::CopyLink, &c, &mut Spy::new(false));
        assert_eq!(t.problem, Some(plain::COPY_FAILED));
        // Un geste qui ne correspond pas au contenu ne fait rien.
        let mut spy = Spy::new(true);
        assert_eq!(
            perform(Action::OpenLink, &Content::File, &mut spy),
            Tap::default()
        );
        assert_eq!(perform(Action::CopyText, &c, &mut spy), Tap::default());
        assert!(spy.calls().is_empty());
    }

    /// Espion qui fabrique, à chaque ouverture, la demande que `ShellExecuteW` recevrait
    /// (`system::shell_open_request`, la seule fabrique de l'appel réel) sans l'appeler.
    struct ShellSpy(Vec<crate::system::ShellOpen>);

    impl Gestures for ShellSpy {
        fn copy(&mut self, _: &str) -> Result<(), String> {
            Ok(())
        }

        fn open(&mut self, url: &CheckedUrl) -> Result<(), String> {
            let req = crate::system::shell_open_request(url.as_str())
                .unwrap_or_else(|| panic!("adresse revalidée refusée par la garde : {url:?}"));
            self.0.push(req);
            Ok(())
        }
    }

    /// Chaîne d'un cas des vecteurs du cœur (segments `utf8` ou `hex`, `repeat`) ; `None` si
    /// les octets ne sont pas de l'UTF-8.
    fn vector_text(segments: &serde_json::Value) -> Option<String> {
        let mut bytes = Vec::new();
        for seg in segments.as_array()? {
            let one: Vec<u8> = if let Some(u) = seg.get("utf8").and_then(|v| v.as_str()) {
                u.as_bytes().to_vec()
            } else {
                let h = seg.get("hex")?.as_str()?;
                (0..h.len())
                    .step_by(2)
                    .map(|i| u8::from_str_radix(&h[i..i + 2], 16).unwrap())
                    .collect()
            };
            let n = seg.get("repeat").and_then(|v| v.as_u64()).unwrap_or(1);
            for _ in 0..n {
                bytes.extend_from_slice(&one);
            }
        }
        String::from_utf8(bytes).ok()
    }

    /// Ce qui atteint l'appel `ShellExecuteW` : pour TOUS les contenus des vecteurs du cœur
    /// (`vecteurs.json` et `corpus.json`), montrés comme un lien forgé (adresse brute, adresse
    /// retouchée, hôte du cœur ou hôte faux) puis « Ouvrir le lien » : seule une adresse que le
    /// cœur rend identique à elle-même, avec son hôte, atteint la fabrique de l'appel ; la
    /// demande est alors le verbe `open` et cette adresse, `http://` ou `https://`, sans
    /// paramètre ni dossier (la structure n'en a pas).
    #[test]
    fn only_revalidated_web_addresses_reach_shell_execute() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../crates/rx/tests/contenu_livre");
        let mut texts = Vec::new();
        for f in ["vecteurs.json", "corpus.json"] {
            let v: serde_json::Value =
                serde_json::from_str(&std::fs::read_to_string(dir.join(f)).unwrap()).unwrap();
            for case in v["classification"].as_array().unwrap() {
                if let Some(t) = vector_text(&case["content"]) {
                    texts.push(t);
                }
            }
        }
        assert!(texts.len() > 400, "{} contenus lus", texts.len());
        let (mut reached, mut refused) = (0usize, 0usize);
        for t in &texts {
            let core = parse_link(t);
            let mut candidates = vec![
                t.clone(),
                t.trim().to_string(),
                t.to_uppercase(),
                format!("{t} "),
                format!("\"{t}\""),
            ];
            if let Some(l) = &core {
                candidates.push(l.url.clone());
            }
            for url in candidates {
                let hosts = [
                    core.as_ref().map(|l| l.host.clone()).unwrap_or_default(),
                    core.as_ref()
                        .map(|l| l.host.to_uppercase())
                        .unwrap_or_default(),
                    "autre.example".to_string(),
                ];
                for host in hosts {
                    let shown = Content::Link {
                        url: url.clone(),
                        host: host.clone(),
                    };
                    let mut spy = ShellSpy(Vec::new());
                    perform(Action::OpenLink, &shown, &mut spy);
                    let again = parse_link(&url);
                    let valid = again
                        .as_ref()
                        .is_some_and(|l| l.url == url && l.host == host.to_ascii_lowercase());
                    if valid {
                        reached += 1;
                        assert_eq!(
                            spy.0,
                            vec![crate::system::ShellOpen {
                                verb: "open",
                                file: url.clone()
                            }]
                        );
                        assert!(url.starts_with("http://") || url.starts_with("https://"));
                    } else {
                        refused += 1;
                        assert!(spy.0.is_empty(), "{url:?} / {host:?} : {:?}", spy.0);
                    }
                }
            }
        }
        assert!(
            reached > 50 && refused > 1000,
            "{reached} ouvertes, {refused} refusées"
        );
        println!("ShellExecuteW : {reached} demandes atteintes, {refused} refusées");
    }

    /// Écran dessiné sans fenêtre ni GPU, image par image, à l'horloge de l'essai (aucune
    /// attente) : `at` est l'instant de la dernière image, en secondes.
    struct Drawn {
        ctx: egui::Context,
        content: Content,
        gestures: Box<dyn Gestures>,
        end: EndScreen,
        at: f64,
        /// Textes de la dernière image : texte, centre, vrai s'il est coupé par le rendu.
        texts: Vec<(String, egui::Pos2, bool)>,
        /// Taille de police des textes de la dernière image, dans le même ordre.
        sizes: Vec<f32>,
        /// Fond et couleur du texte, dans le même ordre : dernier rectangle plein dessiné avant
        /// le texte et qui contient son centre (transparent s'il n'y en a pas).
        colors: Vec<(egui::Color32, egui::Color32)>,
        /// Boutons annoncés à un lecteur d'écran (`enable_accesskit`), dernière image.
        spoken: Vec<String>,
        /// Délai demandé avant l'image suivante.
        repaint: Duration,
    }

    impl Drawn {
        fn new(content: &Content, gestures: impl Gestures + 'static) -> Drawn {
            Drawn {
                ctx: egui::Context::default(),
                content: content.clone(),
                gestures: Box::new(gestures),
                end: EndScreen::default(),
                at: 0.0,
                texts: Vec::new(),
                sizes: Vec::new(),
                colors: Vec::new(),
                spoken: Vec::new(),
                repaint: Duration::ZERO,
            }
        }

        /// Image à l'instant `at`, dessinée par `ui`.
        fn draw(
            &mut self,
            at: f64,
            events: Vec<egui::Event>,
            mut ui: impl FnMut(&mut egui::Ui, &Content, &mut dyn Gestures, &mut EndScreen),
        ) {
            self.at = at;
            let input = egui::RawInput {
                time: Some(at),
                events,
                ..Default::default()
            };
            let out = self.ctx.run_ui(input, |u| {
                ui(u, &self.content, self.gestures.as_mut(), &mut self.end)
            });
            self.texts = out
                .shapes
                .iter()
                .filter_map(|c| match &c.shape {
                    egui::Shape::Text(t) => Some((
                        t.galley.text().to_string(),
                        c.shape.visual_bounding_rect().center(),
                        t.galley.elided,
                    )),
                    _ => None,
                })
                .collect();
            self.sizes = out
                .shapes
                .iter()
                .filter_map(|c| match &c.shape {
                    egui::Shape::Text(t) => Some(t.galley.job.sections[0].format.font_id.size),
                    _ => None,
                })
                .collect();
            let mut fills: Vec<(egui::Rect, egui::Color32)> = Vec::new();
            self.colors.clear();
            for c in &out.shapes {
                match &c.shape {
                    egui::Shape::Rect(r) if r.fill.a() == 255 => fills.push((r.rect, r.fill)),
                    egui::Shape::Text(t) => {
                        let at = c.shape.visual_bounding_rect().center();
                        let behind = fills.iter().rev().find(|f| f.0.contains(at));
                        self.colors.push((
                            behind.map_or(egui::Color32::TRANSPARENT, |f| f.1),
                            t.galley.job.sections[0].format.color,
                        ));
                    }
                    _ => {}
                }
            }
            self.spoken = out
                .platform_output
                .accesskit_update
                .iter()
                .flat_map(|u| &u.nodes)
                .filter(|(_, n)| n.role() == egui::accesskit::Role::Button)
                .filter_map(|(_, n)| n.label().map(str::to_string))
                .collect();
            self.repaint = out.viewport_output[&egui::ViewportId::ROOT].repaint_delay;
            out.drop_without_applying_deltas();
        }

        /// Image de l'écran de fin, `dt` secondes après la précédente.
        fn step(&mut self, dt: f64, events: Vec<egui::Event>) {
            self.draw(self.at + dt, events, body);
        }

        /// Image d'un autre écran, avec un seul bouton, `dt` secondes après la précédente.
        fn step_elsewhere(&mut self, dt: f64, events: Vec<egui::Event>) {
            self.step_elsewhere_after(0, dt, events);
        }

        /// Même chose, le bouton rangé comme ceux de l'écran de fin, après `before` éléments :
        /// egui numérote les éléments, un même rang donne un même identifiant.
        fn step_elsewhere_after(&mut self, before: usize, dt: f64, events: Vec<egui::Event>) {
            self.draw(self.at + dt, events, |ui, _, _, _| {
                ui.skip_ahead_auto_ids(before);
                ui.scope(|ui| {
                    ui.horizontal_wrapped(|ui| {
                        let _ = ui.add(big_button(plain::RECEIVE));
                    })
                });
            });
        }

        /// Première image, puis une image après le délai : boutons actifs.
        fn armed(mut self) -> Drawn {
            self.step(0.0, Vec::new());
            self.step(ARM_DELAY_S + 0.01, Vec::new());
            self
        }

        fn center(&self, label: &str) -> egui::Pos2 {
            let found = self.texts.iter().find(|t| t.0 == label);
            found.unwrap_or_else(|| panic!("« {label} » absent")).1
        }

        fn shows(&self, label: &str) -> bool {
            self.texts.iter().any(|t| t.0 == label)
        }

        fn size(&self, label: &str) -> f32 {
            self.sizes[self.texts.iter().position(|t| t.0 == label).expect(label)]
        }

        fn color(&self, label: &str) -> (egui::Color32, egui::Color32) {
            self.colors[self.texts.iter().position(|t| t.0 == label).expect(label)]
        }

        /// Clic entier sur `label` en deux images de 10 ms ; `at` est ensuite l'heure du geste.
        fn click(&mut self, label: &str) {
            let at = self.center(label);
            self.step(0.01, vec![egui::Event::PointerMoved(at), mouse(at, true)]);
            self.step(0.01, vec![mouse(at, false)]);
        }
    }

    fn mouse(pos: egui::Pos2, pressed: bool) -> egui::Event {
        egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        }
    }

    fn key(key: egui::Key, pressed: bool) -> egui::Event {
        egui::Event::Key {
            key,
            physical_key: None,
            pressed,
            // egui le remplit lui-même (touche déjà enfoncée ou non), comme dans l'application.
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        }
    }

    const URL: &str = "https://example.com/page?q=1#haut";

    /// Les trois boutons : contenu, libellé, appui sur Tab pour l'atteindre, appel attendu.
    fn buttons() -> [(Content, &'static str, usize, (&'static str, String)); 3] {
        let text = Content::from_core(classify_delivered("note.txt", b"Bonjour\n"));
        let lnk = link(URL, "example.com");
        [
            (text, plain::COPY, 1, ("copy", "Bonjour\n".into())),
            (lnk.clone(), plain::OPEN_LINK, 1, ("open", URL.into())),
            (lnk, plain::COPY_ADDRESS, 2, ("copy", URL.into())),
        ]
    }

    /// Rien n'est appelé avant le clic, quel que soit le nombre d'images ; chaque clic fait
    /// exactement un appel, le bon ; un double clic n'en fait qu'un ; un autre clic une seconde
    /// plus tard en fait un second.
    #[test]
    fn nothing_happens_before_a_click_and_one_call_per_click() {
        for (c, button, _, want) in buttons() {
            let spy = Spy::new(true);
            let mut d = Drawn::new(&c, spy.clone()).armed();
            for _ in 0..5 {
                d.step(0.3, Vec::new());
                let texts: Vec<String> = d.texts.iter().map(|t| t.0.clone()).collect();
                plain::assert_plain(&texts, "texte ou lien reçu");
            }
            let at = d.center(button);
            d.step(0.1, vec![egui::Event::PointerMoved(at)]);
            assert_eq!(spy.calls(), vec![], "rien avant le clic");
            // Double clic : quatre images en 200 ms.
            for pressed in [true, false, true, false] {
                d.step(0.05, vec![mouse(at, pressed)]);
            }
            for _ in 0..3 {
                d.step(0.1, Vec::new());
            }
            assert_eq!(spy.calls(), vec![want.clone()], "« {button} »");
            assert_eq!(d.shows(plain::COPIED), want.0 == "copy");
            d.step(1.0, vec![mouse(at, true)]);
            d.step(0.05, vec![mouse(at, false)]);
            assert_eq!(spy.calls(), vec![want.clone(), want], "« {button} »");
        }
    }

    /// Entrée ou Espace sans avoir choisi un bouton au clavier ne fait rien : aucun bouton n'a
    /// le focus de lui-même, et l'écran n'écoute pas ces touches.
    #[test]
    fn enter_and_space_do_nothing_until_a_button_is_chosen() {
        for (c, button, _, _) in buttons() {
            let spy = Spy::new(true);
            let mut d = Drawn::new(&c, spy.clone()).armed();
            for k in [egui::Key::Enter, egui::Key::Space, egui::Key::Enter] {
                d.step(1.1, vec![key(k, true)]);
                d.step(0.1, vec![key(k, false)]);
            }
            assert_eq!(spy.calls(), vec![], "« {button} »");
            assert_eq!(d.ctx.memory(|m| m.focused()), None, "« {button} »");
        }
    }

    /// Au clavier (Tab jusqu'au bouton) : une touche maintenue ne compte qu'une fois, aussi
    /// longtemps qu'elle soit tenue ; un appui distinct compte, sauf à moins d'une seconde du
    /// geste précédent.
    #[test]
    fn a_held_key_counts_once_and_gestures_are_a_second_apart() {
        for (c, button, tabs, want) in buttons() {
            for k in [egui::Key::Enter, egui::Key::Space] {
                let spy = Spy::new(true);
                let mut d = Drawn::new(&c, spy.clone()).armed();
                for _ in 0..tabs {
                    d.step(0.1, vec![key(egui::Key::Tab, true)]);
                    d.step(0.1, vec![key(egui::Key::Tab, false)]);
                }
                assert_eq!(spy.calls(), vec![], "Tab ne fait rien");
                let mut expect = Vec::new();
                // 4 secondes de répétition automatique, une par image.
                for _ in 0..80 {
                    d.step(0.05, vec![key(k, true)]);
                }
                expect.push(want.clone());
                assert_eq!(spy.calls(), expect, "« {button} », {k:?} maintenue");
                d.step(0.05, vec![key(k, false)]);
                d.step(0.05, vec![key(k, true)]);
                expect.push(want.clone());
                assert_eq!(spy.calls(), expect, "« {button} », appui distinct");
                // Appuis distincts mais trop rapprochés : rien avant une seconde.
                for _ in 0..4 {
                    d.step(0.1, vec![key(k, false)]);
                    d.step(0.1, vec![key(k, true)]);
                }
                assert_eq!(spy.calls(), expect, "« {button} », appuis rapprochés");
                d.step(0.1, vec![key(k, false)]);
                d.step(0.3, vec![key(k, true)]);
                expect.push(want.clone());
                assert_eq!(spy.calls(), expect, "« {button} », une seconde après");
            }
        }
    }

    /// Système lent : chaque appel dure deux secondes à l'horloge de l'essai, pendant lesquelles
    /// rien n'est dessiné.
    struct Slow {
        spy: Spy,
        clock: std::sync::Arc<std::sync::Mutex<f64>>,
    }

    const SLOW_S: f64 = 2.0;

    impl Gestures for Slow {
        fn copy(&mut self, text: &str) -> Result<(), String> {
            *self.clock.lock().unwrap() += SLOW_S;
            self.spy.copy(text)
        }

        fn open(&mut self, url: &CheckedUrl) -> Result<(), String> {
            *self.clock.lock().unwrap() += SLOW_S;
            self.spy.open(url)
        }
    }

    /// Double clic pendant un appel lent (navigateur fermé) : le second clic attend dans la file
    /// et arrive après le retour de l'appel, dans l'image suivante ou un peu plus tard ; un seul
    /// appel. L'écart d'une seconde part de la fin du geste, puis un clic compte de nouveau. Même
    /// chose avec deux appuis sur Entrée.
    #[test]
    fn a_click_queued_during_a_slow_call_does_not_count() {
        for (c, button, tabs, want) in buttons() {
            for keyboard in [false, true] {
                // Images vides entre le geste et l'arrivée du second clic : aucune ; une à la
                // même heure que le geste (second passage d'egui) ; une juste après l'appel.
                for between in [&[][..], &[0.0], &[SLOW_S]] {
                    let clock = std::sync::Arc::new(std::sync::Mutex::new(0.0));
                    let spy = Spy::new(true);
                    let slow = Slow {
                        spy: spy.clone(),
                        clock: clock.clone(),
                    };
                    let mut d = Drawn::new(&c, slow).armed();
                    let at = d.center(button);
                    if keyboard {
                        for _ in 0..tabs {
                            d.step(0.1, vec![key(egui::Key::Tab, true)]);
                            d.step(0.1, vec![key(egui::Key::Tab, false)]);
                        }
                    } else {
                        d.step(0.1, vec![egui::Event::PointerMoved(at)]);
                    }
                    // Un geste entier, relâchement compris, dans une seule image.
                    let gesture = || match keyboard {
                        false => vec![mouse(at, true), mouse(at, false)],
                        true => vec![key(egui::Key::Enter, true), key(egui::Key::Enter, false)],
                    };
                    let case = format!("« {button} », clavier {keyboard}, images {between:?}");
                    d.step(0.1, gesture());
                    assert_eq!(spy.calls(), vec![want.clone()], "{case}");
                    // Heure du retour de l'appel : celle de l'image, plus la durée de l'appel.
                    assert_eq!(*clock.lock().unwrap(), SLOW_S);
                    let back = d.at + SLOW_S;
                    for dt in between {
                        d.step(*dt, Vec::new());
                    }
                    d.step(back + 0.01 - d.at, gesture());
                    assert_eq!(spy.calls(), vec![want.clone()], "{case}, en file");
                    d.step(back + 0.9 - d.at, gesture());
                    assert_eq!(spy.calls(), vec![want.clone()], "{case}, 0,9 s après");
                    d.step(back + 1.1 - d.at, gesture());
                    assert_eq!(spy.calls(), vec![want.clone(); 2], "{case}, 1,1 s après");
                }
            }
        }
    }

    /// À l'apparition de l'écran, les boutons d'action ne répondent pas pendant une demi-seconde
    /// (clic destiné à l'écran précédent), ni à un appui commencé pendant ce délai ; une image
    /// est demandée à la fin du délai. Même délai quand l'écran revient après un autre.
    #[test]
    fn action_buttons_are_inert_when_the_screen_appears() {
        for (c, button, _, want) in buttons() {
            let spy = Spy::new(true);
            let mut d = Drawn::new(&c, spy.clone());
            d.step(0.0, Vec::new());
            let at = d.center(button);
            d.step(0.05, vec![egui::Event::PointerMoved(at)]);
            for _ in 0..4 {
                d.step(0.05, vec![mouse(at, true)]);
                d.step(0.05, vec![mouse(at, false)]);
            }
            // Appui à 0,49 s, relâché à 0,60 s.
            d.step(0.04, vec![mouse(at, true)]);
            d.step(0.11, vec![mouse(at, false)]);
            d.step(0.0, Vec::new());
            assert_eq!(spy.calls(), vec![], "« {button} »");
            d.step(0.05, vec![mouse(at, true)]);
            d.step(0.05, vec![mouse(at, false)]);
            assert_eq!(
                spy.calls(),
                vec![want.clone()],
                "« {button} » après le délai"
            );

            // Un autre écran, puis retour bien plus tard : délai de nouveau.
            d.step(0.05, Vec::new());
            d.step_elsewhere(5.0, Vec::new());
            d.step(0.05, Vec::new());
            d.step(0.05, vec![mouse(at, true)]);
            d.step(0.05, vec![mouse(at, false)]);
            assert_eq!(spy.calls(), vec![want.clone()], "« {button} » au retour");
            // egui prend l'appui sur les boutons de l'image d'avant : une image les active.
            d.step(0.5, Vec::new());
            d.step(0.05, vec![mouse(at, true)]);
            d.step(0.05, vec![mouse(at, false)]);
            assert_eq!(spy.calls(), vec![want.clone(), want], "« {button} »");
        }
    }

    /// Sans aucun événement, une image est demandée pour la fin du délai (les boutons deviennent
    /// actifs d'eux-mêmes), puis plus aucune.
    #[test]
    fn a_frame_is_requested_when_the_buttons_become_active() {
        let (c, ..) = buttons()[1].clone();
        let mut d = Drawn::new(&c, Spy::new(true));
        for _ in 0..4 {
            d.step(0.05, Vec::new());
        }
        // Dessiné depuis 0,15 s : 0,35 s au plus.
        assert!(
            d.repaint > Duration::ZERO && d.repaint <= Duration::from_millis(350),
            "{:?}",
            d.repaint
        );
        for _ in 0..12 {
            d.step(0.05, Vec::new());
        }
        assert!(d.repaint > Duration::from_secs(3600), "{:?}", d.repaint);
    }

    /// Un bouton de l'écran précédent ne passe rien à ceux-ci : ni son focus (Entrée, une fois
    /// les boutons actifs), ni son appui (enfoncé là, relâché ici).
    #[test]
    fn the_previous_screen_hands_over_neither_focus_nor_press() {
        let cases = buttons()
            .into_iter()
            .flat_map(|b| (0..16).map(move |n| (b.clone(), n)));
        for ((c, button, _, _), n) in cases {
            let spy = Spy::new(true);
            let mut d = Drawn::new(&c, spy.clone());
            d.step(0.0, Vec::new());
            d.step_elsewhere_after(n, 0.1, Vec::new());
            d.step_elsewhere_after(n, 0.1, vec![key(egui::Key::Tab, true)]);
            d.step_elsewhere_after(n, 0.1, vec![key(egui::Key::Tab, false)]);
            assert!(d.ctx.memory(|m| m.focused()).is_some(), "bouton d'avant");
            d.step(0.1, Vec::new());
            d.step(1.0, vec![key(egui::Key::Enter, true)]);
            d.step(0.1, vec![key(egui::Key::Enter, false)]);
            assert_eq!(spy.calls(), vec![], "« {button} », focus, rang {n}");
            d.step_elsewhere_after(n, 0.1, Vec::new());
            let before = d.center(plain::RECEIVE);
            d.step_elsewhere_after(n, 0.1, vec![egui::Event::PointerMoved(before)]);
            d.step_elsewhere_after(n, 0.1, vec![mouse(before, true)]);
            // Relâché sans bouger, une fois les boutons actifs : pour egui, un clic tient
            // jusqu'à 0,8 s.
            d.step(0.05, Vec::new());
            d.step(ARM_DELAY_S + 0.01, Vec::new());
            d.step(0.05, vec![mouse(before, false)]);
            d.step(0.05, Vec::new());
            assert_eq!(spy.calls(), vec![], "« {button} », appui, rang {n}");
        }
    }

    /// « Site » est suivi de l'hôte SEUL, en minuscules ; « Adresse complète » de l'adresse
    /// ENTIÈRE, telle que reçue, même longue de 2 048 octets, non coupée par le rendu ; c'est
    /// cette chaîne dessinée qui part à l'ouverture et à la copie.
    #[test]
    fn the_site_line_is_the_host_alone_and_the_address_is_whole() {
        let mut long = "https://www.ExampIe.com:8443/Page?q=".to_string();
        while long.len() < vorqalux_rx::delivered::MAX_LINK_BYTES {
            long.push(char::from(b'a' + (long.len() % 26) as u8));
        }
        for (raw, host) in [
            (long.as_str(), "www.exampie.com"),
            ("https://www.ExampIe.com/", "www.exampie.com"),
            ("http://[2001:DB8::ABCD]:8080/X", "[2001:db8::abcd]"),
            (URL, "example.com"),
        ] {
            let c = Content::from_core(classify_delivered("lien.txt", raw.as_bytes()));
            let spy = Spy::new(true);
            let mut d = Drawn::new(&c, spy.clone()).armed();
            let line = |label: &str| {
                let i = d.texts.iter().position(|t| t.0 == label).expect(label);
                assert!(!d.texts[i + 1].2, "texte coupé après « {label} »");
                d.texts[i + 1].0.clone()
            };
            assert_eq!(line(plain::LINK_SITE), host);
            let shown = line(plain::LINK_ADDRESS);
            assert_eq!(shown, raw);
            for (button, call) in [(plain::OPEN_LINK, "open"), (plain::COPY_ADDRESS, "copy")] {
                let at = d.center(button);
                d.step(0.1, vec![egui::Event::PointerMoved(at)]);
                d.step(0.1, vec![mouse(at, true)]);
                d.step(0.1, vec![mouse(at, false)]);
                assert_eq!(spy.calls().last(), Some(&(call, shown.clone())));
            }
            assert_eq!(spy.calls().len(), 2);
        }
        // Même un hôte posé avec une majuscule est montré en minuscules.
        let c = link("https://www.ExampIe.com/", "www.ExampIe.com");
        let d = Drawn::new(&c, Spy::new(true)).armed();
        assert!(d.shows("www.exampie.com") && !d.shows("www.ExampIe.com"));
    }

    /// Lien que le système ne prend pas : l'écran dit que le lien n'a pas pu être ouvert, sans en
    /// affirmer la cause, sauf sous Linux où elle est montrée ; rien n'est relancé ; le message part au
    /// geste suivant qui réussit.
    #[test]
    fn a_link_the_system_refuses_is_said_without_a_cause() {
        let caused = cfg!(target_os = "linux");
        const FAILED: &str = "Le lien n'a pas pu être ouvert.";
        let (c, ..) = buttons()[1].clone();
        let spy = Spy::new(false);
        let mut d = Drawn::new(&c, spy.clone()).armed();
        assert!(!d.shows(FAILED));
        let click = |d: &mut Drawn, label: &str| {
            let at = d.center(label);
            d.step(1.0, vec![egui::Event::PointerMoved(at)]);
            d.step(0.05, vec![mouse(at, true)]);
            d.step(0.05, vec![mouse(at, false)]);
            d.step(0.05, Vec::new());
        };
        click(&mut d, plain::OPEN_LINK);
        for _ in 0..5 {
            d.step(1.0, Vec::new());
        }
        assert!(d.shows(FAILED), "{:?}", d.texts);
        assert!(!d.texts.iter().any(|t| t.0.contains("application")));
        assert_eq!(d.shows(Spy::CAUSE), caused, "{:?}", d.texts);
        assert_eq!(spy.calls(), vec![("open", URL.to_string())]);
        d.gestures = Box::new(Spy::new(true));
        click(&mut d, plain::COPY_ADDRESS);
        assert!(d.shows(plain::COPIED) && !d.shows(FAILED));
        assert!(!d.shows(Spy::CAUSE));
    }

    /// Après une copie faite, le bouton lui-même dit « Copié » dès l'image suivante (demandée
    /// aussitôt), à la même place, pendant deux secondes, puis reprend son libellé sans attendre
    /// un événement. Le libellé est celui qu'un lecteur d'écran recevrait.
    #[test]
    fn the_copy_button_itself_says_copied_for_two_seconds() {
        for (c, button, _, want) in buttons() {
            let mut d = Drawn::new(&c, Spy::new(true)).armed();
            d.ctx.enable_accesskit();
            let places = |d: &Drawn, own: &str| {
                let of = |t: &&(String, egui::Pos2, bool)| t.0 != own;
                d.texts.iter().filter(of).cloned().collect::<Vec<_>>()
            };
            let (at, before) = (d.center(button), places(&d, button));
            d.click(button);
            assert_eq!(d.repaint, Duration::ZERO, "« {button} » : image suivante");
            if want.0 == "open" {
                d.step(0.01, Vec::new());
                assert!(
                    d.shows(button) && !d.shows(plain::COPIED),
                    "le navigateur suffit"
                );
                continue;
            }
            d.step(0.01, Vec::new());
            let end = d.at;
            for t in [0.0, 0.5, 1.0, 1.9] {
                d.step(end + t - d.at, Vec::new());
                assert!(d.shows(plain::COPIED) && !d.shows(button), "à {t} s");
                assert!((d.center(plain::COPIED) - at).length() < 1.5, "même place");
                assert_eq!(places(&d, plain::COPIED), before, "rien d'autre ne bouge");
                assert!(
                    d.spoken.iter().any(|s| s == plain::COPIED),
                    "{:?}",
                    d.spoken
                );
            }
            assert!(
                d.repaint > Duration::ZERO && d.repaint <= Duration::from_millis(101),
                "image demandée à l'échéance : {:?}",
                d.repaint
            );
            d.step(end + COPIED_S + 0.01 - d.at, Vec::new());
            assert!(d.shows(button) && !d.shows(plain::COPIED), "retour");
            assert!(d.spoken.iter().any(|s| s == button), "{:?}", d.spoken);
            d.step(1.0, Vec::new());
            assert!(d.repaint > Duration::from_secs(3600), "{:?}", d.repaint);
        }
    }

    /// La durée part de la fin du geste : un presse-papiers qui met deux secondes à répondre ne
    /// mange pas la confirmation. Une seconde copie la prolonge.
    #[test]
    fn copied_lasts_from_the_end_of_the_last_copy() {
        let (c, button, ..) = buttons()[2].clone();
        let slow = Slow {
            spy: Spy::new(true),
            clock: Default::default(),
        };
        let mut d = Drawn::new(&c, slow).armed();
        d.click(button);
        d.step(SLOW_S, Vec::new());
        assert!(d.shows(plain::COPIED), "première image après l'appel");
        d.step(COPIED_S - 0.1, Vec::new());
        assert!(d.shows(plain::COPIED));
        d.gestures = Box::new(Spy::new(true));
        d.click(plain::COPIED);
        d.step(0.01, Vec::new());
        d.step(COPIED_S - 0.1, Vec::new());
        assert!(d.shows(plain::COPIED), "prolongé");
        d.step(0.11, Vec::new());
        assert!(d.shows(button) && !d.shows(plain::COPIED));
    }

    /// Ouvrir le lien juste après la copie, avec ou sans succès, n'efface pas « Copié » avant
    /// l'heure (avant la séance du 2026-12-22, ce geste l'effaçait aussitôt).
    #[test]
    fn opening_the_link_does_not_wipe_the_copy_confirmation() {
        for ok in [true, false] {
            let (c, ..) = buttons()[2].clone();
            let mut d = Drawn::new(&c, Spy::new(true)).armed();
            d.click(plain::COPY_ADDRESS);
            d.step(0.1, Vec::new());
            let end = d.at;
            d.gestures = Box::new(Spy::new(ok));
            d.click(plain::OPEN_LINK);
            d.step(end + 1.5 - d.at, Vec::new());
            assert!(d.shows(plain::COPIED));
            assert_eq!(d.shows(plain::LINK_OPEN_FAILED), !ok);
            d.step(1.0, Vec::new());
            assert!(!d.shows(plain::COPIED));
            assert_eq!(d.shows(plain::LINK_OPEN_FAILED), !ok, "l'échec reste");
        }
    }

    /// Copie refusée : le bouton ne dit pas « Copié » (même s'il le disait encore), le message
    /// est au moins aussi gros que « Copié » et reste jusqu'au geste suivant.
    #[test]
    fn a_refused_copy_is_at_least_as_visible_and_stays() {
        for (c, button, ..) in [buttons()[0].clone(), buttons()[2].clone()] {
            let mut d = Drawn::new(&c, Spy::new(true)).armed();
            d.click(button);
            d.step(0.1, Vec::new());
            let copied = d.size(plain::COPIED);
            d.gestures = Box::new(Spy::new(false));
            d.step(1.1, Vec::new());
            d.click(plain::COPIED);
            for dt in [0.01, 1.0, 600.0] {
                d.step(dt, Vec::new());
                assert!(d.shows(plain::COPY_FAILED), "« {button} »");
                assert_eq!(d.shows(Spy::CAUSE), cfg!(target_os = "linux"));
                assert!(d.shows(button) && !d.shows(plain::COPIED), "« {button} »");
            }
            assert!(d.size(plain::COPY_FAILED) >= copied);
            d.gestures = Box::new(Spy::new(true));
            d.click(button);
            d.step(0.01, Vec::new());
            assert!(d.shows(plain::COPIED) && !d.shows(plain::COPY_FAILED));
        }
    }

    /// Le fond est la réponse au constat de la séance (« Copié » en petites lettres vertes, pas
    /// vu) : bouton entier en vert clair, bandeau d'échec entier en couleur d'erreur, texte
    /// sombre dessus. Lu dans la liste de dessin d'egui (rectangle sous le texte), sans GPU.
    #[test]
    fn the_confirmation_and_the_failure_have_a_filled_background() {
        for (c, button, ..) in [buttons()[0].clone(), buttons()[2].clone()] {
            let mut d = Drawn::new(&c, Spy::new(true)).armed();
            let usual = d.color(button).0;
            assert!(
                usual != brand::VERIFIED_TEXT && usual.a() == 255,
                "{usual:?}"
            );
            d.click(button);
            d.step(0.01, Vec::new());
            let want = (brand::VERIFIED_TEXT, brand::DEEP_SPACE);
            assert_eq!(d.color(plain::COPIED), want, "« {button} »");
            d.gestures = Box::new(Spy::new(false));
            d.step(3.0, Vec::new());
            // Gris de nouveau (plus clair qu'au départ : la souris est restée dessus).
            assert_ne!(d.color(button).0, brand::VERIFIED_TEXT, "retour");
            d.click(button);
            d.step(0.01, Vec::new());
            let want = (brand::ERROR, brand::DEEP_SPACE);
            assert_eq!(d.color(plain::COPY_FAILED), want, "« {button} »");
        }
    }

    /// Ce que le vrai presse-papiers prendrait, tel qu'un autre programme le lirait. macOS : la vraie
    /// écriture de l'application, sur un presse-papiers privé. Linux : la vraie copie aussi, relue par
    /// un second programme, avec un fichier pour presse-papiers. Ailleurs : ce que Windows recevrait
    /// (`system::clipboard_units`, sa seule source).
    fn clipboard_would_hold(text: &str) -> Option<String> {
        #[cfg(target_os = "macos")]
        {
            crate::macos::copied_to_a_private_board(text)
        }
        #[cfg(target_os = "linux")]
        {
            crate::linux_desktop::tests::copied_to_a_private_file(text)
        }
        #[cfg(not(any(target_os = "macos", target_os = "linux")))]
        {
            let units = crate::system::clipboard_units(text)?;
            let end = units.iter().position(|&u| u == 0).unwrap();
            Some(String::from_utf16(&units[..end]).unwrap())
        }
    }

    /// Presse-papiers simulé : prend ce que le vrai prendrait ([`clipboard_would_hold`]).
    struct ClipSpy(std::sync::Arc<std::sync::Mutex<Option<String>>>);

    impl Gestures for ClipSpy {
        fn copy(&mut self, text: &str) -> Result<(), String> {
            let held = clipboard_would_hold(text).ok_or("refusé")?;
            *self.0.lock().unwrap() = Some(held);
            Ok(())
        }

        fn open(&mut self, _: &CheckedUrl) -> Result<(), String> {
            Err("sans objet".into())
        }
    }

    /// « Copié » ne s'affiche que si le presse-papiers contient tout le texte reçu : un texte
    /// avec U+0000 (que le cœur classe bien « texte ») n'est pas copié du tout, et l'écran dit
    /// que la copie n'a pas pu se faire.
    #[test]
    fn copied_is_said_only_when_the_whole_text_is_in_the_clipboard() {
        for (raw, copied) in [
            ("Bonjour,\r\nà demain 😀\u{202E}\n", true),
            ("debut\0fin", false),
            ("\0", false),
            ("https://example.com/\0", false),
        ] {
            let c = Content::from_core(classify_delivered("note.txt", raw.as_bytes()));
            assert!(matches!(c, Content::Text { .. }), "{raw:?} : {c:?}");
            let clip = std::sync::Arc::new(std::sync::Mutex::new(None));
            let mut d = Drawn::new(&c, ClipSpy(clip.clone())).armed();
            let at = d.center(plain::COPY);
            d.step(0.1, vec![egui::Event::PointerMoved(at)]);
            d.step(0.1, vec![mouse(at, true)]);
            d.step(0.1, vec![mouse(at, false)]);
            d.step(0.1, Vec::new());
            assert_eq!(d.shows(plain::COPIED), copied, "{raw:?}");
            assert_eq!(d.shows(plain::COPY_FAILED), !copied, "{raw:?}");
            let got = clip.lock().unwrap().clone();
            assert_eq!(got, copied.then(|| raw.to_string()), "{raw:?}");
        }
    }

    /// Aucun texte de ces écrans ne nomme un expéditeur ni ne donne d'avis sur la sûreté du
    /// site ; libellés attendus présents.
    #[test]
    fn screens_say_nothing_about_safety_or_sender() {
        let mut all: Vec<String> = Vec::new();
        for c in [
            Content::from_core(classify_delivered("note.txt", b"Bonjour")),
            link("https://example.com/", "example.com"),
        ] {
            let ctx = egui::Context::default();
            let mut spy = Spy::new(true);
            let mut end = EndScreen {
                problem: Some(plain::LINK_OPEN_FAILED),
                ..Default::default()
            };
            let out = ctx.run_ui(egui::RawInput::default(), |ui| {
                body(ui, &c, &mut spy, &mut end)
            });
            all.extend(plain::shapes_text(&out));
            out.drop_without_applying_deltas();
        }
        all.extend(
            [
                plain::TEXT_LONG,
                plain::LINK_REFUSED,
                plain::COPY_FAILED,
                plain::COPIED,
            ]
            .map(String::from),
        );
        all.push(plain::also_saved("partage.txt"));
        let joined = all.join("\n");
        for w in [
            plain::TEXT_RECEIVED,
            plain::LINK_RECEIVED,
            plain::LINK_SITE,
            plain::LINK_ADDRESS,
            plain::LINK_CHECK,
            plain::OPEN_LINK,
            plain::COPY_ADDRESS,
            plain::COPY,
            "example.com",
        ] {
            assert!(joined.contains(w), "{w} absent : {joined}");
        }
        let lower = joined.to_lowercase();
        for bad in [
            "sécuris",
            "sûr",
            "vérifié",
            "fiable",
            "confiance",
            "danger",
            "expédi",
            "envoyé par",
            "de la part",
            "secure",
            "safe",
        ] {
            assert!(!lower.contains(bad), "« {bad} » : {joined}");
        }
        plain::assert_plain(&all, "texte ou lien reçu");
    }

    /// Garde lexicale (complément des essais ci-dessus, qui ne voient pas un appel ajouté
    /// ailleurs) : hors des modules d'essai, le presse-papiers et le navigateur ne sont appelés
    /// que par `SystemGestures` ; `perform` n'est appelée qu'une fois, sous `EndScreen::accepts`,
    /// qui commence par exiger `clicked()` ; le fichier livré n'est ouvert qu'une fois ; les
    /// effets injectés ne sont appelés que dans `perform` ; aucun interpréteur de commandes ni
    /// copie egui n'est employé.
    #[test]
    fn effects_are_reachable_only_from_a_click() {
        let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let code = |name: &str| -> String {
            let t = std::fs::read_to_string(src.join(name)).unwrap();
            t.split("#[cfg(test)]\nmod tests {")
                .next()
                .unwrap()
                .to_string()
        };
        for entry in std::fs::read_dir(&src).unwrap() {
            let path = entry.unwrap().path();
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            if !name.ends_with(".rs") {
                continue;
            }
            let c = code(&name);
            let rules: [(&str, &[&str]); 14] = [
                (
                    "open_web_address(",
                    &[
                        "win32.rs",
                        "macos.rs",
                        "linux_desktop.rs",
                        "system_absent.rs",
                        "received.rs",
                    ],
                ),
                (
                    "set_clipboard_text(",
                    &[
                        "win32.rs",
                        "macos.rs",
                        "linux_desktop.rs",
                        "system_absent.rs",
                        "received.rs",
                    ],
                ),
                ("ShellExecute", &["win32.rs", "received.rs"]),
                ("SetClipboardData", &["win32.rs"]),
                ("generalPasteboard", &["macos.rs"]),
                ("setString_forType", &["macos.rs"]),
                ("/usr/bin/open", &["macos.rs"]),
                ("xdg-open", &["linux_desktop.rs"]),
                ("\"gio\"", &["linux_desktop.rs"]),
                ("process_group", &["linux_desktop.rs"]),
                ("wl-copy", &["linux_desktop.rs"]),
                ("\"xclip\"", &["linux_desktop.rs"]),
                ("\"xsel\"", &["linux_desktop.rs"]),
                ("gnome-session-inhibit", &["linux_desktop.rs"]),
            ];
            for (needle, allowed) in rules {
                if !allowed.contains(&name.as_str()) {
                    assert!(!c.contains(needle), "{name} : {needle}");
                }
            }
            for needle in [
                "copy_text(",
                "OutputCommand::CopyText",
                "OpenUrl",
                "Command::new(\"cmd",
                "rundll32",
                "SEE_MASK_DOENVSUBST",
                "gestures.copy(",
                "gestures.open(",
            ] {
                assert!(!c.contains(needle), "{name} : {needle}");
            }
            if name != "received.rs" {
                assert!(
                    !c.contains("perform("),
                    "{name} : perform appelée hors de l'écran"
                );
            }
        }
        let r = code("received.rs");
        // Une seule définition et un seul appel de `perform`, sous `accepts`.
        let lines: Vec<&str> = r.lines().collect();
        let calls: Vec<usize> = lines
            .iter()
            .enumerate()
            .filter(|(_, l)| l.contains("perform(") && !l.trim_start().starts_with("///"))
            .map(|(i, _)| i)
            .collect();
        assert_eq!(calls.len(), 2, "{calls:?}");
        assert!(lines[calls[0]].contains("pub fn perform("));
        assert!(
            lines[calls[1] - 1].contains("if end.accepts(a, &r) {"),
            "{}",
            lines[calls[1] - 1]
        );
        let accepts = &r[r.find("fn accepts(").unwrap()..];
        assert!(accepts[..accepts.find("let ").unwrap()].contains("if !r.clicked() {"));
        // Octets classés : ceux de l'unique ouverture du fichier livré, jamais relus après le
        // contrôle de l'empreinte.
        let bare = crate::garde_systeme::sans_commentaires(&r);
        assert_eq!(bare.matches("open_without_writers").count(), 1);
        for needle in ["fs::read", "File::", "OpenOptions", "sha256_file"] {
            assert!(!bare.contains(needle), "{needle}");
        }
        // Les seuls autres `.open(` sont ceux du geste « Ouvrir le lien ».
        assert_eq!(
            bare.matches(".open(").count(),
            bare.matches("g.open(").count()
        );
        // Les effets injectés ne sont appelés que dans `perform` (et implémentés par
        // `SystemGestures`).
        let start = r.find("pub fn perform(").unwrap();
        let end = r.find("pub fn body(").unwrap();
        for needle in ["g.copy(", "g.open("] {
            for (i, _) in r.match_indices(needle) {
                assert!(i > start && i < end, "{needle} hors de perform");
            }
        }
        assert_eq!(r.matches("open_web_address(").count(), 1);
        // Un seul appel `ShellExecuteW`, avec la demande de `shell_open_request` et des
        // paramètres et un dossier nuls.
        let w = code("win32.rs");
        assert_eq!(w.matches("ShellExecuteW(").count(), 1);
        let call = &w[w.find("ShellExecuteW(").unwrap()..];
        let call = &call[..call.find("SW_SHOWNORMAL").expect("SW_SHOWNORMAL") + 13];
        for needle in ["verb.as_ptr()", "file.as_ptr()", "SW_SHOWNORMAL"] {
            assert!(call.contains(needle), "{needle} : {call}");
        }
        assert_eq!(call.matches("std::ptr::null()").count(), 2, "{call}");
        assert!(w.contains("let Some(req) = shell_open_request(url) else {"));
        // Mutant équivalent relevé (M18 : `url` au lieu de `req.file`, même chaîne après la
        // garde) : la demande reste la seule source des chaînes passées à l'appel.
        for needle in ["req.verb.encode_utf16()", "req.file.encode_utf16()"] {
            assert_eq!(w.matches(needle).count(), 1, "{needle}");
        }
        assert_eq!(r.matches("set_clipboard_text(").count(), 1);
        // Le presse-papiers ne reçoit que ce que `clipboard_units` rend.
        assert_eq!(w.matches("clipboard_units(text)").count(), 1);
        // macOS : un seul accès au presse-papiers général, une seule écriture, U+0000 refusé avant
        // d'effacer ; un seul programme lancé, l'adresse ne venant que de `shell_open_request`.
        let m = code("macos.rs");
        let m = crate::garde_systeme::sans_commentaires(&m);
        for needle in [
            "generalPasteboard()",
            "setString_forType(",
            "Command::new(",
            "Command::new(\"/usr/bin/open\")",
            "shell_open_request(url)",
        ] {
            assert_eq!(m.matches(needle).count(), 1, "macos.rs : {needle}");
        }
        let write = &m[m.find("fn write_text(").unwrap()..];
        let refusal = write.find("if text.contains(").unwrap();
        assert!(refusal < write.find("clearContents()").unwrap());
        // Linux : tout outil passe par `tool_command`, qui le lance directement ; l'adresse ne vient que
        // de `shell_open_request` ; U+0000 est refusé avant de lancer quoi que ce soit, et une copie
        // n'est faite que si le texte relu est le texte.
        let l = code("linux_desktop.rs");
        let l = l.split("pub(crate) mod tests {").next().unwrap();
        let l = crate::garde_systeme::sans_commentaires(l);
        for needle in [
            "Command::new(",
            "Command::new(tool)",
            "shell_open_request(url)",
        ] {
            assert_eq!(l.matches(needle).count(), 1, "linux_desktop.rs : {needle}");
        }
        for shell in ["\"sh\"", "\"bash\"", "/bin/", "\"-c\""] {
            assert!(!l.contains(shell), "linux_desktop.rs : {shell}");
        }
        let copy = &l[l.find("\nfn copy(").unwrap()..];
        let copy = &copy[..copy.find("\n}").unwrap()];
        assert!(copy.find("if text.contains(").unwrap() < copy.find("commands?").unwrap());
        assert_eq!(copy.matches("Ok(())").count(), 1);
        assert!(copy.contains("Some(held) if held == text.as_bytes() => return Ok(()),"));
        // L'adresse confiée au système ne vient que de `CheckedUrl`, qui ne se construit que
        // dans `recheck` après `parse_link`.
        assert_eq!(r.matches("CheckedUrl(l.url)").count(), 1);
        assert_eq!(
            r.matches("CheckedUrl(").count(),
            2,
            "définition et construction"
        );
        // Aucun effet de dessin différé (pas d'équivalent egui d'un effet de composition) :
        // `body` ne lit pas les entrées et ne donne pas le focus ; seul `EndScreen` lit l'horloge
        // et la répétition des touches.
        let b = &r[end..];
        for needle in [
            "ctx().input",
            "ui.input",
            "request_repaint",
            "memory",
            "focus()",
        ] {
            assert!(!b.contains(needle), "body : {needle}");
        }
    }
}
