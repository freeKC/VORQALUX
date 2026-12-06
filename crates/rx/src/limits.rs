//! Limites et réglages du récepteur.

use crate::RxError;

/// Un Mio.
pub const MIB: u64 = 1024 * 1024;
/// Un Gio.
pub const GIB: u64 = 1024 * MIB;

/// Bornes de mémoire, de disque et de calcul. Les valeurs par défaut suivent DOSSIER §5 et §8.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Limits {
    /// Taille de fichier maximale acceptée (limite produit, DOSSIER §6) : un manifeste plus
    /// grand est refusé avant toute allocation ou création de fichier.
    pub max_file_size: u64,
    /// Tampon des symboles reçus avant manifeste validé et confirmé (4 Mio, DOSSIER §5).
    pub prebuffer_bytes: usize,
    /// Âge maximal d'un symbole dans ce tampon, en ms d'horloge appelant (30 s, DOSSIER §5).
    pub prebuffer_max_age_ms: u64,
    /// Symboles en cours d'assemblage (8 fragments) gardés en RAM, LRU.
    pub assembly_capacity: usize,
    /// Blocs dont l'ensemble des (ESI, empreinte) reçus est gardé en RAM pour la
    /// déduplication, LRU (12 octets par symbole persisté du bloc). Doit couvrir la fenêtre
    /// d'entrelacement de l'émetteur (DOSSIER §7.2 R&D P4 : 8, 32, 128 blocs) : au-delà, chaque
    /// défaut de cache relit le segment du groupe (les ensembles de tout le groupe sont alors
    /// reconstruits d'un seul balayage).
    pub tracked_blocks: usize,
    /// Blocs dont les symboles sont gardés en RAM pour le décodage (« décodeurs actifs »,
    /// LRU de 4 à 8, DOSSIER §8) ; reconstruits depuis le disque s'ils sont évincés.
    pub active_decoders: usize,
    /// 0 : décodage synchrone dans `poll()` ; 1 ou 2 : threads de travail dédiés.
    pub worker_threads: usize,
    /// Nombre maximal de décodages lancés par appel à `poll()` en mode synchrone.
    pub poll_budget: usize,
    /// Intervalle des fsync par lots du magasin de symboles (ms d'horloge appelant).
    pub fsync_interval_ms: u64,
    /// Blocs par segment du magasin de symboles (figé à la création de la session).
    pub group_blocks: u32,
    /// Segments gardés ouverts en écriture simultanément.
    pub open_segments: usize,
    /// Symboles distincts conservés par bloc au-delà de K (plafond par bloc = K + cette valeur).
    pub extra_symbols_per_block: u32,
    /// Plafond explicite des données temporaires ; `None` : 1,5·S + 64 Mio (DOSSIER §8).
    pub temp_cap: Option<u64>,
    /// Budget disque total connu de l'appelant (espace libre) ; `None` : non vérifié.
    pub disk_budget: Option<u64>,
    /// Décodages au plus par tentative de récupération d'un bloc (quarantaine comprise).
    pub max_decode_attempts: u32,
    /// Tours de quarantaine avant purge des symboles du bloc.
    pub max_quarantine_rounds: u8,
    /// Avance de votes requise pour trancher un conflit entre copies d'un même fragment ou
    /// symbole (2 : la version majoritaire doit avoir été vue deux fois de plus).
    pub conflict_lead: u16,
    /// Revérifie à l'ouverture chaque chunk VERIFIED (relecture de file.part + preuve).
    pub reverify_on_open: bool,
    /// Persiste dans le magasin de la session les fragments V1 des symboles SOURCES (ESI < K)
    /// incomplets évincés du LRU d'assemblage (DOSSIER §8 : journal des fragments), pour les
    /// compléter à la visite suivante du bloc ou après un redémarrage. Les réparations (ESI ≥ K)
    /// ne sont pas persistées : leur ESI change à chaque visite (DOSSIER §7.1).
    pub persist_fragments: bool,
}

impl Default for Limits {
    fn default() -> Limits {
        Limits {
            max_file_size: 100 * GIB,
            prebuffer_bytes: 4 * MIB as usize,
            prebuffer_max_age_ms: 30_000,
            assembly_capacity: 4096,
            tracked_blocks: 256,
            active_decoders: 6,
            worker_threads: 0,
            poll_budget: 2,
            fsync_interval_ms: 1000,
            group_blocks: 8,
            open_segments: 8,
            extra_symbols_per_block: 1100,
            temp_cap: None,
            disk_budget: None,
            max_decode_attempts: 12,
            max_quarantine_rounds: 16,
            conflict_lead: 2,
            reverify_on_open: false,
            persist_fragments: true,
        }
    }
}

impl Limits {
    /// Contrôle de cohérence ; appelé par `Receiver::open`.
    pub fn validate(&self) -> Result<(), RxError> {
        if self.worker_threads > 2 {
            return Err(RxError::InvalidLimits(
                "worker_threads doit valoir 0, 1 ou 2",
            ));
        }
        if !(1..=64).contains(&self.active_decoders) {
            return Err(RxError::InvalidLimits("active_decoders hors de 1..=64"));
        }
        if self.tracked_blocks == 0 || self.assembly_capacity == 0 || self.open_segments == 0 {
            return Err(RxError::InvalidLimits("capacités LRU nulles"));
        }
        if self.poll_budget == 0 {
            return Err(RxError::InvalidLimits("poll_budget nul"));
        }
        if !(1..=4096).contains(&self.group_blocks) {
            return Err(RxError::InvalidLimits("group_blocks hors de 1..=4096"));
        }
        if self.max_decode_attempts == 0 {
            return Err(RxError::InvalidLimits("max_decode_attempts nul"));
        }
        if self.conflict_lead == 0 {
            return Err(RxError::InvalidLimits("conflict_lead nul"));
        }
        Ok(())
    }

    /// Plafond des données temporaires pour un fichier de `file_size` octets.
    pub fn temp_cap_for(&self, file_size: u64) -> u64 {
        self.temp_cap.unwrap_or_else(|| {
            file_size
                .saturating_add(file_size / 2)
                .saturating_add(64 * MIB)
        })
    }
}
