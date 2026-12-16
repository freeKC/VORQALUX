//! `vq-web-tx` : émetteur VORQALUX en WebAssembly, EXPÉRIMENTAL (IND-I3-02).
//!
//! Module `wasm32-unknown-unknown` sans wasm-bindgen, chargé par le composant
//! `<vorqalux-sender>` (`web/sender/vorqalux-sender.js`) dans un Worker : il prépare un fichier
//! reçu en mémoire et rend, état après état, l'image FF1 à afficher en pixels physiques exacts.
//! Il émet EXACTEMENT le format optique de l'émetteur Android (aucun format nouveau, aucun format
//! modifié ; l'en-tête commun IND-I3-00 reste ouvert) avec les défauts du parcours simple
//! « Envoyer » ([`reglages`]), trame décidée par la règle partagée
//! `vorqalux_tx::runtime::surface::fit_surface` ([`moteur`]).
//!
//! * [`reglages`] : défauts du téléphone, tenue en temps (`hold_for`) ;
//! * [`moteur`] : préparation, démarrage dans une zone, état suivant, changement de taille ;
//! * [`exports`] : fonctions C du module, une seule importation (`vorqalux.progress`).
//!
//! Sans canal retour : l'émetteur est aveugle, aucune requête réseau, aucun récepteur dans le
//! graphe (la façade `vorqalux-tx` seule, sans ses features `threads` ni `timing`).

#![deny(unsafe_code)]

pub mod exports;
pub mod moteur;
pub mod reglages;

pub use moteur::{Engine, PixelFormat, PrepareInfo, StateMeta, MAX_FILE_BYTES};
