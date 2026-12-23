//! États, compteurs et instantané de progression (DOSSIER §8.1, RECHERCHE_V2 §6.1).
//!
//! Tout ce qui est exposé ici est un fait mesuré : aucun compteur n'est estimé ni simulé. La
//! progression principale est la somme exacte des longueurs réelles des chunks VERIFIED.

#[cfg(feature = "fs")]
use std::path::PathBuf;

use serde::{Serialize, Serializer};

/// État global du récepteur (DOSSIER §8.1). LOST et THERMAL relèvent de la couche capture,
/// qui n'existe pas dans cette crate.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum RxState {
    Searching,
    ManifestPending,
    AwaitConfirmation,
    Receiving,
    FinalVerify,
    Complete,
    Paused,
    LowStorage,
    Error,
}

/// État d'un chunk. PARTIAL : au moins un symbole persisté ; VERIFIED : preuve Merkle passée
/// et entrée durable dans commits.log.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
#[repr(u8)]
pub enum ChunkState {
    #[default]
    Missing = 0,
    Partial = 1,
    Decoding = 2,
    Verified = 3,
    Quarantined = 4,
}

impl ChunkState {
    pub(crate) fn index(self) -> usize {
        self as usize
    }

    /// Gravité pour l'agrégation de la carte : une cellule montre son pire chunk, pour qu'un
    /// trou ou une quarantaine reste visible même dans une cellule presque vérifiée.
    pub(crate) fn severity(self) -> u8 {
        match self {
            ChunkState::Verified => 0,
            ChunkState::Decoding => 1,
            ChunkState::Partial => 2,
            ChunkState::Missing => 3,
            ChunkState::Quarantined => 4,
        }
    }
}

/// Nombre de chunks par état.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize)]
pub struct ChunkCounts {
    pub missing: u32,
    pub partial: u32,
    pub decoding: u32,
    pub verified: u32,
    pub quarantined: u32,
}

impl ChunkCounts {
    pub(crate) fn from_array(c: &[u32; 5]) -> ChunkCounts {
        ChunkCounts {
            missing: c[0],
            partial: c[1],
            decoding: c[2],
            verified: c[3],
            quarantined: c[4],
        }
    }
}

/// Cellule de la carte agrégée (au plus 512 cellules).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct ChunkCell {
    /// Premier chunk de la cellule.
    pub first: u32,
    /// Nombre de chunks agrégés.
    pub count: u32,
    /// Pire état de la cellule (voir [`ChunkState`]).
    pub worst: ChunkState,
    /// Chunks vérifiés de la cellule.
    pub verified: u32,
}

/// Nombre maximal de cellules de la carte des chunks (DOSSIER §10).
pub const MAX_MAP_CELLS: u32 = 512;

/// Compteurs exacts depuis l'ouverture du récepteur. Chaque compteur mesure un événement
/// distinct ; aucun n'est déduit d'un autre par estimation.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Counters {
    // --- Entrée ---
    /// Paquets V1 aux champs valides remis à `ingest_v1`.
    pub packets_accepted: u64,
    /// Paquets ou symboles aux champs invalides (règles de vq-wire).
    pub packets_invalid: u64,
    pub packets_idle: u64,
    pub packets_ignored_paused: u64,
    /// Symboles complets remis par le chemin bulk (`ingest_symbol`).
    pub bulk_symbols_received: u64,
    /// Manifestes complets remis par le chemin bulk.
    pub bulk_manifests_received: u64,

    // --- Fragments V1 ---
    pub fragments_new: u64,
    pub fragments_duplicate: u64,
    /// Copies d'un fragment différentes d'une copie déjà reçue.
    pub fragment_conflicts: u64,
    /// Versions conflictuelles refusées au-delà du nombre de versions gardées.
    pub fragment_versions_refused: u64,
    /// Fragments d'un chunk déjà VERIFIED (ignorés sans assemblage).
    pub fragments_for_verified_chunks: u64,
    /// Symboles retenus en quarantaine d'assemblage (conflit non tranché).
    pub assembly_quarantined_symbols: u64,
    /// Évictions LRU de symboles incomplets (fragments perdus) et complets (déjà livrés).
    pub assembly_evictions_incomplete: u64,
    pub assembly_evictions_complete: u64,
    /// Fragments perdus dans les évictions de symboles incomplets (ni persistés auparavant, ni
    /// écrits dans le magasin à l'éviction : réparations, session inactive, plafonds, erreur).
    pub fragments_evicted: u64,
    /// Fragments écrits dans le magasin de la session (symboles sources incomplets).
    pub fragments_persisted: u64,
    /// Enregistrements de fragments écrits (un par symbole évincé, plus un par version en
    /// conflit).
    pub fragment_records_written: u64,
    /// Fragments à persister refusés par un plafond (par bloc ou disque temporaire).
    pub fragments_refused_cap: u64,
    /// Fragments persistés relus pour amorcer un nouvel assemblage.
    pub fragments_restored: u64,
    /// Symboles complétés dont l'assemblage avait été amorcé par des fragments persistés.
    pub symbols_completed_from_persisted: u64,
    /// Relectures de l'index des fragments persistés d'un bloc (balayage de son segment).
    pub fragment_index_loads: u64,

    // --- Symboles complets ---
    /// Symboles (bloc, ESI) nouveaux écrits dans le magasin.
    pub symbols_unique: u64,
    /// Copies identiques d'un symbole déjà stocké.
    pub symbols_duplicate: u64,
    /// Copies d'un symbole différentes d'une copie déjà stockée.
    pub symbol_conflicts: u64,
    /// Conflits tranchés par majorité de répétitions.
    pub symbol_conflicts_resolved: u64,
    pub symbols_for_verified_chunks: u64,
    pub symbols_refused_block_full: u64,
    pub symbols_refused_low_storage: u64,
    pub symbols_refused_versions: u64,
    pub symbols_dropped_collision: u64,
    /// Symboles adressés à un bloc hors de 0..C.
    pub symbols_invalid_block: u64,
    /// Symboles d'une session terminée.
    pub symbols_after_complete: u64,

    // --- Tampon avant manifeste ---
    pub prebuffer_buffered: u64,
    pub prebuffer_duplicates: u64,
    pub prebuffer_expired: u64,
    pub prebuffer_overflow: u64,
    pub prebuffer_drained: u64,

    // --- Manifestes ---
    pub manifests_valid: u64,
    pub manifests_repeated: u64,
    pub manifests_rejected: u64,
    pub manifests_too_large: u64,
    pub tag_collisions: u64,
    pub sessions_created: u64,
    pub sessions_resumed: u64,

    // --- Décodage ---
    pub decode_jobs: u64,
    /// Tentatives de reconstruction (concaténation des sources ou RaptorQ) ;
    /// = décodages réussis + échecs FEC + échecs Merkle.
    pub decode_attempts: u64,
    pub decode_successes: u64,
    pub decode_fec_failures: u64,
    pub merkle_failures: u64,
    pub quarantines: u64,
    /// Paniques de la bibliothèque de décodage, converties en quarantaine.
    pub decode_panics: u64,
    pub quarantine_purges: u64,
    pub tracker_evictions: u64,
    pub hot_evictions: u64,
    /// Blocs relus depuis les segments (état reconstruit après éviction ou redémarrage).
    pub block_loads: u64,
    pub stale_results: u64,

    // --- Stockage ---
    pub chunks_committed: u64,
    pub part_fsyncs: u64,
    pub commit_fsyncs: u64,
    pub segment_fsyncs: u64,
    pub compactions: u64,
    pub records_reclaimed: u64,
    pub low_storage_events: u64,
    pub io_errors: u64,

    // --- Reprise ---
    pub commit_entries_replayed: u64,
    pub commit_tail_truncated_bytes: u64,
    pub commit_logs_reset: u64,
    pub segment_records_recovered: u64,
    pub segment_tail_truncated_bytes: u64,
    pub segment_corrupt_records: u64,
    pub segments_discarded: u64,
    pub chunks_revoked: u64,
    pub reverify_checked: u64,
    pub reverify_failures: u64,
}

/// Description d'un manifeste validé, pour l'interface (nom, taille, identités).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ManifestInfo {
    #[serde(serialize_with = "ser_hex")]
    pub manifest_id: [u8; 32],
    #[serde(serialize_with = "ser_hex")]
    pub tag: [u8; 8],
    /// Nom tel que transmis (NFC) ; à n'afficher qu'échappé.
    pub name: String,
    /// Nom assaini par `vq_content::sanitize_name`, utilisé pour le fichier final.
    pub safe_name: String,
    pub file_size: u64,
    pub chunk_count: u32,
    #[serde(serialize_with = "ser_hex")]
    pub file_sha256: [u8; 32],
    #[serde(serialize_with = "ser_hex")]
    pub merkle_root: [u8; 32],
    /// Une session persistée existe déjà pour ce manifest_id (reprise).
    pub resumable: bool,
}

/// Fichier publié après vérification intégrale (preuves de tous les chunks puis SHA-256).
/// Contenu relisible depuis le stockage par [`crate::Receiver::open_final_file`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FinalFile {
    /// Emplacement dans le système de fichiers ([`crate::Storage::locate`]) ; chemin logique
    /// relatif à la racine du stockage si celui-ci n'en a pas (feature `fs`).
    #[cfg(feature = "fs")]
    pub path: PathBuf,
    pub size: u64,
    #[serde(serialize_with = "ser_hex")]
    pub sha256: [u8; 32],
    pub safe_name: String,
}

/// Instantané sérialisable de l'état réel du récepteur.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Progress {
    pub state: RxState,
    /// Cause d'un état ERROR ou d'une suspension.
    pub error: Option<String>,
    /// Raison du dernier manifeste rejeté (information, pas une erreur de session).
    pub last_rejection: Option<String>,
    /// Session active (en réception, à vérifier ou terminée).
    pub manifest: Option<ManifestInfo>,
    /// Manifeste validé en attente de confirmation.
    pub pending_manifest: Option<ManifestInfo>,
    pub file_size: u64,
    /// Somme exacte des longueurs réelles des chunks VERIFIED.
    pub verified_bytes: u64,
    /// Symboles à réunir pour tout le fichier : K par chunk, sauf pour le dernier, où le bourrage
    /// que le récepteur connaît par le manifeste est déduit (ADR 0022, règle 10) : 1 pour un texte
    /// de 55 octets, 1 aussi pour un fichier vide ; 0 sans session active. Fixé par le manifeste, ne
    /// change pas pendant une session.
    pub symbols_needed: u64,
    /// Symboles utiles détenus : Σ sur les chunks de min(symboles complets enregistrés pour ce
    /// chunk, besoin du chunk), un chunk VERIFIED comptant son besoin entier ; bourrage connu du
    /// dernier chunk non compté ; symboles repris du magasin compris, fragments non comptés, une
    /// seconde version d'un symbole en conflit comptée comme un symbole. Tenu par transitions (O(1)
    /// par instantané). Jamais plus que `symbols_needed`, et égal quand tous les chunks sont
    /// vérifiés.
    ///
    /// **L'égalité ne dit pas que le fichier est reçu** ; seul `state` à [`RxState::Complete`] le
    /// dit (`FinalVerify` : chunks tous prouvés, SHA-256 du fichier entier pas encore comparé). Un
    /// chunk peut demander un symbole ou deux de plus. Et si le bourrage connu ne suffit pas
    /// (symbole de bourrage reçu non nul, plafond d'essais atteint, symboles faux), les deux valeurs
    /// ne changent pas : elles restent égales pendant que le récepteur réunit les K symboles du
    /// dernier chunk selon les règles ordinaires, sans fin si l'émission est incohérente. La valeur
    /// ne baisse que si des symboles sont abandonnés : bloc purgé après trop d'échecs, chunk altéré
    /// sur le disque.
    pub symbols_useful: u64,
    pub chunk_count: u32,
    pub chunks: ChunkCounts,
    /// Carte agrégée : au plus 512 cellules, chacune avec son pire état.
    pub chunk_map: Vec<ChunkCell>,
    /// Octets temporaires sur disque (segments de symboles + journal des commits).
    pub temp_disk_bytes: u64,
    /// Plafond de ces octets (1,5·S + 64 Mio par défaut).
    pub temp_disk_cap: u64,
    /// Symboles gardés dans le tampon avant manifeste.
    pub prebuffer_symbols: u64,
    pub final_file: Option<FinalFile>,
    pub counters: Counters,
}

impl Progress {
    /// Sérialisation JSON compacte.
    pub fn to_json(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string(self)
    }
}

/// Empreinte mémoire des structures bornées, calculée depuis leurs longueurs et capacités
/// réelles (taille des éléments × capacité allouée).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize)]
pub struct MemoryReport {
    pub assembly_entries: u64,
    pub prebuffer_symbols: u64,
    pub tracked_blocks: u64,
    pub tracked_entries: u64,
    pub hot_blocks: u64,
    pub hot_symbols: u64,
    pub chunk_slots: u64,
    pub ready_blocks: u64,
    /// Blocs dont l'index des fragments persistés (ESI → offsets) est en RAM, et ses entrées.
    pub fragment_index_blocks: u64,
    pub fragment_index_entries: u64,
    pub estimated_bytes: u64,
}

pub(crate) fn ser_hex<T: AsRef<[u8]>, S: Serializer>(v: &T, s: S) -> Result<S::Ok, S::Error> {
    s.serialize_str(&crate::util::hex(v.as_ref()))
}

/// États dans l'ordre de leur indice (`ChunkState::index`).
const MAP_STATES: [ChunkState; 5] = [
    ChunkState::Missing,
    ChunkState::Partial,
    ChunkState::Decoding,
    ChunkState::Verified,
    ChunkState::Quarantined,
];

/// Compteurs d'états par cellule de la carte, entretenus à chaque transition d'état d'un
/// chunk : l'instantané coûte O(cellules) et non O(chunks). Avec 409 600 chunks (100 Gio), un
/// parcours complet à chaque instantané coûtait plus que tout le reste de la réception.
#[derive(Debug, Clone, Default)]
pub(crate) struct MapCounts {
    chunk_count: u32,
    per_cell: u32,
    cells: Vec<[u32; 5]>,
}

impl MapCounts {
    /// Même découpage que [`build_map`] : au plus [`MAX_MAP_CELLS`] cellules de taille égale
    /// (la dernière peut être plus courte).
    pub(crate) fn new(chunk_count: u32) -> MapCounts {
        if chunk_count == 0 {
            return MapCounts::default();
        }
        let per_cell = chunk_count.div_ceil(MAX_MAP_CELLS);
        let cells = chunk_count.div_ceil(per_cell);
        MapCounts {
            chunk_count,
            per_cell,
            cells: vec![[0; 5]; cells as usize],
        }
    }

    /// Remet tous les compteurs à zéro (avant un recomptage complet).
    pub(crate) fn clear(&mut self) {
        self.cells.iter_mut().for_each(|c| *c = [0; 5]);
    }

    fn cell_mut(&mut self, block: u32) -> Option<&mut [u32; 5]> {
        if block >= self.chunk_count {
            return None;
        }
        self.cells.get_mut((block / self.per_cell) as usize)
    }

    /// Compte le chunk `block` dans l'état `state` (recomptage complet).
    pub(crate) fn add(&mut self, block: u32, state: ChunkState) {
        if let Some(c) = self.cell_mut(block) {
            c[state.index()] += 1;
        }
    }

    /// Le chunk `block` passe de `old` à `new`.
    pub(crate) fn transition(&mut self, block: u32, old: ChunkState, new: ChunkState) {
        if let Some(c) = self.cell_mut(block) {
            c[old.index()] = c[old.index()].saturating_sub(1);
            c[new.index()] += 1;
        }
    }

    /// Carte agrégée, identique à `build_map` sur les mêmes états.
    pub(crate) fn map(&self) -> Vec<ChunkCell> {
        let mut out = Vec::with_capacity(self.cells.len());
        for (i, c) in self.cells.iter().enumerate() {
            let first = i as u32 * self.per_cell;
            let count = self.per_cell.min(self.chunk_count - first);
            // Un chunk jamais compté est manquant : même convention que l'état d'un chunk
            // sans slot.
            let uncounted = count.saturating_sub(c.iter().sum());
            let mut worst = ChunkState::Verified;
            for s in MAP_STATES {
                let mut n = c[s.index()];
                if s == ChunkState::Missing {
                    n += uncounted;
                }
                if n > 0 && s.severity() > worst.severity() {
                    worst = s;
                }
            }
            out.push(ChunkCell {
                first,
                count,
                worst,
                verified: c[ChunkState::Verified.index()].min(count),
            });
        }
        out
    }
}

/// Agrège les états de `states` (un par chunk) en au plus [`MAX_MAP_CELLS`] cellules. Parcours
/// complet, O(chunks) : c'est la référence à laquelle [`MapCounts`] est comparé (assertion en
/// compilation de débogage, tests), pas le chemin de l'instantané.
pub(crate) fn build_map(chunk_count: u32, state_of: impl Fn(u32) -> ChunkState) -> Vec<ChunkCell> {
    if chunk_count == 0 {
        return Vec::new();
    }
    let per_cell = chunk_count.div_ceil(MAX_MAP_CELLS);
    let cells = chunk_count.div_ceil(per_cell);
    let mut out = Vec::with_capacity(cells as usize);
    for c in 0..cells {
        let first = c * per_cell;
        let count = per_cell.min(chunk_count - first);
        let mut worst = ChunkState::Verified;
        let mut verified = 0;
        for i in first..first + count {
            let s = state_of(i);
            if s == ChunkState::Verified {
                verified += 1;
            }
            if s.severity() > worst.severity() {
                worst = s;
            }
        }
        out.push(ChunkCell {
            first,
            count,
            worst,
            verified,
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn map_has_at_most_512_cells_and_covers_all_chunks() {
        for c in [1u32, 2, 511, 512, 513, 1024, 40_960, 409_600] {
            let map = build_map(c, |i| {
                if i % 7 == 0 {
                    ChunkState::Missing
                } else {
                    ChunkState::Verified
                }
            });
            assert!(map.len() <= 512, "C={c}");
            assert_eq!(map.iter().map(|m| m.count).sum::<u32>(), c);
            let verified: u32 = map.iter().map(|m| m.verified).sum();
            assert_eq!(verified, (0..c).filter(|i| i % 7 != 0).count() as u32);
            assert!(map
                .iter()
                .all(|m| m.worst == ChunkState::Missing || m.count < 7));
        }
    }

    /// Générateur déterministe minimal (SplitMix64) : pas de dépendance de test.
    fn next(x: &mut u64) -> u64 {
        *x = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = *x;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    #[test]
    fn incremental_map_equals_full_rebuild_after_random_transitions() {
        for c in [0u32, 1, 2, 511, 512, 513, 1024, 1027, 40_960, 409_600] {
            let mut states = vec![ChunkState::Missing; c as usize];
            let mut counts = MapCounts::new(c);
            for (i, s) in states.iter().enumerate() {
                counts.add(i as u32, *s);
            }
            assert_eq!(
                counts.map(),
                build_map(c, |i| states[i as usize]),
                "C={c} initial"
            );
            let mut x = u64::from(c) + 1;
            for step in 0..20_000u32 {
                if c == 0 {
                    break;
                }
                let block = (next(&mut x) % u64::from(c)) as u32;
                let new = MAP_STATES[(next(&mut x) % 5) as usize];
                let old = std::mem::replace(&mut states[block as usize], new);
                counts.transition(block, old, new);
                if step % 4_999 == 0 {
                    assert_eq!(
                        counts.map(),
                        build_map(c, |i| states[i as usize]),
                        "C={c} étape {step}"
                    );
                }
            }
            assert_eq!(
                counts.map(),
                build_map(c, |i| states[i as usize]),
                "C={c} final"
            );
            // Recomptage complet : mêmes cellules qu'après les transitions.
            let after = counts.map();
            counts.clear();
            for (i, s) in states.iter().enumerate() {
                counts.add(i as u32, *s);
            }
            assert_eq!(counts.map(), after, "C={c} recomptage");
        }
    }

    #[test]
    fn uncounted_or_out_of_range_chunks_are_missing_not_a_panic() {
        // Aucun chunk compté : toute la carte est « manquant ».
        let empty = MapCounts::new(1000);
        assert_eq!(empty.map(), build_map(1000, |_| ChunkState::Missing));
        // Un bloc hors plage est ignoré, sans panique ni division par zéro (C = 0 compris).
        let mut m = MapCounts::new(10);
        m.add(10, ChunkState::Verified);
        m.transition(99, ChunkState::Missing, ChunkState::Verified);
        assert_eq!(m.map(), build_map(10, |_| ChunkState::Missing));
        let mut z = MapCounts::new(0);
        z.add(0, ChunkState::Verified);
        z.transition(0, ChunkState::Missing, ChunkState::Verified);
        assert!(z.map().is_empty());
    }

    /// L'instantané ne doit pas dépendre du nombre de chunks : la structure garde au plus
    /// 512 cellules quel que soit C.
    #[test]
    fn incremental_map_storage_is_bounded_by_the_cell_count() {
        for c in [1u32, 512, 513, 409_600, u32::MAX] {
            let m = MapCounts::new(c);
            assert!(m.cells.len() <= MAX_MAP_CELLS as usize, "C={c}");
            let total: u64 = m.map().iter().map(|x| u64::from(x.count)).sum();
            assert_eq!(total, u64::from(c));
        }
    }
}
