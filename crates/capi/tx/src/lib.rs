//! Bibliothèque C d'ÉMISSION de VORQALUX (`vorqalux_tx` : `libvorqalux_tx.so`,
//! `vorqalux_tx.dll`), fonctions `vqtx_*` de `crates/capi/include/vorqalux.h`, ABI 3.1
//! EXPÉRIMENTALE (étape MIG-10d de `docs/product/SDK_ARCHITECTURE.md` § 17 ; décisions :
//! `docs/adr/0018-abi-c-experimentale.md`).
//!
//! Couche 4 (exposition) au-dessus du moteur de l'émission tirée par l'hôte de la façade
//! `vorqalux-tx` (`runtime::host`, celui de l'application Android), sans logique d'émission
//! propre : profil FF1, préparation d'un fichier ou d'octets, prévisualisation, démarrage dans une
//! zone, états écrits dans les tampons de l'hôte, décision d'affichage à chaque synchronisation
//! verticale, arrêt immédiat depuis tout fil, bilan.
//!
//! * [`types`] : structures `repr(C)` et constantes de l'en-tête ;
//! * [`sender`] : cœur en Rust sûr (poignées, horloge de l'hôte, plateforme de l'ABI C) ;
//! * [`exports`] : points d'entrée `extern "C"` ;
//! * [`jni_sdk`] : liaison JNI du SDK Kotlin (`com.vorqalux.sdk.internal.TxNative`, MIG-10e), sur les
//!   mêmes poignées ; avec [`exports`], seuls modules où `unsafe` est permis.
//!
//! L'émetteur est aveugle : aucun réseau, aucune information de réception ; le journal
//! d'émission n'est écrit que dans le fichier local demandé par l'hôte.

pub mod exports;
pub mod jni_sdk;
pub mod sender;
pub mod types;

#[cfg(test)]
#[path = "../../testsupport/ccomp.rs"]
mod ccomp;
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
