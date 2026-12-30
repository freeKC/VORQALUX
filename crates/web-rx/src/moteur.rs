//! Moteur de réception Web en Rust pur, sans fil, sans fichier, sans horloge système : testable
//! en natif, appelé par les exports du module (`exports.rs`).
//!
//! Chaîne réemployée telle quelle, celle de l'application Android « Recevoir » (session rapide
//! FF1 de `vorqalux-rx`, `runtime::fast`) moins ses fils :
//!
//! * réception optique : le récepteur hors ligne de `vq-fast` découpé en ses trois étages publics,
//!   [`Ff1Front`] (marqueurs, amorçage, bandeaux, règles, démodulation), [`Ff1Assembly`] (états,
//!   époques) et [`Ff1DecodeStage`] (combinaison, étalonnage, π⁻¹) suivi du LDPC
//!   (`PreparedState::finish`), exactement l'enchaînement de `Ff1Receiver::push_frame` (même
//!   politique de saut), avec une lecture de l'horloge de l'hôte entre les étages ; réglages : ceux
//!   du pipeline temps réel de l'application ([`receiver_config`], égalité vérifiée par le test
//!   natif `configuration_egale_a_celle_d_android`) ;
//! * transport : `vq_rx::ff1::Ff1Ingest` puis le récepteur persistant `vq_rx::Receiver` (tampon
//!   borné avant l'accord, preuves Merkle, SHA-256 final) sur un [`MemoryStorage`] ;
//! * consentement : règles du parcours simple d'Android (`SimpleReceiveLogic.kt`,
//!   `ConsentGate`) : tout fichier annoncé est proposé (« Recevoir ce fichier ? », nom et taille)
//!   et RIEN n'est écrit avant l'accord (le récepteur ne crée la session qu'à la confirmation) ;
//!   un fichier refusé n'est plus proposé pendant la session ; une question reste posée tant que
//!   son fichier a été vu depuis moins de [`GRACE_MS`] ; un fichier plus gros que la taille
//!   maximale n'est pas proposé (message « trop gros ») et le récepteur refuserait de toute façon
//!   sa confirmation (`Limits::max_file_size`) ;
//! * texte ou lien reçu (ADR 0019) : le fichier publié, relu et revérifié, passe par la règle du
//!   cœur, `vq_rx::delivered::classify_delivered` ([`Engine::classify_delivered`]) ; aucune autre
//!   règle ici.
//!
//! Mémoire bornée : images d'au plus [`MAX_SIDE`] pixels de côté ; fichier d'au plus
//! [`MAX_FILE_BYTES`] octets (tout le stockage vit dans la mémoire du module : fichier en cours,
//! symboles en attente de décodage, journal) ; tampon avant l'accord de [`PREBUFFER_BYTES`].

use std::collections::VecDeque;

use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use vq_fast::ff1::{
    DecodeJob, Ff1Assembly, Ff1DecodeStage, Ff1FrameOutput, Ff1Front, Ff1ReceiverConfig, Ff1Type,
    LdpcWorker, StateDecoded, TrackingOptions, MAX_TYPES,
};
use vq_fast::front::FrameInput;
use vq_ff1::packet::BlockView;
use vq_ff1::program::most_robust_of;
use vq_ff1::{DecodedStateView, Ff1CodeSet};
use vq_rx::delivered::{classify_delivered, MAX_TEXT_BYTES};
use vq_rx::ff1::{ff1_limits, BlockOutcome, Ff1Ingest, IngestObserver};
use vq_rx::{
    ManifestInfo, ManifestOutcome, ManifestReject, MemoryStorage, Receiver, RxError, RxState,
    StorageFile, MIB,
};
use vq_wire::ManifestV1;

/// Taille maximale d'un fichier reçu (octets) : 32 Mio, la même borne que l'émetteur Web. Au-delà,
/// le fichier annoncé n'est pas proposé (refus avant toute écriture). Raison
/// (`web/receiver/README.md` § 4) : tout le stockage vit dans la mémoire du module ; mémoire
/// MESURÉE sous Node à cette taille dans `research/reports/WEB_reception_cout_wasm.md`.
pub const MAX_FILE_BYTES: u64 = 32 * MIB;

/// Fenêtre de l'émetteur couverte par les limites du récepteur logique : celle de l'application
/// Android (`ff1_limits(128)` dans le runtime de `vorqalux-rx`).
pub const FF1_WINDOW: u32 = 128;

/// Plus grand côté d'image accepté (pixels).
pub const MAX_SIDE: u32 = 4096;

/// Plus petit côté d'image accepté (pixels) : en dessous, aucune trame FF1 lisible.
pub const MIN_SIDE: u32 = 64;

/// Tampon des symboles reçus avant l'accord du visiteur (octets). Le profil rapide natif garde
/// 32 Mio (`FF1_PREBUFFER_BYTES`, ADR 0012 D5) ; le module en garde 8 : la mémoire d'un onglet
/// est comptée, et le carrousel repasse les mêmes chunks (un symbole perdu faute de place avant
/// l'accord revient au tour suivant).
pub const PREBUFFER_BYTES: usize = 8 * MIB as usize;

/// Une question reste posée tant que son fichier a été vu depuis moins de ce délai (ms), comme
/// `ConsentGate.GRACE_MS` d'Android.
pub const GRACE_MS: u64 = 2_500;

/// Confirmation d'un fichier accepté refaite au plus une fois par ce délai (ms), comme
/// `ConsentGate.RECONFIRM_MS`.
pub const RECONFIRM_MS: u64 = 1_000;

/// Fichiers refusés retenus au plus (le plus ancien est oublié au-delà), comme
/// `ConsentGate.MAX_REFUSED`.
pub const MAX_REFUSED: usize = 64;

/// Recalage amorti du pipeline temps réel de l'application (`DEFAULT_REGISTER_EVERY` de
/// `vq_fast::ff1::realtime`, module sous la feature `threads`, absent du module WebAssembly) ;
/// égalité vérifiée par le test natif `configuration_egale_a_celle_d_android`.
pub const REGISTER_EVERY: u32 = 2;

/// Étages chronométrés (ms de l'horloge de l'hôte), dans l'ordre de [`Timings::values`].
pub const STAGES: [&str; 6] = [
    "front",
    "assemblage",
    "etalonnage",
    "ldpc",
    "transport",
    "total",
];

/// Réglages du récepteur optique : ceux du pipeline temps réel de l'application Android
/// (`RealtimeConfig::default`, puis `FastConfig::realtime` aux réglages par défaut de la
/// session : suivi des marqueurs, recalage une image sur deux, politique de saut des sessions
/// mêlées, codes décidés 0 à 3, pureté 0,70).
pub fn receiver_config() -> Ff1ReceiverConfig {
    let mut c = Ff1ReceiverConfig::default();
    c.front.tracking = TrackingOptions::enabled();
    c.front.register_every = REGISTER_EVERY;
    c.skip_policy = true;
    c.codes = Ff1CodeSet::Decided;
    c
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

/// Disposition d'une image soumise.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PixelFormat {
    /// Plan de luminance 8 bits (plan Y d'une image NV12, I420… ou luminance déjà calculée).
    Luma8,
    /// R, V, B, A (ou X) par pixel.
    Rgba8888,
    /// B, V, R, A (ou X) par pixel.
    Bgra8888,
}

impl PixelFormat {
    /// Code de l'interface : 1 = luminance, 4 = RGBA, 5 = BGRA.
    pub fn from_code(code: u32) -> Option<PixelFormat> {
        match code {
            1 => Some(PixelFormat::Luma8),
            4 => Some(PixelFormat::Rgba8888),
            5 => Some(PixelFormat::Bgra8888),
            _ => None,
        }
    }

    /// Octets par pixel.
    pub fn bytes_per_pixel(self) -> usize {
        match self {
            PixelFormat::Luma8 => 1,
            PixelFormat::Rgba8888 | PixelFormat::Bgra8888 => 4,
        }
    }
}

/// Image soumise : `data[offset..]`, `height` rangées de `stride` octets, `width` pixels utiles
/// par rangée au format `format`.
#[derive(Debug, Clone, Copy)]
pub struct Plane<'a> {
    pub data: &'a [u8],
    pub format: PixelFormat,
    pub width: u32,
    pub height: u32,
    pub offset: usize,
    pub stride: usize,
}

impl Plane<'_> {
    /// Contrôle des bornes (aucune lecture hors de `data`), sans allocation.
    pub fn check(&self) -> Result<(), String> {
        let (w, h) = (self.width, self.height);
        if !(MIN_SIDE..=MAX_SIDE).contains(&w) || !(MIN_SIDE..=MAX_SIDE).contains(&h) {
            return Err(format!(
                "image {w}×{h} hors de {MIN_SIDE}..={MAX_SIDE} pixels de côté"
            ));
        }
        let row = w as usize * self.format.bytes_per_pixel();
        if self.stride < row {
            return Err(format!("pas de rangée {} < {row} octets", self.stride));
        }
        let end = self
            .stride
            .checked_mul(h as usize - 1)
            .and_then(|v| v.checked_add(row))
            .and_then(|v| v.checked_add(self.offset));
        match end {
            Some(e) if e <= self.data.len() => Ok(()),
            _ => Err(format!(
                "image {w}×{h} (décalage {}, pas {}) au-delà du tampon de {} octets",
                self.offset,
                self.stride,
                self.data.len()
            )),
        }
    }

    /// Plan de luminance compact (`width × height` octets) : la tranche elle-même si l'image en
    /// est déjà un, sinon une copie dans `scratch` (luminance BT.601 entière pour RGBA et BGRA :
    /// `(77·R + 150·V + 29·B + 128) / 256`). Appeler [`Plane::check`] d'abord.
    pub fn luma<'s>(&'s self, scratch: &'s mut Vec<u8>) -> &'s [u8] {
        let (w, h) = (self.width as usize, self.height as usize);
        if self.format == PixelFormat::Luma8 && self.stride == w {
            return &self.data[self.offset..self.offset + w * h];
        }
        scratch.clear();
        scratch.reserve(w * h);
        for r in 0..h {
            let start = self.offset + r * self.stride;
            let row = &self.data[start..start + w * self.format.bytes_per_pixel()];
            match self.format {
                PixelFormat::Luma8 => scratch.extend_from_slice(row),
                PixelFormat::Rgba8888 => scratch.extend(row.chunks_exact(4).map(|p| {
                    ((77 * u32::from(p[0]) + 150 * u32::from(p[1]) + 29 * u32::from(p[2]) + 128)
                        >> 8) as u8
                })),
                PixelFormat::Bgra8888 => scratch.extend(row.chunks_exact(4).map(|p| {
                    ((77 * u32::from(p[2]) + 150 * u32::from(p[1]) + 29 * u32::from(p[0]) + 128)
                        >> 8) as u8
                })),
            }
        }
        scratch
    }
}

/// Durées d'une image par étage (ms de l'horloge de l'hôte).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Timings {
    pub front: f64,
    pub assembly: f64,
    pub calibration: f64,
    pub ldpc: f64,
    pub transport: f64,
    pub total: f64,
}

impl Timings {
    /// Valeurs dans l'ordre de [`STAGES`].
    pub fn values(&self) -> [f64; 6] {
        [
            self.front,
            self.assembly,
            self.calibration,
            self.ldpc,
            self.transport,
            self.total,
        ]
    }
}

/// Dégradation propre au fil unique : un état dont le LDPC n'aboutit pas coûte cher au module,
/// seul sur son fil (MESURE sous Node, `research/reports/WEB_reception_cout_wasm.md`), et des
/// images sont sautées pendant ce temps. Aucune donnée fausse n'en résulte (blocs contrôlés par
/// CRC, symboles par Merkle et SHA-256) : seulement moins d'états décodés.
///
/// Le type le plus ROBUSTE de la session (`most_robust_of`, la règle de `vq-fast`) échappe aux deux
/// règles : c'est souvent le seul que lit une webcam. Il n'est jamais sauté, comme dans `vq-fast`. Il
/// n'est pas plafonné tant que l'état a au plus [`FULL_LDPC_BLOCKS`] blocs ; le pipeline temps réel de
/// l'application, lui, plafonne tous les types dès que deux états attendent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Degrade {
    /// Plafond d'itérations LDPC par bloc : la règle (3) du pipeline temps réel de l'application
    /// (`ldpc_capped_iterations` = 20, appliqué là quand des états attendent le LDPC). `None` :
    /// 50 itérations (décodeur du format).
    pub ldpc_cap: Option<u32>,
    /// Saut du LDPC des types qui échouent ([`WEB_SKIP_FAILURES`] états de suite sans aucun
    /// bloc) : réessai après 2, 4… jusqu'à 64 états du type, et au plus tard après
    /// [`WEB_SKIP_MAX_MS`]. Un état sauté compte comme un échec pour la politique de saut de
    /// `vq-fast`, qui évite alors aussi la démodulation du type. S'ajoute à la politique de saut de `vq-fast` (sauts d'au plus 2 s,
    /// jamais pour un type qui a décodé un bloc depuis 30 s), conçue pour un récepteur à
    /// plusieurs fils.
    pub type_skip: bool,
}

impl Degrade {
    /// Aucune dégradation : décodage identique à `Ff1Receiver::push_frame`.
    pub const NONE: Degrade = Degrade {
        ldpc_cap: None,
        type_skip: false,
    };
}

impl Default for Degrade {
    /// Réglages du module : plafond de 20 itérations et saut des types qui échouent.
    fn default() -> Self {
        Degrade {
            ldpc_cap: Some(20),
            type_skip: true,
        }
    }
}

/// Échecs consécutifs d'un type avant le premier saut de son LDPC.
pub const WEB_SKIP_FAILURES: u32 = 3;
/// Niveau maximal du saut (2^6 = 64 états du type).
pub const WEB_SKIP_MAX_LEVEL: u32 = 6;
/// Durée maximale d'un saut (ms d'horodatage des images) ; atteinte seulement aux derniers
/// niveaux, par un type qui n'a rien décodé en huit essais au moins.
pub const WEB_SKIP_MAX_MS: u64 = 16_000;
/// Écran perdu depuis plus longtemps que ce délai (ms), puis retrouvé : le visiteur a bougé, les
/// sauts repartent de zéro et chaque type est réessayé aussitôt.
pub const WEB_SKIP_FORGET_MS: u64 = 1_000;
/// Blocs d'un état du type le plus robuste jusqu'auxquels son LDPC garde ses 50 itérations : un
/// lot du décodeur (`vq-fast` décode 16 blocs à la fois ; un lot incomplet coûte autant).
pub const FULL_LDPC_BLOCKS: usize = 16;

#[derive(Clone, Copy, Debug)]
struct WebSkipEntry {
    kind: Ff1Type,
    failures: u32,
    level: u32,
    /// Saut en cours : états du type restant à sauter, début (ms).
    window: Option<(u32, u64)>,
}

/// Saut du LDPC des types qui échouent (voir [`Degrade::type_skip`]).
#[derive(Clone, Debug, Default)]
struct WebSkip {
    entries: Vec<WebSkipEntry>,
    skipped: u64,
}

impl WebSkip {
    fn entry(&mut self, kind: Ff1Type) -> &mut WebSkipEntry {
        let i = match self.entries.iter().position(|e| e.kind == kind) {
            Some(i) => i,
            None => {
                if self.entries.len() >= MAX_TYPES {
                    self.entries.remove(0);
                }
                self.entries.push(WebSkipEntry {
                    kind,
                    failures: 0,
                    level: 0,
                    window: None,
                });
                self.entries.len() - 1
            }
        };
        &mut self.entries[i]
    }

    /// `true` : LDPC de cet état du type `kind` sauté. `robust` : type le plus robuste de la
    /// session, jamais sauté.
    fn decide(&mut self, kind: Ff1Type, robust: bool, now: u64) -> bool {
        if robust {
            return false;
        }
        let e = self.entry(kind);
        let Some((left, start)) = e.window else {
            return false;
        };
        if left > 0 && now.saturating_sub(start) < WEB_SKIP_MAX_MS {
            e.window = Some((left - 1, start));
            self.skipped += 1;
            return true;
        }
        e.window = None;
        false
    }

    fn report(&mut self, kind: Ff1Type, success: bool, now: u64) {
        let e = self.entry(kind);
        if success {
            e.failures = 0;
            e.level = 0;
            e.window = None;
            return;
        }
        e.failures = e.failures.saturating_add(1);
        if e.failures >= WEB_SKIP_FAILURES {
            e.level = (e.level + 1).min(WEB_SKIP_MAX_LEVEL);
            e.window = Some((1 << e.level, now));
        }
    }

    fn reset(&mut self) {
        self.entries.clear();
    }
}

/// Phase de la réception, vue du visiteur.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    /// Aucun fichier annoncé (« Recherche de l'écran… »).
    Searching,
    /// « Recevoir ce fichier ? » : rien n'est écrit avant la réponse.
    Question,
    /// Fichier annoncé au-delà de la taille maximale : non proposé.
    TooBig,
    /// Fichier accepté, symboles en cours de collecte (« Réception… »).
    Receiving,
    /// Tous les chunks prouvés, SHA-256 complet en cours (« Vérification du fichier… »).
    Verifying,
    /// Fichier publié, SHA-256 égal au manifeste (« Fichier reçu »).
    Complete,
    /// Erreur du récepteur (message dans l'état).
    Error,
}

impl Phase {
    /// Nom stable (JSON).
    pub fn name(self) -> &'static str {
        match self {
            Phase::Searching => "searching",
            Phase::Question => "question",
            Phase::TooBig => "too_big",
            Phase::Receiving => "receiving",
            Phase::Verifying => "verifying",
            Phase::Complete => "complete",
            Phase::Error => "error",
        }
    }
}

/// Fichier annoncé (question, refus de taille, réception).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Announced {
    pub manifest_id: [u8; 32],
    pub name: String,
    pub safe_name: String,
    pub size: u64,
    pub chunks: u32,
    pub sha256: [u8; 32],
}

impl Announced {
    fn of(m: &ManifestInfo) -> Announced {
        Announced {
            manifest_id: m.manifest_id,
            name: m.name.clone(),
            safe_name: m.safe_name.clone(),
            size: m.file_size,
            chunks: m.chunk_count,
            sha256: m.file_sha256,
        }
    }

    /// Forme JSON. `name` est le nom ASSAINI (`sanitize_name` de `vq-content`, celui que montre
    /// l'application Android : sans caractères de contrôle ni de sens d'écriture, qui pourraient
    /// maquiller une extension) ; le nom brut du manifeste est dans `raw_name`, à ne jamais
    /// montrer.
    fn json(&self) -> Value {
        json!({
            "manifest_id": hex(&self.manifest_id),
            "name": self.safe_name,
            "raw_name": self.name,
            "safe_name": self.safe_name,
            "size": self.size,
            "chunks": self.chunks,
            "sha256": hex(&self.sha256),
        })
    }
}

/// Rangs (dans l'état) des blocs dont le manifeste a été refusé par le récepteur pour sa taille :
/// le récepteur n'en garde rien, le moteur relit le manifeste de ces blocs pour dire au visiteur
/// quel fichier est trop gros.
#[derive(Default)]
struct TooLargeWatch {
    index: usize,
    hits: Vec<usize>,
}

impl IngestObserver for TooLargeWatch {
    fn block(&mut self, outcome: &BlockOutcome) {
        if let BlockOutcome::Accepted {
            manifest: Some(ManifestOutcome::Rejected(ManifestReject::TooLarge)),
            ..
        } = outcome
        {
            self.hits.push(self.index);
        }
        self.index += 1;
    }
}

/// Manifeste du bloc décodé `i` de l'état `st` (refusé pour sa taille : étiquette déjà contrôlée
/// par le récepteur).
fn manifest_of_block(st: &StateDecoded, codes: Ff1CodeSet, i: usize) -> Option<Announced> {
    let m = codes.symbols_per_block(st.session.format.code)?;
    let view = BlockView::parse(st.decoded_payload(i), m).ok()?;
    let bytes = view.manifest()?;
    let mf = ManifestV1::parse(bytes).ok()?;
    let mut id = [0u8; 32];
    id.copy_from_slice(&Sha256::digest(bytes));
    Some(Announced {
        manifest_id: id,
        safe_name: vq_content::sanitize_name(&mf.name),
        name: mf.name,
        size: mf.file_size,
        chunks: mf.chunk_count,
        sha256: mf.file_sha256,
    })
}

/// Question posée au visiteur.
#[derive(Debug, Clone)]
struct Question {
    /// Numéro de la question (croissant) : une réponse à une question remplacée est refusée.
    seq: u32,
    file: Announced,
    seen_ms: u64,
}

/// Fichier publié, prêt à être remis.
#[derive(Debug, Clone)]
struct Published {
    file: Announced,
    size: u64,
    sha256: [u8; 32],
}

/// Lecture du fichier publié par morceaux (remise au visiteur), avec SHA-256 recalculé sur les
/// octets remis.
struct Export {
    reader: Box<dyn StorageFile>,
    hasher: Sha256,
    done: u64,
}

/// Empreintes du décodage, sur option ([`Engine::enable_fingerprint`]) : mêmes champs et mêmes
/// définitions que `FingerprintInfo` de la session rapide de `vorqalux-rx` (`snapshot.fingerprint`
/// du bilan), que le module ne peut pas lier (fils, fichiers) ; égalité vérifiée par le test natif
/// `empreintes_egales_a_celles_de_la_session_rapide` et par le corpus commun (`corpus_n3.txt`).
#[derive(Default)]
struct Fingerprint {
    decode: Sha256,
    blocks: Sha256,
    states_text: Sha256,
    states: u64,
    blocks_shown: u64,
    blocks_decoded: u64,
}

impl Fingerprint {
    fn add(&mut self, st: &StateDecoded) {
        let r = &st.report;
        self.states += 1;
        self.blocks_shown += r.blocks as u64;
        self.blocks_decoded += st.blocks.len() as u64;
        for v in [
            u64::from(r.counter),
            u64::from(r.epoch),
            r.blocks as u64,
            r.decoded as u64,
            r.lost_not_converged as u64,
            r.lost_crc as u64,
            r.lost_erased as u64,
            r.rejected_header as u64,
        ] {
            self.decode.update(v.to_le_bytes());
        }
        for b in &st.blocks {
            for v in [
                u64::from(r.counter),
                u64::from(r.epoch),
                b.index as u64,
                u64::from(b.iterations),
            ] {
                self.blocks.update(v.to_le_bytes());
            }
            self.blocks.update(&b.payload);
            self.decode.update((b.index as u64).to_le_bytes());
            self.decode.update(&b.payload);
        }
        // Même texte que `state_line` de `vorqalux-rx`.
        let tried = r.blocks.saturating_sub(r.lost_erased).max(1);
        let line = format!(
            "{},{},{},{},{},{},{},{},{:.2},{}\n",
            r.counter,
            r.epoch,
            r.blocks,
            r.decoded,
            r.lost_not_converged,
            r.lost_crc,
            r.lost_erased,
            r.rejected_header,
            r.iterations as f64 / tried as f64,
            r.iterations_max
        );
        self.states_text.update(line.as_bytes());
    }

    fn json(&self) -> Value {
        json!({
            "states": self.states,
            "blocks_shown": self.blocks_shown,
            "blocks_decoded": self.blocks_decoded,
            "decode_sha256": hex(&self.decode.clone().finalize()),
            "blocks_sha256": hex(&self.blocks.clone().finalize()),
            "states_sha256": hex(&self.states_text.clone().finalize()),
        })
    }
}

/// Compteurs exacts de la session (images, états, blocs).
#[derive(Debug, Clone, Default)]
pub struct Counters {
    pub frames: u64,
    pub frames_locked: u64,
    pub frames_banner: u64,
    pub frames_invalid: u64,
    pub dropped_declared: u64,
    pub states: u64,
    pub blocks: u64,
    pub blocks_decoded: u64,
    pub new_epochs: u64,
    /// États dont le LDPC a été sauté (type qui échoue, [`Degrade::type_skip`]).
    pub ldpc_skipped: u64,
    /// Par type, dans l'ordre d'apparition.
    pub by_type: Vec<TypeCounters>,
    /// Compteurs d'état distincts vus sur une image (au moins une rangée propre).
    pub states_seen: u64,
    /// États émis entre le premier et le dernier compteur vus d'une époque (les deux compris).
    pub states_span: u64,
    /// Images verrouillées dont les règles ont été lues, somme de leurs fractions de rangées
    /// propres et de leurs échelles (pixels capteur par pixel d'écran).
    pub rows_frames: u64,
    pub rows_clean_sum: f64,
    pub scale_sum: f64,
    /// Mêmes images : somme des résidus de l'homographie (pixels capteur).
    pub rms_sum: f64,
}

/// Compteurs d'un type d'état.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TypeCounters {
    pub kind: Ff1Type,
    /// États passés au LDPC, leurs blocs annoncés et décodés.
    pub states: u64,
    pub blocks: u64,
    pub blocks_decoded: u64,
    /// Blocs perdus : non-convergence, CRC faux, aucune cellule vue.
    pub not_converged: u64,
    pub crc: u64,
    pub erased: u64,
    /// États dont le LDPC a été sauté par le module ([`Degrade::type_skip`]).
    pub ldpc_skipped: u64,
    /// Observations écartées avant démodulation par la politique de saut de `vq-fast`.
    pub front_skipped: u64,
    /// Images ayant contribué aux états passés au LDPC.
    pub frames: u64,
    /// Cellules de référence de ces états, et celles lues au niveau émis.
    pub reference_cells: u64,
    pub reference_agreeing: u64,
}

impl TypeCounters {
    fn new(kind: Ff1Type) -> TypeCounters {
        TypeCounters {
            kind,
            states: 0,
            blocks: 0,
            blocks_decoded: 0,
            not_converged: 0,
            crc: 0,
            erased: 0,
            ldpc_skipped: 0,
            front_skipped: 0,
            frames: 0,
            reference_cells: 0,
            reference_agreeing: 0,
        }
    }

    fn json(&self) -> Value {
        json!({
            "type": format!("c{}:{}", self.kind.cell_px, self.kind.code),
            "states": self.states,
            "blocks": self.blocks,
            "blocks_decoded": self.blocks_decoded,
            "not_converged": self.not_converged,
            "crc": self.crc,
            "erased": self.erased,
            "ldpc_skipped": self.ldpc_skipped,
            "front_skipped": self.front_skipped,
            "frames": self.frames,
            "reference_cells": self.reference_cells,
            "reference_agreeing": self.reference_agreeing,
            "reference_error": ratio(
                self.reference_cells - self.reference_agreeing,
                self.reference_cells,
            ),
        })
    }
}

/// `a / b` arrondi au dix-millième ; nul si `b` est nul.
fn ratio(a: u64, b: u64) -> Option<f64> {
    mean(a as f64, b)
}

fn mean(sum: f64, n: u64) -> Option<f64> {
    (n > 0).then(|| (sum / n as f64 * 1e4).round() / 1e4)
}

impl Counters {
    /// Compteurs du type `kind` (`None` : trop de types distincts, non compté).
    fn of(&mut self, kind: Ff1Type) -> Option<&mut TypeCounters> {
        let i = match self.by_type.iter().position(|e| e.kind == kind) {
            Some(i) => i,
            None => {
                if self.by_type.len() >= 2 * MAX_TYPES {
                    return None;
                }
                self.by_type.push(TypeCounters::new(kind));
                self.by_type.len() - 1
            }
        };
        Some(&mut self.by_type[i])
    }

    fn add_type(&mut self, st: &StateDecoded) {
        let Some(e) = self.of(st.session.kind()) else {
            return;
        };
        let r = &st.report;
        e.states += 1;
        e.blocks += r.blocks as u64;
        e.blocks_decoded += r.decoded as u64;
        e.not_converged += r.lost_not_converged as u64;
        e.crc += r.lost_crc as u64;
        e.erased += r.lost_erased as u64;
        e.frames += r.frames as u64;
        e.reference_cells += r.reference_cells as u64;
        e.reference_agreeing += r.reference_agreeing.min(r.reference_cells) as u64;
    }

    /// Relevés du front pour une image (`seen_max` : dernier compteur vu de l'époque).
    fn add_frame(&mut self, f: &Ff1FrameOutput, seen_max: &mut Option<u64>) {
        for &pos in &f.seen {
            match *seen_max {
                Some(m) if pos <= m => {}
                Some(m) => {
                    self.states_seen += 1;
                    self.states_span += pos - m;
                    *seen_max = Some(pos);
                }
                None => {
                    self.states_seen += 1;
                    self.states_span += 1;
                    *seen_max = Some(pos);
                }
            }
        }
        if f.locked && f.ruler_rows > 0 && f.clean_row_fraction.is_finite() && f.scale.is_finite() {
            self.rows_frames += 1;
            self.rows_clean_sum += f.clean_row_fraction;
            self.scale_sum += f.scale;
            if f.rms_px.is_finite() {
                self.rms_sum += f.rms_px;
            }
        }
        // Aucun filtre de types ici : la politique de saut est la seule cause d'écart.
        for d in &f.type_drops {
            if let Some(e) = self.of(d.kind) {
                e.front_skipped += 1;
            }
        }
    }
}

/// Moteur d'une session de réception.
pub struct Engine {
    clock: fn() -> f64,
    max_file: u64,
    front: Ff1Front,
    assembly: Ff1Assembly,
    stage: Ff1DecodeStage,
    ldpc: LdpcWorker,
    degrade: Degrade,
    web_skip: WebSkip,
    /// Types vus depuis le début de l'époque (choix du plus robuste).
    kinds: Vec<Ff1Type>,
    /// Dernier compteur d'état vu dans l'époque.
    seen_max: Option<u64>,
    /// Taille de la trame émise (pixels d'écran) et côté de module, d'après la session lue.
    screen: Option<(u16, u16, u8)>,
    codes: Ff1CodeSet,
    ingest: Ff1Ingest,
    storage: MemoryStorage,
    scratch: Vec<u8>,
    counters: Counters,
    last: Timings,
    last_ts_ms: Option<u64>,
    first_ts_ms: Option<u64>,
    last_lock_ms: Option<u64>,
    refused: VecDeque<[u8; 32]>,
    accepted: Option<[u8; 32]>,
    confirmed_at: Option<u64>,
    question: Option<Question>,
    question_seq: u32,
    too_big: Option<(Announced, u64)>,
    published: Option<Published>,
    export: Option<Export>,
    error: Option<String>,
    complete_ms: Option<u64>,
    /// Empreinte des états décodés (contrôle d'égalité des tests ; `None` : non calculée).
    digest: Option<u64>,
    /// Empreintes du décodage (`None` : non calculées, absentes de l'état).
    fingerprint: Option<Fingerprint>,
}

/// Ajoute à l'empreinte FNV-1a 64 bits `h` un état décodé : compteur, blocs annoncés et décodés,
/// rang et charge de chaque bloc décodé (aucun champ de durée).
pub fn state_digest(h: &mut u64, st: &StateDecoded) {
    let mut fnv = |bytes: &[u8]| {
        for &b in bytes {
            *h ^= u64::from(b);
            *h = h.wrapping_mul(0x0100_0000_01b3);
        }
    };
    fnv(&st.report.counter.to_le_bytes());
    fnv(&(st.report.blocks as u64).to_le_bytes());
    fnv(&(st.report.decoded as u64).to_le_bytes());
    for b in &st.blocks {
        fnv(&(b.index as u64).to_le_bytes());
        fnv(&b.payload);
    }
}

/// Valeur initiale de l'empreinte de [`state_digest`].
pub const DIGEST_SEED: u64 = 0xcbf2_9ce4_8422_2325;

impl Engine {
    /// Session neuve : fichier d'au plus `max_file` octets (ramené à 1..=[`MAX_FILE_BYTES`]) ;
    /// `clock` : horloge de l'hôte en ms (durées des étages seulement, aucune décision n'en
    /// dépend).
    pub fn new(max_file: u64, clock: fn() -> f64) -> Result<Engine, String> {
        Engine::with_degrade(max_file, clock, Degrade::default())
    }

    /// [`Engine::new`] avec une dégradation choisie (mesures, tests).
    pub fn with_degrade(
        max_file: u64,
        clock: fn() -> f64,
        degrade: Degrade,
    ) -> Result<Engine, String> {
        let max_file = max_file.clamp(1, MAX_FILE_BYTES);
        let cfg = receiver_config();
        let storage = MemoryStorage::new();
        // Limites du profil rapide de l'application Android (`ff1_limits(128)`, 128 étant la
        // fenêtre maximale de l'émetteur, `MAX_FAST_WINDOW`), fichier borné, tampon avant
        // accord réduit.
        let limits = vq_rx::Limits {
            max_file_size: max_file,
            prebuffer_bytes: PREBUFFER_BYTES,
            ..ff1_limits(FF1_WINDOW)
        };
        let rx = Receiver::with_storage(Box::new(storage.clone()), limits)
            .map_err(|e| format!("récepteur : {e}"))?;
        Ok(Engine {
            clock,
            max_file,
            front: Ff1Front::from_config(&cfg),
            assembly: Ff1Assembly::new(cfg),
            stage: Ff1DecodeStage::from_config(&cfg),
            ldpc: LdpcWorker::new(),
            degrade,
            web_skip: WebSkip::default(),
            kinds: Vec::new(),
            seen_max: None,
            screen: None,
            codes: cfg.codes,
            ingest: Ff1Ingest::new(rx, cfg.codes),
            storage,
            scratch: Vec::new(),
            counters: Counters::default(),
            last: Timings::default(),
            last_ts_ms: None,
            first_ts_ms: None,
            last_lock_ms: None,
            refused: VecDeque::new(),
            accepted: None,
            confirmed_at: None,
            question: None,
            question_seq: 0,
            too_big: None,
            published: None,
            export: None,
            error: None,
            complete_ms: None,
            digest: None,
            fingerprint: None,
        })
    }

    /// Calcule désormais les empreintes du décodage, rendues dans l'état sous la clé `fingerprint`.
    /// À appeler avant la première image.
    pub fn enable_fingerprint(&mut self) {
        self.fingerprint.get_or_insert_with(Fingerprint::default);
    }

    /// Calcule désormais l'empreinte des états décodés ([`state_digest`]) ; tests seulement.
    pub fn enable_digest(&mut self) {
        self.digest.get_or_insert(DIGEST_SEED);
    }

    /// Empreinte des états décodés depuis [`Self::enable_digest`].
    pub fn digest(&self) -> Option<u64> {
        self.digest
    }

    /// Taille maximale de fichier de cette session.
    pub fn max_file(&self) -> u64 {
        self.max_file
    }

    /// Compteurs.
    pub fn counters(&self) -> &Counters {
        &self.counters
    }

    /// Durées de la dernière image.
    pub fn last_timings(&self) -> Timings {
        self.last
    }

    /// Octets tenus par le stockage en mémoire (fichier, symboles, journaux).
    pub fn storage_bytes(&self) -> u64 {
        self.storage.total_bytes()
    }

    /// Phase courante.
    pub fn phase(&self) -> Phase {
        self.phase_of(&self.ingest.receiver().snapshot())
    }

    fn phase_of(&self, p: &vq_rx::Progress) -> Phase {
        if self.error.is_some() {
            return Phase::Error;
        }
        if self.published.is_some() {
            return Phase::Complete;
        }
        match p.state {
            RxState::FinalVerify => return Phase::Verifying,
            RxState::Receiving | RxState::Complete => return Phase::Receiving,
            RxState::Error => return Phase::Error,
            _ => {}
        }
        if p.manifest.is_some() {
            return Phase::Receiving;
        }
        if self.question.is_some() {
            return Phase::Question;
        }
        if self.too_big.is_some() {
            return Phase::TooBig;
        }
        Phase::Searching
    }

    /// Soumet une image : réception optique, transport, consentement, complétion. `ts_ms` :
    /// horodatage de l'image (ms, monotone ; un recul est ramené au dernier) ; `dropped` :
    /// images perdues ou sautées depuis la précédente. Après la complétion, les images sont
    /// ignorées (rien n'est plus écrit).
    pub fn submit(&mut self, plane: &Plane<'_>, ts_ms: f64, dropped: u64) -> Result<(), String> {
        plane.check()?;
        if self.published.is_some() || self.error.is_some() {
            self.last = Timings::default();
            return Ok(());
        }
        let now = self.time(ts_ms);
        let clock = self.clock;
        let t0 = clock();
        let mut t = Timings::default();
        let index = self.counters.frames;
        self.counters.frames += 1;
        self.counters.dropped_declared += dropped;

        // Image : plan de luminance compact (copie seulement si nécessaire).
        let mut scratch = std::mem::take(&mut self.scratch);
        let luma = plane.luma(&mut scratch);
        let input = FrameInput {
            index,
            ts: Some(now as i64 * 1_000_000),
            dropped_before: dropped,
            luma,
            width: plane.width as usize,
            height: plane.height as usize,
        };

        // Même enchaînement que `Ff1Receiver::push_frame` (front, assemblage, travaux de
        // décodage dans l'ordre, politique de saut).
        let mut frame = self.front.process(&input);
        let t1 = clock();
        t.front = t1 - t0;
        let step = self.assembly.push_frame(&mut frame, input.ts);
        let t2 = clock();
        t.assembly = t2 - t1;
        self.scratch = scratch;

        if frame.invalid_image {
            self.counters.frames_invalid += 1;
        }
        if frame.locked {
            self.counters.frames_locked += 1;
            if self
                .last_lock_ms
                .is_some_and(|l| now.saturating_sub(l) > WEB_SKIP_FORGET_MS)
            {
                self.web_skip.reset();
            }
            self.last_lock_ms = Some(now);
        }
        if frame.headers.iter().any(Option::is_some) {
            self.counters.frames_banner += 1;
        }
        if step.report.new_epoch {
            self.counters.new_epochs += 1;
            self.web_skip.reset();
            self.kinds.clear();
            self.seen_max = None;
        }
        self.counters.add_frame(&frame, &mut self.seen_max);
        if let Some(s) = &frame.session {
            self.screen = Some((s.format.width, s.format.height, s.format.module));
        }

        let states = self.decode(&step.jobs, now, &mut t);

        // Transport : ingestion, consentement, décodages RaptorQ, complétion.
        let t3 = clock();
        self.ingest_states(&states, now);
        let t4 = clock();
        t.transport = t4 - t3;
        t.total = t4 - t0;
        self.last = t;
        Ok(())
    }

    /// Fin du flux, après la dernière image : ferme et décode les états encore ouverts (comme
    /// `Ff1Receiver::flush`), les compte et les remet au transport, à l'instant de la dernière
    /// image. Sans effet après la complétion ou une erreur, comme [`Self::submit`].
    pub fn finish_stream(&mut self) {
        if self.published.is_some() || self.error.is_some() {
            return;
        }
        let now = self.last_ts_ms.unwrap_or(0);
        let jobs = self.assembly.flush();
        let states = self.decode(&jobs, now, &mut Timings::default());
        self.ingest_states(&states, now);
    }

    /// Décode les états clos, dans l'ordre (étalonnage, LDPC, dégradation), et les rend à la
    /// politique de saut du front (un état sauté ici y compte comme un échec) ; durées ajoutées
    /// à `t`.
    fn decode(&mut self, jobs: &[DecodeJob], now: u64, t: &mut Timings) -> Vec<StateDecoded> {
        let clock = self.clock;
        let mut states: Vec<StateDecoded> = Vec::new();
        let mut skipped = Vec::new();
        for job in jobs {
            let a = clock();
            let prepared = self.stage.prepare(job);
            let b = clock();
            t.calibration += b - a;
            let Some(p) = prepared else {
                continue;
            };
            debug_assert!(matches!(job, DecodeJob::Decode { .. }));
            let kind = p.session().kind();
            let robust = self.is_most_robust(kind);
            if self.degrade.type_skip && self.web_skip.decide(kind, robust, now) {
                self.counters.ldpc_skipped += 1;
                if let Some(e) = self.counters.of(kind) {
                    e.ldpc_skipped += 1;
                }
                skipped.push(*p.session());
                continue;
            }
            let cap = self
                .degrade
                .ldpc_cap
                .filter(|_| !(robust && p.report().blocks <= FULL_LDPC_BLOCKS));
            let st = match cap {
                None => p.finish(),
                Some(cap) => p.finish_with(&mut self.ldpc, Some(cap)),
            };
            if self.degrade.type_skip {
                self.web_skip.report(kind, st.report.decoded > 0, now);
            }
            states.push(st);
            t.ldpc += clock() - b;
        }
        if let Some(p) = self.front.skip_policy() {
            let mut p = p.lock().unwrap_or_else(|e| e.into_inner());
            for s in &states {
                p.report(&s.session, s.report.decoded > 0);
            }
            for s in &skipped {
                p.report(s, false);
            }
        }
        states
    }

    /// `kind` est-il le type le plus robuste de ceux vus depuis le début de l'époque ?
    fn is_most_robust(&mut self, kind: Ff1Type) -> bool {
        if !self.kinds.contains(&kind) {
            if self.kinds.len() >= MAX_TYPES {
                self.kinds.remove(0);
            }
            self.kinds.push(kind);
        }
        self.kinds[most_robust_of(&self.kinds, self.codes)] == kind
    }

    /// Compte les états décodés et les remet au transport, puis consentement, décodages RaptorQ et
    /// complétion, à l'instant `now` (ms).
    fn ingest_states(&mut self, states: &[StateDecoded], now: u64) {
        for st in states {
            if let Some(h) = self.digest.as_mut() {
                state_digest(h, st);
            }
            if let Some(f) = self.fingerprint.as_mut() {
                f.add(st);
            }
            self.counters.states += 1;
            self.counters.add_type(st);
            self.counters.blocks += st.report.blocks as u64;
            self.counters.blocks_decoded += st.report.decoded as u64;
            let mut watch = TooLargeWatch::default();
            self.ingest.ingest_state_observed(st, &mut watch);
            for i in watch.hits {
                if let Some(a) = manifest_of_block(st, Ff1CodeSet::Decided, i) {
                    self.too_big = Some((a, now));
                }
            }
        }
        self.after_ingest(now);
    }

    fn time(&mut self, ts_ms: f64) -> u64 {
        let v = if ts_ms.is_finite() && ts_ms > 0.0 {
            ts_ms.min(1e15) as u64
        } else {
            0
        };
        let now = self.last_ts_ms.map_or(v, |l| l.max(v));
        self.last_ts_ms = Some(now);
        self.first_ts_ms.get_or_insert(now);
        now
    }

    /// Consentement, décodages en attente et complétion, à l'instant `now` (ms).
    fn after_ingest(&mut self, now: u64) {
        let rx = self.ingest.receiver_mut();
        rx.set_time(now);
        self.consent(now);
        let rx = self.ingest.receiver_mut();
        if let Err(e) = rx.poll() {
            self.error = Some(format!("décodage : {e}"));
            return;
        }
        self.check_completion(now);
    }

    fn consent(&mut self, now: u64) {
        let rx = self.ingest.receiver();
        let pending = if rx.state() == RxState::AwaitConfirmation {
            rx.pending_manifest()
        } else {
            None
        };
        // Question devenue sans objet : retirée après le délai de grâce.
        if let Some(q) = &mut self.question {
            if pending
                .as_ref()
                .is_some_and(|p| p.manifest_id == q.file.manifest_id)
            {
                q.seen_ms = now;
            } else if now.saturating_sub(q.seen_ms) > GRACE_MS {
                self.question = None;
            }
        }
        // Fichier trop gros : jamais en attente (refusé par le récepteur à la lecture de son
        // manifeste) ; message retiré quand il n'a plus été vu depuis le délai de grâce.
        if self
            .too_big
            .as_ref()
            .is_some_and(|(_, seen)| now.saturating_sub(*seen) > GRACE_MS)
        {
            self.too_big = None;
        }
        let Some(p) = pending else {
            return;
        };
        let id = p.manifest_id;
        if self.refused.contains(&id) {
            return;
        }
        if self.accepted == Some(id) {
            // Fichier accepté qui attend de nouveau (un autre attendait à l'accord) : confirmé
            // sans nouvelle question, au plus une fois par RECONFIRM_MS.
            if self
                .confirmed_at
                .is_none_or(|t| now.saturating_sub(t) >= RECONFIRM_MS)
            {
                self.confirmed_at = Some(now);
                self.confirm(id);
            }
            return;
        }
        if self.question.is_some() {
            return;
        }
        self.question_seq = self.question_seq.wrapping_add(1).max(1);
        self.question = Some(Question {
            seq: self.question_seq,
            file: Announced::of(&p),
            seen_ms: now,
        });
    }

    fn confirm(&mut self, id: [u8; 32]) {
        match self.ingest.receiver_mut().confirm(id) {
            Ok(()) => {}
            Err(RxError::UnknownManifest) => {}
            Err(e @ (RxError::FileTooLarge { .. } | RxError::InsufficientStorage { .. })) => {
                self.accepted = None;
                self.error = Some(format!("fichier refusé : {e}"));
            }
            Err(e) => self.error = Some(format!("confirmation : {e}")),
        }
    }

    /// Réponse du visiteur à la question numéro `seq` : `true` = « Recevoir », `false` =
    /// « Refuser ». Une réponse à une question qui n'est plus posée est refusée (erreur).
    pub fn answer(&mut self, seq: u32, accept: bool) -> Result<(), String> {
        let q = match &self.question {
            Some(q) if q.seq == seq => q.clone(),
            _ => return Err(format!("question {seq} : plus posée")),
        };
        self.question = None;
        let id = q.file.manifest_id;
        if accept {
            self.accepted = Some(id);
            self.refused.retain(|r| *r != id);
            let now = self.last_ts_ms.unwrap_or(0);
            self.confirmed_at = Some(now);
            if self
                .ingest
                .receiver()
                .pending_manifest()
                .is_some_and(|p| p.manifest_id == id)
            {
                self.confirm(id);
            }
            self.after_ingest(now);
        } else {
            if self.refused.len() >= MAX_REFUSED {
                self.refused.pop_front();
            }
            self.refused.push_back(id);
            if self.accepted == Some(id) {
                self.accepted = None;
            }
        }
        Ok(())
    }

    /// Fichier refusé plus tôt sur la même page (session précédente) : jamais proposé dans
    /// celle-ci (les refus valent tant que la page reste ouverte, comme sur Android tant que
    /// l'écran reste ouvert).
    pub fn refuse_id(&mut self, id: [u8; 32]) {
        if self.refused.contains(&id) {
            return;
        }
        if self.refused.len() >= MAX_REFUSED {
            self.refused.pop_front();
        }
        self.refused.push_back(id);
        if self
            .question
            .as_ref()
            .is_some_and(|q| q.file.manifest_id == id)
        {
            self.question = None;
        }
    }

    fn check_completion(&mut self, now: u64) {
        let rx = self.ingest.receiver_mut();
        if !matches!(rx.state(), RxState::FinalVerify | RxState::Complete) {
            return;
        }
        if let Err(e) = rx.run_until_idle() {
            self.error = Some(format!("décodages avant finalisation : {e}"));
            return;
        }
        let Some(m) = rx.snapshot().manifest else {
            return;
        };
        match rx.finalize() {
            Ok(f) => {
                if f.sha256 != m.file_sha256 || f.size != m.file_size {
                    self.error = Some("SHA-256 du fichier publié différent du manifeste".into());
                    return;
                }
                self.complete_ms = Some(now);
                self.published = Some(Published {
                    file: Announced::of(&m),
                    size: f.size,
                    sha256: f.sha256,
                });
            }
            Err(RxError::NotComplete { .. }) => {}
            Err(e) => self.error = Some(format!("finalisation : {e}")),
        }
    }

    /// Ouvre la remise du fichier publié ; rend sa description (nom, taille, SHA-256 attendu).
    pub fn export_open(&mut self) -> Result<Value, String> {
        let p = self.published.clone().ok_or("aucun fichier reçu")?;
        let reader = self
            .ingest
            .receiver_mut()
            .open_final_file()
            .map_err(|e| format!("fichier reçu : {e}"))?;
        self.export = Some(Export {
            reader,
            hasher: Sha256::new(),
            done: 0,
        });
        let mut v = p.file.json();
        v["size"] = json!(p.size);
        v["sha256"] = json!(hex(&p.sha256));
        Ok(v)
    }

    /// Lit au plus `out.len()` octets suivants du fichier remis ; 0 en fin de fichier.
    pub fn export_read(&mut self, out: &mut [u8]) -> Result<usize, String> {
        let e = self.export.as_mut().ok_or("remise non ouverte")?;
        let mut n = 0;
        while n < out.len() {
            match e.reader.read(&mut out[n..]) {
                Ok(0) => break,
                Ok(k) => n += k,
                Err(err) => return Err(format!("lecture du fichier reçu : {err}")),
            }
        }
        e.hasher.update(&out[..n]);
        e.done += n as u64;
        Ok(n)
    }

    /// Fin de la remise : octets remis et SHA-256 recalculé sur eux, comparé au manifeste.
    pub fn export_finish(&mut self) -> Result<Value, String> {
        let e = self.export.take().ok_or("remise non ouverte")?;
        let p = self.published.as_ref().ok_or("aucun fichier reçu")?;
        let mut sha = [0u8; 32];
        sha.copy_from_slice(&e.hasher.finalize());
        let verified = e.done == p.size && sha == p.file.sha256;
        Ok(json!({
            "bytes": e.done,
            "sha256": hex(&sha),
            "expected_sha256": hex(&p.file.sha256),
            "verified": verified,
        }))
    }

    /// Sens du fichier publié (ADR 0019) : fichier, texte ou lien, rendu par la règle unique du
    /// cœur ([`classify_delivered`], nom assaini et octets du fichier) sous sa forme JSON commune
    /// aux liaisons (`Delivered::to_json`, schéma `vorqalux-delivered-1`). Rien d'autre que le
    /// fichier de cette session ne peut lui être soumis : le fichier est relu du stockage, au plus
    /// [`MAX_TEXT_BYTES`] + 1 octets (un octet de trop suffit au cœur pour rendre `file`), et un
    /// fichier lu en entier dont le SHA-256 n'est plus celui du manifeste est une erreur.
    pub fn classify_delivered(&mut self) -> Result<String, String> {
        let p = self.published.clone().ok_or("aucun fichier reçu")?;
        let mut reader = self
            .ingest
            .receiver_mut()
            .open_final_file()
            .map_err(|e| format!("fichier reçu : {e}"))?;
        let mut buf = vec![0u8; MAX_TEXT_BYTES + 1];
        let mut n = 0;
        while n < buf.len() {
            match reader.read(&mut buf[n..]) {
                Ok(0) => break,
                Ok(k) => n += k,
                Err(e) => return Err(format!("lecture du fichier reçu : {e}")),
            }
        }
        let bytes = &buf[..n];
        if n <= MAX_TEXT_BYTES && Sha256::digest(bytes)[..] != p.file.sha256[..] {
            return Err("fichier reçu relu différent du manifeste".into());
        }
        Ok(classify_delivered(&p.file.safe_name, bytes).to_json())
    }

    /// État complet (JSON) : phase, fichier, question, progression exacte, compteurs, durées ; et,
    /// seulement après [`Self::enable_fingerprint`], empreintes du décodage (`fingerprint`).
    pub fn status(&self) -> Value {
        let rx = self.ingest.receiver();
        let p = rx.snapshot();
        let phase = self.phase_of(&p);
        let file = p.manifest.as_ref().map(|m| {
            let mut v = Announced::of(m).json();
            v["verified_bytes"] = json!(p.verified_bytes);
            v["chunks_verified"] = json!(p.chunks.verified);
            v["symbols_useful"] = json!(p.symbols_useful);
            v["symbols_needed"] = json!(p.symbols_needed);
            v
        });
        let c = &self.counters;
        let ic = self.ingest.stats();
        let rc = &p.counters;
        let t = self.last;
        let mut v = json!({
            "phase": phase.name(),
            "rx_state": format!("{:?}", p.state),
            "file": file,
            "question": self.question.as_ref().map(|q| {
                let mut v = q.file.json();
                v["seq"] = json!(q.seq);
                v
            }),
            "too_big": self.too_big.as_ref().map(|(f, _)| {
                let mut v = f.json();
                v["max"] = json!(self.max_file);
                v
            }),
            "final": self.published.as_ref().map(|f| json!({
                "name": f.file.safe_name,
                "raw_name": f.file.name,
                "safe_name": f.file.safe_name,
                "size": f.size,
                "sha256": hex(&f.sha256),
                "manifest_id": hex(&f.file.manifest_id),
            })),
            "refused": self.refused.len(),
            "error": self.error.clone().or(p.error.clone()),
            "max_file": self.max_file,
            "frames": {
                "submitted": c.frames,
                "locked": c.frames_locked,
                "banner": c.frames_banner,
                "invalid": c.frames_invalid,
                "dropped_declared": c.dropped_declared,
                "new_epochs": c.new_epochs,
            },
            "locked_recently": self.last_lock_ms.is_some_and(|l| {
                self.last_ts_ms.unwrap_or(0).saturating_sub(l) <= 1_000
            }),
            "states": {
                "decoded": c.states,
                "blocks": c.blocks,
                "blocks_decoded": c.blocks_decoded,
                "ldpc_skipped": c.ldpc_skipped,
                "seen": c.states_seen,
                "span": c.states_span,
                "by_type": c.by_type.iter().map(TypeCounters::json).collect::<Vec<_>>(),
            },
            "signal": {
                "screen": self.screen.map(|(w, h, m)| json!([w, h, m])),
                "scale": mean(c.scale_sum, c.rows_frames),
                "clean_rows": mean(c.rows_clean_sum, c.rows_frames),
                // Cumuls : la page en tire des moyennes sur les dernières secondes.
                "sums": {
                    "frames": c.rows_frames,
                    "scale": c.scale_sum,
                    "clean_rows": c.rows_clean_sum,
                    "rms_px": c.rms_sum,
                },
            },
            "transport": {
                "symbols": ic.symbols,
                "symbols_stored": ic.symbols_stored,
                "symbols_buffered": ic.symbols_buffered,
                "symbols_duplicate": ic.symbols_duplicate,
                "manifests": ic.manifests,
                "decode_successes": rc.decode_successes,
                "decode_fec_failures": rc.decode_fec_failures,
                "merkle_failures": rc.merkle_failures,
            },
            "storage_bytes": self.storage.total_bytes(),
            "elapsed_ms": match (self.first_ts_ms, self.last_ts_ms) {
                (Some(a), Some(b)) => b - a,
                _ => 0,
            },
            "complete_ms": self.complete_ms.zip(self.first_ts_ms).map(|(c, f)| c - f),
            "last_ms": {
                "front": t.front,
                "assemblage": t.assembly,
                "etalonnage": t.calibration,
                "ldpc": t.ldpc,
                "transport": t.transport,
                "total": t.total,
            },
        });
        if let Some(f) = &self.fingerprint {
            v["fingerprint"] = f.json();
        }
        v
    }
}

/// Garde partagée de l'horloge (tests natifs) : millisecondes depuis la première lecture.
pub fn native_clock() -> f64 {
    #[cfg(not(target_arch = "wasm32"))]
    {
        use std::sync::OnceLock;
        use std::time::Instant;
        static T0: OnceLock<Instant> = OnceLock::new();
        T0.get_or_init(Instant::now).elapsed().as_secs_f64() * 1e3
    }
    #[cfg(target_arch = "wasm32")]
    {
        0.0
    }
}
