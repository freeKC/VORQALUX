//! Récepteur VORQALUX en WebAssembly, EXPÉRIMENTAL (IND-I3-01, IND-I3-03) : module chargé par le
//! composant `<vorqalux-receiver>` (`web/receiver/vorqalux-receiver.js`), dans un Worker, sur un
//! seul fil. Images de caméra (plan de luminance ou RGBA) → fichier reconstruit et vérifié
//! (SHA-256 égal au manifeste), sans réseau, sans fichier, sans horloge système.
//!
//! * [`moteur`] : la session de réception en Rust pur (testable en natif) : chaîne de réception
//!   de l'application Android, consentement avant toute écriture, mémoire bornée ;
//! * [`exports`] : interface C du module (sans wasm-bindgen).

#![deny(unsafe_code)]

pub mod exports;
pub mod moteur;
