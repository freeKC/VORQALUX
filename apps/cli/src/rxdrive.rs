//! Pilotage du récepteur persistant commun à `logical`, `sim` et `decode-frames` : ingestion
//! avec statistiques par voie, confirmation du manifeste, finalisation et contrôle du SHA-256.

use std::path::{Path, PathBuf};

use serde::Serialize;
use vorqalux_rx::runtime::funnel::PacketWindow;
use vq_phy::Lane;
use vq_rx::{
    FragmentOutcome, Funnel, IngestOutcome, Limits, ManifestInfo, ManifestOutcome, ManifestReject,
    PhyCounters, Progress, Receiver, RxState, SymbolOutcome,
};
use vq_wire::{PacketType, PacketV1};

use crate::common::{hex, lane_name, sha256_file, CliError};

/// Statistiques réelles d'une voie, telles que le récepteur les a classées.
#[derive(Debug, Clone, Default, Serialize, PartialEq, Eq)]
pub struct LaneStats {
    pub lane: String,
    /// Paquets V1 remis au récepteur (CRC valide).
    pub packets: u64,
    /// Fragments nouveaux pour le récepteur (y compris celui qui complète un symbole).
    pub fragments_new: u64,
    /// Fragments déjà reçus (même voie ou autre voie).
    pub fragments_duplicate: u64,
    /// Fragments d'un chunk déjà vérifié.
    pub fragments_for_verified: u64,
    /// Symboles nouveaux complétés par un fragment de cette voie.
    pub symbols_new: u64,
    /// Symboles complétés mais déjà stockés.
    pub symbols_duplicate: u64,
    /// Paquets du manifeste.
    pub manifest_packets: u64,
    /// Autres issues (conflits, refus, tampon avant manifeste…).
    pub other: u64,
}

/// Raison pour laquelle la réception ne peut plus progresser dans ce processus, quel que soit
/// le nombre de paquets encore observés.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Blocked {
    /// Le manifeste visé a été refusé (taille au-delà de la limite, espace insuffisant,
    /// collision de tag, reprise impossible) : le carrousel le répétera sans fin, toujours
    /// refusé.
    Refused(String),
    /// La session active est suspendue (erreur d'entrée/sortie, collision de tag) : plus aucun
    /// symbole n'est accepté.
    Suspended(String),
}

impl Blocked {
    /// Statut de rapport correspondant.
    pub fn status(&self) -> &'static str {
        match self {
            Blocked::Refused(_) => "REFUSED",
            Blocked::Suspended(_) => "SUSPENDED",
        }
    }

    /// Motif lisible.
    pub fn reason(&self) -> &str {
        match self {
            Blocked::Refused(r) | Blocked::Suspended(r) => r,
        }
    }
}

/// Récepteur + statistiques par voie.
pub struct RxDriver {
    pub rx: Receiver,
    pub lanes: [LaneStats; 4],
    /// Seul manifeste confirmé automatiquement (`None` : le premier manifeste valide).
    expected: Option<[u8; 32]>,
    /// Session reprise depuis le disque (reprise après arrêt).
    pub resumed: bool,
    /// Chunks vérifiés présents au moment de la reprise.
    pub verified_at_resume: u32,
    pub manifest: Option<ManifestInfo>,
    /// Manifestes valides non confirmés (autre manifest_id que celui attendu).
    pub foreign_manifests: u64,
    /// Refus du manifeste visé (le manifeste attendu, ou, sans attente, le premier manifeste
    /// tant qu'aucune session n'est confirmée), avec son motif.
    pub refusal: Option<String>,
    /// Octets vérifiés de la session au moment de sa reprise (0 sans reprise) : partage
    /// optique / repris de l'entonnoir (`Funnel::set_verified_at_attach`).
    pub verified_bytes_at_resume: u64,
    /// Compteurs de l'entonnoir que `vq-rx` ne tient pas (docs/TRACE_FUNNEL.md §2.2, §2.4) :
    /// paquets V1 de manifeste et de données remis aux champs valides et hors pause…
    pub packets_manifest: u64,
    pub packets_data: u64,
    /// … et symboles complétés par l'assemblage V1 (issues `Symbol(_)` sauf `InvalidBlock`).
    pub symbols_completed: u64,
    /// Fenêtre de la ligne de trace `packets` (identités des paquets remis), si demandée.
    pub packet_window: Option<PacketWindow>,
}

/// Résultat de la finalisation.
#[derive(Debug, Clone, Serialize)]
pub struct FinalCheck {
    pub path: PathBuf,
    pub size: u64,
    /// SHA-256 recalculé par la CLI en relisant le fichier publié (indépendamment du récepteur).
    pub sha256: String,
    /// SHA-256 annoncé par le manifeste.
    pub manifest_sha256: String,
}

impl RxDriver {
    /// Ouvre le magasin. Si `expected` désigne une session persistée, elle est reprise
    /// immédiatement : c'est l'action « Reprendre » d'un récepteur réel, qui n'attend pas de
    /// revoir le manifeste pour rattacher ses données.
    pub fn open(
        store: &Path,
        limits: Limits,
        expected: Option<[u8; 32]>,
    ) -> Result<RxDriver, CliError> {
        let mut rx = Receiver::open(store, limits)?;
        let mut resumed = false;
        let mut verified_at_resume = 0;
        let mut verified_bytes_at_resume = 0;
        let mut manifest = None;
        if let Some(id) = expected {
            if let Some(info) = rx.sessions().into_iter().find(|s| s.manifest_id == id) {
                rx.resume_session(id)?;
                resumed = true;
                verified_at_resume = rx.chunk_counts().verified;
                verified_bytes_at_resume = rx.snapshot().verified_bytes;
                manifest = Some(info);
            }
        }
        Ok(RxDriver {
            rx,
            lanes: std::array::from_fn(|i| LaneStats {
                lane: Lane::from_index(i).map(lane_name).unwrap_or("?").into(),
                ..LaneStats::default()
            }),
            expected,
            resumed,
            verified_at_resume,
            manifest,
            foreign_manifests: 0,
            refusal: None,
            verified_bytes_at_resume,
            packets_manifest: 0,
            packets_data: 0,
            symbols_completed: 0,
            packet_window: None,
        })
    }

    /// Relevé de l'entonnoir (docs/TRACE_FUNNEL.md §6.1) tiré de l'instantané `snap` de ce
    /// récepteur : compteurs de `vq-rx`, compteurs de type de paquet et de symboles complétés
    /// tenus ici, partage optique / repris dès qu'une session est rattachée, et étage PHY si
    /// la commande démodule (`None` : champs PHY à `null`, transport logique).
    pub fn funnel(&self, snap: &Progress, phy: Option<&PhyCounters>) -> Funnel {
        let mut f = Funnel::from_progress(snap);
        if let Some(phy) = phy {
            f.set_phy(phy);
        }
        f.packets_manifest = Some(self.packets_manifest);
        f.packets_data = Some(self.packets_data);
        f.symbols_completed = Some(self.symbols_completed);
        if self.manifest.is_some() {
            f.set_verified_at_attach(if self.resumed {
                self.verified_bytes_at_resume
            } else {
                0
            });
        }
        f
    }

    /// Remet un paquet validé (CRC) observé sur `lane`.
    pub fn ingest(&mut self, lane: Lane, pkt: &PacketV1) -> Result<IngestOutcome, CliError> {
        let outcome = self.rx.ingest_v1(pkt);
        if !matches!(outcome, IngestOutcome::Invalid | IngestOutcome::Paused) {
            match pkt.ptype {
                PacketType::Manifest => self.packets_manifest += 1,
                PacketType::Data => self.packets_data += 1,
                PacketType::Idle => {}
            }
        }
        if matches!(outcome, IngestOutcome::Symbol(o) if o != SymbolOutcome::InvalidBlock) {
            self.symbols_completed += 1;
        }
        if let Some(w) = self.packet_window.as_mut() {
            w.record(lane, pkt, outcome);
        }
        let st = &mut self.lanes[lane.index()];
        st.packets += 1;
        match outcome {
            IngestOutcome::Fragment(FragmentOutcome::New) => st.fragments_new += 1,
            IngestOutcome::Fragment(FragmentOutcome::Duplicate) => st.fragments_duplicate += 1,
            IngestOutcome::Fragment(FragmentOutcome::ForVerifiedChunk)
            | IngestOutcome::Symbol(SymbolOutcome::ForVerifiedChunk) => {
                st.fragments_for_verified += 1
            }
            IngestOutcome::Symbol(SymbolOutcome::Stored) => {
                st.fragments_new += 1;
                st.symbols_new += 1;
            }
            IngestOutcome::Symbol(SymbolOutcome::Duplicate | SymbolOutcome::BufferDuplicate) => {
                st.fragments_new += 1;
                st.symbols_duplicate += 1;
            }
            IngestOutcome::Symbol(SymbolOutcome::Buffered) => st.fragments_new += 1,
            IngestOutcome::Manifest(_) => st.manifest_packets += 1,
            _ => st.other += 1,
        }
        if let IngestOutcome::Manifest(m) = outcome {
            match m {
                ManifestOutcome::AwaitingConfirmation | ManifestOutcome::OtherSessionActive => {
                    self.confirm_pending()?
                }
                ManifestOutcome::Resumed => {
                    if !self.resumed {
                        self.resumed = true;
                        self.verified_at_resume = self.rx.chunk_counts().verified;
                        self.verified_bytes_at_resume = self.rx.snapshot().verified_bytes;
                    }
                    self.manifest = self.rx.snapshot().manifest;
                    self.refusal = None;
                }
                // Motif dans `last_rejection` pour un refus de taille, dans `error` sinon.
                ManifestOutcome::Rejected(ManifestReject::TooLarge) => {
                    self.note_refusal(&pkt.tag, true)
                }
                ManifestOutcome::Collision | ManifestOutcome::ResumeFailed => {
                    self.note_refusal(&pkt.tag, false)
                }
                // Étiquette incohérente ou manifeste mal formé : paquets corrompus ou forgés,
                // pas un refus du manifeste visé ; la réception continue.
                _ => {}
            }
        }
        Ok(outcome)
    }

    /// Le manifeste de tag `tag` est-il celui que ce pilote cherche à recevoir ?
    fn targets(&self, tag: &[u8; 8]) -> bool {
        match &self.expected {
            Some(id) => id[..8] == tag[..],
            None => self.manifest.is_none(),
        }
    }

    /// Enregistre le refus du manifeste visé, avec le motif donné par le récepteur.
    fn note_refusal(&mut self, tag: &[u8; 8], rejection: bool) {
        if self.refusal.is_some() || !self.targets(tag) {
            return;
        }
        let snap = self.rx.snapshot();
        let why = if rejection {
            snap.last_rejection
        } else {
            snap.error
        }
        .unwrap_or_else(|| "motif non communiqué par le récepteur".into());
        self.refusal = Some(format!("manifeste refusé : {why}"));
    }

    /// Raison pour laquelle la réception ne peut plus progresser, s'il y en a une : manifeste
    /// visé refusé, ou session active suspendue. Peu coûteux tant que rien n'est bloqué.
    pub fn blocked(&self) -> Option<Blocked> {
        if let Some(r) = &self.refusal {
            return Some(Blocked::Refused(r.clone()));
        }
        if self.rx.state() == RxState::Error {
            let why = self
                .rx
                .snapshot()
                .error
                .unwrap_or_else(|| "motif non communiqué par le récepteur".into());
            return Some(Blocked::Suspended(format!("session suspendue : {why}")));
        }
        None
    }

    /// Confirme le manifeste en attente. Lancer la commande avec `--store` vaut accord de
    /// l'utilisateur pour écrire dans ce magasin, mais seulement pour le manifeste attendu
    /// quand il est connu (TX local en simulation) ; les limites du récepteur (taille maximale,
    /// budget disque) s'appliquent dans `confirm`.
    fn confirm_pending(&mut self) -> Result<(), CliError> {
        let Some(info) = self.rx.pending_manifest() else {
            return Ok(());
        };
        // Un autre manifeste que celui attendu, ou que celui de la session en cours : pas de
        // bascule implicite vers une autre session.
        let other_than_expected = self.expected.is_some_and(|id| id != info.manifest_id);
        let other_than_current = self
            .manifest
            .as_ref()
            .is_some_and(|m| m.manifest_id != info.manifest_id);
        if other_than_expected || other_than_current {
            self.foreign_manifests += 1;
            return Ok(());
        }
        match self.rx.confirm(info.manifest_id) {
            Ok(()) => {
                self.manifest = Some(info);
                self.refusal = None;
                Ok(())
            }
            // Taille excessive ou espace insuffisant : refus local, la réception continue
            // d'ignorer ces données ; l'appelant le voit dans le rapport (`blocked`).
            Err(
                e @ (vq_rx::RxError::FileTooLarge { .. }
                | vq_rx::RxError::InsufficientStorage { .. }),
            ) => {
                self.foreign_manifests += 1;
                if self.refusal.is_none() && self.targets(&info.tag) {
                    self.refusal = Some(format!("manifeste refusé : {e}"));
                }
                Ok(())
            }
            Err(e) => Err(e.into()),
        }
    }

    /// Nombre de chunks vérifiés et total de la session active.
    pub fn verified(&self) -> (u32, u32) {
        let c = self.rx.chunk_counts();
        let total = self.manifest.as_ref().map(|m| m.chunk_count).unwrap_or(0);
        (c.verified, total)
    }

    pub fn is_complete(&self) -> bool {
        let (v, t) = self.verified();
        t > 0 && v == t
    }

    /// Termine les décodages en cours puis, si tout est vérifié, finalise (SHA-256 complet par
    /// le récepteur) et relit le fichier publié pour recalculer son SHA-256.
    pub fn finish(&mut self) -> Result<Option<FinalCheck>, CliError> {
        self.rx.run_until_idle()?;
        if !self.is_complete() {
            self.rx.flush()?;
            return Ok(None);
        }
        let f = self.rx.finalize()?;
        let sha = sha256_file(&f.path)?;
        let manifest_sha = self
            .manifest
            .as_ref()
            .map(|m| hex(&m.file_sha256))
            .unwrap_or_default();
        Ok(Some(FinalCheck {
            path: f.path,
            size: f.size,
            sha256: hex(&sha),
            manifest_sha256: manifest_sha,
        }))
    }

    /// Somme des statistiques de toutes les voies.
    pub fn totals(&self) -> LaneStats {
        let mut t = LaneStats {
            lane: "total".into(),
            ..LaneStats::default()
        };
        for l in &self.lanes {
            t.packets += l.packets;
            t.fragments_new += l.fragments_new;
            t.fragments_duplicate += l.fragments_duplicate;
            t.fragments_for_verified += l.fragments_for_verified;
            t.symbols_new += l.symbols_new;
            t.symbols_duplicate += l.symbols_duplicate;
            t.manifest_packets += l.manifest_packets;
            t.other += l.other;
        }
        t
    }
}

/// Sous-ensemble des compteurs du récepteur reporté par la CLI.
#[derive(Debug, Clone, Serialize)]
pub struct RxCounters {
    pub symbols_unique: u64,
    pub symbols_duplicate: u64,
    pub fragments_new: u64,
    pub fragments_duplicate: u64,
    pub fragment_conflicts: u64,
    /// Symboles incomplets évincés du LRU d'assemblage et fragments perdus avec eux.
    pub assembly_evictions_incomplete: u64,
    pub fragments_evicted: u64,
    pub decode_attempts: u64,
    pub decode_successes: u64,
    pub decode_fec_failures: u64,
    pub merkle_failures: u64,
    pub quarantines: u64,
    pub chunks_committed: u64,
    pub manifests_valid: u64,
    pub manifests_rejected: u64,
    pub manifests_too_large: u64,
    pub sessions_created: u64,
    pub sessions_resumed: u64,
    pub commit_tail_truncated_bytes: u64,
    pub segment_tail_truncated_bytes: u64,
    pub io_errors: u64,
}

impl RxCounters {
    pub fn of(rx: &Receiver) -> RxCounters {
        let c = rx.counters();
        RxCounters {
            symbols_unique: c.symbols_unique,
            symbols_duplicate: c.symbols_duplicate,
            fragments_new: c.fragments_new,
            fragments_duplicate: c.fragments_duplicate,
            fragment_conflicts: c.fragment_conflicts,
            assembly_evictions_incomplete: c.assembly_evictions_incomplete,
            fragments_evicted: c.fragments_evicted,
            decode_attempts: c.decode_attempts,
            decode_successes: c.decode_successes,
            decode_fec_failures: c.decode_fec_failures,
            merkle_failures: c.merkle_failures,
            quarantines: c.quarantines,
            chunks_committed: c.chunks_committed,
            manifests_valid: c.manifests_valid,
            manifests_rejected: c.manifests_rejected,
            manifests_too_large: c.manifests_too_large,
            sessions_created: c.sessions_created,
            sessions_resumed: c.sessions_resumed,
            commit_tail_truncated_bytes: c.commit_tail_truncated_bytes,
            segment_tail_truncated_bytes: c.segment_tail_truncated_bytes,
            io_errors: c.io_errors,
        }
    }
}
