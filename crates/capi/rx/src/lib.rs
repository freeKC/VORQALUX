//! Bibliothèque C de RÉCEPTION de VORQALUX (`vorqalux_rx` : `libvorqalux_rx.so`,
//! `vorqalux_rx.dll`), fonctions `vqrx_*` de `crates/capi/include/vorqalux.h`, ABI 3.5
//! EXPÉRIMENTALE (étape MIG-10c de `docs/product/SDK_ARCHITECTURE.md` § 17 ; décisions :
//! `docs/adr/0018-abi-c-experimentale.md`).
//!
//! Couche 4 (exposition) au-dessus de la session rapide FF1 du runtime de la façade `vorqalux-rx`
//! (`runtime::fast::FastSession`), sans logique de réception propre : la bibliothèque traduit
//! des structures C en appels du runtime et ses résultats en codes de la table unique
//! (`vq_abi::status`). Seul le profil FF1 est exposé (P0 : liaison JNI historique seulement).
//!
//! * [`types`] : structures `repr(C)` et constantes de l'en-tête ;
//! * [`receiver`] : cœur en Rust sûr (configuration, consentement, poignées, finalisation) ;
//! * [`exports`] : points d'entrée `extern "C"` ;
//! * [`jni_sdk`] : liaison JNI du SDK Kotlin (`com.vorqalux.sdk.internal.RxNative`, MIG-10e), sur les
//!   mêmes poignées ; avec [`exports`], seuls modules où `unsafe` est permis.
//!
//! Aucun réseau, aucun canal retour : la bibliothèque ne fait que lire des images fournies par
//! l'hôte et écrire dans le magasin qu'il désigne, après son accord.

pub mod exports;
pub mod jni_sdk;
pub mod receiver;
pub mod types;

#[cfg(test)]
#[path = "../../testsupport/ccomp.rs"]
mod ccomp;
#[cfg(test)]
#[path = "../../testsupport/contenu_livre.rs"]
mod contenu_livre;
#[cfg(test)]
mod entete;
#[cfg(test)]
#[path = "../../testsupport/entete_checks.rs"]
mod entete_checks;
#[cfg(test)]
#[path = "../../testsupport/entete_parse.rs"]
mod entete_parse;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_abi31;
#[cfg(test)]
mod tests_abi34;
#[cfg(test)]
mod tests_abi35;
