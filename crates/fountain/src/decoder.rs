//! Décodeur d'un record : accumulation idempotente, décodage seulement sur ensemble nouveau.

use std::collections::BTreeMap;

use raptorq::{EncodingPacket, SourceBlockDecoder};

use crate::{esi, BlockParams, FountainError, SOURCE_BLOCK_NUMBER, SYMBOL_SIZE};

/// Résultat de [`BlockDecoder::push`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PushOutcome {
    /// Symbole nouveau, conservé.
    Accepted,
    /// Même ESI et mêmes octets que le symbole déjà conservé : ignoré.
    Duplicate,
    /// Même ESI mais octets différents : ignoré, le premier est gardé. Signale qu'un des deux
    /// a franchi le CRC en étant corrompu ; la vérification Merkle tranchera.
    Conflict,
    /// ESI >= 2^24 : refusé.
    InvalidEsi,
    /// Plafond mémoire atteint : refusé (voir [`BlockDecoder::with_symbol_limit`]).
    LimitReached,
}

/// État observable du décodeur. Aucun état ne signifie « vérifié ».
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DecodeStatus {
    /// Moins de K symboles distincts : aucun décodage n'est tenté.
    Collecting,
    /// Au moins K symboles et ensemble jamais essayé : `try_decode` va tenter.
    Ready,
    /// Dernière tentative en échec (rang insuffisant) ; attend de nouveaux symboles.
    Failed,
    /// Dernière tentative résolue mais bourrage final non nul : symboles corrompus probables.
    /// Attend de nouveaux symboles ou un retrait ([`BlockDecoder::remove`]).
    Inconsistent,
    /// Dernière tentative résolue et restituée ; résultat **non vérifié** (Merkle ailleurs).
    Decoded,
}

/// Compteurs cumulés, pour métriques RX.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct DecoderStats {
    pub duplicates: u64,
    pub conflicts: u64,
    pub invalid_esi: u64,
    pub refused_limit: u64,
    pub attempts: u64,
    pub failures: u64,
    pub inconsistent: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AttemptResult {
    Failed,
    Inconsistent,
    Decoded,
}

/// Décodeur RaptorQ d'un record de longueur F connue.
///
/// Les symboles sont gardés dans l'ordre des ESI (déterministe, indépendant de l'ordre
/// d'arrivée) et un `SourceBlockDecoder` neuf est construit à chaque tentative : `raptorq`
/// reconstruit de toute façon sa matrice à chaque appel, et garder nos propres symboles
/// permet de retirer un ESI suspect (quarantaine) ou de les persister.
#[derive(Debug, Clone)]
pub struct BlockDecoder {
    params: BlockParams,
    symbols: BTreeMap<u32, [u8; SYMBOL_SIZE]>,
    source_count: u32,
    symbol_limit: usize,
    /// Incrémenté à chaque modification de l'ensemble de symboles.
    generation: u64,
    last_attempt: Option<(u64, AttemptResult)>,
    stats: DecoderStats,
}

impl BlockDecoder {
    /// Décodeur pour un record de `record_len` octets, avec le plafond par défaut
    /// K + max(K, 64) symboles distincts.
    pub fn new(record_len: u64) -> Result<BlockDecoder, FountainError> {
        let params = BlockParams::new(record_len)?;
        let k = params.k() as usize;
        Ok(Self::build(params, k + k.max(64)))
    }

    /// Décodeur avec plafond explicite de symboles distincts conservés (au moins K).
    ///
    /// Le plafond borne la mémoire (256 octets par symbole) face à un flux de réparations
    /// sans fin ; au-delà de K + quelques symboles, un échec de décodage n'est plus une
    /// question de rang et des symboles supplémentaires n'aident plus.
    pub fn with_symbol_limit(record_len: u64, limit: usize) -> Result<BlockDecoder, FountainError> {
        let params = BlockParams::new(record_len)?;
        let k = params.k() as usize;
        Ok(Self::build(params, limit.max(k)))
    }

    fn build(params: BlockParams, symbol_limit: usize) -> BlockDecoder {
        BlockDecoder {
            params,
            symbols: BTreeMap::new(),
            source_count: 0,
            symbol_limit,
            generation: 0,
            last_attempt: None,
            stats: DecoderStats::default(),
        }
    }

    /// Paramètres RaptorQ du record.
    pub fn params(&self) -> &BlockParams {
        &self.params
    }

    /// K : nombre de symboles sources.
    pub fn k(&self) -> u32 {
        self.params.k()
    }

    /// Ajoute un symbole. Idempotent : un ESI déjà présent ne modifie rien et ne provoque
    /// aucune nouvelle tentative de décodage. Ne panique jamais.
    pub fn push(&mut self, esi: u32, symbol: &[u8; SYMBOL_SIZE]) -> PushOutcome {
        if esi::validate(esi).is_err() {
            self.stats.invalid_esi += 1;
            return PushOutcome::InvalidEsi;
        }
        if let Some(existing) = self.symbols.get(&esi) {
            if existing == symbol {
                self.stats.duplicates += 1;
                return PushOutcome::Duplicate;
            }
            self.stats.conflicts += 1;
            return PushOutcome::Conflict;
        }
        if self.symbols.len() >= self.symbol_limit {
            self.stats.refused_limit += 1;
            return PushOutcome::LimitReached;
        }
        self.symbols.insert(esi, *symbol);
        if self.params.is_source(esi) {
            self.source_count += 1;
        }
        self.generation += 1;
        PushOutcome::Accepted
    }

    /// Retire un symbole (quarantaine après échec Merkle). Retourne vrai s'il était présent.
    pub fn remove(&mut self, esi: u32) -> bool {
        if self.symbols.remove(&esi).is_some() {
            if self.params.is_source(esi) {
                self.source_count -= 1;
            }
            self.generation += 1;
            true
        } else {
            false
        }
    }

    /// Vrai si l'ESI est déjà conservé.
    pub fn contains(&self, esi: u32) -> bool {
        self.symbols.contains_key(&esi)
    }

    /// Nombre de symboles distincts conservés.
    pub fn symbols_received(&self) -> u32 {
        // Borné par le plafond, lui-même raisonnable ; saturation par prudence sur 32 bits.
        u32::try_from(self.symbols.len()).unwrap_or(u32::MAX)
    }

    /// Nombre de symboles sources (ESI < K) distincts conservés.
    pub fn source_symbols_received(&self) -> u32 {
        self.source_count
    }

    /// ESI conservés, en ordre croissant (pour persistance ou diagnostic).
    pub fn esis(&self) -> impl Iterator<Item = u32> + '_ {
        self.symbols.keys().copied()
    }

    /// Compteurs cumulés.
    pub fn stats(&self) -> DecoderStats {
        self.stats
    }

    /// État courant.
    pub fn status(&self) -> DecodeStatus {
        if self.symbols.len() < self.params.k() as usize {
            return DecodeStatus::Collecting;
        }
        match self.last_attempt {
            Some((generation, result)) if generation == self.generation => match result {
                AttemptResult::Failed => DecodeStatus::Failed,
                AttemptResult::Inconsistent => DecodeStatus::Inconsistent,
                AttemptResult::Decoded => DecodeStatus::Decoded,
            },
            _ => DecodeStatus::Ready,
        }
    }

    /// Tente de restituer exactement F octets.
    ///
    /// Ne fait rien (retourne `None`) s'il y a moins de K symboles, ou si l'ensemble n'a pas
    /// changé depuis la tentative précédente — y compris après un succès : le record n'est
    /// rendu qu'une fois par ensemble de symboles. Le résultat n'est **pas vérifié** : il doit
    /// passer la preuve Merkle avant tout commit (DOSSIER §7).
    pub fn try_decode(&mut self) -> Option<Vec<u8>> {
        if self.status() != DecodeStatus::Ready {
            return None;
        }
        self.stats.attempts += 1;
        let (result, record) = self.attempt();
        if result == AttemptResult::Failed {
            self.stats.failures += 1;
        } else if result == AttemptResult::Inconsistent {
            self.stats.inconsistent += 1;
        }
        self.last_attempt = Some((self.generation, result));
        record
    }

    fn attempt(&self) -> (AttemptResult, Option<Vec<u8>>) {
        let oti = self.params.oti();
        let padded_len = self.params.padded_len();
        let mut inner = SourceBlockDecoder::new(SOURCE_BLOCK_NUMBER, &oti, padded_len as u64);
        let packets = self.symbols.iter().filter_map(|(&esi, sym)| {
            // Les ESI conservés ont été validés à l'entrée ; filter_map par défense.
            esi::to_payload_id(esi)
                .ok()
                .map(|id| EncodingPacket::new(id, sym.to_vec()))
        });
        let Some(mut data) = inner.decode(packets) else {
            return (AttemptResult::Failed, None);
        };
        if data.len() != padded_len {
            return (AttemptResult::Inconsistent, None);
        }
        // Le bourrage F..K*T est nul chez tout émetteur conforme et n'est couvert par aucune
        // preuve Merkle : un octet non nul trahit un symbole corrompu passé au travers du CRC.
        let f = self.params.record_len_usize();
        if data[f..].iter().any(|&b| b != 0) {
            return (AttemptResult::Inconsistent, None);
        }
        data.truncate(f);
        (AttemptResult::Decoded, Some(data))
    }
}
