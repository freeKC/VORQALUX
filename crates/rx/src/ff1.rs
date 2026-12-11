//! Ingestion du profil rapide FF1 (ADR 0012 D4 et D5, lot L4) : états décodés (lus par le trait
//! [`DecodedStateView`] de `vq-ff1`, que `vq_fast::ff1::StateDecoded` implémente : `vq-rx` ne
//! dépend pas du décodeur depuis MIG-7b) ou charges de blocs FF1 → [`Receiver`] par
//! `ingest_manifest` et `ingest_symbol`, SANS modification du récepteur ni de ses invariants
//! (tampon borné avant manifeste, accord avant écriture, preuves Merkle, SHA-256 final).
//!
//! Chaque bloc est lu avec l'étiquette de la session de SON état
//! ([`DecodedStateView::session`], lue dans le bandeau), jamais une étiquette courante : `vq-rx` refuse un manifeste dont le SHA-256
//! ne commence pas par cette étiquette, et range dans le tampon avant manifeste (borné) les
//! symboles d'une étiquette sans session. Refus propres, comptés, sans panique et sans
//! allocation pilotée par l'entrée : mode mire ou étiquette nulle, identifiant de code hors du
//! jeu admis, longueur de charge différente de `8 + 256·m` (m du code annoncé), type de bloc
//! réservé, ESI au-delà de 2²⁴ − 1, chunk au-delà du fichier dont le manifeste est connu. Un
//! bloc « manifeste + données » de chunk `0xFFFF_FFFF` (émission terminée, lot L4) ne porte que
//! son manifeste : ses cases de données sont ignorées.
//!
//! Le consentement reste à l'appelant : ce module ne confirme jamais une session
//! ([`Receiver::pending_manifest`], [`Receiver::confirm`]).

use serde::Serialize;
use vq_ff1::packet::{payload_len, BlockKind, BlockView, PacketError};
use vq_ff1::{DecodedStateView, Ff1CodeSet, Ff1Header};
use vq_wire::{ManifestV1, NO_BLOCK};

use crate::{IngestOutcome, Limits, ManifestOutcome, Receiver, SymbolOutcome, MIB};

/// Tampon avant manifeste confirmé du profil rapide (ADR 0012 D5 : 32 Mio en mémoire, aucune
/// écriture disque avant l'accord).
pub const FF1_PREBUFFER_BYTES: usize = 32 * MIB as usize;

/// Étiquettes de manifestes validés retenues (taille du fichier, pour refuser un chunk hors
/// fichier avant `vq-rx`).
const KNOWN_TAGS: usize = 8;

/// Limites de `vq-rx` pour le profil rapide à fenêtre `window` : tampon avant manifeste de
/// 32 Mio, suivi de déduplication de `2·W` blocs (blocs ouverts attendus ≤ 2W quand ε couvre les
/// pertes) et autant de segments ouverts que la fenêtre en exige ; le reste par défaut.
pub fn ff1_limits(window: u32) -> Limits {
    let d = Limits::default();
    let w2 = (2 * window.max(1)) as usize;
    let groups = w2.div_ceil(d.group_blocks as usize).max(d.open_segments);
    Limits {
        prebuffer_bytes: FF1_PREBUFFER_BYTES,
        tracked_blocks: w2.max(8),
        open_segments: groups,
        ..d
    }
}

/// Raison du refus d'un bloc.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum BlockRefusal {
    /// État en mode mire (aucun fichier).
    Mire,
    /// Étiquette nulle hors mode mire.
    NoTag,
    /// Identifiant de code hors du jeu admis.
    Code(u8),
    /// Longueur de charge différente de `8 + 256·m` (m du code annoncé).
    Length {
        /// Attendue.
        expected: usize,
        /// Reçue.
        got: usize,
    },
    /// Type de bloc réservé.
    Kind(u8),
    /// ESI au-delà de 2²⁴ − 1.
    Esi(u32),
    /// Chunk au-delà du fichier (manifeste connu), ou `0xFFFF_FFFF` dans un bloc de données.
    Chunk(u32),
}

/// Issue de l'ingestion d'un bloc.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BlockOutcome {
    /// Bourrage (rien à transmettre).
    Padding,
    /// Bloc refusé, rien n'a été remis à `vq-rx`.
    Refused(BlockRefusal),
    /// Bloc remis à `vq-rx`.
    Accepted {
        /// Issue du manifeste (bloc de type 1).
        manifest: Option<ManifestOutcome>,
        /// Symboles remis.
        symbols: u32,
        /// Dont nouveaux (stockés dans la session ou dans le tampon avant manifeste).
        new_symbols: u32,
    },
}

/// Compteurs de l'ingestion FF1 (tous exacts).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub struct Ff1IngestStats {
    /// États reçus par [`Ff1Ingest::ingest_state`] (mode mire compris).
    pub states: u64,
    /// États en mode mire (ignorés).
    pub states_mire: u64,
    /// Blocs annoncés par ces états (`StateReport::blocks`).
    pub state_blocks: u64,
    /// Blocs décodés de ces états (charges rendues par le décodeur).
    pub state_blocks_decoded: u64,
    /// Blocs examinés (états et appels directs).
    pub blocks: u64,
    /// Blocs de bourrage.
    pub padding: u64,
    /// Blocs refusés, par raison.
    pub refused_mire: u64,
    /// Étiquette nulle.
    pub refused_no_tag: u64,
    /// Code hors du jeu admis.
    pub refused_code: u64,
    /// Longueur incohérente avec le code.
    pub refused_length: u64,
    /// Type réservé.
    pub refused_kind: u64,
    /// ESI hors bornes.
    pub refused_esi: u64,
    /// Chunk hors fichier.
    pub refused_chunk: u64,
    /// Blocs « manifeste seul » (chunk `0xFFFF_FFFF`).
    pub manifest_only: u64,
    /// Manifestes remis à `vq-rx`.
    pub manifests: u64,
    /// Dont refusés par `vq-rx` (étiquette, champs, taille).
    pub manifests_rejected: u64,
    /// Symboles remis à `vq-rx`.
    pub symbols: u64,
    /// Stockés dans la session.
    pub symbols_stored: u64,
    /// Gardés dans le tampon avant manifeste.
    pub symbols_buffered: u64,
    /// Doublons (session ou tampon).
    pub symbols_duplicate: u64,
    /// Pour un chunk déjà vérifié.
    pub symbols_for_verified: u64,
    /// Autres issues (refusés par `vq-rx`, tampon plein, session suspendue, pause…).
    pub symbols_other: u64,
}

/// Bilan de l'ingestion d'un état.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct StateIngest {
    /// Blocs décodés de l'état.
    pub blocks: u32,
    /// Remis à `vq-rx`.
    pub accepted: u32,
    /// Refusés.
    pub refused: u32,
    /// Symboles nouveaux.
    pub new_symbols: u32,
}

/// Symbole remis à `vq-rx` et son issue (vu par un [`IngestObserver`]).
#[derive(Debug, Clone, Copy)]
pub struct SymbolSeen<'a> {
    /// Étiquette de la session de l'état (bandeau).
    pub tag: [u8; 8],
    /// Chunk (le `block` de `vq-rx`).
    pub chunk: u32,
    /// ESI.
    pub esi: u32,
    /// Symbole.
    pub data: &'a [u8; 256],
    /// Issue rendue par [`Receiver::ingest_symbol`].
    pub outcome: IngestOutcome,
}

/// Observateur de l'ingestion (collecteur multi-sources, `crate::multi`) : appelé APRÈS chaque
/// décision, il ne change rien à l'ingestion ni aux compteurs de [`Ff1Ingest`].
pub trait IngestObserver {
    /// Issue d'un bloc (après ses symboles).
    fn block(&mut self, _outcome: &BlockOutcome) {}
    /// Symbole remis à `vq-rx`.
    fn symbol(&mut self, _seen: &SymbolSeen<'_>) {}
}

/// Observateur vide (chemin historique).
impl IngestObserver for () {}

/// Consommateur d'états FF1 décodés : possède le [`Receiver`].
pub struct Ff1Ingest {
    rx: Receiver,
    codes: Ff1CodeSet,
    stats: Ff1IngestStats,
    /// (étiquette, chunks) des derniers manifestes acceptés par `vq-rx`.
    known: Vec<([u8; 8], u32)>,
}

impl std::fmt::Debug for Ff1Ingest {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Ff1Ingest")
            .field("codes", &self.codes)
            .field("stats", &self.stats)
            .finish_non_exhaustive()
    }
}

impl Ff1Ingest {
    /// Consommateur sur le récepteur `rx` (ouvert de préférence avec [`ff1_limits`]) ; `codes` :
    /// identifiants de code admis ([`Ff1CodeSet::Decided`] pour le produit).
    pub fn new(rx: Receiver, codes: Ff1CodeSet) -> Ff1Ingest {
        Ff1Ingest {
            rx,
            codes,
            stats: Ff1IngestStats::default(),
            known: Vec::with_capacity(KNOWN_TAGS),
        }
    }

    /// Récepteur.
    pub fn receiver(&self) -> &Receiver {
        &self.rx
    }

    /// Récepteur (confirmation, `poll`, finalisation…).
    pub fn receiver_mut(&mut self) -> &mut Receiver {
        &mut self.rx
    }

    /// Rend le récepteur.
    pub fn into_receiver(self) -> Receiver {
        self.rx
    }

    /// Compteurs.
    pub fn stats(&self) -> &Ff1IngestStats {
        &self.stats
    }

    /// Ingère les blocs décodés d'un état, avec la session de CET état (par exemple un
    /// `vq_fast::ff1::StateDecoded`).
    pub fn ingest_state<S: DecodedStateView + ?Sized>(&mut self, st: &S) -> StateIngest {
        self.ingest_state_observed(st, &mut ())
    }

    /// [`Self::ingest_state`] avec un observateur des blocs et des symboles (mêmes décisions,
    /// mêmes compteurs).
    pub fn ingest_state_observed<S: DecodedStateView + ?Sized>(
        &mut self,
        st: &S,
        obs: &mut dyn IngestObserver,
    ) -> StateIngest {
        let session = st.session();
        let decoded = st.decoded_count();
        self.stats.states += 1;
        self.stats.state_blocks += st.block_count() as u64;
        self.stats.state_blocks_decoded += decoded as u64;
        let mut out = StateIngest {
            blocks: decoded as u32,
            ..StateIngest::default()
        };
        if session.mire() {
            self.stats.states_mire += 1;
        }
        for i in 0..decoded {
            match self.ingest_block_observed(session, st.decoded_payload(i), obs) {
                BlockOutcome::Accepted { new_symbols, .. } => {
                    out.accepted += 1;
                    out.new_symbols += new_symbols;
                }
                BlockOutcome::Refused(_) => out.refused += 1,
                BlockOutcome::Padding => {}
            }
        }
        out
    }

    fn refuse(&mut self, r: BlockRefusal) -> BlockOutcome {
        let s = &mut self.stats;
        match r {
            BlockRefusal::Mire => s.refused_mire += 1,
            BlockRefusal::NoTag => s.refused_no_tag += 1,
            BlockRefusal::Code(_) => s.refused_code += 1,
            BlockRefusal::Length { .. } => s.refused_length += 1,
            BlockRefusal::Kind(_) => s.refused_kind += 1,
            BlockRefusal::Esi(_) => s.refused_esi += 1,
            BlockRefusal::Chunk(_) => s.refused_chunk += 1,
        }
        BlockOutcome::Refused(r)
    }

    fn chunk_count_of(&self, tag: &[u8; 8]) -> Option<u32> {
        self.known.iter().find(|(t, _)| t == tag).map(|&(_, c)| c)
    }

    fn remember(&mut self, tag: [u8; 8], bytes: &[u8; 256]) {
        if self.chunk_count_of(&tag).is_some() {
            return;
        }
        if let Ok(m) = ManifestV1::parse(bytes) {
            if self.known.len() >= KNOWN_TAGS {
                self.known.remove(0);
            }
            self.known.push((tag, m.chunk_count));
        }
    }

    /// Ingère la charge `payload` d'un bloc d'un état de session `session` (bandeau de l'état :
    /// format, drapeaux, étiquette). Sert aussi aux simulations sans optique (charges passées
    /// directement de l'émetteur au récepteur).
    pub fn ingest_block(&mut self, session: &Ff1Header, payload: &[u8]) -> BlockOutcome {
        self.ingest_block_observed(session, payload, &mut ())
    }

    /// [`Self::ingest_block`] avec un observateur (mêmes décisions, mêmes compteurs).
    pub fn ingest_block_observed(
        &mut self,
        session: &Ff1Header,
        payload: &[u8],
        obs: &mut dyn IngestObserver,
    ) -> BlockOutcome {
        let out = self.ingest_block_inner(session, payload, obs);
        obs.block(&out);
        out
    }

    fn ingest_block_inner(
        &mut self,
        session: &Ff1Header,
        payload: &[u8],
        obs: &mut dyn IngestObserver,
    ) -> BlockOutcome {
        self.stats.blocks += 1;
        if session.mire() {
            return self.refuse(BlockRefusal::Mire);
        }
        if session.tag == [0u8; 8] {
            return self.refuse(BlockRefusal::NoTag);
        }
        let code = session.format.code;
        let Some(m) = self.codes.symbols_per_block(code) else {
            return self.refuse(BlockRefusal::Code(code));
        };
        let view = match BlockView::parse(payload, m) {
            Ok(v) => v,
            Err(PacketError::Kind(k)) => return self.refuse(BlockRefusal::Kind(k)),
            Err(PacketError::Esi(e)) => return self.refuse(BlockRefusal::Esi(e)),
            Err(_) => {
                return self.refuse(BlockRefusal::Length {
                    expected: payload_len(m),
                    got: payload.len(),
                })
            }
        };
        let h = view.header;
        if h.kind == BlockKind::Padding {
            self.stats.padding += 1;
            return BlockOutcome::Padding;
        }
        let tag = session.tag;
        let manifest_only = h.kind == BlockKind::ManifestAndData && h.chunk == NO_BLOCK;
        if !manifest_only {
            let out_of_file =
                h.chunk == NO_BLOCK || self.chunk_count_of(&tag).is_some_and(|c| h.chunk >= c);
            if out_of_file {
                return self.refuse(BlockRefusal::Chunk(h.chunk));
            }
        }
        let mut manifest = None;
        if let Some(mf) = view.manifest() {
            self.stats.manifests += 1;
            let o = match self.rx.ingest_manifest(tag, mf) {
                IngestOutcome::Manifest(o) => o,
                // Pause : le manifeste n'a pas été examiné.
                _ => ManifestOutcome::Rejected(crate::ManifestReject::Invalid),
            };
            if matches!(o, ManifestOutcome::Rejected(_)) {
                self.stats.manifests_rejected += 1;
            } else {
                self.remember(tag, mf);
            }
            manifest = Some(o);
            // Chunk connu seulement maintenant (premier manifeste de cette étiquette).
            if !manifest_only && self.chunk_count_of(&tag).is_some_and(|c| h.chunk >= c) {
                return self.refuse(BlockRefusal::Chunk(h.chunk));
            }
        }
        if manifest_only {
            self.stats.manifest_only += 1;
            return BlockOutcome::Accepted {
                manifest,
                symbols: 0,
                new_symbols: 0,
            };
        }
        let (mut symbols, mut new_symbols) = (0u32, 0u32);
        for (esi, sym) in view.symbols() {
            symbols += 1;
            self.stats.symbols += 1;
            let outcome = self.rx.ingest_symbol(tag, h.chunk, esi, sym);
            obs.symbol(&SymbolSeen {
                tag,
                chunk: h.chunk,
                esi,
                data: sym,
                outcome,
            });
            match outcome {
                IngestOutcome::Symbol(SymbolOutcome::Stored) => {
                    self.stats.symbols_stored += 1;
                    new_symbols += 1;
                }
                IngestOutcome::Symbol(SymbolOutcome::Buffered) => {
                    self.stats.symbols_buffered += 1;
                    new_symbols += 1;
                }
                IngestOutcome::Symbol(
                    SymbolOutcome::Duplicate | SymbolOutcome::BufferDuplicate,
                ) => self.stats.symbols_duplicate += 1,
                IngestOutcome::Symbol(SymbolOutcome::ForVerifiedChunk) => {
                    self.stats.symbols_for_verified += 1
                }
                _ => self.stats.symbols_other += 1,
            }
        }
        BlockOutcome::Accepted {
            manifest,
            symbols,
            new_symbols,
        }
    }
}
