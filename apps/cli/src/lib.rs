//! `vorqalux` : interface en ligne de commande de VORQALUX (DOSSIER §9, RECHERCHE_V2 §7).
//!
//! Sous-commandes : `inspect`, `export-frames`, `decode-frames`, `analyze-frames` (diagnostic
//! image par image d'un enregistrement de la caméra du récepteur), `sim` (boucle optique
//! synthétique complète), `logical` (transport logique sans optique), `fast-logical`
//! (transport du profil rapide FF1 en simulation logique, ADR 0012 lot L4), `fast-decode`
//! (récepteur hors ligne du profil rapide sur un jeu `vqlab-capture-1`, lot L6), `fast-synth`
//! (cachée : caméra synthétique qui écrit un tel jeu, outil de test du lot L6, pas une mesure),
//! `bench` et `analyze-trace` (entonnoir de débits d'une ou plusieurs traces du récepteur,
//! rapproché du bilan et du journal de l'émetteur, docs/TRACE_FUNNEL.md).
//!
//! La bibliothèque expose chaque sous-commande comme une fonction `run` qui rend un rapport
//! sérialisable : le binaire n'est qu'une couche d'analyse des arguments et d'affichage, et
//! les tests de bout en bout peuvent appeler les mêmes fonctions ou lancer le binaire.
//!
//! Aucune sous-commande n'ouvre de socket ni n'accède au réseau. Les rapports de `sim` et
//! `logical` sont des résultats de simulation, jamais des mesures matérielles.

// `unsafe` interdit partout sauf dans `affinity` (appels système d'épinglage des fils, déclarés à
// la main, lot L8b), qui le permet explicitement.
#![deny(unsafe_code)]

pub mod affinity;
pub mod analyze;
pub mod bench;
pub mod capture;
pub mod cli;
pub mod common;
pub mod decode;
pub mod emission;
pub mod export;
pub mod fastdecode;
pub mod fastlogical;
pub mod fastrealtime;
pub mod fastsynth;
pub mod fasttypes;
pub mod framedir;
pub mod inspect;
pub mod logical;
pub mod optical;
pub mod packets;
pub mod rxdrive;
pub mod screen;
pub mod sim;
pub mod trace;
pub mod trace_analysis;

pub use common::CliError;
