//! Session d'émission logique : source ouverte (fichier, mémoire ou source de l'hôte),
//! préparation, manifeste, politique et encodeurs.

#[cfg(feature = "fs")]
use std::fs::File;
#[cfg(feature = "fs")]
use std::path::Path;
use std::sync::atomic::AtomicBool;

use vq_content::{Prepared, Source};
use vq_fountain::{BlockEncoder, EncodingPlan, SYMBOL_SIZE};
use vq_p0::Lane;
use vq_wire::{ManifestV1, PacketV1};

use crate::error::TxError;
use crate::policy::{
    encode_state, Geometry, InterleavedPolicy, JointPolicy, LaneState, P0Carousel, PacketSpec,
    PolicyKind, R1sAffinePolicy, SchedulePolicy, StaggeredPolicy, DEFAULT_JOINT_WINDOW, LANES,
};

/// Fenêtre d'entrelacement maximale (blocs en vol par voie) de la politique expérimentale
/// [`PolicyChoice::Interleaved`]. Chaque bloc en vol garde un encodeur RaptorQ en mémoire :
/// d'après sa structure (record complété K·256 octets, symboles sources K·256 octets et
/// symboles intermédiaires L·256 octets dans raptorq 2.0.2), environ 0,8 Mo pour K = 1025
/// (estimation, non mesurée). La borne garde la mémoire indépendante de C (DOSSIER
/// §1.1 « RAM bornée » ; même esprit que la règle RX du §8 : ne pas garder le RaptorQ de
/// milliers de blocs en RAM).
pub const MAX_INTERLEAVE_WINDOW: u32 = 32;

/// Capacité maximale du cache d'encodeurs : 4 voies × [`MAX_INTERLEAVE_WINDOW`] = 128, soit
/// de l'ordre de 100 Mo au pire (même estimation).
pub const MAX_ENCODER_CACHE: usize = LANES * MAX_INTERLEAVE_WINDOW as usize;

/// Fenêtre maximale de [`PolicyChoice::Joint`] : 64 blocs.
///
/// La borne vient du RÉCEPTEUR : l'index des fragments persistés de vq-rx 0.1.0 garde
/// `tracked_blocks / 4` = 256 / 4 = 64 blocs en RAM. Au-delà, chaque passage entrelacé sur la
/// fenêtre relit l'index sur disque à presque chaque fragment (simulation, C = 400, 1 % :
/// 139 300 relectures pour W = 128 contre 400 pour W = 64 ; `research/reports/M4_ordonnancement.md`).
/// L'émetteur, lui, supporterait W + 4 ≤ [`MAX_ENCODER_CACHE`] encodeurs. Le banc de simulation
/// construit directement [`JointPolicy`] et peut donc étudier des fenêtres plus larges.
pub const MAX_JOINT_WINDOW: u32 = 64;
const _: () = assert!(MAX_JOINT_WINDOW as usize + LANES <= MAX_ENCODER_CACHE);
const _: () = assert!(DEFAULT_JOINT_WINDOW <= MAX_JOINT_WINDOW);

/// Choix de la politique d'ordonnancement.
///
/// Défaut depuis l'ADR 0010 : [`PolicyChoice::Joint`] (fenêtre conjointe de
/// [`DEFAULT_JOINT_WINDOW`] blocs). Le carrousel P0 strict reste disponible et testé.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PolicyChoice {
    /// Carrousel P0 de référence (DOSSIER §7.1).
    P0Carousel,
    /// Expérimental : permutation affine par tour (R1-S).
    R1sAffine,
    /// Expérimental : entrelacement des symboles entre `window` blocs.
    Interleaved { window: u32 },
    /// Expérimental (ablation ADR 0010) : fenêtres par voie, départs pondérés, rangs tournés.
    Staggered { window: u32 },
    /// Hors P0, défaut de l'émetteur : fenêtre conjointe des quatre voies (ADR 0010).
    Joint { window: u32 },
}

impl Default for PolicyChoice {
    fn default() -> Self {
        PolicyChoice::Joint {
            window: DEFAULT_JOINT_WINDOW,
        }
    }
}

impl PolicyChoice {
    /// Nom court stable (option `--schedule`, rapports) : `p0`, `r1s`, `interleaved:W`,
    /// `staggered:W`, `joint:W`.
    pub fn name(&self) -> String {
        match self {
            PolicyChoice::P0Carousel => "p0".into(),
            PolicyChoice::R1sAffine => "r1s".into(),
            PolicyChoice::Interleaved { window } => format!("interleaved:{window}"),
            PolicyChoice::Staggered { window } => format!("staggered:{window}"),
            PolicyChoice::Joint { window } => format!("joint:{window}"),
        }
    }

    /// Analyse un nom produit par [`PolicyChoice::name`] ; `joint` seul = fenêtre par défaut.
    /// Les bornes de fenêtre sont contrôlées à l'ouverture de la session.
    pub fn parse(text: &str) -> Result<PolicyChoice, String> {
        let t = text.trim().to_ascii_lowercase();
        let (head, arg) = match t.split_once(':') {
            Some((h, a)) => (h, Some(a)),
            None => (t.as_str(), None),
        };
        let window = |default: Option<u32>| -> Result<u32, String> {
            match (arg, default) {
                (Some(a), _) => a
                    .parse::<u32>()
                    .ok()
                    .filter(|&w| w > 0)
                    .ok_or_else(|| format!("fenêtre « {a} » invalide (entier > 0)")),
                (None, Some(d)) => Ok(d),
                (None, None) => Err(format!("« {head} » exige une fenêtre : {head}:W")),
            }
        };
        let no_arg = |c: PolicyChoice| -> Result<PolicyChoice, String> {
            if arg.is_some() {
                Err(format!("« {head} » ne prend pas de paramètre"))
            } else {
                Ok(c)
            }
        };
        match head {
            "p0" => no_arg(PolicyChoice::P0Carousel),
            "r1s" => no_arg(PolicyChoice::R1sAffine),
            "interleaved" => Ok(PolicyChoice::Interleaved {
                window: window(None)?,
            }),
            "staggered" => Ok(PolicyChoice::Staggered {
                window: window(None)?,
            }),
            "joint" => Ok(PolicyChoice::Joint {
                window: window(Some(DEFAULT_JOINT_WINDOW))?,
            }),
            other => Err(format!(
                "ordonnancement « {other} » inconnu (p0, r1s, interleaved:W, staggered:W, joint[:W])"
            )),
        }
    }

    /// Vrai pour le carrousel P0 normatif.
    pub fn is_reference_p0(&self) -> bool {
        *self == PolicyChoice::P0Carousel
    }
}

/// Paramètres d'une session.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TxConfig {
    /// Capacité demandée du cache LRU d'encodeurs. Elle est relevée au minimum utile de la
    /// politique (4 voies × blocs en vol par voie) : un cache plus petit que l'ensemble de
    /// travail reconstruirait un encodeur à chaque symbole.
    pub encoder_cache: usize,
    /// Politique d'ordonnancement.
    pub policy: PolicyChoice,
    /// Contrôle taille/date de la source tous les N paquets, en plus du contrôle
    /// systématique (taille, date et feuille Merkle) à chaque lecture de record.
    pub source_check_interval: u32,
}

impl Default for TxConfig {
    fn default() -> Self {
        TxConfig {
            // 4 voies sur des blocs différents + marge pour les revisites rapprochées (petit C).
            // Relevé automatiquement au besoin de la politique (68 pour la fenêtre conjointe).
            encoder_cache: 8,
            policy: PolicyChoice::Joint {
                window: DEFAULT_JOINT_WINDOW,
            },
            source_check_interval: 1024,
        }
    }
}

/// Compteurs internes de la session (coût réel de génération, pas de progression RX).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct TxStats {
    /// Paquets produits par voie.
    pub packets: [u64; LANES],
    /// Records relus sur disque (= encodeurs construits).
    pub records_read: u64,
    /// Symboles calculés (un par groupe de 8 fragments, sources comprises).
    pub symbols_computed: u64,
    /// Encodeurs évincés du cache.
    pub encoder_evictions: u64,
    /// Contrôles périodiques du fichier source.
    pub source_checks: u64,
}

struct CachedEncoder {
    block: u32,
    encoder: BlockEncoder,
    last_use: u64,
}

/// Cache LRU borné d'encodeurs par bloc. Capacité faible (une dizaine) : la recherche
/// linéaire est plus rapide qu'une table de hachage et n'alloue rien.
struct EncoderCache {
    capacity: usize,
    entries: Vec<CachedEncoder>,
    clock: u64,
}

impl EncoderCache {
    fn new(capacity: usize) -> EncoderCache {
        EncoderCache {
            capacity,
            entries: Vec::with_capacity(capacity),
            clock: 0,
        }
    }

    fn get(&mut self, block: u32) -> Option<&BlockEncoder> {
        self.clock += 1;
        let clock = self.clock;
        let e = self.entries.iter_mut().find(|e| e.block == block)?;
        e.last_use = clock;
        Some(&e.encoder)
    }

    /// Insère ; retourne vrai si une entrée a été évincée.
    fn insert(&mut self, block: u32, encoder: BlockEncoder) -> bool {
        self.clock += 1;
        let entry = CachedEncoder {
            block,
            encoder,
            last_use: self.clock,
        };
        if self.entries.len() < self.capacity {
            self.entries.push(entry);
            return false;
        }
        match self.entries.iter_mut().min_by_key(|e| e.last_use) {
            Some(victim) => {
                *victim = entry;
                true
            }
            // Capacité nulle (refusée à l'ouverture) : on garde au moins l'entrée courante.
            None => {
                self.entries.push(entry);
                false
            }
        }
    }

    fn clear(&mut self) {
        self.entries.clear();
    }
}

/// Dernier symbole calculé par une voie : ses 8 fragments sont servis sans recalcul.
#[derive(Clone, Copy)]
struct CurrentSymbol {
    block: u32,
    esi: u32,
    data: [u8; SYMBOL_SIZE],
}

const TX_STATE_MAGIC: [u8; 8] = *b"VQTXST01";

/// Refuse une fenêtre hors bornes avant toute préparation (lecture intégrale du fichier).
fn check_choice(choice: PolicyChoice) -> Result<(), TxError> {
    match choice {
        PolicyChoice::Interleaved { window } | PolicyChoice::Staggered { window }
            if window > MAX_INTERLEAVE_WINDOW =>
        {
            Err(TxError::Config(
                "fenêtre d'entrelacement trop large (au plus MAX_INTERLEAVE_WINDOW = 32)",
            ))
        }
        PolicyChoice::Joint { window } if window > MAX_JOINT_WINDOW => Err(TxError::Config(
            "fenêtre conjointe trop large : au plus MAX_JOINT_WINDOW = 64 blocs, taille de \
             l'index des fragments du récepteur vq-rx 0.1.0 (tracked_blocks / 4 = 64)",
        )),
        _ => Ok(()),
    }
}

/// Construit la politique demandée et la capacité utile du cache d'encodeurs.
fn build_policy(
    choice: PolicyChoice,
    geom: Geometry,
    manifest_id: [u8; 32],
    requested_cache: usize,
) -> Result<(Box<dyn SchedulePolicy>, usize), TxError> {
    check_choice(choice)?;
    let policy: Box<dyn SchedulePolicy> = match choice {
        PolicyChoice::P0Carousel => Box::new(P0Carousel::new(geom)),
        PolicyChoice::R1sAffine => Box::new(R1sAffinePolicy::new(geom, manifest_id)),
        PolicyChoice::Interleaved { window } => Box::new(InterleavedPolicy::new(geom, window)?),
        PolicyChoice::Staggered { window } => Box::new(StaggeredPolicy::new(geom, window)?),
        PolicyChoice::Joint { window } => Box::new(JointPolicy::new(geom, window)?),
    };
    // Fenêtres bornées par check_choice : la capacité reste ≤ MAX_ENCODER_CACHE.
    let capacity = requested_cache.max(policy.encoder_working_set());
    if capacity > MAX_ENCODER_CACHE {
        return Err(TxError::Inconsistent(
            "cache d'encodeurs au-delà de la borne",
        ));
    }
    Ok((policy, capacity))
}

/// Session d'émission d'un fichier ou d'une source ([`TxSession::from_source`]).
pub struct TxSession {
    // Source gardée ouverte pour les relectures de records (fichier pour TxSession::open).
    source: Box<dyn Source + Send>,
    prepared: Prepared,
    manifest: ManifestV1,
    manifest_bytes: [u8; 256],
    manifest_id: [u8; 32],
    tag: [u8; 8],
    choice: PolicyChoice,
    requested_cache: usize,
    policy: Box<dyn SchedulePolicy>,
    encoders: EncoderCache,
    current: [Option<CurrentSymbol>; LANES],
    source_check_interval: u32,
    since_check: u32,
    halted: Option<String>,
    stats: TxStats,
}

impl std::fmt::Debug for TxSession {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TxSession")
            .field("manifest", &self.manifest)
            .field("policy", &self.policy.kind())
            .field("stats", &self.stats)
            .field("halted", &self.halted)
            .finish_non_exhaustive()
    }
}

/// Nom du manifeste : nom de fichier seul, NFC. Si le nom brut ne convient pas (plus de
/// 128 octets après NFC, caractère NUL), on retombe sur la forme assainie de vq-content,
/// tronquée si besoin, pour que deux émetteurs du même fichier produisent le même manifeste.
#[cfg(feature = "fs")]
fn manifest_name(path: &Path) -> String {
    let raw = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    manifest_name_from(raw)
}

/// Nom du manifeste à partir du nom brut : gardé s'il convient, sinon forme assainie tronquée
/// (voir `manifest_name`).
fn manifest_name_from(raw: String) -> String {
    if ManifestV1::new(0, [0; 32], [0; 32], &raw).is_ok() {
        return raw;
    }
    let mut name = vq_content::sanitize_name(&raw);
    // La normalisation NFC peut allonger la chaîne : on raccourcit jusqu'à acceptation.
    while !name.is_empty() && ManifestV1::new(0, [0; 32], [0; 32], &name).is_err() {
        name.pop();
    }
    name
}

/// Contrôles de configuration faits avant toute préparation (lecture intégrale de la source).
fn check_config(config: &TxConfig) -> Result<(), TxError> {
    if config.encoder_cache == 0 {
        return Err(TxError::Config("cache d'encodeurs de capacité nulle"));
    }
    if config.encoder_cache > MAX_ENCODER_CACHE {
        return Err(TxError::Config(
            "cache d'encodeurs trop grand (au plus MAX_ENCODER_CACHE = 128)",
        ));
    }
    // Refusé avant la préparation (lecture intégrale du fichier) : inutile de la payer.
    check_choice(config.policy)
}

impl TxSession {
    /// Ouvre `path`, garde le descripteur en lecture, prépare (SHA-256 + Merkle, progression
    /// et annulation), construit le manifeste et la politique, et précalcule le plan RaptorQ.
    #[cfg(feature = "fs")]
    pub fn open(
        path: &Path,
        config: &TxConfig,
        progress: &mut dyn FnMut(u64, u64),
        cancel: &AtomicBool,
    ) -> Result<TxSession, TxError> {
        check_config(config)?;
        let file = File::open(path)?;
        if !file.metadata()?.is_file() {
            return Err(TxError::NotAFile);
        }
        let prepared = vq_content::prepare(path, progress, cancel)?;
        // Notre descripteur doit voir le même fichier que celui préparé (taille et date).
        prepared.check_source(&file)?;
        Self::with_prepared(Box::new(file), prepared, manifest_name(path), config)
    }

    /// Émet la source `source` (contenu en mémoire, descripteur fourni par l'hôte…) sous le nom
    /// `name` : même préparation (SHA-256 + Merkle, progression et annulation), même manifeste,
    /// même politique et mêmes paquets qu'une session ouverte par [`TxSession::open`] sur un
    /// fichier de même contenu nommé `name`. La source est gardée pour les relectures de
    /// records ; son identité ([`vq_content::Source::stamp`]) et chaque feuille relue sont
    /// contrôlées comme pour un fichier. `name` suit la règle du nom de fichier de
    /// [`TxSession::open`] (gardé s'il convient au manifeste, sinon forme assainie tronquée) ;
    /// il n'est pas réduit à son dernier composant de chemin.
    pub fn from_source(
        name: &str,
        mut source: Box<dyn Source + Send>,
        config: &TxConfig,
        progress: &mut dyn FnMut(u64, u64),
        cancel: &AtomicBool,
    ) -> Result<TxSession, TxError> {
        check_config(config)?;
        let prepared = vq_content::prepare_source(&mut *source, progress, cancel)?;
        Self::with_prepared(
            source,
            prepared,
            manifest_name_from(name.to_owned()),
            config,
        )
    }

    /// Suite commune de l'ouverture, une fois la source préparée : manifeste, politique, plan.
    fn with_prepared(
        source: Box<dyn Source + Send>,
        prepared: Prepared,
        name: String,
        config: &TxConfig,
    ) -> Result<TxSession, TxError> {
        let manifest = ManifestV1::new(
            prepared.file_size,
            prepared.file_sha256,
            prepared.merkle_root,
            &name,
        )?;
        if manifest.chunk_count != prepared.chunk_count
            || manifest.record_len() != prepared.record_len() as u64
        {
            return Err(TxError::Inconsistent("préparation et manifeste divergent"));
        }
        let manifest_bytes = manifest.try_to_bytes()?;
        let manifest_id = manifest.id();
        let tag = manifest.tag();
        let k = manifest.symbols_per_block();
        // Le plan RaptorQ (inversion de la matrice de contraintes) ne dépend que de K : le
        // calculer maintenant évite de le payer pendant la première présentation.
        EncodingPlan::cached(k)?;
        let geom = Geometry::new(manifest.chunk_count, k)?;
        let (policy, capacity) =
            build_policy(config.policy, geom, manifest_id, config.encoder_cache)?;
        Ok(TxSession {
            source,
            prepared,
            manifest,
            manifest_bytes,
            manifest_id,
            tag,
            choice: config.policy,
            requested_cache: config.encoder_cache,
            policy,
            encoders: EncoderCache::new(capacity),
            current: [None; LANES],
            source_check_interval: config.source_check_interval.max(1),
            since_check: 0,
            halted: None,
            stats: TxStats::default(),
        })
    }

    /// Variante sans progression ni annulation, au **carrousel P0 de référence** (cache par
    /// défaut). Les outils de laboratoire et les tests qui supposent l'ordre exact du
    /// DOSSIER §7.1 s'en servent ; l'émetteur, lui, part de [`TxConfig::default()`] (fenêtre
    /// conjointe, ADR 0010).
    #[cfg(feature = "fs")]
    pub fn open_default(path: &Path) -> Result<TxSession, TxError> {
        Self::open(
            path,
            &TxConfig {
                policy: PolicyChoice::P0Carousel,
                ..TxConfig::default()
            },
            &mut |_, _| {},
            &AtomicBool::new(false),
        )
    }

    pub fn manifest(&self) -> &ManifestV1 {
        &self.manifest
    }

    /// Les 256 octets du manifeste.
    pub fn manifest_bytes(&self) -> &[u8; 256] {
        &self.manifest_bytes
    }

    pub fn manifest_id(&self) -> &[u8; 32] {
        &self.manifest_id
    }

    pub fn prepared(&self) -> &Prepared {
        &self.prepared
    }

    pub fn geometry(&self) -> &Geometry {
        self.policy.geometry()
    }

    pub fn policy_kind(&self) -> PolicyKind {
        self.policy.kind()
    }

    /// Ordonnancement choisi à l'ouverture ou par [`TxSession::set_policy`].
    pub fn policy_choice(&self) -> PolicyChoice {
        self.choice
    }

    /// Change d'ordonnancement sans repréparer le fichier : la nouvelle politique repart de
    /// son état initial (un état de reprise de l'ancienne politique n'est plus valable et
    /// serait refusé par [`TxSession::restore_state`]). Le cache d'encodeurs est vidé et
    /// redimensionné. En cas d'erreur, la session est inchangée.
    pub fn set_policy(&mut self, choice: PolicyChoice) -> Result<(), TxError> {
        let geom = *self.policy.geometry();
        let (policy, capacity) =
            build_policy(choice, geom, self.manifest_id, self.requested_cache)?;
        self.policy = policy;
        self.choice = choice;
        self.encoders = EncoderCache::new(capacity);
        self.current = [None; LANES];
        Ok(())
    }

    /// Vrai si la politique est le carrousel P0 de référence.
    pub fn is_reference_p0(&self) -> bool {
        self.policy.is_reference_p0()
    }

    pub fn lane_state(&self, lane: Lane) -> LaneState {
        self.policy.lane_state(lane)
    }

    /// Bloc du prochain fragment de données de la voie.
    pub fn current_block(&self, lane: Lane) -> u32 {
        self.policy.current_block(lane)
    }

    /// Capacité effective du cache d'encodeurs.
    pub fn encoder_cache_capacity(&self) -> usize {
        self.encoders.capacity
    }

    pub fn stats(&self) -> TxStats {
        self.stats
    }

    /// Erreur ayant arrêté la session, le cas échéant.
    pub fn halted(&self) -> Option<&str> {
        self.halted.as_deref()
    }

    /// Prochain micro-paquet de cette voie.
    ///
    /// Après une erreur (fichier modifié, E/S…) la session reste arrêtée : chaque appel
    /// suivant renvoie [`TxError::Halted`].
    pub fn next_packet(&mut self, lane: Lane) -> Result<PacketV1, TxError> {
        if let Some(reason) = &self.halted {
            return Err(TxError::Halted(reason.clone()));
        }
        match self.produce(lane) {
            Ok(p) => Ok(p),
            Err(e) => {
                self.halted = Some(e.to_string());
                Err(e)
            }
        }
    }

    fn produce(&mut self, lane: Lane) -> Result<PacketV1, TxError> {
        self.since_check += 1;
        if self.since_check >= self.source_check_interval {
            self.since_check = 0;
            self.stats.source_checks += 1;
            self.prepared.check_source_from(&*self.source)?;
        }
        let spec = self.policy.next(lane);
        self.stats.packets[lane.index()] += 1;
        match spec {
            PacketSpec::Manifest { frag } => {
                let start = usize::from(frag) * 32;
                let mut payload = [0u8; 32];
                payload.copy_from_slice(&self.manifest_bytes[start..start + 32]);
                Ok(PacketV1::manifest(self.tag, frag, payload)?)
            }
            PacketSpec::Data { block, esi, frag } => {
                let symbol = self.symbol(lane, block, esi)?;
                let start = usize::from(frag) * 32;
                let mut payload = [0u8; 32];
                payload.copy_from_slice(&symbol[start..start + 32]);
                Ok(PacketV1::data(self.tag, block, esi, frag, payload)?)
            }
            PacketSpec::Idle => Ok(PacketV1::idle(self.tag)),
        }
    }

    /// Symbole (`block`, `esi`), calculé une seule fois pour ses 8 fragments.
    fn symbol(&mut self, lane: Lane, block: u32, esi: u32) -> Result<[u8; SYMBOL_SIZE], TxError> {
        if let Some(cur) = &self.current[lane.index()] {
            if cur.block == block && cur.esi == esi {
                return Ok(cur.data);
            }
        }
        if self.encoders.get(block).is_none() {
            // read_record revérifie taille, date et feuille Merkle du chunk relu.
            let record = self.prepared.read_record_from(&mut *self.source, block)?;
            let encoder = BlockEncoder::new(&record)?;
            self.stats.records_read += 1;
            if self.encoders.insert(block, encoder) {
                self.stats.encoder_evictions += 1;
            }
        }
        let encoder = self
            .encoders
            .get(block)
            .ok_or(TxError::Inconsistent("encodeur absent après insertion"))?;
        let mut data = [0u8; SYMBOL_SIZE];
        encoder.symbol_into(esi, &mut data)?;
        self.stats.symbols_computed += 1;
        self.current[lane.index()] = Some(CurrentSymbol { block, esi, data });
        Ok(data)
    }

    /// Profil rapide FF1 (ADR 0012 D5, lot L4) : `out.len()` symboles RaptorQ de 256 octets du
    /// chunk `chunk`, aux ESI consécutifs `first_esi, first_esi + 1, …` (les `m` symboles d'un
    /// bloc FF1, ou `m − 1` pour un bloc « manifeste + données »). Indépendant de la politique
    /// P0 : ni curseur de voie ni état de reprise P0 n'est touché. Mêmes garanties que
    /// [`TxSession::next_packet`] : record relu et revérifié (taille, date, feuille Merkle) à la
    /// construction de son encodeur, contrôle périodique de la source, session arrêtée après
    /// toute erreur d'entrée/sortie ou de contenu. Refusé sans effet : chunk hors du fichier,
    /// dernier ESI au-delà de 2²⁴ − 1.
    pub fn symbols_into(
        &mut self,
        chunk: u32,
        first_esi: u32,
        out: &mut [[u8; SYMBOL_SIZE]],
    ) -> Result<(), TxError> {
        if let Some(reason) = &self.halted {
            return Err(TxError::Halted(reason.clone()));
        }
        if chunk >= self.manifest.chunk_count {
            return Err(TxError::Config("chunk hors du fichier"));
        }
        let last = u64::from(first_esi) + (out.len() as u64).saturating_sub(1);
        if last > u64::from(vq_wire::MAX_ESI) {
            return Err(TxError::Config("ESI au-delà de 2^24 - 1"));
        }
        match self.produce_group(chunk, first_esi, out) {
            Ok(()) => Ok(()),
            Err(e) => {
                self.halted = Some(e.to_string());
                Err(e)
            }
        }
    }

    fn produce_group(
        &mut self,
        chunk: u32,
        first_esi: u32,
        out: &mut [[u8; SYMBOL_SIZE]],
    ) -> Result<(), TxError> {
        self.since_check += 1;
        if self.since_check >= self.source_check_interval {
            self.since_check = 0;
            self.stats.source_checks += 1;
            self.prepared.check_source_from(&*self.source)?;
        }
        if self.encoders.get(chunk).is_none() {
            let record = self.prepared.read_record_from(&mut *self.source, chunk)?;
            let encoder = BlockEncoder::new(&record)?;
            self.stats.records_read += 1;
            if self.encoders.insert(chunk, encoder) {
                self.stats.encoder_evictions += 1;
            }
        }
        let encoder = self
            .encoders
            .get(chunk)
            .ok_or(TxError::Inconsistent("encodeur absent après insertion"))?;
        for (i, sym) in out.iter_mut().enumerate() {
            encoder.symbol_into(first_esi + i as u32, sym)?;
        }
        self.stats.symbols_computed += out.len() as u64;
        Ok(())
    }

    /// Redimensionne (et vide) le cache LRU d'encodeurs : le profil rapide en garde un par chunk
    /// de sa fenêtre (et de la fenêtre de rattrapage), au plus [`MAX_ENCODER_CACHE`].
    pub fn set_encoder_cache(&mut self, capacity: usize) -> Result<(), TxError> {
        if capacity == 0 || capacity > MAX_ENCODER_CACHE {
            return Err(TxError::Config(
                "cache d'encodeurs hors de 1..=MAX_ENCODER_CACHE (128)",
            ));
        }
        self.encoders = EncoderCache::new(capacity);
        self.current = [None; LANES];
        Ok(())
    }

    /// État de reprise : manifest_id puis état de la politique.
    pub fn save_state(&self) -> Vec<u8> {
        let policy = self.policy.save_state();
        let mut out = Vec::with_capacity(8 + 32 + policy.len());
        out.extend_from_slice(&TX_STATE_MAGIC);
        out.extend_from_slice(&self.manifest_id);
        out.extend_from_slice(&policy);
        out
    }

    /// État de reprise composé : même format que [`TxSession::save_state`], mais avec les
    /// curseurs de voie fournis (pris par le diffuseur avant la dernière mise à jour de chaque
    /// voie). Les curseurs doivent provenir de cette session.
    pub(crate) fn save_state_with_lanes(&self, lanes: &[LaneState; LANES]) -> Vec<u8> {
        let policy = encode_state(self.policy.kind(), self.policy.geometry(), lanes);
        let mut out = Vec::with_capacity(8 + 32 + policy.len());
        out.extend_from_slice(&TX_STATE_MAGIC);
        out.extend_from_slice(&self.manifest_id);
        out.extend_from_slice(&policy);
        out
    }

    /// Reprend l'émission à un état sauvegardé par [`TxSession::save_state`] pour le même
    /// manifeste et la même politique. Les encodeurs en cache restent valides (même fichier).
    pub fn restore_state(&mut self, bytes: &[u8]) -> Result<(), TxError> {
        if bytes.len() < 40 || bytes[..8] != TX_STATE_MAGIC {
            return Err(crate::SchedError::State("en-tête d'état de session invalide").into());
        }
        if bytes[8..40] != self.manifest_id {
            return Err(crate::SchedError::StateMismatch.into());
        }
        self.policy.restore_state(&bytes[40..])?;
        self.current = [None; LANES];
        Ok(())
    }

    /// Vide le cache d'encodeurs (mesures de latence à froid).
    pub fn drop_encoders(&mut self) {
        self.encoders.clear();
        self.current = [None; LANES];
    }
}
