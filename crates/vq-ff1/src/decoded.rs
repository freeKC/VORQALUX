//! Vue en lecture seule d'un état FF1 décodé (étape MIG-7b de `docs/product/SDK_ARCHITECTURE.md`
//! § 17) : ce que l'ingestion du transport (`vq-rx` : `Ff1Ingest::ingest_state`,
//! `MultiCollector::ingest_state`) lit d'un état sorti du décodeur, sans dépendre du décodeur.
//!
//! Le décodeur FF1 de `vq-fast` implémente ce trait pour `vq_fast::ff1::StateDecoded`. Une
//! implémentation rend des références vers ses propres données : aucune allocation, aucune copie.

use crate::banner::Ff1Header;

/// État FF1 décodé vu par l'ingestion : session de l'état, compteur, nombre de blocs de l'état et
/// charges des blocs décodés, par rang croissant.
pub trait DecodedStateView {
    /// Session sous laquelle l'état a été décodé (bandeau de CET état : format, drapeaux,
    /// étiquette) ; l'ingestion lit l'étiquette ici, jamais la session courante du récepteur.
    fn session(&self) -> &Ff1Header;

    /// Compteur de l'état, tel que le donne le compte rendu du décodeur.
    fn counter(&self) -> u32;

    /// Blocs de l'état, décodés ou perdus (compte rendu du décodeur).
    fn block_count(&self) -> usize;

    /// Blocs décodés.
    fn decoded_count(&self) -> usize;

    /// Charge complète (`8 + 256·m` octets) du bloc décodé de rang `i` parmi les blocs décodés
    /// (`i < decoded_count()`, ordre des rangs croissants) ; panique au-delà, comme un indice de
    /// tranche.
    fn decoded_payload(&self, i: usize) -> &[u8];
}
