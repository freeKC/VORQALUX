//! Récepteur : aiguillage des paquets, manifestes, machine d'états globale (DOSSIER §8.1).

use std::collections::{BTreeMap, HashSet};
use std::io::Read;
#[cfg(feature = "fs")]
use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};
use vq_content::sanitize_name;
use vq_wire::{BulkV2, ManifestV1, PacketType, PacketV1, MAX_ESI, NO_BLOCK};

use crate::assembly::{AsmKey, Assembler, FragOutcome, Partial, PreBuffer, PreOutcome};
use crate::decode::run_job_guarded;
#[cfg(feature = "threads")]
use crate::decode::WorkerPool;
use crate::error::{IoContext, RxError};
use crate::lru::Lru;
use crate::progress::{
    build_map, ChunkCounts, ChunkState, Counters, FinalFile, ManifestInfo, MemoryReport, Progress,
    RxState,
};
use crate::session::{Session, MANIFEST_FILE};
use crate::short::ShortPathCounters;
use crate::storage::{OpenMode, Storage, StorageFile, StorePath};
use crate::util::{hex, parse_hex32};
use crate::Limits;

/// Manifestes validés gardés en mémoire (indexés par tag) pour la détection des collisions.
const SEEN_MANIFESTS: usize = 64;
/// Tags suspendus gardés au plus (une collision réelle de 64 bits est hautement improbable).
const MAX_SUSPENDED_TAGS: usize = 1024;

/// Issue de l'ajout d'un fragment qui n'a pas (encore) complété de symbole.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FragmentOutcome {
    New,
    Duplicate,
    /// Copie différente d'un fragment déjà reçu : symbole en quarantaine jusqu'à arbitrage.
    Conflict,
    /// Version conflictuelle de trop, refusée.
    Refused,
    ForVerifiedChunk,
    DroppedCollision,
}

/// Issue d'un symbole complet (assemblé ou reçu par le chemin bulk).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SymbolOutcome {
    /// Nouveau (bloc, ESI) écrit dans le magasin de la session.
    Stored,
    Duplicate,
    /// Version différente d'un (bloc, ESI) déjà stocké : gardée, ESI écarté jusqu'à arbitrage.
    Conflict,
    /// Gardé dans le tampon avant manifeste.
    Buffered,
    BufferDuplicate,
    BufferDropped,
    ForVerifiedChunk,
    InvalidBlock,
    RefusedBlockFull,
    RefusedLowStorage,
    RefusedVersions,
    DroppedCollision,
    SessionComplete,
    Suspended,
    /// Erreur d'entrée/sortie : session suspendue (voir `Progress::error`).
    Failed,
}

/// Raison du rejet d'un manifeste.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ManifestReject {
    /// Le tag du paquet n'est pas le préfixe du SHA-256 des 256 octets.
    TagMismatch,
    /// Champ invalide ou incohérent (parseur strict de vq-wire).
    Invalid,
    /// Taille au-delà de `Limits::max_file_size` : refus avant toute allocation.
    TooLarge,
}

/// Issue d'un manifeste complet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ManifestOutcome {
    /// Manifeste de la session active.
    Active,
    /// Nouveau manifeste valide : attend `confirm`.
    AwaitingConfirmation,
    /// Session persistée reprise automatiquement (même manifest_id).
    Resumed,
    /// Valide, mais une autre session est en cours : proposé via `pending_manifest`.
    OtherSessionActive,
    /// Deux manifestes différents de même tag : sessions suspendues.
    Collision,
    /// La reprise de la session persistée a échoué (voir `Progress::error`) ; avec
    /// [`ResumeRule::AutoUnlessOffered`], le contenu est mis en attente d'accord.
    ResumeFailed,
    Rejected(ManifestReject),
}

/// Reprise d'une session persistée dont le manifeste est revu ([`Receiver::set_resume_rule`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ResumeRule {
    /// D'elle-même, dès qu'aucune session incomplète n'est active (comportement historique).
    #[default]
    Auto,
    /// D'elle-même, pour le PREMIER contenu vu par ce récepteur seulement : dès qu'une session y a été
    /// activée (même terminée) ou qu'un manifeste quelconque, nouveau compris, y a attendu un accord, tout
    /// autre contenu attend l'accord. Une reprise impossible (données illisibles, fichier publié disparu) met le
    /// contenu en attente : [`Receiver::confirm`] rend alors l'erreur. Emploi : ABI C 3.5, SDK Kotlin.
    AutoUnlessOffered,
    /// Jamais : proposée comme manifeste en attente, reprise à [`Receiver::confirm`].
    Ask,
}

/// Issue de l'ingestion d'un paquet ou d'un symbole.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IngestOutcome {
    /// Champs invalides (règles de vq-wire).
    Invalid,
    Idle,
    /// Réception en pause : paquet ignoré (compté).
    Paused,
    Fragment(FragmentOutcome),
    Symbol(SymbolOutcome),
    Manifest(ManifestOutcome),
}

#[derive(Debug, Clone)]
struct Known {
    id: [u8; 32],
    tag: [u8; 8],
    bytes: [u8; 256],
    manifest: ManifestV1,
}

impl Known {
    fn info(&self, resumable: bool) -> ManifestInfo {
        ManifestInfo {
            manifest_id: self.id,
            tag: self.tag,
            name: self.manifest.name.clone(),
            safe_name: sanitize_name(&self.manifest.name),
            file_size: self.manifest.file_size,
            chunk_count: self.manifest.chunk_count,
            file_sha256: self.manifest.file_sha256,
            merkle_root: self.manifest.merkle_root,
            resumable,
        }
    }
}

fn tag_of(id: &[u8; 32]) -> [u8; 8] {
    let mut t = [0u8; 8];
    t.copy_from_slice(&id[..8]);
    t
}

/// Récepteur persistant (contrat docs/ARCHITECTURE.md §3.7).
///
/// Le temps est un paramètre : l'appelant fournit son horloge monotone en millisecondes via
/// [`Receiver::set_time`] ; la logique n'appelle jamais l'horloge système, ce qui rend les
/// tests déterministes. Le stockage aussi : tous les fichiers passent par le [`Storage`] reçu
/// à la construction ([`Receiver::with_storage`] ; [`Receiver::open`] pour un répertoire).
pub struct Receiver {
    storage: Box<dyn Storage + Send>,
    sessions_dir: StorePath,
    limits: Limits,
    now_ms: u64,
    counters: Counters,
    assembler: Assembler,
    prebuffer: PreBuffer,
    seen: Lru<[u8; 8], Known>,
    persisted: BTreeMap<[u8; 32], Known>,
    suspended: HashSet<[u8; 8]>,
    pending: Option<Known>,
    active: Option<Session>,
    paused: bool,
    last_error: Option<String>,
    last_rejection: Option<String>,
    /// Bits du tag comparés au SHA-256 du manifeste (64 ; réduit seulement par les tests
    /// internes pour simuler une collision de tag).
    tag_check_bits: u32,
    /// Reprise des sessions persistées revues.
    resume_rule: ResumeRule,
    /// Une session a été activée, ou un manifeste mis en attente d'accord, par ce récepteur : plus rien
    /// n'y reprend seul (règle `AutoUnlessOffered`).
    engaged: bool,
    /// Vrai : sessions sans voie courte (ADR 0022), récepteur de référence des essais internes.
    #[cfg(test)]
    short_path_off: bool,
    #[cfg(feature = "threads")]
    workers: Option<WorkerPool>,
}

impl Receiver {
    /// Ouvre le répertoire racine et inventorie les sessions persistées
    /// (`<root>/sessions/<manifest_id hex>/manifest.bin`). Une session n'est rechargée
    /// (journal, segments) que lorsque son manifeste est revu, ou par [`Receiver::resume_session`].
    /// Équivaut à [`Receiver::with_storage`] sur un [`crate::FsStorage`] enraciné en `root`.
    #[cfg(feature = "fs")]
    pub fn open(root: &Path, limits: Limits) -> Result<Receiver, RxError> {
        Receiver::with_storage(Box::new(crate::FsStorage::new(root)), limits)
    }

    /// Ouvre le récepteur sur un stockage quelconque (mémoire, stockage fourni par l'hôte) et
    /// inventorie les sessions persistées (`sessions/<manifest_id hex>/manifest.bin`), comme
    /// [`Receiver::open`].
    pub fn with_storage(
        mut storage: Box<dyn Storage + Send>,
        limits: Limits,
    ) -> Result<Receiver, RxError> {
        limits.validate()?;
        let sessions_dir = StorePath::root().join("sessions");
        storage
            .create_dir_all(&sessions_dir)
            .ctx("création de sessions/")?;
        let mut persisted = BTreeMap::new();
        let mut counters = Counters::default();
        storage
            .list(&sessions_dir, &mut |st, entry| {
                let Some((name, id)) = entry
                    .name()
                    .and_then(|n| parse_hex32(n).map(|id| (n.to_owned(), id)))
                else {
                    return Ok(());
                };
                match read_persisted_manifest(st, &sessions_dir.join(&name), &id) {
                    Some((bytes, manifest)) => {
                        persisted.insert(
                            id,
                            Known {
                                id,
                                tag: tag_of(&id),
                                bytes,
                                manifest,
                            },
                        );
                    }
                    None => counters.manifests_rejected += 1,
                }
                Ok(())
            })
            .ctx("lecture de sessions/")?;
        // Deux sessions persistées de même tag : collision, toutes deux suspendues.
        let mut suspended = HashSet::new();
        let mut tags = HashSet::new();
        for k in persisted.values() {
            if !tags.insert(k.tag) && suspended.insert(k.tag) {
                counters.tag_collisions += 1;
            }
        }
        // Sans la feature `threads`, `worker_threads` est sans effet : décodage sur le fil appelant
        // dans `poll` (mêmes résultats, budget `poll_budget` par appel).
        #[cfg(feature = "threads")]
        let workers = if limits.worker_threads > 0 {
            Some(WorkerPool::new(limits.worker_threads).ctx("création des threads de décodage")?)
        } else {
            None
        };
        Ok(Receiver {
            storage,
            sessions_dir,
            assembler: Assembler::new(limits.assembly_capacity, limits.conflict_lead),
            prebuffer: PreBuffer::new(limits.prebuffer_bytes, limits.prebuffer_max_age_ms),
            limits,
            now_ms: 0,
            counters,
            seen: Lru::new(SEEN_MANIFESTS),
            persisted,
            suspended,
            pending: None,
            active: None,
            paused: false,
            last_error: None,
            last_rejection: None,
            tag_check_bits: 64,
            resume_rule: ResumeRule::default(),
            engaged: false,
            #[cfg(test)]
            short_path_off: false,
            #[cfg(feature = "threads")]
            workers,
        })
    }

    /// Horloge de l'appelant (ms, monotone). Une valeur antérieure est ignorée.
    pub fn set_time(&mut self, now_ms: u64) {
        self.now_ms = self.now_ms.max(now_ms);
    }

    pub fn now_ms(&self) -> u64 {
        self.now_ms
    }

    pub fn limits(&self) -> &Limits {
        &self.limits
    }

    /// Suspend l'ingestion (les paquets sont comptés puis ignorés) ; `poll` continue.
    pub fn pause(&mut self) {
        self.paused = true;
    }

    pub fn resume(&mut self) {
        self.paused = false;
    }

    // ------------------------------------------------------------------ ingestion

    /// Paquet V1 déjà validé par RS + CRC (vq-phy) : fragments → symboles → magasin.
    pub fn ingest_v1(&mut self, pkt: &PacketV1) -> IngestOutcome {
        if pkt.validate().is_err() {
            self.counters.packets_invalid += 1;
            return IngestOutcome::Invalid;
        }
        self.counters.packets_accepted += 1;
        if self.paused {
            self.counters.packets_ignored_paused += 1;
            return IngestOutcome::Paused;
        }
        match pkt.ptype {
            PacketType::Idle => {
                self.counters.packets_idle += 1;
                IngestOutcome::Idle
            }
            PacketType::Manifest => {
                let r = self.assembler.push(
                    AsmKey::manifest(pkt.tag),
                    pkt.frag,
                    &pkt.payload,
                    None,
                    &mut self.counters,
                );
                if let Some((k, p)) = r.evicted {
                    self.on_assembly_eviction(k, p);
                }
                match r.symbol {
                    Some(bytes) => IngestOutcome::Manifest(self.on_manifest(pkt.tag, &bytes)),
                    None => IngestOutcome::Fragment(frag_outcome(r.outcome)),
                }
            }
            PacketType::Data => {
                if self.suspended.contains(&pkt.tag) {
                    self.counters.symbols_dropped_collision += 1;
                    return IngestOutcome::Fragment(FragmentOutcome::DroppedCollision);
                }
                if let Some(s) = self.active.as_ref().filter(|s| s.tag == pkt.tag) {
                    if pkt.block >= s.manifest.chunk_count {
                        self.counters.symbols_invalid_block += 1;
                        return IngestOutcome::Symbol(SymbolOutcome::InvalidBlock);
                    }
                    if s.chunk_state(pkt.block) == ChunkState::Verified {
                        // Inutile d'assembler : économise la RAM d'assemblage.
                        self.counters.fragments_for_verified_chunks += 1;
                        return IngestOutcome::Fragment(FragmentOutcome::ForVerifiedChunk);
                    }
                }
                let key = AsmKey {
                    tag: pkt.tag,
                    block: pkt.block,
                    esi: pkt.esi,
                };
                // Nouvel assemblage : amorcé par les fragments persistés du symbole, s'il y en a.
                let restored = if self.assembler.contains(&key) {
                    None
                } else {
                    self.active
                        .as_mut()
                        .filter(|s| s.tag == pkt.tag)
                        .and_then(|s| {
                            s.restore_fragments(
                                &mut *self.storage,
                                pkt.block,
                                pkt.esi,
                                &mut self.counters,
                            )
                        })
                };
                let r =
                    self.assembler
                        .push(key, pkt.frag, &pkt.payload, restored, &mut self.counters);
                if let Some((k, p)) = r.evicted {
                    self.on_assembly_eviction(k, p);
                }
                match r.symbol {
                    Some(sym) => {
                        IngestOutcome::Symbol(self.route_symbol(pkt.tag, pkt.block, pkt.esi, &sym))
                    }
                    None => IngestOutcome::Fragment(frag_outcome(r.outcome)),
                }
            }
        }
    }

    /// Symbole complet de 256 octets (format bulk V2, profils denses) : même magasin que V1.
    pub fn ingest_symbol(
        &mut self,
        tag: [u8; 8],
        block: u32,
        esi: u32,
        sym: &[u8; 256],
    ) -> IngestOutcome {
        if block == NO_BLOCK || esi > MAX_ESI {
            self.counters.packets_invalid += 1;
            return IngestOutcome::Invalid;
        }
        self.counters.bulk_symbols_received += 1;
        if self.paused {
            self.counters.packets_ignored_paused += 1;
            return IngestOutcome::Paused;
        }
        IngestOutcome::Symbol(self.route_symbol(tag, block, esi, sym))
    }

    /// Manifeste complet de 256 octets (paquet bulk V2 de type manifeste).
    pub fn ingest_manifest(&mut self, tag: [u8; 8], bytes: &[u8; 256]) -> IngestOutcome {
        self.counters.bulk_manifests_received += 1;
        if self.paused {
            self.counters.packets_ignored_paused += 1;
            return IngestOutcome::Paused;
        }
        IngestOutcome::Manifest(self.on_manifest(tag, bytes))
    }

    /// Paquet bulk V2 décodé (RS + CRC) : aiguillé selon son type.
    pub fn ingest_bulk(&mut self, pkt: &BulkV2) -> IngestOutcome {
        if pkt.validate().is_err() {
            self.counters.packets_invalid += 1;
            return IngestOutcome::Invalid;
        }
        match pkt.ptype {
            PacketType::Idle => {
                self.counters.packets_idle += 1;
                IngestOutcome::Idle
            }
            PacketType::Manifest => self.ingest_manifest(pkt.tag, &pkt.payload),
            PacketType::Data => self.ingest_symbol(pkt.tag, pkt.block, pkt.esi, &pkt.payload),
        }
    }

    /// Symbole incomplet évincé du LRU d'assemblage : ses fragments non encore persistés sont
    /// écrits dans le magasin de la session active si possible, sinon comptés perdus.
    fn on_assembly_eviction(&mut self, key: AsmKey, mut p: Partial) {
        let lost = match self.active.as_mut() {
            Some(s) if s.tag == key.tag && !key.is_manifest() => s.persist_fragments(
                &mut *self.storage,
                key.block,
                key.esi,
                &mut p,
                &mut self.counters,
            ),
            _ => p.unpersisted_count(),
        };
        self.counters.fragments_evicted += lost;
    }

    /// Persiste les fragments des symboles incomplets de la session active encore en RAM
    /// (fermeture, mise en arrière-plan) : ils survivent ainsi à un redémarrage.
    fn persist_assembly(&mut self) {
        let Some(s) = self.active.as_mut() else {
            return;
        };
        let tag = s.tag;
        let counters = &mut self.counters;
        let st = &mut *self.storage;
        self.assembler.for_each_incomplete(&tag, &mut |k, p| {
            let _ = s.persist_fragments(st, k.block, k.esi, p, counters);
        });
    }

    fn route_symbol(
        &mut self,
        tag: [u8; 8],
        block: u32,
        esi: u32,
        sym: &[u8; 256],
    ) -> SymbolOutcome {
        if self.suspended.contains(&tag) {
            self.counters.symbols_dropped_collision += 1;
            return SymbolOutcome::DroppedCollision;
        }
        let now = self.now_ms;
        if let Some(s) = self.active.as_mut().filter(|s| s.tag == tag) {
            return s.ingest(&mut *self.storage, block, esi, sym, now, &mut self.counters);
        }
        // Tag inconnu, manifeste non confirmé ou autre session : tampon borné, jamais attaché
        // à une session avant validation complète de son manifeste.
        match self
            .prebuffer
            .push(tag, block, esi, sym, now, &mut self.counters)
        {
            PreOutcome::Buffered => SymbolOutcome::Buffered,
            PreOutcome::Duplicate => SymbolOutcome::BufferDuplicate,
            PreOutcome::Dropped => SymbolOutcome::BufferDropped,
        }
    }

    fn tag_matches(&self, tag: &[u8; 8], id: &[u8; 32]) -> bool {
        let a = u64::from_be_bytes(*tag);
        let b = u64::from_be_bytes(tag_of(id));
        let bits = self.tag_check_bits.min(64);
        if bits == 0 {
            return true;
        }
        (a ^ b) >> (64 - bits) == 0
    }

    fn on_manifest(&mut self, tag: [u8; 8], bytes: &[u8; 256]) -> ManifestOutcome {
        let id: [u8; 32] = Sha256::digest(bytes).into();
        if !self.tag_matches(&tag, &id) {
            self.counters.manifests_rejected += 1;
            self.last_rejection = Some("tag différent du préfixe de SHA-256(manifeste)".into());
            return ManifestOutcome::Rejected(ManifestReject::TagMismatch);
        }
        let known = match self.seen.get_mut(&tag) {
            Some(k) if k.id == id => {
                self.counters.manifests_repeated += 1;
                k.clone()
            }
            _ => {
                let manifest = match ManifestV1::parse(bytes) {
                    Ok(m) => m,
                    Err(e) => {
                        self.counters.manifests_rejected += 1;
                        self.last_rejection = Some(format!("manifeste invalide : {e}"));
                        return ManifestOutcome::Rejected(ManifestReject::Invalid);
                    }
                };
                if manifest.file_size > self.limits.max_file_size {
                    self.counters.manifests_rejected += 1;
                    self.counters.manifests_too_large += 1;
                    self.last_rejection = Some(format!(
                        "fichier de {} octets au-delà de la limite de {} octets",
                        manifest.file_size, self.limits.max_file_size
                    ));
                    return ManifestOutcome::Rejected(ManifestReject::TooLarge);
                }
                if self.collides(&tag, &id) {
                    self.handle_collision(tag);
                    return ManifestOutcome::Collision;
                }
                self.counters.manifests_valid += 1;
                let k = Known {
                    id,
                    tag,
                    bytes: *bytes,
                    manifest,
                };
                self.seen.insert(tag, k.clone());
                k
            }
        };
        if self.suspended.contains(&tag) {
            return ManifestOutcome::Collision;
        }
        if self.active.as_ref().is_some_and(|s| s.id == id) {
            return ManifestOutcome::Active;
        }
        let can_switch = self
            .active
            .as_ref()
            .is_none_or(|s| s.is_complete() || s.is_suspended());
        let persisted = self.persisted.contains_key(&id);
        let auto = match self.resume_rule {
            ResumeRule::Auto => can_switch,
            ResumeRule::AutoUnlessOffered => !self.engaged,
            ResumeRule::Ask => false,
        };
        let mut failed = false;
        if persisted && auto {
            match self.activate_persisted(&id) {
                Ok(()) => return ManifestOutcome::Resumed,
                Err(e) => {
                    self.last_error = Some(format!("reprise impossible : {e}"));
                    failed = true;
                }
            }
            if self.resume_rule == ResumeRule::Auto {
                return ManifestOutcome::ResumeFailed;
            }
        }
        self.engaged = true;
        self.pending = Some(known);
        if failed {
            return ManifestOutcome::ResumeFailed;
        }
        if can_switch {
            ManifestOutcome::AwaitingConfirmation
        } else {
            ManifestOutcome::OtherSessionActive
        }
    }

    fn collides(&self, tag: &[u8; 8], id: &[u8; 32]) -> bool {
        self.seen.peek(tag).is_some_and(|k| &k.id != id)
            || self
                .persisted
                .values()
                .any(|k| &k.tag == tag && &k.id != id)
            || self
                .active
                .as_ref()
                .is_some_and(|s| &s.tag == tag && &s.id != id)
            || self
                .pending
                .as_ref()
                .is_some_and(|k| &k.tag == tag && &k.id != id)
    }

    fn handle_collision(&mut self, tag: [u8; 8]) {
        self.counters.tag_collisions += 1;
        if self.suspended.len() < MAX_SUSPENDED_TAGS {
            self.suspended.insert(tag);
        }
        let msg = format!("collision de tag {} : sessions suspendues", hex(&tag));
        if let Some(s) = self.active.as_mut().filter(|s| s.tag == tag) {
            s.suspend(&msg);
        }
        if self.pending.as_ref().is_some_and(|k| k.tag == tag) {
            self.pending = None;
        }
        let dropped = self.prebuffer.drain_tag(&tag);
        self.counters.symbols_dropped_collision += dropped.len() as u64;
        self.assembler.forget_tag(&tag);
        self.last_error = Some(msg);
    }

    // ------------------------------------------------------------------ sessions

    /// Reprise des sessions persistées : `false` (défaut) les reprend d'elles-mêmes dès que leur
    /// manifeste est revu ; `true` les propose comme manifeste en attente
    /// ([`Receiver::pending_manifest`], reprise possible) et ne les reprend qu'à
    /// [`Receiver::confirm`] (ou [`Receiver::resume_session`]). Réglage employé par l'ABI C 3.0
    /// (consentement explicite, ADR 0018) ; les autres usagers gardent la reprise automatique.
    /// Équivaut à [`Receiver::set_resume_rule`] avec [`ResumeRule::Ask`] ou [`ResumeRule::Auto`].
    pub fn set_resume_needs_confirmation(&mut self, on: bool) {
        self.resume_rule = if on {
            ResumeRule::Ask
        } else {
            ResumeRule::Auto
        };
    }

    /// Règle de reprise des sessions persistées ; à choisir avant la première ingestion.
    pub fn set_resume_rule(&mut self, rule: ResumeRule) {
        self.resume_rule = rule;
    }

    /// Manifeste validé en attente de confirmation (état AWAIT_CONFIRMATION).
    pub fn pending_manifest(&self) -> Option<ManifestInfo> {
        self.pending
            .as_ref()
            .map(|k| k.info(self.persisted.contains_key(&k.id)))
    }

    /// Sessions persistées connues (reprise possible).
    pub fn sessions(&self) -> Vec<ManifestInfo> {
        self.persisted.values().map(|k| k.info(true)).collect()
    }

    /// Accord de l'utilisateur : crée la session (ou reprend la session persistée de même
    /// manifest_id). Aucune écriture massive n'a lieu avant cet appel.
    pub fn confirm(&mut self, manifest_id: [u8; 32]) -> Result<(), RxError> {
        if self.active.as_ref().is_some_and(|s| s.id == manifest_id) {
            return Ok(());
        }
        if self.persisted.contains_key(&manifest_id) {
            return self.resume_session(manifest_id);
        }
        let Some(known) = self.pending.clone().filter(|k| k.id == manifest_id) else {
            return Err(RxError::UnknownManifest);
        };
        if self.suspended.contains(&known.tag) {
            return Err(RxError::TagCollision);
        }
        let size = known.manifest.file_size;
        if size > self.limits.max_file_size {
            return Err(RxError::FileTooLarge {
                size,
                limit: self.limits.max_file_size,
            });
        }
        if let Some(budget) = self.limits.disk_budget {
            let needed = size.saturating_add(self.limits.temp_cap_for(size));
            if needed > budget {
                return Err(RxError::InsufficientStorage { needed, budget });
            }
        }
        self.close_active()?;
        let dir = self.sessions_dir.join(&hex(&known.id));
        #[cfg_attr(not(test), allow(unused_mut))]
        let mut session = Session::create(
            &mut *self.storage,
            &dir,
            known.manifest.clone(),
            &known.bytes,
            &self.limits,
            self.now_ms,
        )?;
        #[cfg(test)]
        if self.short_path_off {
            session.disable_short_path();
        }
        self.counters.sessions_created += 1;
        self.persisted.insert(known.id, known.clone());
        self.active = Some(session);
        self.engaged = true;
        self.pending = None;
        self.drain_prebuffer(known.tag);
        Ok(())
    }

    /// Reprise explicite d'une session persistée (même manifest_id), sans attendre son
    /// manifeste à l'écran. Les données ne sont attachées que par le tag de ce manifeste
    /// déjà validé.
    pub fn resume_session(&mut self, manifest_id: [u8; 32]) -> Result<(), RxError> {
        if self.active.as_ref().is_some_and(|s| s.id == manifest_id) {
            return Ok(());
        }
        let tag = self
            .persisted
            .get(&manifest_id)
            .map(|k| k.tag)
            .ok_or(RxError::UnknownManifest)?;
        if self.suspended.contains(&tag) {
            return Err(RxError::TagCollision);
        }
        self.activate_persisted(&manifest_id)
    }

    fn activate_persisted(&mut self, id: &[u8; 32]) -> Result<(), RxError> {
        let known = self
            .persisted
            .get(id)
            .cloned()
            .ok_or(RxError::UnknownManifest)?;
        // Même borne qu'à la réception d'un manifeste, avant toute allocation à la taille annoncée :
        // une session relue du stockage n'est pas plus sûre qu'un manifeste lu à l'écran.
        let size = known.manifest.file_size;
        if size > self.limits.max_file_size {
            return Err(RxError::FileTooLarge {
                size,
                limit: self.limits.max_file_size,
            });
        }
        self.close_active()?;
        let dir = self.sessions_dir.join(&hex(id));
        let mut session = Session::open(
            &mut *self.storage,
            &dir,
            known.manifest.clone(),
            &known.bytes,
            &self.limits,
            &mut self.counters,
            self.now_ms,
        )?;
        #[cfg(test)]
        if self.short_path_off {
            session.disable_short_path();
        }
        // Session finie dont le fichier publié a disparu ou changé de taille : rien à rendre, rien à
        // recevoir. Dite tout de suite, au lieu d'un état COMPLETE que la finalisation démentirait.
        if self.resume_rule == ResumeRule::AutoUnlessOffered && session.is_complete() {
            session.finalize(&mut *self.storage, &mut self.counters)?;
        }
        self.counters.sessions_resumed += 1;
        self.active = Some(session);
        self.engaged = true;
        if self.pending.as_ref().is_some_and(|k| &k.id == id) {
            self.pending = None;
        }
        self.drain_prebuffer(known.tag);
        Ok(())
    }

    fn close_active(&mut self) -> Result<(), RxError> {
        self.persist_assembly();
        if let Some(mut s) = self.active.take() {
            s.close(&mut *self.storage, &mut self.counters)
                .ctx("fermeture de la session")?;
        }
        Ok(())
    }

    fn drain_prebuffer(&mut self, tag: [u8; 8]) {
        let syms = self.prebuffer.drain_tag(&tag);
        let now = self.now_ms;
        if let Some(s) = self.active.as_mut() {
            for p in syms {
                self.counters.prebuffer_drained += 1;
                s.ingest(
                    &mut *self.storage,
                    p.block,
                    p.esi,
                    &p.data,
                    now,
                    &mut self.counters,
                );
            }
        }
    }

    // ------------------------------------------------------------------ travail

    /// Avance les décodages et les commits (budget borné en mode synchrone ; collecte non
    /// bloquante des threads de travail sinon) et applique les fsync par lots.
    pub fn poll(&mut self) -> Result<(), RxError> {
        self.poll_inner(false).map(|_| ())
    }

    /// Répète `poll` jusqu'à épuisement du travail décodable (attend les threads de travail).
    pub fn run_until_idle(&mut self) -> Result<(), RxError> {
        loop {
            self.poll_inner(true)?;
            // Chaque tour vide la file des blocs prêts ou récupère un résultat : la boucle se
            // termine, car un bloc en échec n'est reproposé qu'avec de nouveaux symboles.
            #[cfg(feature = "threads")]
            let busy = self.workers.as_ref().is_some_and(|p| p.busy_count() > 0);
            #[cfg(not(feature = "threads"))]
            let busy = false;
            let ready = self
                .active
                .as_ref()
                .is_some_and(|s| s.has_ready() && !s.is_suspended());
            if !busy && !ready {
                return Ok(());
            }
        }
    }

    fn poll_inner(&mut self, blocking: bool) -> Result<usize, RxError> {
        let now = self.now_ms;
        self.prebuffer.expire(now, &mut self.counters);
        let Some(s) = self.active.as_mut() else {
            return Ok(0);
        };
        let st = &mut *self.storage;
        // Un fsync en échec (disque plein : LOW_STORAGE ; autre : session suspendue) est
        // retenté au lot suivant ; il n'empêche pas la collecte des résultats en vol.
        let sync_err = match s.maybe_sync(st, now, &mut self.counters) {
            Ok(()) => None,
            Err(e) => s.sync_failure(e, &mut self.counters),
        };
        // Une erreur de planification n'interrompt pas l'intégration des résultats déjà
        // obtenus (collectés ou calculés) : ils sont appliqués avant de la rendre.
        let mut results = Vec::new();
        let mut sched_err = None;
        #[cfg(feature = "threads")]
        let pool = self.workers.as_mut();
        #[cfg(not(feature = "threads"))]
        let pool: Option<std::convert::Infallible> = None;
        #[cfg(not(feature = "threads"))]
        let _ = blocking;
        match pool {
            None => {
                for _ in 0..self.limits.poll_budget {
                    match s.next_job(st, &mut self.counters) {
                        Ok(Some(job)) => results.push(run_job_guarded(&job)),
                        Ok(None) => break,
                        Err(e) => {
                            sched_err = Some(e);
                            break;
                        }
                    }
                }
            }
            #[cfg(not(feature = "threads"))]
            Some(never) => match never {},
            #[cfg(feature = "threads")]
            Some(pool) => {
                results.extend(pool.try_collect());
                while pool.has_idle() {
                    match s.next_job(st, &mut self.counters) {
                        Ok(Some(job)) => {
                            if let Some(r) = pool.dispatch(job) {
                                results.push(r);
                            }
                        }
                        Ok(None) => break,
                        Err(e) => {
                            sched_err = Some(e);
                            break;
                        }
                    }
                }
                if blocking && results.is_empty() && sched_err.is_none() {
                    if let Some(r) = pool.recv_blocking() {
                        results.push(r);
                    }
                }
            }
        }
        let n = results.len();
        let applied = s.apply(st, results, &mut self.counters);
        s.update_low_storage();
        if let Some(e) = sched_err {
            return Err(e);
        }
        applied?;
        match sync_err {
            Some(e) => Err(e),
            None => Ok(n),
        }
    }

    /// Vide les tampons et fsync immédiatement (mise en arrière-plan de l'application).
    pub fn flush(&mut self) -> Result<(), RxError> {
        self.persist_assembly();
        if let Some(s) = self.active.as_mut() {
            s.close(&mut *self.storage, &mut self.counters)
                .ctx("fsync des segments")?;
        }
        Ok(())
    }

    /// SHA-256 complet de file.part, comparaison au manifeste, puis publication sous
    /// `final/<nom assaini>` dans le répertoire de session.
    pub fn finalize(&mut self) -> Result<FinalFile, RxError> {
        let s = self.active.as_mut().ok_or(RxError::NoActiveSession)?;
        s.finalize(&mut *self.storage, &mut self.counters)
    }

    /// Chemin logique, dans le stockage, du fichier publié de la session active (après
    /// [`Receiver::finalize`], ou à la reprise d'une session déjà finalisée).
    pub fn final_location(&self) -> Option<StorePath> {
        let s = self.active.as_ref()?;
        let f = s.final_file()?;
        Some(s.dir().join(crate::session::FINAL_DIR).join(&f.safe_name))
    }

    /// Ouvre en lecture seule le fichier publié de la session active, depuis le stockage :
    /// accès au fichier reconstruit pour un hôte sans système de fichiers (export par flux).
    pub fn open_final_file(&mut self) -> Result<Box<dyn StorageFile>, RxError> {
        let path = self.final_location().ok_or(RxError::NoActiveSession)?;
        self.storage
            .open(&path, OpenMode::READ)
            .ctx("ouverture du fichier final")
    }

    // ------------------------------------------------------------------ observation

    /// État global (DOSSIER §8.1).
    pub fn state(&self) -> RxState {
        // Une session en erreur reste visible même en pause : l'utilisateur doit agir.
        if self.active.as_ref().is_some_and(|s| s.is_suspended()) {
            return RxState::Error;
        }
        if self.paused {
            return RxState::Paused;
        }
        if let Some(s) = &self.active {
            if !s.is_complete() || self.pending.is_none() {
                return s.state();
            }
        }
        if self.pending.is_some() {
            return RxState::AwaitConfirmation;
        }
        if self.assembler.has_pending_manifest() || !self.prebuffer.is_empty() {
            return RxState::ManifestPending;
        }
        RxState::Searching
    }

    /// État d'un chunk de la session active.
    pub fn chunk_state(&self, block: u32) -> Option<ChunkState> {
        let s = self.active.as_ref()?;
        (block < s.manifest.chunk_count).then(|| s.chunk_state(block))
    }

    /// Chunks par état de la session active (sans construire la carte).
    pub fn chunk_counts(&self) -> ChunkCounts {
        ChunkCounts::from_array(&self.active.as_ref().map(|s| s.counts()).unwrap_or([0; 5]))
    }

    /// Étiquette de la session active (lecture seule, O(1) ; sert au collecteur multi-sources
    /// pour compter les symboles d'une autre émission, jamais rattachés à la session active).
    pub fn active_tag(&self) -> Option<[u8; 8]> {
        self.active.as_ref().map(|s| s.tag)
    }

    /// Répertoire de la session active ([`Storage::locate`] ; chemin logique relatif à la racine
    /// du stockage si celui-ci n'a pas d'emplacement dans le système de fichiers).
    #[cfg(feature = "fs")]
    pub fn session_dir(&self) -> Option<PathBuf> {
        let dir = self.active.as_ref()?.dir();
        Some(
            self.storage
                .locate(dir)
                .unwrap_or_else(|| dir.to_path_buf()),
        )
    }

    /// Chemin logique, dans le stockage, du répertoire de la session active.
    pub fn session_location(&self) -> Option<StorePath> {
        self.active.as_ref().map(|s| s.dir().clone())
    }

    pub fn counters(&self) -> &Counters {
        &self.counters
    }

    /// Compteurs de la voie courte des petits contenus (ADR 0022) pour la session active ; nuls
    /// sans session. Tenus à part de [`Receiver::counters`].
    pub fn short_path_counters(&self) -> ShortPathCounters {
        self.active
            .as_ref()
            .map(|s| s.short_counters())
            .unwrap_or_default()
    }

    /// Octets temporaires sur disque de la session active (symboles et journal), en O(1) :
    /// à préférer à [`Receiver::snapshot`] dans une boucle de réception.
    pub fn temp_disk_bytes(&self) -> u64 {
        self.active.as_ref().map(|s| s.temp_bytes()).unwrap_or(0)
    }

    /// Octets vérifiés de la session active, en O(1).
    pub fn verified_bytes(&self) -> u64 {
        self.active
            .as_ref()
            .map(|s| s.verified_bytes())
            .unwrap_or(0)
    }

    /// Instantané : uniquement des états et compteurs réels.
    pub fn snapshot(&self) -> Progress {
        let active = self.active.as_ref();
        let manifest = active.and_then(|s| self.persisted.get(&s.id).map(|k| k.info(true)));
        let (file_size, chunk_count) = active
            .map(|s| (s.manifest.file_size, s.manifest.chunk_count))
            .unwrap_or((0, 0));
        let counts = active.map(|s| s.counts()).unwrap_or([0; 5]);
        let chunk_map = match active {
            Some(s) => {
                // Carte entretenue par transitions : un parcours des `chunk_count` chunks à
                // chaque instantané coûtait O(C) par appel (27 fois plus lent à 100 Gio).
                let map = s.chunk_map();
                debug_assert_eq!(
                    map,
                    build_map(chunk_count, |i| s.chunk_state(i)),
                    "carte incrémentale différente du parcours complet"
                );
                map
            }
            None => Vec::new(),
        };
        let error = active
            .and_then(|s| s.error().map(str::to_owned))
            .or_else(|| self.last_error.clone());
        if let Some(s) = active {
            // Somme tenue par transitions : comparée au parcours complet en débogage seulement.
            debug_assert_eq!(
                s.symbols_useful(),
                s.symbols_useful_rescan(),
                "symboles utiles différents du parcours complet"
            );
        }
        Progress {
            state: self.state(),
            error,
            last_rejection: self.last_rejection.clone(),
            manifest,
            pending_manifest: self.pending_manifest(),
            file_size,
            verified_bytes: active.map(|s| s.verified_bytes()).unwrap_or(0),
            symbols_needed: active.map(|s| s.symbols_needed()).unwrap_or(0),
            symbols_useful: active.map(|s| s.symbols_useful()).unwrap_or(0),
            chunk_count,
            chunks: ChunkCounts::from_array(&counts),
            chunk_map,
            temp_disk_bytes: active.map(|s| s.temp_bytes()).unwrap_or(0),
            temp_disk_cap: active.map(|s| s.temp_cap()).unwrap_or(0),
            prebuffer_symbols: self.prebuffer.len() as u64,
            final_file: active.and_then(|s| s.final_file().cloned()),
            counters: self.counters.clone(),
        }
    }

    /// Empreinte mémoire des structures bornées.
    pub fn memory_report(&self) -> MemoryReport {
        let mut r = MemoryReport {
            assembly_entries: self.assembler.len() as u64,
            prebuffer_symbols: self.prebuffer.len() as u64,
            estimated_bytes: self.assembler.estimated_bytes() + self.prebuffer.bytes() as u64,
            ..MemoryReport::default()
        };
        if let Some(s) = &self.active {
            s.memory(&mut r);
        }
        r
    }

    /// Réduit la comparaison tag/SHA-256 pour fabriquer une collision de tag (tests internes).
    #[cfg(test)]
    pub(crate) fn weaken_tag_check_for_tests(&mut self, bits: u32) {
        self.tag_check_bits = bits;
    }

    /// Progression selon les règles d'avant le lot 2 de l'ADR 0022 (tests internes).
    #[cfg(test)]
    pub(crate) fn old_symbol_counts_for_tests(&self) -> (u64, u64) {
        self.active
            .as_ref()
            .map_or((0, 0), |s| s.old_symbol_counts())
    }

    /// Règles d'avant l'ADR 0022 pour les sessions ouvertes ensuite (tests internes).
    #[cfg(test)]
    pub(crate) fn disable_short_path_for_tests(&mut self) {
        self.short_path_off = true;
    }
}

impl Drop for Receiver {
    fn drop(&mut self) {
        // Fermeture propre au mieux : les écritures tamponnées sont rendues durables. Un échec
        // ici équivaut à un crash, cas que la reprise traite.
        self.persist_assembly();
        if let Some(s) = self.active.as_mut() {
            let _ = s.close(&mut *self.storage, &mut self.counters);
        }
    }
}

fn frag_outcome(o: FragOutcome) -> FragmentOutcome {
    match o {
        FragOutcome::New => FragmentOutcome::New,
        FragOutcome::Duplicate => FragmentOutcome::Duplicate,
        FragOutcome::Conflict => FragmentOutcome::Conflict,
        FragOutcome::Refused => FragmentOutcome::Refused,
    }
}

/// Lit et valide `manifest.bin` d'une session : parse strict et SHA-256 égal au nom du
/// répertoire.
fn read_persisted_manifest(
    st: &mut dyn Storage,
    dir: &StorePath,
    id: &[u8; 32],
) -> Option<([u8; 256], ManifestV1)> {
    let mut f = st.open(&dir.join(MANIFEST_FILE), OpenMode::READ).ok()?;
    let mut bytes = [0u8; 256];
    if crate::util::read_full(&mut f, &mut bytes).ok()? != 256 {
        return None;
    }
    let mut extra = [0u8; 1];
    if f.read(&mut extra).ok()? != 0 {
        return None;
    }
    let digest: [u8; 32] = Sha256::digest(bytes).into();
    if &digest != id {
        return None;
    }
    let manifest = ManifestV1::parse(&bytes).ok()?;
    Some((bytes, manifest))
}
