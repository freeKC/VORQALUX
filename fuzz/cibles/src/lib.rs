//! Cibles de fuzzing de VORQALUX (`IND-I5-04`), en Rust stable.
//!
//! Une cible est une fonction `cible_xxx(&[u8])` qui passe des octets quelconques à une interface
//! réelle d'une crate du dépôt. Elle ne doit jamais paniquer, tourner sans fin ni allouer sans
//! borne ; quand une propriété plus forte se vérifie (aller-retour, deux lectures qui s'accordent,
//! jamais de fichier publié au SHA-256 faux), elle la vérifie : une propriété violée est une
//! panique, donc un plantage pour l'outil de fuzzing.
//!
//! La liste [`CIBLES`] sert aux essais stables (`tests/essais.rs`), au programme `graines` et aux
//! enveloppes libFuzzer du dossier parent. Voir `fuzz/README.md`.

#![deny(unsafe_code)]

pub mod contenu;
pub mod emetteur;
pub mod fil;
pub mod format_ff1;
pub mod graines;
pub mod hote;
pub mod image;
pub mod lecture;
pub mod transport;

// Décodage MJPEG du récepteur webcam : mêmes sources, sans le reste de l'application (accès aux
// périphériques). `mjpeg_linux` n'a rien de propre à Linux que son choix de bibliothèque.
#[path = "../../../apps/webcam-rx/src/mjpeg.rs"]
#[allow(dead_code)]
mod mjpeg;
#[path = "../../../apps/webcam-rx/src/mjpeg_linux.rs"]
mod mjpeg_linux;

/// Une cible : son nom (celui de son enveloppe et de son dossier de graines), sa fonction, et la
/// plus longue entrée utile, en octets.
pub struct Cible {
    /// Nom.
    pub nom: &'static str,
    /// Fonction.
    pub f: fn(&[u8]),
    /// Longueur maximale conseillée des entrées (`-max_len` de libFuzzer).
    pub max: usize,
}

macro_rules! cibles {
    ($($module:ident :: $f:ident, $nom:literal, $max:expr;)*) => {
        $(pub use $module::$f;)*
        /// Toutes les cibles.
        pub const CIBLES: &[Cible] = &[$(Cible { nom: $nom, f: $f, max: $max }),*];
    };
}

cibles! {
    fil::cible_reed_solomon, "reed_solomon", 1024;
    fil::cible_paquet_v1, "paquet_v1", 256;
    fil::cible_paquet_v2, "paquet_v2", 640;
    fil::cible_paquet_e3, "paquet_e3", 320;
    fil::cible_manifeste, "manifeste", 320;
    contenu::cible_nom_fichier, "nom_fichier", 512;
    contenu::cible_merkle, "merkle", 1500;
    contenu::cible_catalogue_d1, "catalogue_d1", 4096;
    contenu::cible_contenu_livre, "contenu_livre", 4096;
    format_ff1::cible_bandeau_ff1, "bandeau_ff1", 64;
    format_ff1::cible_bloc_ff1, "bloc_ff1", 2100;
    format_ff1::cible_programme_ff1, "programme_ff1", 300;
    format_ff1::cible_bloc_ldpc, "bloc_ldpc", 2048;
    transport::cible_fontaine, "fontaine", 1024;
    transport::cible_recepteur_v1, "recepteur_v1", 1024;
    transport::cible_ingestion_ff1, "ingestion_ff1", 1024;
    transport::cible_reprise_session, "reprise_session", 1024;
    image::cible_image_ff1, "image_ff1", 1024;
    image::cible_image_brute, "image_brute", 4100;
    image::cible_image_p0, "image_p0", 512;
    image::cible_geometrie_image, "geometrie_image", 2048;
    image::cible_mjpeg, "mjpeg", 8192;
    hote::cible_config_json, "config_json", 2048;
    hote::cible_interface_c, "interface_c", 1024;
    hote::cible_jeu_de_captures, "jeu_de_captures", 2048;
    hote::cible_etat_emetteur, "etat_emetteur", 1024;
}
