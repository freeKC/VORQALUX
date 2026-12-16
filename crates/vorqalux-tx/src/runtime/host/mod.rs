//! Émission « tirée » par l'hôte (étape MIG-10b) : moteur d'une émission FF1 dont l'hôte fournit
//! la zone d'affichage, les tampons des états et les instants de synchronisation verticale
//! ([`engine::TxEngine`]), réglages de cette émission ([`settings::EmitSettings`]) et erreurs à
//! code stable ([`error::TxCoreError`]). Descendu de la liaison JNI d'émission `vq-ffi-tx`, qui
//! le réexporte sous ses anciens chemins ; employé aussi par l'ABI C d'émission. EXPÉRIMENTAL,
//! INSTABLE, comme tout le module `runtime`.

pub mod engine;
pub mod error;
pub mod settings;
