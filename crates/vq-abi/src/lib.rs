//! Couche commune des liaisons de VORQALUX (nom PROVISOIRE, étape MIG-10a de
//! `docs/product/SDK_ARCHITECTURE.md` § 17), sans JNI ni code non sûr : ce que les deux liaisons
//! JNI (`crates/ffi`, `crates/ffi-tx`) recopiaient, et ce dont l'ABI C et une liaison WebAssembly
//! auront besoin.
//!
//! - [`HandleTable`] : table de poignées opaques (entiers ≥ 1, jamais réutilisés), numérotées
//!   par un compteur UNIQUE pour toute la bibliothèque, quelles que soient la table et la sorte
//!   d'objet : dans une bibliothèque qui réunirait réception et émission, une poignée de l'une ne
//!   peut pas désigner un objet de l'autre.
//! - [`panic_text`], [`guard`] : texte d'une charge de panique, exécution gardée (une panique
//!   devient une erreur, jamais un déroulement qui traverse la frontière).
//! - [`copy_out`] : sortie en deux temps sur une tranche de l'appelant (taille nécessaire rendue,
//!   rien d'écrit si la tranche est trop petite).
//! - [`status`] : table numérique UNIQUE des codes de retour de l'ABI C 3.0 et de la future liaison
//!   JNI 3 (étape MIG-10c, ADR 0018), et correspondance des codes textuels des runtimes.
//! - [`set_last_error`], [`last_error`], [`set_last_status`], [`last_status`] : message et code de
//!   la dernière erreur, par fil (et par bibliothèque qui lie cette crate).
//!
//! Couche 4 (« exposition ») : aucune dépendance, ni d'émission ni de réception (règles DEP-1 et
//! DEP-2) ; bibliothèque standard seule.

#![forbid(unsafe_code)]

mod guard;
mod handles;
mod last_error;
mod output;
pub mod status;

pub use guard::{guard, panic_text, NON_TEXT_PANIC};
pub use handles::HandleTable;
pub use last_error::{last_error, last_status, set_last_error, set_last_status};
pub use output::copy_out;
