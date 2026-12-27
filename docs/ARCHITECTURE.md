# VORQALUX : Architecture du monorepo

Ce document fixe les décisions d'implémentation et les **contrats d'interface entre crates**.
Les spécifications normatives restent dans le kit d'origine, sous `docs/spec/` (`docs/spec/DOSSIER.md`, `docs/spec/RECHERCHE_V2.md`,
`docs/spec/RECHERCHE_V3.md`, `docs/spec/BENCHMARK.md`, `docs/spec/QUALIFICATION_V3.md`) ; en cas de conflit sur un format
filaire, le kit et ses fixtures (`docs/spec/fixtures/*.json`) priment sur ce document.

## 1. Arborescence

```
Cargo.toml                workspace Rust
crates/wire      vq-wire      CRC32C, GF(256)/Reed-Solomon, paquets V1/V2/E3, manifeste V1
crates/content   vq-content   SHA-256 streaming, Merkle VQ, records, blob_id, catalogue D1
crates/fountain  vq-fountain  adaptateur RaptorQ RFC 6330 (crate `raptorq`)
crates/sched     vq-sched     carrousel P0 exact, politiques R1, session d'émission (TX logique) ; FastCarousel et producteur d'états FF1 (ADR 0012, L4)
crates/phy       vq-phy       géométrie P0/P1, modulateur, détection, démodulateur, FrameSource
crates/sim       vq-sim       canal optique synthétique (LUT, flou, bruit, homographie, rolling shutter)
crates/rx        vq-rx        assemblage, journal durable, décodage, preuves, fichier final ; ingestion des états FF1 (module ff1, L4)
crates/ffi       vq-ffi       JNI Android (cdylib)                         [étape applications]
crates/softfec   vq-softfec   blocs LDPC à décision souple (codes du labo, décodeur entier, CRC32C), non branchée (ADR 0011)
crates/fast      vq-fast      profil rapide FF1 : front porté du labo (L1), format FF1 hors E/S (L3 : bandeau, géométrie, blocs, rendu, récepteur aveugle) ; codes 0 à 3 décidés, 4 à 6 expérimentaux ; branchée sur vq-sched et vq-rx par le lot L4 (ADR 0012)
apps/cli         vorqalux-lab CLI de recherche : inspect, export-frames, decode-frames (PNG ou PGM + frames.jsonl), analyze-frames, sim, bench, fast-logical (FF1, simulation logique), fast-decode (FF1, récepteur hors ligne sur un jeu vqlab-capture-1, L6), fast-synth (cachée, caméra synthétique de test, L6 ; --emitted filme l'émission enregistrée par vorqalux-tx)
apps/desktop     vorqalux     application de bureau, Windows, Linux et macOS (binaire ; paquet vorqalux-desktop ; eframe/wgpu) ; P0 par défaut ; send --profile fast : émetteur FF1 (ADR 0012, L5 ; dépend de vq-fast), chemin hors écran --offscreen
apps/android                  récepteur Android (Kotlin/Compose/Camera2)   [étape applications]
apps/ios                      application iPhone (SwiftUI, XcodeGen ; bibliothèque Rust statique par l'interface C de crates/capi)
tools/sim                     oracle Python indépendant (NumPy/OpenCV)
research/reports              rapports de recherche et de mesure, pièces versées (data/) ; matrice : research/MATRIX.md
research/lab                  Optical Lab (workspace Cargo séparé)
research/tools/ff1_croise.sh  essai croisé FF1 : vorqalux (hors écran) → fast-synth --emitted → fast-decode, SHA-256 et recoupement du journal (ff1_croise_txlog.py)
docs/adr                      décisions d'architecture
docs/spec                     kit d'origine figé : spécification, fixtures, oracles Python, SHA256SUMS.txt
releases/                     binaires versionnés compilés et testés
```

Les fichiers du kit, rangés sous `docs/spec/`, restent **immuables** (leurs empreintes sont dans
`docs/spec/SHA256SUMS.txt`).

## 2. Règles communes

- `unsafe` interdit hors `vq-ffi` (lint workspace `unsafe_code = "deny"`).
- Aucune dépendance réseau à l'exécution : pas de socket, pas de client HTTP, pas de télémétrie.
- Aucune cryptographie ni RaptorQ maison : `sha2`, `raptorq`. CRC32C et Reed-Solomon : bibliothèque
  si elle reproduit les fixtures octet pour octet, sinon implémentation de référence validée contre
  l'oracle Python (RS n'est pas de la cryptographie ; le choix est consigné par ADR).
- Arithmétique vérifiée (`checked_*`) sur toute taille/offset venant du fil ou du disque ;
  un parseur ne panique jamais et n'alloue jamais selon une longueur non validée.
- Tailles et offsets de fichier en `u64`. Aucune structure en RAM proportionnelle à la taille du
  fichier, hormis l'arbre Merkle côté TX (64 octets par chunk de 256 Kio, soit 26 Mio pour 100 Gio).
- Erreurs typées (`thiserror`), pas de `unwrap()` sur des données externes.
- Chaque crate livre ses tests (`cargo test -p <crate>`), dont la concordance avec les fixtures.
- Une mesure n'est écrite dans un rapport que si elle a été exécutée ; sinon `NOT RUN`.

## 3. Contrats d'interface

Les signatures ci-dessous sont le contrat minimal ; chaque crate peut exposer davantage.

### 3.1 `vq-wire` (aucune E/S, aucune dépendance interne)

```rust
pub fn crc32c(data: &[u8]) -> u32;

pub mod rs {
    /// RS systématique raccourci de RS(255, 255-(n-k)) sur GF(256), polynôme 0x11d, alpha=2,
    /// racines alpha^0..alpha^(n-k-1), coefficients de haut degré d'abord (DOSSIER §5).
    pub struct RsCodec { /* n, k, tables */ }
    impl RsCodec {
        pub fn new(n: usize, k: usize) -> Result<RsCodec, RsError>;
        pub fn encode(&self, msg: &[u8]) -> Vec<u8>;                       // n octets
        /// Corrige en place ; `erasures` = positions (0..n) déclarées effacées.
        /// Garantit 2*erreurs + effacements <= n-k, sinon Err. Retourne le nombre de positions corrigées.
        pub fn decode(&self, codeword: &mut [u8], erasures: &[usize]) -> Result<usize, RsError>;
    }
    pub fn v1() -> &'static RsCodec;        // (96, 60)
    pub fn v2_half() -> &'static RsCodec;   // (192, 144)
}

pub enum PacketType { Manifest = 0, Data = 1, Idle = 2 }
pub struct PacketV1 { pub ptype: PacketType, pub tag: [u8; 8], pub block: u32, pub esi: u32, pub frag: u8, pub payload: [u8; 32] }
impl PacketV1 {
    pub fn to_message(&self) -> [u8; 60];
    pub fn to_wire(&self) -> [u8; 96];                                      // message + parité RS
    pub fn parse_message(msg: &[u8; 60]) -> Result<PacketV1, WireError>;    // CRC + validation stricte
    pub fn from_wire(codeword: &[u8; 96], erasures: &[usize]) -> Result<(PacketV1, usize), WireError>; // RS puis CRC
}
pub struct BulkV2 { pub ptype: PacketType, pub tag: [u8; 8], pub block: u32, pub esi: u32, pub payload: [u8; 256] }   // 288 -> 384 octets (2 x RS(192,144))
pub struct E3Packet { pub manifest_id: [u8; 32], pub equation_id: u64, pub payload: [u8; 256] }                      // 304 octets, laboratoire

pub struct ManifestV1 { pub file_size: u64, pub chunk_count: u32, pub file_sha256: [u8; 32], pub merkle_root: [u8; 32], pub name: String }
impl ManifestV1 {
    pub const CHUNK_SIZE: u32 = 262_144; pub const SYMBOL_SIZE: u16 = 256;
    pub fn new(file_size: u64, file_sha256: [u8; 32], merkle_root: [u8; 32], name: &str) -> Result<ManifestV1, WireError>; // NFC, <=128 octets
    pub fn to_bytes(&self) -> [u8; 256];
    pub fn parse(bytes: &[u8; 256]) -> Result<ManifestV1, WireError>;       // rejette tout champ incohérent
    pub fn id(&self) -> [u8; 32];  pub fn tag(&self) -> [u8; 8];
    pub fn merkle_depth(&self) -> u32;          // d = ceil(log2(C))
    pub fn record_len(&self) -> u64;            // F = 262144 + 32*d
    pub fn symbols_per_block(&self) -> u32;     // K = ceil(F/256)
    pub fn chunk_len(&self, index: u32) -> Option<u32>;   // longueur réelle du chunk
}
```

### 3.2 `vq-content` (E/S fichier ; ne dépend pas de `vq-wire`)

```rust
pub const CHUNK_SIZE: usize = 262_144;
pub struct Prepared { pub file_size: u64, pub chunk_count: u32, pub file_sha256: [u8; 32], pub merkle_root: [u8; 32], /* niveaux de l'arbre */ }
pub fn prepare(path: &Path, progress: &mut dyn FnMut(u64, u64), cancel: &AtomicBool) -> Result<Prepared, ContentError>; // lecture streaming
impl Prepared {
    pub fn depth(&self) -> u32;
    pub fn proof(&self, index: u32) -> Vec<[u8; 32]>;
    pub fn record_len(&self) -> usize;                                        // F
    /// Record = données réelles + zéros jusqu'à 262144 + preuve (32*d). Relit le chunk et
    /// revalide sa feuille (détection de modification du fichier source).
    pub fn read_record(&self, file: &mut File, index: u32) -> Result<Vec<u8>, ContentError>;
}
/// Vérifie preuve, longueur et zéros de bourrage ; retourne la tranche des octets réels.
pub fn verify_record<'a>(record: &'a [u8], index: u32, chunk_len: u32, depth: u32, root: &[u8; 32]) -> Result<&'a [u8], ContentError>;
pub fn blob_id(data: &[u8]) -> [u8; 32];
pub mod d1 { /* catalogue D1 : construction streaming, parseur streaming borné, catalog_id */ }
pub fn sanitize_name(name: &str) -> String;   // jamais un chemin
```

### 3.3 `vq-fountain`

```rust
pub const SYMBOL_SIZE: usize = 256;
pub struct BlockEncoder { /* ... */ }
impl BlockEncoder {
    pub fn new(record: &[u8]) -> Result<BlockEncoder, FountainError>;   // F multiple de 4, T=256, Z=1, N=1, Al=4, SBN=0
    pub fn k(&self) -> u32;
    pub fn symbol(&self, esi: u32) -> [u8; 256];                         // ESI < 2^24 ; ESI < K = symbole source
}
pub struct BlockDecoder { /* ... */ }
impl BlockDecoder {
    pub fn new(record_len: u64) -> Result<BlockDecoder, FountainError>;
    pub fn k(&self) -> u32;
    pub fn push(&mut self, esi: u32, symbol: &[u8; 256]);                // doublons ignorés
    pub fn symbols_received(&self) -> u32;
    pub fn try_decode(&mut self) -> Option<Vec<u8>>;                     // record de F octets ; jamais « vérifié » sans Merkle
}
```

### 3.4 `vq-sched` (dépend de wire, content, fountain)

```rust
pub enum Lane { B = 0, H = 1, V = 2, D = 3 }
pub enum PacketSpec { Manifest { frag: u8 }, Data { block: u32, esi: u32, frag: u8 }, Idle }
pub trait SchedulePolicy { fn next(&mut self, lane: Lane) -> PacketSpec; }
pub struct P0Carousel { /* ordre exact DOSSIER §7.1 : offset floor(lane*C/4), K sources puis R=ceil(K/4) réparations,
                           ESI réparation K+(4e+lane)*R+j, slot manifeste 1/16 par voie */ }
pub struct JointPolicy { /* HORS P0, ADR 0010 : fenêtre conjointe de W ≤ 64 blocs entrelacés, les quatre voies
                            se partagent les K+R rangs de chaque bloc (B 1 unité, H/V/D 2 unités sur 7) */ }
pub enum PolicyChoice { P0Carousel, R1sAffine, Interleaved { window }, Staggered { window }, Joint { window } }
                        // Default = Joint { window: 64 } : défaut de l'ÉMETTEUR (application vorqalux).
                        // TxSession::open_default et les commandes `vorqalux-lab logical|sim|export-frames`
                        // restent en P0 (référence normative, rapports antérieurs reproductibles).
pub struct TxSession { /* fichier ouvert + Prepared + ManifestV1 + cache LRU d'encodeurs */ }
impl TxSession {
    pub fn open(path: &Path, ...) -> Result<TxSession, TxError>;
    pub fn manifest(&self) -> &ManifestV1;
    pub fn next_packet(&mut self, lane: Lane) -> Result<PacketV1, TxError>;   // prochain micro-paquet de cette voie
    // Profil rapide FF1 (ADR 0012 D5, lot L4) : out.len() symboles du chunk aux ESI consécutifs.
    pub fn symbols_into(&mut self, chunk: u32, first_esi: u32, out: &mut [[u8; 256]]) -> Result<(), TxError>;
    pub fn set_encoder_cache(&mut self, capacity: usize) -> Result<(), TxError>;
}

// Module `fast` (HORS P0, ADR 0012 D5, lot L4 ; dépend de vq-fast, sans cycle).
pub struct FastConfig { pub epsilon_ppm: u32, pub window: u32, pub catchup_permille: u32, pub max_tours: Option<u32> }
pub struct FastParams { pub chunk_count: u32, pub k: u32, pub m: u32, pub blocks_per_state: u32, pub config: FastConfig }
pub enum BlockSpec { ManifestAndData(Option<SymbolGroup>), Data(SymbolGroup), Padding }   // SymbolGroup { chunk, first_esi, count, catchup }
impl FastCarousel {   // une voie, fenêtres équilibrées de ≤ W chunks, quota D5 en symboles, tours à ESI neufs, rattrapage ρ
    pub fn new(p: FastParams) -> Result<FastCarousel, SchedError>;
    pub fn next_state_into(&mut self, out: &mut Vec<BlockSpec>);          // les B blocs du prochain état
    pub fn save_state(&self) -> Vec<u8>;  pub fn restore_state(&mut self, b: &[u8]) -> Result<(), SchedError>;
}
impl Ff1StateProducer {   // fichier préparé + format FF1 + réglages + compteur initial -> charges des blocs
    pub fn new(session: TxSession, format: Ff1Format, codes: Ff1CodeSet, config: FastConfig, initial_counter: u32) -> Result<Ff1StateProducer, TxError>;
    pub fn tag(&self) -> [u8; 8];
    pub fn next_state(&mut self) -> Result<ProducedState<'_>, TxError>;   // { counter, specs, payloads } -> Ff1Renderer::render_state
    pub fn save_state(&self) -> Vec<u8>;  pub fn restore_state(&mut self, b: &[u8], counter: u32) -> Result<(), TxError>;
}

// Sessions à types mêlés (ADR 0012, révision FF1-H, lot A5) : une session à UN type garde le
// chemin ci-dessus bit pour bit (états, empreintes, état de reprise).
pub struct TypeShape { pub m: u32, pub blocks_per_state: u32 }
pub struct FastProgram { pub types: Vec<TypeShape>, pub slots: Vec<u8> }   // ≤ MAX_FAST_TYPES = 6 types ; T de période 16, 32 ou 64
impl FastCarousel {   // compteur d'ESI par chunk PARTAGÉ, un tourniquet par type (jamais remis à zéro),
                      // quota Q en symboles, pas E = Q + m_max, tour initial = compteur initial mod tours avant rebouclage
    pub fn new_mixed(chunk_count: u32, k: u32, config: FastConfig, program: FastProgram, initial_counter: u32) -> Result<FastCarousel, SchedError>;
    pub fn next_state_at(&mut self, counter: u32, out: &mut Vec<BlockSpec>) -> usize;   // type T[compteur mod p] et ses B_t blocs
}
impl Ff1StateProducer {
    pub fn with_program(session: TxSession, program: &Ff1Program, width: u16, height: u16, module: u8, config: FastConfig, initial_counter: u32) -> Result<Ff1StateProducer, TxError>;
    // chaque type validé sur l'écran réel ; un programme à un type revient à `new`
    pub fn flags(&self) -> u8;  pub fn format_of(&self, t: usize) -> Option<Ff1Format>;  pub fn capacity_of(&self, t: usize) -> Option<&Capacity>;
    // next_state() -> ProducedState { counter, kind, format, specs, payloads } -> Ff1Renderer::render_typed(kind, …)
}
```

### 3.5 `vq-phy` (dépend de wire uniquement)

- `profile` : géométrie normative P0 (208×112 macro-cellules, 18 tuiles 32×32, marqueurs ArUco DICT_4X4_50
  IDs 0..3, étalons, bordures, pilotes) ; P1-Turbo en second temps.
- `Modulator::render(&FrameState) -> Canvas` : `FrameState` = pour chacune des 18 tuiles et des 4 voies,
  un mot de code de 96 octets ou « voie inactive ». `Canvas` en lumière linéaire (f32, 416×224 sous-cellules
  pour P0), puis conversion sRGB 8 bits **une seule fois**, mise à l'échelle entière au plus proche voisin.
- `Demodulator::decode_capture(luma: &[u8], meta: &FrameMeta) -> CaptureReport` : localisation des marqueurs,
  homographie + raffinement local par tuile, LUT inverse par étalons, estimation par pilotes, décision par
  voie, effacements, RS + CRC. Retourne des `PacketObservation { tile, lane, packet: PacketV1, rs_corrected, .. }`
  uniquement pour les paquets dont le CRC est valide, plus des métriques (verrouillage, SNR par voie, taux CRC).
- `FrameMeta`, `FrameSource`, `FrameLease`, `ReplaySource`, `FakeSource` : contrat RECHERCHE_V3 §10.2.

### 3.6 `vq-sim` (indépendant)

`Channel::capture(frames: &dyn Fn(f64) -> Canvas linéaire, t0, params) -> image luma u8` avec : réponse
écran/caméra (gamma, gain/offset spatial), PSF gaussienne, homographie, bruit shot/read, exposition
intégrée, rolling shutter ligne par ligne, saturation, pertes de frames. Le flou est appliqué en lumière
linéaire avant la non-linéarité caméra. Paramètres et seeds sérialisables en JSON.

### 3.7 `vq-rx` (dépend de wire, content, fountain)

```rust
pub struct Receiver { /* ... */ }
impl Receiver {
    pub fn open(root: &Path, limits: Limits) -> Result<Receiver, RxError>;   // rouvre les sessions persistées
    pub fn ingest_v1(&mut self, pkt: &PacketV1) -> IngestOutcome;           // fragments -> symboles -> journal
    pub fn ingest_symbol(&mut self, tag: [u8; 8], block: u32, esi: u32, sym: &[u8; 256]) -> IngestOutcome; // chemin bulk V2
    pub fn pending_manifest(&self) -> Option<ManifestInfo>;                  // AWAIT_CONFIRMATION
    pub fn confirm(&mut self, manifest_id: [u8; 32]) -> Result<(), RxError>; // accord utilisateur avant écriture massive
    pub fn poll(&mut self) -> Result<(), RxError>;                           // avance les décodages et les commits
    pub fn snapshot(&self) -> Progress;                                      // états réels uniquement
    pub fn finalize(&mut self) -> Result<FinalFile, RxError>;                // SHA-256 complet avant toute publication
}
```

Module `ff1` (profil rapide, ADR 0012, lot L4 ; dépend de vq-fast, sans cycle ; l'API ci-dessus
est inchangée) :

```rust
pub fn ff1_limits(window: u32) -> Limits;                    // tampon avant manifeste 32 Mio, suivi de 2W blocs
pub struct Ff1Ingest { /* possède le Receiver */ }
impl Ff1Ingest {
    pub fn new(rx: Receiver, codes: Ff1CodeSet) -> Ff1Ingest;
    pub fn ingest_state(&mut self, st: &StateDecoded) -> StateIngest;           // étiquette de StateDecoded::session
    pub fn ingest_block(&mut self, session: &Ff1Header, payload: &[u8]) -> BlockOutcome;  // refus propres, comptés
    pub fn receiver_mut(&mut self) -> &mut Receiver;  pub fn stats(&self) -> &Ff1IngestStats;
}
```

Sessions à types mêlés (ADR 0012, révision FF1-H, lot A5) : AUCUN code de `vq-rx` ne change ;
`ingest_state` lit `m` dans le code de l'état porté par `StateDecoded::session`, si bien que des
états de `m` différents d'une même session (même étiquette, même manifeste) s'ingèrent tels
quels (test `ff1_transport.rs::mixed_session_with_two_m_round_trips`). La reprise persistante
(`Receiver::open`, fragments RaptorQ persistés) sert `fast-decode --resume`.

Stockage par session : `sessions/<manifest_id hex>/{manifest.bin, file.part, commits.log, symbols/…}`.
Ordre de durabilité d'un chunk : écrire `file.part` → `fsync` → ajouter l'entrée `commits.log` (CRC) → `fsync`.
Au redémarrage : queue déchirée tronquée, chunk sans commit revérifiable, jamais de perte d'un chunk VERIFIED.

### 3.8 Frontière avec le système (`apps/desktop`, `apps/webcam-rx`)

L'application de bureau est publiée pour Windows (0.3.3), pour Linux (0.3.4, paquets fabriqués par
`tools/build-linux-packages.sh`, IND-I2-45) et pour macOS (0.3.4, émission seulement, `tools/build-macos-app.sh`,
IND-I2-48). Ce qui dépend du système est rangé derrière deux
frontières, pour que Linux et macOS (IND-I2-15, IND-I2-16) s'ajoutent sans toucher au reste :

| Frontière | Fixe | Réalisation Windows | Autres systèmes |
|---|---|---|---|
| `apps/desktop/src/system.rs` | horloge des journaux et son nom, écran maintenu allumé, écrans, presse-papiers, navigateur, dossiers à ouvrir, moteur graphique | `win32.rs`, où `unsafe` est admis (DEP-7) | macOS : `macos.rs` (écran allumé, presse-papiers, lien, dossier ; un seul bloc `unsafe`, compté par un essai), le reste par `system_absent.rs`. Linux : `linux_desktop.rs` (lien, dossier, écran allumé sous GNOME, presse-papiers, arrêt à la demande du système, par les outils présents), sans `unsafe`, le reste par `system_absent.rs`. Les autres : `system_absent.rs`, qui compile et refuse (« pas encore disponible sous Linux », « sous macOS », ailleurs « non disponible sur ce système ») |
| `apps/webcam-rx/src/camera.rs` | noms, modes, relevé, ouverture d'une caméra, arrêt par Ctrl+C | `mf.rs` (Media Foundation), seul module à code non sûr | Linux 64 bits : `v4l2.rs` (logique, sans code non sûr, essayée partout contre un faux pilote) et `linux.rs` (appels du noyau, seul module à code non sûr) ; images MJPEG : `mjpeg.rs` (contrôle de l'en-tête, essayé partout) et `mjpeg_linux.rs` (décodage de la luminance par `zune-jpeg`, seul module lié à cette bibliothèque) ; jamais essayé sur une vraie webcam. Ailleurs, macOS compris (IND-I2-47), `camera_absent.rs` : refuse ; le rejeu d'un jeu fonctionne |

- Le choix se fait à la compilation, dans ces deux fichiers seulement. Une macro `contract!` y fixe
  les types ; elle est contrôlée sur la réalisation de Windows et sur la réalisation absente, même
  sous Windows.
- Un essai par application relit le code hors des modules d'essai (`crates/testsupport/garde_systeme.rs`)
  et refuse ailleurs : toute condition `cfg`, `cfg_attr` ou `cfg!` qui nomme une plateforme, `std::os`,
  `winit::platform`, les bibliothèques `windows`, `windows-sys`, `libc`, `rustix`, `nix`, `zbus` et
  `objc2`, une réalisation nommée directement (même par un alias), `wgpu::Backends`, `temp_dir`,
  `home_dir`, un programme lancé, les variables de dossiers. Les commentaires ne comptent pas. Une
  réalisation nouvelle n'est relevée que si l'essai la nomme : le lot qui l'ajoute ajoute son nom. Les exceptions y sont écrites en entier : `main.rs`, `folders.rs`, la déclaration de `mf`,
  de `linux` et de `mjpeg_linux`, et le verrou du magasin de `rx.rs`. C'est une garde textuelle : elle arrête les écritures
  courantes, pas une macro qui les cacherait.
- Ajouter un système : écrire sa réalisation avec les mêmes fonctions, puis la choisir dans la
  frontière. Les règles que les types ne disent pas (rang des caméras, unité de la pose, remise en
  état, erreurs) sont en tête de `camera.rs` et de `system.rs`.
- Les dossiers de l'utilisateur sont des règles pures (`apps/desktop/src/folders.rs`), essayées pour
  Windows, macOS et la norme XDG sur n'importe quel système. Les chemins de Windows sont ceux des
  versions publiées, noms de fichiers compris, et un essai les compare aux chemins que vise le
  script de l'installateur (texte lu, aucune désinstallation jouée). Ailleurs, l'application ne choisit jamais le dossier temporaire. Sans dossier personnel
  connu, elle refuse de recevoir sous Linux, et le dit ; sous macOS, elle écrit encore sous le dossier
  courant.
- L'application se construit et passe ses essais sans écran sous Linux (IND-I2-41). Depuis le
  2026-12-26 (IND-I2-45), ses fenêtres y ont été vues dans un écran virtuel (serveur X sans écran
  physique, pilote Vulkan logiciel) : accueil, envoi en plein écran, choix d'un fichier ; et, par une
  construction d'essai rejouant un jeu simulé, texte et lien reçus, copiés (`xclip`, `xsel`) et ouverts
  (`xdg-open` remplacé par un faux programme). Pas encore sur
  un vrai écran ni avec une vraie webcam. Ses manifestes activent, pour cette seule cible, `x11` de
  `winit`, `vulkan` de `wgpu` et `xdg-portal` de `rfd` ; l'arbre de Windows n'en reçoit rien. Vulkan,
  X11, xkbcommon et D-Bus sont chargés à l'exécution : rien à installer pour construire.
- Services du bureau sous Linux (IND-I2-44), jamais vus sur un vrai bureau. L'application n'ouvre elle-même
  aucun socket, même local (T06) : elle lance les outils du système, trouvés dans les dossiers absolus de
  `PATH`, sans interpréteur de commandes. Un outil absent est dit à l'écran.
  - *Lien et dossier* : `xdg-open`, sinon `gio open`, réponse lue pendant 2 s au plus. `xdg-open` est lui-même
    un script du système, qui reçoit l'adresse comme un seul argument.
  - *Écran allumé* : sous GNOME seulement, `gnome-session-inhibit --inhibit idle` tient la commande `cat`,
    reliée à l'application par un tube. L'outil ne lance `cat` qu'une fois la demande acceptée : l'accord n'est
    cru que si `cat` renvoie une ligne. Si l'application s'arrête, même tuée net, le tube se ferme et tout
    s'arrête. Ailleurs (KDE compris), l'application prévient avant d'émettre que l'écran peut s'éteindre.
    L'accord est demandé une première fois, puis aussitôt rendu, quand l'écran Envoyer s'ouvre : savoir s'il
    faut avertir avant de démarrer. La demande se fait hors du fil de l'interface, 2 s au plus, moins que le
    compte à rebours de 3 s. Rien n'est lancé à l'ouverture de l'application (deux essais). En ligne de
    commande (`vorqalux send`), la demande n'est faite qu'au début de l'émission : l'outil absent est dit
    avant, un refus du bureau à ce moment-là, sur la sortie d'erreur.
  - *Presse-papiers* : `wl-copy` (session Wayland), sinon `xclip`, sinon `xsel` ; texte par l'entrée standard,
    puis relu ; « Copié » seulement si le texte entier en revient. `wl-paste` ne relit qu'une fois : sur
    certains bureaux, chacun de ses lancements ouvre un instant une fenêtre. `xclip` et `xsel` relisent au
    besoin plusieurs fois, parce qu'ils peuvent rendre la main avant de tenir le texte. La fenêtre de
    l'application est figée pendant la copie : un instant d'ordinaire, 2 s au plus sur un vrai échec. Aucun de
    ces outils n'est installé d'origine sur Ubuntu : la copie y est alors refusée, avec la raison. Le
    paquet `.deb` les recommande (IND-I2-45).
  - *Demande de fin* (`SIGTERM`, `SIGHUP`, Ctrl+C) : même chemin que la fermeture de la fenêtre, donc
    webcam remise en état ; sortie forcée après 15 s. Vu le 2026-12-26 dans un
    écran virtuel : `SIGTERM` ferme l'application, code 0, à l'accueil comme pendant une émission ; pas
    encore avec une vraie webcam.
- Elle se construit et passe ses essais sans écran sous macOS aussi (IND-I2-46), sur un Mac Intel sous
  10.15 ; première publication : release `macos-v0.3.4` ; la fenêtre s'y est ouverte, aucune émission
  n'y a été vue. `tools/build-macos-app.sh` en fait une application universelle (IND-I2-48) ; sa moitié arm64 n'a jamais été exécutée. Une seule
  fonctionnalité pour cette cible : `metal` de `wgpu`. La construction demande les outils en ligne de
  commande d'Apple avec un SDK 11 au moins (`rfd` lie `UniformTypeIdentifiers`), que `build.rs` lie
  faiblement : sinon l'exécutable ne démarre pas sous 10.15.
- Les essais de rendu hors écran écrivent la carte employée, ou NOT RUN (`apps/desktop/src/gpu.rs`,
  fonction `device` de l'essai) ; `tools/ci.sh` le porte au bilan. Sans carte, ils échouent, sauf si
  `VQ_SANS_CARTE_GRAPHIQUE` est posée. Les essais qui exigent un serveur
  d'affichage sont ignorés hors de Windows et joués par `tools/ci.sh` si `DISPLAY` est posée ; sous
  macOS il les dit NOT RUN, car ils mettraient l'application au premier plan.

## 4. Identités (RECHERCHE_V3 §3.1)

`manifest_id` (plan de reconstruction), `file_sha256` (octets du fichier), `blob_id` (contenu d'un chunk,
indépendant de la position) sont trois identités distinctes. La clé d'un symbole est
`(manifest_id, block_id, ESI)` : ni la voie, ni la tuile, ni la caméra n'y participent.

## 5. Invariants produit à ne jamais violer

Aucun retour vers l'émetteur ; la voie B couvre seule tout l'objet ; aucun fichier publié avant SHA-256
final ; seuls les octets prouvés (Merkle) entrent dans `file.part` comme VERIFIED ; APK sans permission
`INTERNET` ; aucun compteur d'interface factice.
