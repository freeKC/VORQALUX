//! Encodeur d'un record : accès direct à n'importe quel ESI < 2^24.

use raptorq::SourceBlockEncoder;

use crate::{
    esi, BlockParams, EncodingPlan, FountainError, MAX_ESI, SOURCE_BLOCK_NUMBER, SYMBOL_SIZE,
};

/// Encodeur RaptorQ d'un record (un bloc source, SBN = 0).
///
/// La création résout une fois les symboles intermédiaires ; ensuite chaque symbole de
/// réparation coûte une seule combinaison XOR de quelques symboles intermédiaires
/// (RFC 6330 §5.3.5.3), quel que soit son ESI : aucune plage n'est régénérée.
#[derive(Clone)]
pub struct BlockEncoder {
    params: BlockParams,
    /// Record bourré de zéros jusqu'à K*T : sert les symboles sources par simple tranche.
    padded: Vec<u8>,
    inner: SourceBlockEncoder,
}

impl std::fmt::Debug for BlockEncoder {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("BlockEncoder")
            .field("params", &self.params)
            .finish_non_exhaustive()
    }
}

impl BlockEncoder {
    /// Encode un record de F octets avec le plan partagé (cache de processus) de son K.
    pub fn new(record: &[u8]) -> Result<BlockEncoder, FountainError> {
        let params = BlockParams::new(record.len() as u64)?;
        let plan = EncodingPlan::cached(params.k())?;
        Self::build(params, record, &plan)
    }

    /// Encode un record avec un plan fourni par l'appelant (doit avoir été calculé pour le même K).
    pub fn with_plan(record: &[u8], plan: &EncodingPlan) -> Result<BlockEncoder, FountainError> {
        let params = BlockParams::new(record.len() as u64)?;
        Self::build(params, record, plan)
    }

    fn build(
        params: BlockParams,
        record: &[u8],
        plan: &EncodingPlan,
    ) -> Result<BlockEncoder, FountainError> {
        // `with_encoding_plan` panique si le plan ne correspond pas au K du bloc :
        // on vérifie avant l'appel.
        if plan.k() != params.k() {
            return Err(FountainError::PlanMismatch {
                plan_k: plan.k(),
                block_k: params.k(),
            });
        }
        // Bourrage final à zéro (DOSSIER §6, RFC 6330 §4.4.1.2) jusqu'à K*T octets.
        let mut padded = vec![0u8; params.padded_len()];
        padded[..record.len()].copy_from_slice(record);
        let inner = SourceBlockEncoder::with_encoding_plan(
            SOURCE_BLOCK_NUMBER,
            &params.oti(),
            &padded,
            plan.inner(),
        );
        Ok(BlockEncoder {
            params,
            padded,
            inner,
        })
    }

    /// Paramètres RaptorQ du record.
    pub fn params(&self) -> &BlockParams {
        &self.params
    }

    /// K : nombre de symboles sources.
    pub fn k(&self) -> u32 {
        self.params.k()
    }

    /// Symbole d'ESI `esi` : tranche du record (bourrée de zéros) si ESI < K, réparation sinon.
    ///
    /// # Panics
    /// Si `esi > 0xffffff`. L'ESI est choisi par l'émetteur lui-même (DOSSIER §7.1 boucle
    /// avant 2^24) : un dépassement est un bogue de l'ordonnanceur, pas une donnée externe.
    /// Utiliser [`BlockEncoder::try_symbol`] pour un ESI non maîtrisé.
    pub fn symbol(&self, esi: u32) -> [u8; SYMBOL_SIZE] {
        match self.try_symbol(esi) {
            Ok(sym) => sym,
            Err(_) => panic!("ESI {esi:#x} hors du domaine 24 bits (max {MAX_ESI:#x})"),
        }
    }

    /// Variante sans panique de [`BlockEncoder::symbol`].
    pub fn try_symbol(&self, esi: u32) -> Result<[u8; SYMBOL_SIZE], FountainError> {
        let mut out = [0u8; SYMBOL_SIZE];
        self.symbol_into(esi, &mut out)?;
        Ok(out)
    }

    /// Écrit le symbole d'ESI `esi` dans `out`.
    pub fn symbol_into(&self, esi: u32, out: &mut [u8; SYMBOL_SIZE]) -> Result<(), FountainError> {
        let esi = esi::validate(esi)?;
        if self.params.is_source(esi) {
            // esi < K <= 56403 : l'offset tient largement dans usize.
            let start = esi as usize * SYMBOL_SIZE;
            out.copy_from_slice(&self.padded[start..start + SYMBOL_SIZE]);
            return Ok(());
        }
        // `repair_packets(r, 1)` produit l'ESI K + r, avec ISI = r + K' (RFC 6330 §5.3.1 :
        // ISI = ESI + K' - K) : c'est bien la réparation RFC de cet ESI, pas l'ISI brut.
        let repair_index = esi - self.params.k();
        let packets = self.inner.repair_packets(repair_index, 1);
        let packet = packets.first().ok_or(FountainError::UnexpectedMapping(
            "raptorq n'a produit aucun symbole",
        ))?;
        if packet.payload_id().encoding_symbol_id() != esi
            || packet.payload_id().source_block_number() != SOURCE_BLOCK_NUMBER
        {
            return Err(FountainError::UnexpectedMapping(
                "ESI produit par raptorq différent",
            ));
        }
        if packet.data().len() != SYMBOL_SIZE {
            return Err(FountainError::UnexpectedMapping(
                "taille de symbole raptorq différente",
            ));
        }
        out.copy_from_slice(packet.data());
        Ok(())
    }
}
