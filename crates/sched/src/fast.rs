//! Profil rapide FF1 (ADR 0012 D5, lot L4) : carrousel [`FastCarousel`] et producteur d'états
//! [`Ff1StateProducer`].
//!
//! # Carrousel (une voie, sans fragments)
//!
//! Le fichier de `C` chunks est découpé en `G = ⌈C/W⌉` fenêtres de tailles ÉQUILIBRÉES
//! (`⌊C/G⌋` ou `⌈C/G⌉` chunks, jamais un dernier chunk isolé). Un PASSAGE d'une fenêtre sert ses
//! chunks en tourniquet (le bloc de rang `r` du passage va au chunk `base + (r mod W')`, un chunk
//! qui a déjà son quota étant sauté) jusqu'à ce que CHAQUE chunk ait reçu son quota de
//! `Q = m·⌈(K + 2)(1 + ε)/m⌉` symboles (règle D5 comptée en symboles : un bloc « manifeste +
//! données » n'en apporte que `m − 1`, le tourniquet le compense). Les fenêtres se suivent ; après
//! la dernière, un nouveau TOUR recommence à la première avec des réparations NEUVES : au tour `t`,
//! les ESI d'un chunk partent de `t·E` (`E = Q + m`, le dépassement d'un passage étant `< m`), de
//! sorte qu'aucun ESI n'est émis deux fois pour un chunk tant que `t·E` reste dans l'espace des
//! tours (`2²⁴` sans rattrapage, `2²³` avec). Le tour 0 commence par les symboles sources (ESI
//! `0 … K − 1`).
//!
//! Rattrapage `ρ` (D5) : `round(ρ·B)` cases de chaque état (jamais la case 0), régulièrement
//! espacées, servent des réparations fraîches à une fenêtre DÉJÀ PASSÉE, à revisite
//! décroissante : la visite `n` (`n = 0, 1, …`) sert la fenêtre située `2^k` fenêtres avant la
//! fenêtre courante, `k` = nombre de zéros terminaux de `n + 1` (règle « W, 2W, 4W… » : la
//! fenêtre précédente reçoit la moitié des visites, celle d'avant un quart…), un bloc de `m`
//! symboles par chunk et par visite, ESI `2²³ + n·m … 2²³ + n·m + m − 1` (moitié haute de
//! l'espace des ESI, jamais utilisée par les tours). Avec une seule fenêtre, le rattrapage sert
//! la fenêtre courante.
//!
//! Approche de `MAX_ESI` : après `⌊S/E⌋` tours, la suite des ESI des tours reprend à 0, avec
//! `S = 2²⁴` sans rattrapage (ρ = 0, défaut : toute l'étendue des ESI sert aux tours) et
//! `S = 2²³` avec rattrapage (la moitié haute lui est réservée). Elle se répète alors à
//! l'identique : un récepteur arrivé tard en profite, un récepteur présent depuis le début reçoit
//! des doublons (ignorés par `vq-rx`) et ne gagne que les symboles qu'il avait perdus au cycle
//! précédent. De même pour les visites de rattrapage après `⌊2²³/m⌋` visites. Ordre de grandeur
//! (CALCUL, relecture adverse ; « 6 700 tours, des années » était faux) : code 3, `E = 1 140`,
//! `⌊2²⁴/E⌋ = 14 716` tours à ρ = 0 (`7 358` avec rattrapage), soit à 14,946 états/s environ
//! 4,4 jours d'émission continue pour 30 Mio (387 états par tour), 14,7 jours pour 100 Mio et
//! 3,6 h pour 1 Mio (13 états par tour) ; deux fois moins avec rattrapage.
//!
//! Bourrage (type 2) : une fontaine a toujours une réparation neuve à offrir ; il n'y a donc
//! « plus rien d'utile » que lorsque l'émission a un nombre de tours borné
//! ([`FastConfig::max_tours`]) et l'a atteint : chaque état porte alors un bloc 0 « manifeste
//! seul » (type 1, chunk `0xFFFF_FFFF`, cases de données à 0, ignorées par le récepteur) et des
//! blocs de bourrage.
//!
//! L'état du carrousel (tour, fenêtre, quotas de la fenêtre courante, visite de rattrapage) est
//! sérialisable ([`FastCarousel::save_state`]) : un émetteur redémarré reprend sans réémettre les
//! mêmes ESI. Mémoire : `O(W)`, indépendante de `C`.
//!
//! # Session à types mêlés (ADR 0012, révision FF1-H § 1.3 et § 3 ; lot A5)
//!
//! [`FastCarousel::new_mixed`] : de 1 à [`MAX_FAST_TYPES`] types `t` (symboles par bloc `m_t`,
//! blocs par état `B_t`) et la table `T` du programme ([`FastProgram`]) ; le type de l'état de
//! compteur `x` est `T[x mod p]` ([`FastCarousel::next_state_at`]). Une session à UN type passe
//! par [`FastCarousel::new`] et reste identique bit pour bit au carrousel d'avant A5.
//!
//! - **Compteur d'ESI par chunk partagé** par tous les types : un symbole n'est jamais émis deux
//!   fois dans un tour, quel que soit le type de l'état qui le porte.
//! - **Quota** d'un passage compté en symboles, commun à tous les types :
//!   `Q = ⌈(K + 2)(1 + ε)⌉` ; pas des tours `E = Q + m_max` (le dépassement d'un passage reste
//!   `< m_max`).
//! - **Un tourniquet par type** (`cursor_t`) et un tourniquet à part pour les blocs 0 de chaque
//!   type (`cursor1_t`) ; ces curseurs ne sont PAS remis à zéro au changement de passage (ils
//!   continuent modulo la taille de la fenêtre) : la suite des chunks d'un type ne dépend ni de
//!   `p`, ni des autres types, ni de la longueur du passage (anti-résonance), et un récepteur qui
//!   ne lit qu'un type visite tous les chunks au fil des passages.
//! - **Tour initial** tiré du compteur initial : le carrousel part du tour
//!   `compteur initial mod tours_before_wrap` (un émetteur relancé, nouveau compteur tiré au
//!   hasard, apporte des symboles neufs à un récepteur qui reprend son magasin).
//! - **Rattrapage** : cases réparties par type sur `B_t` (même règle qu'à un type), ESI
//!   `2²³ + visite · m_max`, `m_t` symboles.
//! - [`FastCarousel::save_state`] porte un en-tête propre aux sessions mêlées et l'empreinte du
//!   programme (formes des types et table `T`).
//! - **Critère (e) au-delà d'une fenêtre** (lot G0) : un type qui porte la part `s_t` des
//!   symboles ne reçoit, à chaque visite d'une fenêtre, que `s_t·Q` symboles de chaque chunk ;
//!   s'il lui faut plusieurs visites, il attend un tour entier entre deux visites, et son
//!   rapport à la durée idéale tend vers `⌈(K + 2)/(s_t·Q)⌉·s_t·Q/(K + 2)` (jusqu'à 2 quand la
//!   part tombe juste sous 1). Le carrousel est gardé (aucune variante essayée ne tient) ;
//!   [`FastCarousel::criterion_e_prediction`] prédit ce rapport pour l'avertissement de
//!   l'émetteur.

use vq_ff1::geometry::Capacity;
use vq_ff1::packet::{build_payload, payload_len, BlockHeader, BlockKind, SYMBOL_LEN};
use vq_ff1::{Ff1CodeSet, Ff1Format, Ff1Program};
use vq_wire::NO_BLOCK;

use crate::error::{SchedError, TxError};
use crate::session::{TxSession, MAX_ENCODER_CACHE};

/// Fenêtre par défaut (ADR 0012 D5 : W = 64 chunks).
pub const DEFAULT_FAST_WINDOW: u32 = 64;
/// Fenêtre maximale quand le fichier tient en une seule fenêtre (`C ≤ W`) : le cache
/// d'encodeurs de l'émetteur ([`MAX_ENCODER_CACHE`]) en garde un par chunk.
pub const MAX_FAST_WINDOW: u32 = MAX_ENCODER_CACHE as u32;
/// Fenêtre maximale quand le fichier a plusieurs fenêtres : fenêtre courante et fenêtre de
/// rattrapage tiennent ensemble dans le cache d'encodeurs.
pub const MAX_FAST_WINDOW_MULTI: u32 = MAX_FAST_WINDOW / 2;
/// Réserve par défaut (ADR 0012 D5 : défaut provisoire de 10 %).
pub const DEFAULT_EPSILON_PPM: u32 = 100_000;
/// Rattrapage maximal (50 % des cases).
pub const MAX_CATCHUP_PERMILLE: u32 = 500;
/// Début de l'espace des ESI réservé au rattrapage (2²³) ; les tours restent en dessous.
pub const CATCHUP_ESI_BASE: u32 = 1 << 23;

/// Types au plus d'une session mêlée (révision FF1-H § 1.1, `MAX_TYPES`).
pub const MAX_FAST_TYPES: usize = vq_ff1::MAX_TYPES;

const FAST_STATE_MAGIC: [u8; 8] = *b"VQFCST02";
/// En-tête de l'état de reprise d'un carrousel de session mêlée (jamais confondu avec celui
/// d'une session à un type).
const MIXED_STATE_MAGIC: [u8; 8] = *b"VQFCSM01";

/// Forme d'un type de session mêlée vue du carrousel : symboles par bloc `m_t` et blocs par
/// état `B_t` ([`Capacity::symbols_per_block`], [`Capacity::blocks`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TypeShape {
    /// Symboles par bloc `m_t` (2 à 64).
    pub m: u32,
    /// Blocs par état `B_t` (1 à 65 536).
    pub blocks_per_state: u32,
}

/// Programme d'une session mêlée vu du carrousel : formes des types (ordre de déclaration du
/// programme, l'indice d'un type est son rang) et table `T` (résidu du compteur → indice).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct FastProgram {
    /// Formes des types (1 à [`MAX_FAST_TYPES`]).
    pub types: Vec<TypeShape>,
    /// Table `T` de période 16, 32 ou 64 ; chaque type y figure au moins une fois.
    pub slots: Vec<u8>,
}

impl FastProgram {
    /// Contrôle : nombre de types, formes, période, indices de la table, chaque type présent.
    fn validate(&self) -> Result<(), SchedError> {
        let n = self.types.len();
        if n == 0 || n > MAX_FAST_TYPES {
            return Err(SchedError::State(
                "nombre de types du programme hors bornes",
            ));
        }
        if self.types.iter().any(|t| {
            !(2..=64).contains(&t.m) || t.blocks_per_state == 0 || t.blocks_per_state > 65_536
        }) {
            return Err(SchedError::State("m ou blocs par état hors bornes"));
        }
        if !vq_ff1::program::PERIODS
            .iter()
            .any(|&p| p as usize == self.slots.len())
        {
            return Err(SchedError::State(
                "période du programme hors de {16, 32, 64}",
            ));
        }
        let mut seen = [false; MAX_FAST_TYPES];
        for &s in &self.slots {
            match seen.get_mut(usize::from(s)) {
                Some(x) if usize::from(s) < n => *x = true,
                _ => return Err(SchedError::State("table T : indice de type hors bornes")),
            }
        }
        if seen[..n].iter().any(|&x| !x) {
            return Err(SchedError::State("table T : type absent"));
        }
        Ok(())
    }
}

/// Cases de rattrapage d'un état de `blocks` blocs (jamais la case 0) et leur nombre `r`.
fn catchup_positions(blocks: u32, permille: u32) -> (Vec<bool>, usize) {
    let b = blocks as usize;
    let r = ((u64::from(blocks) * u64::from(permille) + 500) / 1000).min(u64::from(blocks) - 1)
        as usize;
    let mut slots = vec![false; b];
    for i in 0..r {
        // Positions régulièrement espacées dans 1..B (la case 0 porte le manifeste).
        let j = 1 + (2 * i + 1) * (b - 1) / (2 * r);
        slots[j.min(b - 1)] = true;
    }
    (slots, r)
}

/// État propre à une session mêlée.
#[derive(Clone, Debug)]
struct Mixed {
    program: FastProgram,
    /// Cases de rattrapage de chaque type.
    catchup: Vec<Vec<bool>>,
    /// Tourniquet des blocs de données de chaque type (jamais remis à zéro).
    cursor: Vec<u32>,
    /// Tourniquet des blocs 0 de chaque type (jamais remis à zéro).
    cursor1: Vec<u32>,
}

/// Réglages du carrousel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FastConfig {
    /// Réserve ε en millionièmes (100 000 = 10 %), au plus 1 000 000.
    pub epsilon_ppm: u32,
    /// Fenêtre W (chunks) : 1 à [`MAX_FAST_WINDOW_MULTI`] si le fichier a plus de W chunks,
    /// jusqu'à [`MAX_FAST_WINDOW`] s'il tient en une fenêtre.
    pub window: u32,
    /// Part ρ des cases de chaque état servant le rattrapage, en millièmes (0, 50, 100 : ADR
    /// 0012 D5), au plus [`MAX_CATCHUP_PERMILLE`].
    pub catchup_permille: u32,
    /// Nombre de tours au plus (`None` : émission sans fin, cas du produit).
    pub max_tours: Option<u32>,
}

impl Default for FastConfig {
    fn default() -> FastConfig {
        FastConfig {
            epsilon_ppm: DEFAULT_EPSILON_PPM,
            window: DEFAULT_FAST_WINDOW,
            catchup_permille: 0,
            max_tours: None,
        }
    }
}

impl FastConfig {
    /// Réglages avec ε donné en fraction (0,10 = 10 %), arrondi au millionième.
    pub fn with_epsilon(epsilon: f64) -> FastConfig {
        FastConfig {
            epsilon_ppm: (epsilon.clamp(0.0, 1.0) * 1e6).round() as u32,
            ..FastConfig::default()
        }
    }

    /// ε en fraction.
    pub fn epsilon(&self) -> f64 {
        f64::from(self.epsilon_ppm) / 1e6
    }
}

/// Paramètres complets d'un carrousel (fichier, code, état FF1, réglages).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FastParams {
    /// Chunks du fichier `C`.
    pub chunk_count: u32,
    /// Symboles sources par chunk `K` (`ManifestV1::symbols_per_block`).
    pub k: u32,
    /// Symboles par bloc `m` (code FF1).
    pub m: u32,
    /// Blocs par état `B` ([`Capacity::blocks`]).
    pub blocks_per_state: u32,
    /// Réglages.
    pub config: FastConfig,
}

/// Groupe de symboles d'un bloc : `count` ESI consécutifs du chunk `chunk`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct SymbolGroup {
    /// Chunk (le `block` de `vq-rx`).
    pub chunk: u32,
    /// ESI du premier symbole.
    pub first_esi: u32,
    /// Nombre de symboles (`m`, ou `m − 1` dans un bloc « manifeste + données »).
    pub count: u32,
    /// Vrai pour une case de rattrapage.
    pub catchup: bool,
}

/// Contenu prévu d'un bloc d'un état.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BlockSpec {
    /// Type 1 : manifeste en case 0 puis `m − 1` symboles ; `None` : manifeste seul (émission
    /// terminée, chunk `0xFFFF_FFFF` sur le fil, cases de données à 0).
    ManifestAndData(Option<SymbolGroup>),
    /// Type 0 : `m` symboles.
    Data(SymbolGroup),
    /// Type 2 : bourrage.
    Padding,
}

impl BlockSpec {
    /// Groupe de symboles porté, s'il y en a un.
    pub fn group(&self) -> Option<&SymbolGroup> {
        match self {
            BlockSpec::ManifestAndData(g) => g.as_ref(),
            BlockSpec::Data(g) => Some(g),
            BlockSpec::Padding => None,
        }
    }
}

/// Fenêtre `g` : (premier chunk, taille).
fn window_bounds(c: u32, g_count: u32, g: u32) -> (u32, u32) {
    let base = c / g_count;
    let extra = c % g_count;
    let size = base + u32::from(g < extra);
    let start = g * base + g.min(extra);
    (start, size)
}

/// Seuil du critère (e) du § 6 bis de la révision FF1-H : un récepteur limité à un type finit
/// en au plus 1,15 fois sa durée idéale.
pub const CRITERION_E_LIMIT: f64 = 1.15;

/// Arrivées des récepteurs de [`FastCarousel::criterion_e_prediction`], en tours (estimés,
/// `C·Q / symboles de données par état`) après l'état de départ : au début de l'émission, puis
/// en cours d'émission.
pub const CRITERION_E_ARRIVALS: [f64; 3] = [0.0, 0.37, 1.71];

/// Comptes (chunk × récepteur) au plus d'une prédiction du critère (e) : 128 Mio.
const MAX_PREDICTION_COUNTS: usize = 64 << 20;

/// Rapport prédit d'un récepteur ([`FastCarousel::criterion_e_prediction`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CriterionERatio {
    /// Pire rapport, sur les arrivées, de la durée de complétion à la durée idéale
    /// `C·(K + 2) / (symboles de données par état du récepteur)` ; MINORANT si `complete` est
    /// faux.
    pub ratio: f64,
    /// Faux si la simulation s'est arrêtée (budget d'états, ou trois fois la durée idéale)
    /// avant que ce récepteur ait fini pour toutes les arrivées.
    pub complete: bool,
}

/// Prédiction du critère (e) pour un carrousel ([`FastCarousel::criterion_e_prediction`]).
#[derive(Clone, Debug, PartialEq)]
pub struct CriterionEPrediction {
    /// Récepteur limité au type `t` (ordre de déclaration du programme ; un seul élément à un
    /// type, égal à `all_types`).
    pub per_type: Vec<CriterionERatio>,
    /// Récepteur de tous les types.
    pub all_types: CriterionERatio,
    /// États simulés.
    pub states_simulated: u64,
}

/// Carrousel du profil rapide (voir la documentation du module).
#[derive(Clone, Debug)]
pub struct FastCarousel {
    p: FastParams,
    quota: u32,
    stride: u32,
    tours_before_wrap: u64,
    visits_before_wrap: u64,
    windows: u32,
    catchup_slots: Vec<bool>,
    // État.
    tour: u64,
    window: u32,
    cursor: u32,
    cursor1: u32,
    sent: Vec<u32>,
    full: u32,
    visit: u64,
    visit_target: u32,
    visit_pos: u32,
    states: u64,
    finished: bool,
    /// Tour de départ des ESI (session mêlée : compteur initial mod `tours_before_wrap` ; 0 à
    /// un type).
    tour_offset: u64,
    mixed: Option<Mixed>,
}

impl FastCarousel {
    /// Carrousel à son état initial (tour 0, fenêtre 0, symboles sources d'abord).
    pub fn new(p: FastParams) -> Result<FastCarousel, SchedError> {
        FastCarousel::build(p, None, 0)
    }

    /// Carrousel d'une session à types mêlés (voir la documentation du module) : fichier de
    /// `chunk_count` chunks de `k` symboles sources, réglages `config`, programme `program`,
    /// compteur initial `initial_counter` (tour de départ). Dans [`Self::params`], `m` et
    /// `blocks_per_state` sont les MAXIMA des types.
    pub fn new_mixed(
        chunk_count: u32,
        k: u32,
        config: FastConfig,
        program: FastProgram,
        initial_counter: u32,
    ) -> Result<FastCarousel, SchedError> {
        program.validate()?;
        let m = program.types.iter().map(|t| t.m).max().unwrap_or(0);
        let b = program
            .types
            .iter()
            .map(|t| t.blocks_per_state)
            .max()
            .unwrap_or(0);
        let p = FastParams {
            chunk_count,
            k,
            m,
            blocks_per_state: b,
            config,
        };
        FastCarousel::build(p, Some(program), initial_counter)
    }

    fn build(
        p: FastParams,
        program: Option<FastProgram>,
        initial_counter: u32,
    ) -> Result<FastCarousel, SchedError> {
        let c = &p.config;
        if p.chunk_count == 0 || p.chunk_count == NO_BLOCK {
            return Err(SchedError::ChunkCount(p.chunk_count));
        }
        if p.k == 0 || p.k > 56_403 {
            return Err(SchedError::SourceSymbols(p.k));
        }
        if !(2..=64).contains(&p.m) || p.blocks_per_state == 0 || p.blocks_per_state > 65_536 {
            return Err(SchedError::State("m ou blocs par état hors bornes"));
        }
        if c.epsilon_ppm > 1_000_000 || c.catchup_permille > MAX_CATCHUP_PERMILLE {
            return Err(SchedError::State("ε ou ρ hors bornes"));
        }
        let max_w = if p.chunk_count > c.window {
            MAX_FAST_WINDOW_MULTI
        } else {
            MAX_FAST_WINDOW
        };
        if c.window == 0 || c.window > max_w {
            return Err(SchedError::Window);
        }
        if c.max_tours == Some(0) {
            return Err(SchedError::State("max_tours nul"));
        }
        // `m` : celui de la session à un type, `m_max` en session mêlée.
        let m = u64::from(p.m);
        let need = (u64::from(p.k) + 2) * (1_000_000 + u64::from(c.epsilon_ppm));
        let quota = if program.is_some() {
            // Session mêlée : quota en symboles, `⌈(K + 2)(1 + ε)⌉` (révision FF1-H § 3).
            need.div_ceil(1_000_000)
        } else {
            need.div_ceil(1_000_000 * m) * m
        };
        let stride = quota + m;
        let half = u64::from(CATCHUP_ESI_BASE);
        if stride > half {
            return Err(SchedError::EsiLimit(stride as u32));
        }
        let windows = p.chunk_count.div_ceil(c.window);
        let (catchup_slots, r) = catchup_positions(p.blocks_per_state, c.catchup_permille);
        let mixed = program.map(|program| {
            let catchup: Vec<Vec<bool>> = program
                .types
                .iter()
                .map(|t| catchup_positions(t.blocks_per_state, c.catchup_permille).0)
                .collect();
            let n = program.types.len();
            Mixed {
                program,
                catchup,
                cursor: vec![0; n],
                cursor1: vec![0; n],
            }
        });
        // Session mêlée : le rattrapage existe si au moins un type a des cases de rattrapage.
        let r = match &mixed {
            Some(mx) => mx.catchup.iter().flatten().filter(|&&x| x).count(),
            None => r,
        };
        // Espace des ESI des tours : tout [0, 2²⁴) sans rattrapage, [0, 2²³) sinon.
        let tour_space = if r == 0 {
            u64::from(vq_ff1::packet::MAX_ESI) + 1
        } else {
            half
        };
        let tours_before_wrap = tour_space / stride;
        let tour_offset = if mixed.is_some() {
            u64::from(initial_counter) % tours_before_wrap
        } else {
            0
        };
        let (_, size0) = window_bounds(p.chunk_count, windows, 0);
        let mut fc = FastCarousel {
            quota: quota as u32,
            stride: stride as u32,
            tours_before_wrap,
            visits_before_wrap: half / m,
            windows,
            catchup_slots,
            tour: 0,
            window: 0,
            cursor: 0,
            cursor1: 0,
            sent: vec![0; size0 as usize],
            full: 0,
            visit: 0,
            visit_target: 0,
            visit_pos: 0,
            states: 0,
            finished: false,
            tour_offset,
            mixed,
            p,
        };
        fc.visit_target = fc.catchup_target(0);
        Ok(fc)
    }

    /// Paramètres.
    pub fn params(&self) -> &FastParams {
        &self.p
    }

    /// Quota d'un passage en symboles : `Q = m·⌈(K + 2)(1 + ε)/m⌉` à un type,
    /// `Q = ⌈(K + 2)(1 + ε)⌉` en session mêlée.
    pub fn quota_symbols(&self) -> u32 {
        self.quota
    }

    /// Blocs par chunk et par passage selon D5, `⌈(K + 2)(1 + ε)/m⌉` ; en session mêlée,
    /// `⌈Q/m_max⌉` (le nombre réel dépend des types des états qui servent le chunk).
    pub fn blocks_per_chunk_pass(&self) -> u32 {
        self.quota.div_ceil(self.p.m)
    }

    /// Nombre de fenêtres `G`.
    pub fn windows(&self) -> u32 {
        self.windows
    }

    /// Premier chunk et taille de la fenêtre `g`.
    pub fn window_bounds(&self, g: u32) -> (u32, u32) {
        window_bounds(self.p.chunk_count, self.windows, g)
    }

    /// Cases de rattrapage d'un état (rangs) ; en session mêlée, celles d'un état de `B_max`
    /// blocs (voir [`Self::catchup_slots_of`]).
    pub fn catchup_slots(&self) -> impl Iterator<Item = usize> + '_ {
        self.catchup_slots
            .iter()
            .enumerate()
            .filter_map(|(j, &c)| c.then_some(j))
    }

    /// Cases de rattrapage d'un état du type `t` (session mêlée ; à un type, `t` est ignoré).
    pub fn catchup_slots_of(&self, t: usize) -> impl Iterator<Item = usize> + '_ {
        let slots = match &self.mixed {
            Some(mx) => mx.catchup.get(t).map_or(&[][..], Vec::as_slice),
            None => &self.catchup_slots[..],
        };
        slots
            .iter()
            .enumerate()
            .filter_map(|(j, &c)| c.then_some(j))
    }

    /// Programme de la session mêlée (`None` à un type).
    pub fn program(&self) -> Option<&FastProgram> {
        self.mixed.as_ref().map(|mx| &mx.program)
    }

    /// Indice du type de l'état de compteur `counter` (`T[counter mod p]` ; 0 à un type).
    pub fn type_at(&self, counter: u32) -> usize {
        match &self.mixed {
            Some(mx) => {
                let slots = &mx.program.slots;
                usize::from(slots[counter as usize % slots.len()])
            }
            None => 0,
        }
    }

    /// Tours achevés depuis le début de l'émission ou depuis l'état restauré (compte total,
    /// avant tout rebouclage des ESI).
    pub fn tour(&self) -> u64 {
        self.tour
    }

    /// Tour de départ des ESI : `compteur initial mod tours_before_wrap` en session mêlée, 0 à
    /// un type. Les ESI du tour `t` partent de `((t + tour_offset) mod tours_before_wrap)·E`.
    pub fn tour_offset(&self) -> u64 {
        self.tour_offset
    }

    /// Pas des tours `E` en symboles : `Q + m`, ou `Q + m_max` en session mêlée.
    pub fn stride(&self) -> u32 {
        self.stride
    }

    /// Fenêtre courante.
    pub fn current_window(&self) -> u32 {
        self.window
    }

    /// États produits depuis le début (ou depuis l'état restauré).
    pub fn states(&self) -> u64 {
        self.states
    }

    /// Vrai quand [`FastConfig::max_tours`] est atteint (bourrage seulement).
    pub fn finished(&self) -> bool {
        self.finished
    }

    /// Tours avant le rebouclage des ESI (`⌊2²⁴/E⌋` sans rattrapage, `⌊2²³/E⌋` avec).
    pub fn tours_before_wrap(&self) -> u64 {
        self.tours_before_wrap
    }

    /// Prédiction du critère (e) du § 6 bis de la révision FF1-H (CALCUL, modèle de comptage de
    /// `fast-logical --receiver count`, 0 % de pertes) : la suite d'états de CE carrousel est
    /// simulée depuis son état présent (copie ; `self` n'avance pas), le premier état portant le
    /// compteur `counter`, pour un récepteur limité à chaque type et un récepteur de tous les
    /// types, arrivés aux instants [`CRITERION_E_ARRIVALS`] ; un chunk est complet à `K + 2`
    /// symboles reçus. Rend le pire rapport à la durée idéale de chaque récepteur. La simulation
    /// s'arrête quand tous ont fini, à trois fois la plus longue durée idéale, ou après
    /// `max_states` états (rapports alors MINORANTS, `complete` faux).
    ///
    /// Raison (lot G0, critère (e) au-delà d'une fenêtre) : avec plusieurs fenêtres, un type qui
    /// porte la part `s_t` des symboles reçoit `x = s_t·Q/(K + 2)` de son besoin à chaque visite
    /// d'une fenêtre ; il lui faut `⌈1/x⌉` visites et le rapport tend vers `⌈1/x⌉·x` (G-A, c2:3 :
    /// x = 0,85, 2 visites, 1,47 à 3 fenêtres, 1,65 à 13), au-delà de 1,15 sauf si `x` est juste
    /// au-dessus de `1/n`. Aucune règle de fin de passage ne le corrige sans dégrader le
    /// récepteur de tous les types ou les bornes de mémoire (rapport du lot A5, § 5 point 5) :
    /// l'émetteur avertit.
    pub fn criterion_e_prediction(&self, counter: u32, max_states: u64) -> CriterionEPrediction {
        let mut fc = self.clone();
        let c = self.p.chunk_count;
        // `K + 2 ≤ 56 405` et un groupe ≤ 64 symboles : les comptes tiennent sur 16 bits.
        let need = (self.p.k + 2) as u16;
        // Symboles de données par état de chaque type, en moyenne sur la période.
        let rates: Vec<f64> = match &self.mixed {
            None => vec![f64::from(self.p.blocks_per_state * self.p.m - 1)],
            Some(mx) => {
                let p = mx.program.slots.len() as f64;
                mx.program
                    .types
                    .iter()
                    .enumerate()
                    .map(|(t, s)| {
                        let k = mx
                            .program
                            .slots
                            .iter()
                            .filter(|&&x| usize::from(x) == t)
                            .count();
                        k as f64 * f64::from(s.blocks_per_state * s.m - 1) / p
                    })
                    .collect()
            }
        };
        let n = rates.len();
        let total: f64 = rates.iter().sum();
        let tour = f64::from(c) * f64::from(self.quota) / total;
        struct Rx {
            kind: Option<usize>,
            arrival: u64,
            ideal: f64,
            got: Vec<u16>,
            complete: u32,
            finish: Option<u64>,
        }
        // Mémoire : 2 octets par chunk et par récepteur ; au-delà de 128 Mio (fichier de plus
        // de 256 Gio environ), rien n'est simulé (rapports nuls, incomplets).
        let receivers = CRITERION_E_ARRIVALS.len() * (n + 1);
        let simulate = (c as usize).saturating_mul(receivers) <= MAX_PREDICTION_COUNTS;
        let mut rxs: Vec<Rx> = Vec::new();
        for a in CRITERION_E_ARRIVALS {
            let arrival = (a * tour) as u64;
            for kind in (0..n).map(Some).chain([None]) {
                let rate = kind.map_or(total, |t| rates[t]);
                rxs.push(Rx {
                    kind,
                    arrival,
                    ideal: f64::from(c) * f64::from(need) / rate,
                    got: if simulate {
                        vec![0; c as usize]
                    } else {
                        Vec::new()
                    },
                    complete: 0,
                    finish: None,
                });
            }
        }
        let limit = rxs
            .iter()
            .map(|r| r.arrival as f64 + 3.0 * r.ideal)
            .fold(0.0f64, f64::max) as u64
            + 64;
        let limit = if simulate { limit.min(max_states) } else { 0 };
        let mut out = Vec::new();
        let mut left = rxs.len();
        let mut s = 0u64;
        while left > 0 && s < limit {
            let t = fc.next_state_at(counter.wrapping_add(s as u32), &mut out);
            for rx in rxs.iter_mut() {
                if rx.finish.is_some() || rx.kind.is_some_and(|k| k != t) || s < rx.arrival {
                    continue;
                }
                for g in out.iter().filter_map(BlockSpec::group) {
                    let got = &mut rx.got[g.chunk as usize];
                    if *got >= need {
                        continue;
                    }
                    *got += g.count as u16;
                    if *got >= need {
                        rx.complete += 1;
                    }
                }
                if rx.complete == c {
                    rx.finish = Some(s);
                    left -= 1;
                }
            }
            s += 1;
        }
        let worst = |kind: Option<usize>| {
            let mut r = CriterionERatio {
                ratio: 0.0,
                complete: true,
            };
            for rx in rxs.iter().filter(|rx| rx.kind == kind) {
                let ratio = match rx.finish {
                    Some(f) => (f - rx.arrival + 1) as f64 / rx.ideal,
                    None => {
                        r.complete = false;
                        s.saturating_sub(rx.arrival) as f64 / rx.ideal
                    }
                };
                r.ratio = r.ratio.max(ratio);
            }
            r
        };
        CriterionEPrediction {
            per_type: (0..n).map(|t| worst(Some(t))).collect(),
            all_types: worst(None),
            states_simulated: s,
        }
    }

    fn catchup_target(&self, visit: u64) -> u32 {
        let g = self.windows;
        // Fenêtres déjà passées : toutes après le premier tour ; au premier tour, seulement celles
        // qui précèdent la fenêtre courante (viser une fenêtre pas encore servie ouvrirait ses
        // chunks bien avant leur passage : jusqu'à C blocs ouverts au lieu de 2W, lot L4).
        let past = if self.tour == 0 { self.window } else { g - 1 };
        if g <= 1 || past == 0 {
            return self.window;
        }
        // Plus grand niveau k tel que 2^k ≤ fenêtres passées : la fenêtre visée est passée.
        let kmax = 31 - past.leading_zeros();
        let k = (visit.wrapping_add(1)).trailing_zeros() % (kmax + 1);
        let dist = 1u32 << k;
        (self.window + g - dist % g) % g
    }

    /// Prochain groupe de la fenêtre courante ; `type1` : bloc 0 d'un état (`m − 1` symboles),
    /// servi par un tourniquet À PART pour que le déficit d'un symbole de ces blocs se répartisse
    /// sur tous les chunks de la fenêtre (sinon, quand `B` est un multiple de la taille de la
    /// fenêtre, le bloc 0 de chaque état tombe toujours sur le même chunk, dont le retard est
    /// rattrapé en fin de passage par des états entiers consacrés à lui seul : un état perdu à ce
    /// moment lui coûte `B` blocs ; trouvé par le rejeu du motif d'A-r1-main2, lot L4). En
    /// session mêlée, les tourniquets sont ceux du type `t` (ignoré à un type).
    fn next_main(&mut self, count: u32, type1: bool, t: usize) -> Option<SymbolGroup> {
        if self.finished {
            return None;
        }
        let (start, size) = window_bounds(self.p.chunk_count, self.windows, self.window);
        loop {
            let cur = match self.mixed.as_mut() {
                None if type1 => &mut self.cursor1,
                None => &mut self.cursor,
                Some(mx) if type1 => &mut mx.cursor1[t],
                Some(mx) => &mut mx.cursor[t],
            };
            let i = *cur % size;
            *cur = cur.wrapping_add(1);
            let s = &mut self.sent[i as usize];
            if *s >= self.quota {
                continue;
            }
            // À un type, `tour_offset` = 0 : `tour mod W`, comme avant A5.
            let w = self.tours_before_wrap;
            let base = ((self.tour % w + self.tour_offset) % w) * u64::from(self.stride);
            let group = SymbolGroup {
                chunk: start + i,
                first_esi: (base + u64::from(*s)) as u32,
                count,
                catchup: false,
            };
            *s += count;
            if *s >= self.quota {
                self.full += 1;
                if self.full == size {
                    self.advance_window();
                }
            }
            return Some(group);
        }
    }

    fn advance_window(&mut self) {
        self.window += 1;
        if self.window == self.windows {
            self.window = 0;
            self.tour += 1;
            if self
                .p
                .config
                .max_tours
                .is_some_and(|t| self.tour >= u64::from(t))
            {
                self.finished = true;
            }
        }
        let (_, size) = window_bounds(self.p.chunk_count, self.windows, self.window);
        self.sent.clear();
        self.sent.resize(size as usize, 0);
        self.full = 0;
        // Session mêlée : les tourniquets par type continuent, modulo la taille de la fenêtre
        // (anti-résonance, révision FF1-H § 3).
        if self.mixed.is_none() {
            self.cursor = 0;
            self.cursor1 = 0;
        }
    }

    /// Prochaine case de rattrapage : `count` symboles (`m`, ou `m_t` en session mêlée) à
    /// partir de l'ESI `2²³ + visite·m` (`m_max` en session mêlée).
    fn next_catchup(&mut self, count: u32) -> Option<SymbolGroup> {
        if self.finished {
            return None;
        }
        let (start, size) = window_bounds(self.p.chunk_count, self.windows, self.visit_target);
        let first = u64::from(CATCHUP_ESI_BASE)
            + (self.visit % self.visits_before_wrap) * u64::from(self.p.m);
        let group = SymbolGroup {
            chunk: start + self.visit_pos,
            first_esi: first as u32,
            count,
            catchup: true,
        };
        self.visit_pos += 1;
        if self.visit_pos >= size {
            self.visit_pos = 0;
            self.visit = self.visit.wrapping_add(1);
            self.visit_target = self.catchup_target(self.visit);
        }
        Some(group)
    }

    /// Contenu des `B` blocs du prochain état, dans `out` (vidé d'abord). En session mêlée,
    /// l'état prend le type `T[rang de l'état mod p]` ; le producteur passe par
    /// [`Self::next_state_at`] avec le compteur du bandeau.
    pub fn next_state_into(&mut self, out: &mut Vec<BlockSpec>) {
        if self.mixed.is_some() {
            self.next_state_at(self.states as u32, out);
            return;
        }
        out.clear();
        let b = self.p.blocks_per_state as usize;
        let m = self.p.m;
        out.push(BlockSpec::ManifestAndData(self.next_main(m - 1, true, 0)));
        for j in 1..b {
            let g = if self.catchup_slots[j] {
                self.next_catchup(m)
            } else {
                self.next_main(m, false, 0)
            };
            out.push(g.map_or(BlockSpec::Padding, BlockSpec::Data));
        }
        self.states += 1;
    }

    /// Contenu du prochain état, de compteur `counter`, dans `out` (vidé d'abord) ; rend
    /// l'indice de son type. Session mêlée : type `T[counter mod p]`, `B_t` blocs de `m_t`
    /// symboles ; à un type : 0 et [`Self::next_state_into`] (le compteur est ignoré).
    pub fn next_state_at(&mut self, counter: u32, out: &mut Vec<BlockSpec>) -> usize {
        let (t, m, b) = match &self.mixed {
            None => {
                self.next_state_into(out);
                return 0;
            }
            Some(mx) => {
                let slots = &mx.program.slots;
                let t = usize::from(slots[counter as usize % slots.len()]);
                let shape = mx.program.types[t];
                (t, shape.m, shape.blocks_per_state as usize)
            }
        };
        out.clear();
        out.push(BlockSpec::ManifestAndData(self.next_main(m - 1, true, t)));
        for j in 1..b {
            let catchup = self
                .mixed
                .as_ref()
                .is_some_and(|mx| mx.catchup[t].get(j).copied().unwrap_or(false));
            let g = if catchup {
                self.next_catchup(m)
            } else {
                self.next_main(m, false, t)
            };
            out.push(g.map_or(BlockSpec::Padding, BlockSpec::Data));
        }
        self.states += 1;
        t
    }

    /// Contenu du prochain état.
    pub fn next_state(&mut self) -> Vec<BlockSpec> {
        let mut v = Vec::with_capacity(self.p.blocks_per_state as usize);
        self.next_state_into(&mut v);
        v
    }

    fn fingerprint(&self, out: &mut Vec<u8>) {
        let p = &self.p;
        for v in [
            p.chunk_count,
            p.k,
            p.m,
            p.blocks_per_state,
            p.config.epsilon_ppm,
            p.config.window,
            p.config.catchup_permille,
            p.config.max_tours.unwrap_or(0),
        ] {
            out.extend_from_slice(&v.to_be_bytes());
        }
        // Session mêlée : le programme (formes des types et table `T`) en fait partie.
        if let Some(mx) = &self.mixed {
            out.extend_from_slice(&(mx.program.types.len() as u32).to_be_bytes());
            for t in &mx.program.types {
                out.extend_from_slice(&t.m.to_be_bytes());
                out.extend_from_slice(&t.blocks_per_state.to_be_bytes());
            }
            out.extend_from_slice(&(mx.program.slots.len() as u32).to_be_bytes());
            out.extend_from_slice(&mx.program.slots);
        }
    }

    fn magic(&self) -> [u8; 8] {
        if self.mixed.is_some() {
            MIXED_STATE_MAGIC
        } else {
            FAST_STATE_MAGIC
        }
    }

    /// État de reprise (en-tête, paramètres, curseurs) : `O(W)` octets. En session mêlée :
    /// en-tête propre, programme dans l'empreinte, tour de départ des ESI et tourniquets par
    /// type.
    pub fn save_state(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(96 + 4 * self.sent.len());
        out.extend_from_slice(&self.magic());
        self.fingerprint(&mut out);
        out.extend_from_slice(&self.tour.to_be_bytes());
        if let Some(mx) = &self.mixed {
            out.extend_from_slice(&self.tour_offset.to_be_bytes());
            out.extend_from_slice(&self.window.to_be_bytes());
            for (c, c1) in mx.cursor.iter().zip(&mx.cursor1) {
                out.extend_from_slice(&c.to_be_bytes());
                out.extend_from_slice(&c1.to_be_bytes());
            }
        } else {
            out.extend_from_slice(&self.window.to_be_bytes());
            out.extend_from_slice(&self.cursor.to_be_bytes());
            out.extend_from_slice(&self.cursor1.to_be_bytes());
        }
        out.extend_from_slice(&self.visit.to_be_bytes());
        out.extend_from_slice(&self.visit_target.to_be_bytes());
        out.extend_from_slice(&self.visit_pos.to_be_bytes());
        out.extend_from_slice(&self.states.to_be_bytes());
        out.push(u8::from(self.finished));
        out.extend_from_slice(&(self.sent.len() as u32).to_be_bytes());
        for s in &self.sent {
            out.extend_from_slice(&s.to_be_bytes());
        }
        out
    }

    /// Reprend à un état produit par [`FastCarousel::save_state`] avec les MÊMES paramètres ;
    /// refuse (sans rien changer) un état illisible, d'autres paramètres (programme compris),
    /// l'état d'une session de l'autre nature (un type ou types mêlés) ou des curseurs hors
    /// bornes.
    pub fn restore_state(&mut self, bytes: &[u8]) -> Result<(), SchedError> {
        let mut fp = Vec::new();
        self.fingerprint(&mut fp);
        let head = 8 + fp.len();
        let magic = self.magic();
        // État de l'autre nature (un type ou types mêlés) : autres paramètres.
        let known =
            bytes.len() >= 8 && (bytes[..8] == FAST_STATE_MAGIC || bytes[..8] == MIXED_STATE_MAGIC);
        if known && bytes[..8] != magic {
            return Err(SchedError::StateMismatch);
        }
        if bytes.len() < head || bytes[..8] != magic {
            return Err(SchedError::State("en-tête d'état du carrousel rapide"));
        }
        if bytes[8..head] != fp[..] {
            return Err(SchedError::StateMismatch);
        }
        let mut r = Reader(&bytes[head..]);
        let tour = r.u64()?;
        let (tour_offset, window, cursor, cursor1, typed) = match &self.mixed {
            Some(mx) => {
                let offset = r.u64()?;
                let window = r.u32()?;
                let mut typed = Vec::with_capacity(mx.cursor.len());
                for _ in 0..mx.cursor.len() {
                    typed.push((r.u32()?, r.u32()?));
                }
                if offset >= self.tours_before_wrap {
                    return Err(SchedError::State("tour de départ hors bornes"));
                }
                (offset, window, 0, 0, typed)
            }
            None => (0, r.u32()?, r.u32()?, r.u32()?, Vec::new()),
        };
        let visit = r.u64()?;
        let visit_target = r.u32()?;
        let visit_pos = r.u32()?;
        let states = r.u64()?;
        let finished = r.u8()? != 0;
        let n = r.u32()?;
        if window >= self.windows || visit_target >= self.windows {
            return Err(SchedError::State("fenêtre hors bornes"));
        }
        let (_, size) = window_bounds(self.p.chunk_count, self.windows, window);
        let (_, tsize) = window_bounds(self.p.chunk_count, self.windows, visit_target);
        if n != size || visit_pos >= tsize {
            return Err(SchedError::State("taille de fenêtre incohérente"));
        }
        let mut sent = Vec::with_capacity(size as usize);
        for _ in 0..n {
            let s = r.u32()?;
            if s >= self.quota + self.p.m {
                return Err(SchedError::State("quota de chunk hors bornes"));
            }
            sent.push(s);
        }
        if !r.0.is_empty() {
            return Err(SchedError::State("octets en trop"));
        }
        let full = sent.iter().filter(|&&s| s >= self.quota).count() as u32;
        if full >= size {
            return Err(SchedError::State("fenêtre déjà servie"));
        }
        self.tour = tour;
        self.tour_offset = tour_offset;
        self.window = window;
        self.cursor = cursor;
        self.cursor1 = cursor1;
        if let Some(mx) = self.mixed.as_mut() {
            for (t, (c, c1)) in typed.into_iter().enumerate() {
                mx.cursor[t] = c;
                mx.cursor1[t] = c1;
            }
        }
        self.visit = visit;
        self.visit_target = visit_target;
        self.visit_pos = visit_pos;
        self.states = states;
        self.finished = finished;
        self.sent = sent;
        self.full = full;
        Ok(())
    }

    #[cfg(test)]
    fn set_tour_for_tests(&mut self, tour: u64) {
        self.tour = tour;
    }

    #[cfg(test)]
    fn set_visit_for_tests(&mut self, visit: u64) {
        self.visit = visit;
    }
}

struct Reader<'a>(&'a [u8]);

impl Reader<'_> {
    fn take<const N: usize>(&mut self) -> Result<[u8; N], SchedError> {
        if self.0.len() < N {
            return Err(SchedError::State("état tronqué"));
        }
        let mut a = [0u8; N];
        a.copy_from_slice(&self.0[..N]);
        self.0 = &self.0[N..];
        Ok(a)
    }
    fn u8(&mut self) -> Result<u8, SchedError> {
        Ok(self.take::<1>()?[0])
    }
    fn u32(&mut self) -> Result<u32, SchedError> {
        Ok(u32::from_be_bytes(self.take()?))
    }
    fn u64(&mut self) -> Result<u64, SchedError> {
        Ok(u64::from_be_bytes(self.take()?))
    }
}

/// État produit : compteur, type et charges des `B_t` blocs, prêtes pour
/// `vq_ff1::Ff1Renderer::render_state(counter, &refs)` (session à un type) ou
/// `Ff1Renderer::render_typed(kind, counter, &refs)` (session mêlée).
#[derive(Debug)]
pub struct ProducedState<'a> {
    /// Compteur d'état (bandeau, graines de brouillage).
    pub counter: u32,
    /// Indice du type de l'état dans le programme (`T[compteur mod p]` ; 0 à un type).
    pub kind: usize,
    /// Format de l'état : écran, module, cellule et code de son type.
    pub format: Ff1Format,
    /// Contenu prévu de chaque bloc.
    pub specs: &'a [BlockSpec],
    /// Charges des blocs (`8 + 256·m_t` octets chacune), dans l'ordre des blocs.
    pub payloads: &'a [Vec<u8>],
}

impl ProducedState<'_> {
    /// Tranches empruntées, au type attendu par `Ff1Renderer::render_state`.
    pub fn payload_refs(&self) -> Vec<&[u8]> {
        self.payloads.iter().map(Vec::as_slice).collect()
    }
}

/// Programme d'une session mêlée côté producteur : formats et capacités par type (ordre de
/// déclaration), validés sur l'écran de l'émission.
#[derive(Debug)]
struct ProducerProgram {
    program: Ff1Program,
    formats: Vec<Ff1Format>,
    capacities: Vec<Capacity>,
}

/// Producteur d'états FF1 : fichier préparé ([`TxSession`]), format FF1 (ou programme de types,
/// [`Ff1StateProducer::with_program`]), réglages du carrousel, compteur initial → pour chaque
/// état, les charges de ses blocs. L'étiquette du manifeste (bandeau, brouillage) est
/// [`Ff1StateProducer::tag`]. Aucune E/S autre que la relecture des records par la session ;
/// aucune allocation par état après le premier (tampons réutilisés, dimensionnés au plus grand
/// type en session mêlée).
pub struct Ff1StateProducer {
    session: TxSession,
    carousel: FastCarousel,
    format: Ff1Format,
    capacity: Capacity,
    counter: u32,
    specs: Vec<BlockSpec>,
    payloads: Vec<Vec<u8>>,
    symbols: Vec<[u8; SYMBOL_LEN]>,
    program: Option<ProducerProgram>,
}

impl std::fmt::Debug for Ff1StateProducer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Ff1StateProducer")
            .field("format", &self.format)
            .field(
                "program",
                &self.program.as_ref().map(|p| p.program.to_string()),
            )
            .field("carousel", &self.carousel.params())
            .field("counter", &self.counter)
            .finish_non_exhaustive()
    }
}

/// Taille du cache d'encodeurs : fenêtre courante + fenêtre de rattrapage (plusieurs
/// fenêtres), une seule sinon.
fn encoder_cache_for(carousel: &FastCarousel) -> usize {
    let (_, w0) = carousel.window_bounds(0);
    let working = if carousel.windows() > 1 {
        2 * w0 as usize + 2
    } else {
        w0 as usize
    };
    working.clamp(1, MAX_ENCODER_CACHE)
}

impl Ff1StateProducer {
    /// Producteur pour la session `session` (fichier préparé, manifeste), le format `format`
    /// (code admis par `codes` : [`Ff1CodeSet::Decided`] pour le produit) et les réglages
    /// `config` ; le premier état porte le compteur `initial_counter` (tiré au hasard par
    /// l'émetteur à chaque démarrage, ADR 0012 D1).
    pub fn new(
        mut session: TxSession,
        format: Ff1Format,
        codes: Ff1CodeSet,
        config: FastConfig,
        initial_counter: u32,
    ) -> Result<Ff1StateProducer, TxError> {
        let capacity = format
            .capacity_in(codes)
            .map_err(|e| TxError::Fast(e.to_string()))?;
        let manifest = session.manifest();
        let params = FastParams {
            chunk_count: manifest.chunk_count,
            k: manifest.symbols_per_block(),
            m: capacity.symbols_per_block as u32,
            blocks_per_state: u32::try_from(capacity.blocks)
                .map_err(|_| TxError::Fast("trop de blocs par état".into()))?,
            config,
        };
        let carousel = FastCarousel::new(params)?;
        session.set_encoder_cache(encoder_cache_for(&carousel))?;
        let plen = payload_len(capacity.symbols_per_block);
        Ok(Ff1StateProducer {
            session,
            carousel,
            format,
            capacity,
            counter: initial_counter,
            specs: Vec::with_capacity(capacity.blocks),
            payloads: vec![vec![0u8; plen]; capacity.blocks],
            symbols: vec![[0u8; SYMBOL_LEN]; capacity.symbols_per_block],
            program: None,
        })
    }

    /// Producteur d'une session au programme `program` (ADR 0012, révision FF1-H § 3) sur
    /// l'écran RÉEL `width × height`, module `module` : chaque type est validé sur cet écran
    /// (refus si l'un n'a aucun bloc) ; le type de l'état de compteur `x` est `T[x mod p]`. Un
    /// programme à UN type est une session FF1 à un type : [`Self::new`] avec son format
    /// (états identiques octet pour octet).
    pub fn with_program(
        mut session: TxSession,
        program: &Ff1Program,
        width: u16,
        height: u16,
        module: u8,
        config: FastConfig,
        initial_counter: u32,
    ) -> Result<Ff1StateProducer, TxError> {
        let capacities = program
            .capacities(width, height, module)
            .map_err(|e| TxError::Fast(e.to_string()))?;
        let formats = program.formats(width, height, module);
        if !program.is_mixed() {
            return Ff1StateProducer::new(
                session,
                formats[0],
                program.code_set(),
                config,
                initial_counter,
            );
        }
        let types = capacities
            .iter()
            .map(|c| {
                Ok(TypeShape {
                    m: c.symbols_per_block as u32,
                    blocks_per_state: u32::try_from(c.blocks)
                        .map_err(|_| TxError::Fast("trop de blocs par état".into()))?,
                })
            })
            .collect::<Result<Vec<_>, TxError>>()?;
        let manifest = session.manifest();
        let carousel = FastCarousel::new_mixed(
            manifest.chunk_count,
            manifest.symbols_per_block(),
            config,
            FastProgram {
                types,
                slots: program.slots().to_vec(),
            },
            initial_counter,
        )?;
        session.set_encoder_cache(encoder_cache_for(&carousel))?;
        let m_max = capacities
            .iter()
            .map(|c| c.symbols_per_block)
            .max()
            .unwrap_or(1);
        let b_max = capacities.iter().map(|c| c.blocks).max().unwrap_or(1);
        let plen_max = payload_len(m_max);
        Ok(Ff1StateProducer {
            session,
            carousel,
            format: formats[0],
            capacity: capacities[0],
            counter: initial_counter,
            specs: Vec::with_capacity(b_max),
            // Tampons au plus grand type ; chaque état les ramène à `8 + 256·m_t` octets
            // (sans réallocation).
            payloads: (0..b_max).map(|_| Vec::with_capacity(plen_max)).collect(),
            symbols: vec![[0u8; SYMBOL_LEN]; m_max],
            program: Some(ProducerProgram {
                program: program.clone(),
                formats,
                capacities,
            }),
        })
    }

    /// Étiquette du manifeste (bandeau et graines de brouillage).
    pub fn tag(&self) -> [u8; 8] {
        self.session.manifest().tag()
    }

    /// Format FF1 (session mêlée : celui du premier type déclaré).
    pub fn format(&self) -> Ff1Format {
        self.format
    }

    /// Tailles d'un état (session mêlée : celles du premier type déclaré).
    pub fn capacity(&self) -> &Capacity {
        &self.capacity
    }

    /// Programme de la session mêlée (`None` pour une session à un type).
    pub fn program(&self) -> Option<&Ff1Program> {
        self.program.as_ref().map(|p| &p.program)
    }

    /// Drapeaux du bandeau : `FLAG_MIXED` et la période en session mêlée, 0 à un type.
    pub fn flags(&self) -> u8 {
        self.program.as_ref().map_or(0, |p| p.program.flags())
    }

    /// Nombre de types (1 à un type).
    pub fn type_count(&self) -> usize {
        self.program.as_ref().map_or(1, |p| p.formats.len())
    }

    /// Format du type `t` (ordre de déclaration du programme ; à un type, `t = 0`).
    pub fn format_of(&self, t: usize) -> Option<Ff1Format> {
        match &self.program {
            Some(p) => p.formats.get(t).copied(),
            None => (t == 0).then_some(self.format),
        }
    }

    /// Tailles d'un état du type `t`.
    pub fn capacity_of(&self, t: usize) -> Option<&Capacity> {
        match &self.program {
            Some(p) => p.capacities.get(t),
            None => (t == 0).then_some(&self.capacity),
        }
    }

    /// Carrousel.
    pub fn carousel(&self) -> &FastCarousel {
        &self.carousel
    }

    /// Session d'émission (manifeste, statistiques).
    pub fn session(&self) -> &TxSession {
        &self.session
    }

    /// Compteur du prochain état.
    pub fn next_counter(&self) -> u32 {
        self.counter
    }

    /// Prochain état : compteur, type, contenu prévu et charges des blocs. Après une erreur de
    /// la session (fichier modifié, E/S), la session reste arrêtée ([`TxError::Halted`]).
    pub fn next_state(&mut self) -> Result<ProducedState<'_>, TxError> {
        let counter = self.counter;
        let kind = self.carousel.next_state_at(counter, &mut self.specs);
        let (m, format) = match &self.program {
            None => (self.capacity.symbols_per_block, self.format),
            Some(p) => {
                let cap = p.capacities[kind];
                let plen = payload_len(cap.symbols_per_block);
                for out in &mut self.payloads[..cap.blocks] {
                    out.resize(plen, 0);
                }
                (cap.symbols_per_block, p.formats[kind])
            }
        };
        let blocks = self.specs.len();
        let manifest = *self.session.manifest_bytes();
        for (spec, out) in self.specs.iter().zip(self.payloads.iter_mut()) {
            let (header, mf, n) = match spec {
                BlockSpec::ManifestAndData(Some(g)) => (
                    BlockHeader {
                        kind: BlockKind::ManifestAndData,
                        first_esi: g.first_esi,
                        chunk: g.chunk,
                    },
                    Some(&manifest),
                    m - 1,
                ),
                BlockSpec::ManifestAndData(None) => {
                    // Manifeste seul : chunk réservé, cases de données à 0.
                    let h = BlockHeader {
                        kind: BlockKind::ManifestAndData,
                        first_esi: 0,
                        chunk: NO_BLOCK,
                    };
                    self.symbols[..m - 1].fill([0u8; SYMBOL_LEN]);
                    build_payload(&h, Some(&manifest), &self.symbols[..m - 1], m, out)
                        .map_err(|e| TxError::Fast(e.to_string()))?;
                    continue;
                }
                BlockSpec::Data(g) => (
                    BlockHeader {
                        kind: BlockKind::Data,
                        first_esi: g.first_esi,
                        chunk: g.chunk,
                    },
                    None,
                    m,
                ),
                BlockSpec::Padding => {
                    out.fill(0);
                    out[0] = BlockKind::Padding.byte();
                    continue;
                }
            };
            self.session
                .symbols_into(header.chunk, header.first_esi, &mut self.symbols[..n])?;
            build_payload(&header, mf, &self.symbols[..n], m, out)
                .map_err(|e| TxError::Fast(e.to_string()))?;
        }
        self.counter = self.counter.wrapping_add(1);
        Ok(ProducedState {
            counter,
            kind,
            format,
            specs: &self.specs,
            payloads: &self.payloads[..blocks],
        })
    }

    /// État de reprise du carrousel (le compteur d'état n'en fait pas partie : un émetteur
    /// redémarré en tire un nouveau au hasard, ADR 0012 D1).
    pub fn save_state(&self) -> Vec<u8> {
        self.carousel.save_state()
    }

    /// Reprend le carrousel à un état de [`Ff1StateProducer::save_state`] (mêmes fichier,
    /// format ou programme, et réglages) ; le prochain état portera le compteur `counter`.
    pub fn restore_state(&mut self, bytes: &[u8], counter: u32) -> Result<(), TxError> {
        self.carousel.restore_state(bytes)?;
        self.counter = counter;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{HashMap, HashSet};

    fn params(c: u32, k: u32, m: u32, b: u32, eps: u32, w: u32, rho: u32) -> FastParams {
        FastParams {
            chunk_count: c,
            k,
            m,
            blocks_per_state: b,
            config: FastConfig {
                epsilon_ppm: eps,
                window: w,
                catchup_permille: rho,
                max_tours: None,
            },
        }
    }

    /// Règle D5 : ⌈(K + 2)(1 + ε)/m⌉ blocs par chunk et par passage ; fenêtres équilibrées.
    #[test]
    fn quota_and_windows_follow_d5() {
        let fc = FastCarousel::new(params(400, 1026, 3, 58, 100_000, 64, 0)).unwrap();
        assert_eq!(fc.blocks_per_chunk_pass(), 377); // ⌈1 028 × 1,1 / 3⌉ (ADR : 377)
        assert_eq!(fc.quota_symbols(), 1131);
        assert_eq!(fc.windows(), 7);
        let sizes: Vec<u32> = (0..7).map(|g| fc.window_bounds(g).1).collect();
        assert_eq!(sizes.iter().sum::<u32>(), 400);
        assert!(sizes.iter().all(|&s| s == 57 || s == 58), "{sizes:?}");
        let fc = FastCarousel::new(params(120, 1025, 6, 59, 100_000, 64, 0)).unwrap();
        assert_eq!(fc.windows(), 2);
        assert_eq!(
            (fc.window_bounds(0), fc.window_bounds(1)),
            ((0, 60), (60, 60))
        );
        assert_eq!(fc.blocks_per_chunk_pass(), 189); // ⌈1 027 × 1,1 / 6⌉ = ⌈188,3⌉
                                                     // Fenêtre trop large pour un fichier à plusieurs fenêtres ; admise s'il tient en une.
        assert!(FastCarousel::new(params(200, 1026, 4, 66, 0, 65, 0)).is_err());
        assert!(FastCarousel::new(params(120, 1025, 4, 66, 0, 128, 0)).is_ok());
        assert!(FastCarousel::new(params(129, 1025, 4, 66, 0, 128, 0)).is_err());
        assert!(FastCarousel::new(params(10, 1025, 1, 66, 0, 64, 0)).is_err());
        assert!(FastCarousel::new(params(10, 1025, 4, 66, 1_000_001, 64, 0)).is_err());
        assert!(FastCarousel::new(params(10, 1025, 4, 66, 0, 64, 501)).is_err());
    }

    /// Un tour complet : chaque chunk reçoit au moins Q symboles distincts par passage, jamais
    /// deux fois le même ESI, sources d'abord ; bloc 0 de chaque état de type 1.
    #[test]
    fn one_tour_serves_every_chunk_its_quota_with_distinct_esis() {
        for (c, m, b, rho) in [
            (5u32, 4u32, 66u32, 0u32),
            (130, 3, 58, 0),
            (130, 6, 59, 100),
        ] {
            let mut fc = FastCarousel::new(params(c, 1025, m, b, 100_000, 64, rho)).unwrap();
            let q = fc.quota_symbols();
            let mut seen: HashMap<u32, HashSet<u32>> = HashMap::new();
            let mut main: HashMap<u32, u32> = HashMap::new();
            let mut states = 0;
            while fc.tour() == 0 {
                let st = fc.next_state();
                states += 1;
                assert_eq!(st.len(), b as usize);
                assert!(matches!(st[0], BlockSpec::ManifestAndData(Some(g)) if g.count == m - 1));
                for (j, s) in st.iter().enumerate() {
                    let g = s.group().copied().expect("aucun bourrage en régime normal");
                    assert!(g.chunk < c);
                    assert_eq!(g.catchup, fc.catchup_slots[j]);
                    for e in g.first_esi..g.first_esi + g.count {
                        assert!(seen.entry(g.chunk).or_default().insert(e), "ESI répété");
                    }
                    // Le dernier état du tour 0 déborde sur le tour 1 (ESI ≥ E) : non compté.
                    if !g.catchup && g.first_esi < fc.stride {
                        *main.entry(g.chunk).or_default() += g.count;
                        assert!(g.first_esi < CATCHUP_ESI_BASE);
                    } else if g.catchup {
                        assert!(g.first_esi >= CATCHUP_ESI_BASE);
                    }
                }
                assert!(states < 1_000_000);
            }
            for chunk in 0..c {
                let got = main[&chunk];
                assert!(got >= q && got < q + m, "chunk {chunk} : {got} / {q}");
                // Sources (ESI < K) toutes émises au premier tour (un bloc de type 1 prend
                // m − 1 ESI consécutifs : aucun n'est sauté).
                let src = seen[&chunk].iter().filter(|&&e| e < 1025).count();
                assert_eq!(src, 1025);
            }
        }
    }

    /// Tours suivants : réparations neuves (ESI disjoints du tour précédent) ; rebouclage défini
    /// à l'approche de 2²³ (tours) et de 2²⁴ (rattrapage).
    #[test]
    fn later_tours_use_fresh_esis_and_wrap_near_the_esi_limit() {
        let mut fc = FastCarousel::new(params(3, 1025, 4, 66, 50_000, 64, 100)).unwrap();
        let mut tour_esis: Vec<HashSet<(u32, u32)>> = vec![HashSet::new(); 3];
        while fc.tour() < 3 {
            let t = fc.tour() as usize;
            for s in fc.next_state() {
                if let Some(g) = s.group().filter(|g| !g.catchup) {
                    for e in g.first_esi..g.first_esi + g.count {
                        tour_esis[t].insert((g.chunk, e));
                    }
                }
            }
        }
        assert!(tour_esis[0].is_disjoint(&tour_esis[1]));
        assert!(tour_esis[1].is_disjoint(&tour_esis[2]));
        // Dernier tour avant rebouclage : ESI < 2²³, puis retour exact au tour 0.
        let wrap = fc.tours_before_wrap();
        assert!(wrap > 1000);
        fc.set_tour_for_tests(wrap - 1);
        let st = fc.next_state();
        let g = st[1].group().unwrap();
        assert_eq!(g.first_esi / fc.stride, (wrap - 1) as u32);
        let mut last = 0;
        while fc.tour() < wrap {
            for s in fc.next_state() {
                if let Some(g) = s.group().filter(|g| !g.catchup) {
                    last = last.max(g.first_esi + g.count - 1);
                }
            }
        }
        assert!(last < CATCHUP_ESI_BASE, "{last:#x}");
        let st = fc.next_state();
        let g = st[0].group().unwrap();
        assert!(
            g.first_esi < fc.stride,
            "rebouclage au tour 0 : {}",
            g.first_esi
        );
        // Rattrapage : dernière visite avant 2²⁴, puis retour à 2²³.
        let vmax = fc.visits_before_wrap;
        fc.set_visit_for_tests(vmax - 1);
        let mut top = 0;
        let mut wrapped = false;
        for _ in 0..50 {
            for s in fc.next_state() {
                if let Some(g) = s.group().filter(|g| g.catchup) {
                    assert!(u64::from(g.first_esi) + u64::from(g.count) - 1 <= 0xFF_FFFF);
                    top = top.max(g.first_esi);
                    wrapped |= g.first_esi == CATCHUP_ESI_BASE;
                }
            }
        }
        assert!(top > 0xFF_FF00 && wrapped, "{top:#x}");
    }

    /// Sans rattrapage (ρ = 0, défaut du produit), les tours occupent tout l'espace des ESI : le
    /// rebouclage a lieu après `⌊2²⁴/E⌋` tours (deux fois plus tard qu'avec rattrapage), le
    /// dernier tour reste ≤ 2²⁴ − 1, puis la suite reprend au tour 0 (relecture adverse).
    #[test]
    fn without_catchup_tours_use_the_whole_esi_space() {
        let mut fc = FastCarousel::new(params(120, 1024, 6, 59, 100_000, 128, 0)).unwrap();
        assert_eq!(fc.stride, 1140);
        assert_eq!(fc.tours_before_wrap(), (1u64 << 24) / 1140);
        let with = FastCarousel::new(params(120, 1024, 6, 59, 100_000, 64, 50)).unwrap();
        assert_eq!(with.tours_before_wrap(), (1u64 << 23) / 1140);
        let wrap = fc.tours_before_wrap();
        fc.set_tour_for_tests(wrap - 1);
        let mut last = 0u32;
        while fc.tour() < wrap {
            for s in fc.next_state() {
                if let Some(g) = s.group() {
                    assert!(!g.catchup);
                    last = last.max(g.first_esi + g.count - 1);
                }
            }
        }
        assert!(last > CATCHUP_ESI_BASE && last <= 0xFF_FFFF, "{last:#x}");
        let st = fc.next_state();
        let g = st[1].group().unwrap();
        assert!(g.first_esi < fc.stride, "rebouclage : {}", g.first_esi);
    }

    /// Revisite décroissante : la fenêtre précédente reçoit la moitié des visites, celle d'avant
    /// le quart, etc. ; jamais la fenêtre courante quand il y en a plusieurs.
    #[test]
    fn catchup_revisits_past_windows_with_decreasing_frequency() {
        let mut fc = FastCarousel::new(params(64 * 9, 1025, 4, 66, 100_000, 64, 100)).unwrap();
        assert_eq!(fc.windows(), 9);
        // Premier tour, fenêtre 0 : aucune fenêtre passée, le rattrapage sert la fenêtre courante ;
        // fenêtre 2 : seulement les fenêtres 1 et 0.
        assert_eq!(fc.catchup_target(0), 0);
        fc.window = 2;
        assert!((0..64).all(|v| fc.catchup_target(v) < 2));
        fc.window = 0;
        fc.set_tour_for_tests(1);
        let mut dist = HashMap::new();
        for v in 0..1024u64 {
            let t = fc.catchup_target(v);
            let d = (fc.window + 9 - t) % 9;
            assert_ne!(d, 0);
            *dist.entry(d).or_insert(0) += 1;
        }
        assert_eq!(dist[&1], 512 + 32 + 2); // k = 0, puis k = 4 ≡ 0 (mod 4), k = 8…
        assert_eq!(dist[&2], 256 + 16 + 1);
        assert!(dist[&4] > dist[&8] && dist[&8] > 0);
        let n = fc.catchup_slots().count();
        assert_eq!(n, 7); // round(0,1 × 66)
        assert!(fc.catchup_slots().all(|j| j > 0));
    }

    /// Sauvegarde et reprise : la suite des états est la même ; états hostiles refusés.
    #[test]
    fn save_and_restore_reproduce_the_sequence() {
        let p = params(150, 1026, 5, 60, 80_000, 64, 50);
        let mut a = FastCarousel::new(p).unwrap();
        for _ in 0..777 {
            a.next_state();
        }
        let saved = a.save_state();
        let want: Vec<Vec<BlockSpec>> = (0..300).map(|_| a.next_state()).collect();
        let mut b = FastCarousel::new(p).unwrap();
        b.restore_state(&saved).unwrap();
        let got: Vec<Vec<BlockSpec>> = (0..300).map(|_| b.next_state()).collect();
        assert_eq!(want, got);
        // Autres paramètres, troncature, octets en trop, curseurs hors bornes.
        let mut other = FastCarousel::new(params(150, 1026, 5, 60, 90_000, 64, 50)).unwrap();
        assert_eq!(other.restore_state(&saved), Err(SchedError::StateMismatch));
        let mut c = FastCarousel::new(p).unwrap();
        let before = c.save_state();
        for cut in [0, 7, 20, saved.len() - 1] {
            assert!(c.restore_state(&saved[..cut]).is_err());
        }
        let mut longer = saved.clone();
        longer.push(0);
        assert!(c.restore_state(&longer).is_err());
        let mut bad = saved.clone();
        let w = 8 + 32 + 8; // fenêtre courante
        bad[w..w + 4].copy_from_slice(&99u32.to_be_bytes());
        assert!(c.restore_state(&bad).is_err());
        let mut bad = saved.clone();
        let last = bad.len() - 4;
        bad[last..].copy_from_slice(&u32::MAX.to_be_bytes());
        assert!(c.restore_state(&bad).is_err());
        assert_eq!(c.save_state(), before, "un refus ne change rien");
    }

    /// `B` multiple de la taille de fenêtre (code 2 : 60 blocs, fenêtre de 60 chunks) : les blocs
    /// de type 1 se répartissent sur tous les chunks, et aucun état ne sert un seul chunk en fin
    /// de passage (défaut trouvé par le rejeu du motif d'A-r1-main2).
    #[test]
    fn type1_blocks_are_spread_when_b_is_a_multiple_of_the_window() {
        let mut fc = FastCarousel::new(params(120, 1025, 5, 60, 100_000, 64, 0)).unwrap();
        assert_eq!(fc.window_bounds(0), (0, 60));
        let mut t1 = vec![0u32; 60];
        let mut worst = 0usize;
        while fc.current_window() == 0 && fc.tour() == 0 {
            let st = fc.next_state();
            if let BlockSpec::ManifestAndData(Some(g)) = st[0] {
                if g.chunk < 60 && g.first_esi < fc.stride {
                    t1[g.chunk as usize] += 1;
                }
            }
            let mut per: HashMap<u32, usize> = HashMap::new();
            for g in st.iter().filter_map(|s| s.group()) {
                if g.chunk < 60 {
                    *per.entry(g.chunk).or_default() += 1;
                }
            }
            worst = worst.max(per.values().copied().max().unwrap_or(0));
        }
        let (lo, hi) = (t1.iter().min().unwrap(), t1.iter().max().unwrap());
        assert!(hi - lo <= 1, "{t1:?}");
        assert!(worst <= 2, "un état sert {worst} blocs au même chunk");
    }

    /// Empreinte SHA-256 d'une suite d'états du carrousel (contenu de chaque bloc) et de ses
    /// états de reprise.
    fn carousel_digest(p: FastParams, states: usize, wrap_probe: bool) -> String {
        use sha2::{Digest, Sha256};
        let mut h = Sha256::new();
        let mut fc = FastCarousel::new(p).unwrap();
        let put = |h: &mut Sha256, st: &[BlockSpec]| {
            for s in st {
                let (kind, g) = match s {
                    BlockSpec::ManifestAndData(g) => (1u8, *g),
                    BlockSpec::Data(g) => (0, Some(*g)),
                    BlockSpec::Padding => (2, None),
                };
                h.update([kind]);
                if let Some(g) = g {
                    h.update(g.chunk.to_be_bytes());
                    h.update(g.first_esi.to_be_bytes());
                    h.update(g.count.to_be_bytes());
                    h.update([u8::from(g.catchup)]);
                }
            }
        };
        for i in 0..states {
            let st = fc.next_state();
            put(&mut h, &st);
            if i % 97 == 0 {
                h.update(fc.save_state());
            }
        }
        if wrap_probe {
            let wrap = fc.tours_before_wrap();
            fc.set_tour_for_tests(wrap - 1);
            for _ in 0..states {
                let st = fc.next_state();
                put(&mut h, &st);
            }
            h.update(fc.save_state());
        }
        h.finalize()
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>()
    }

    /// Fichier d'essai déterministe de `len` octets (dossier temporaire propre au test). Les
    /// essais du producteur qui ouvrent un fichier exigent la feature `fs` (MIG-9e : tests
    /// internes compilables sans features).
    #[cfg(feature = "fs")]
    fn test_file(name: &str, len: usize) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("vq-sched-fast-{}-{name}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("f.bin");
        let mut x = 0x9E37_79B9u32;
        let data: Vec<u8> = (0..len)
            .map(|_| {
                x ^= x << 13;
                x ^= x >> 17;
                x ^= x << 5;
                x as u8
            })
            .collect();
        std::fs::write(&path, data).unwrap();
        path
    }

    /// Empreinte des charges produites par [`Ff1StateProducer`] (session à un type).
    #[cfg(feature = "fs")]
    fn producer_digest(format: Ff1Format, config: FastConfig, c0: u32, states: usize) -> String {
        use sha2::{Digest, Sha256};
        let path = test_file(&format!("prod{}{}", format.code, config.window), 700_000);
        let session = TxSession::open_default(&path).unwrap();
        let mut p =
            Ff1StateProducer::new(session, format, Ff1CodeSet::Decided, config, c0).unwrap();
        let mut h = Sha256::new();
        for _ in 0..states {
            let st = p.next_state().unwrap();
            h.update(st.counter.to_be_bytes());
            h.update((st.payloads.len() as u32).to_be_bytes());
            for pl in st.payloads {
                h.update(pl);
            }
        }
        h.update(p.save_state());
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
        h.finalize()
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>()
    }

    /// Révision FF1-H (lot A5) : une session à UN type produit exactement les mêmes états,
    /// charges et états de reprise qu'avant le carrousel à N types. Empreintes relevées sur le
    /// code d'avant A5 (même fonction d'empreinte), figées ici.
    #[test]
    fn single_type_sessions_are_bit_identical_to_before_a5() {
        let cases: [(FastParams, usize, bool, &str); 5] = [
            (
                params(5, 1025, 4, 66, 100_000, 64, 0),
                400,
                true,
                "a18e8a447a22f77ceb01c6f9c8d37c22e83b078f52f2fd7b69ab17a585bdeba3",
            ),
            (
                params(130, 1025, 3, 58, 100_000, 64, 100),
                900,
                true,
                "29963633216b250230fb7bc7440567ad2110695b2174d5bb2c5118e902c5a028",
            ),
            (
                params(120, 1025, 5, 60, 100_000, 64, 0),
                700,
                false,
                "009de291255e61b3b4e425d2602146f9759c3626c7ade833c958618c7dacb269",
            ),
            (
                params(64 * 9, 1025, 4, 66, 80_000, 64, 50),
                1200,
                true,
                "3804b393019d6ffe4aed6948d11c4144a7437b540855cc9b9b316abe0fa95aaf",
            ),
            (
                FastParams {
                    config: FastConfig {
                        max_tours: Some(1),
                        ..params(3, 1025, 6, 59, 0, 64, 100).config
                    },
                    ..params(3, 1025, 6, 59, 0, 64, 100)
                },
                300,
                false,
                "e709081a6eff1607d5188abcbb93cfb668537946abd12ce5e1459ef1d89f5a25",
            ),
        ];
        for (i, (p, n, wrap, want)) in cases.into_iter().enumerate() {
            assert_eq!(carousel_digest(p, n, wrap), want, "cas {}", i + 1);
        }
        // Producteur sur un fichier : feature `fs`.
        #[cfg(feature = "fs")]
        let f = Ff1Format {
            width: 1280,
            height: 800,
            module: 8,
            cell_px: 2,
            code: 1,
        };
        #[cfg(feature = "fs")]
        assert_eq!(
            producer_digest(f, FastConfig::default(), u32::MAX - 3, 60),
            "72e4aa4edbfb3bdde20d9ff5fc6b94c8f03801d68a5717bee4c877e36e963e6c"
        );
        #[cfg(feature = "fs")]
        let f3 = Ff1Format { code: 3, ..f };
        #[cfg(feature = "fs")]
        let cfg = FastConfig {
            window: 1,
            catchup_permille: 100,
            ..FastConfig::default()
        };
        #[cfg(feature = "fs")]
        assert_eq!(
            producer_digest(f3, cfg, 77, 60),
            "ee67b44cdf9e3d1c75e245e04b3d12c1c8d817ec7eb83d65d584abeac6269ec1"
        );
    }

    /// Émission bornée : après `max_tours`, bloc 0 « manifeste seul » et bourrage.
    #[test]
    fn bounded_emission_ends_with_manifest_and_padding() {
        let mut p = params(2, 1025, 4, 66, 0, 64, 100);
        p.config.max_tours = Some(1);
        let mut fc = FastCarousel::new(p).unwrap();
        let mut n = 0;
        while !fc.finished() {
            fc.next_state();
            n += 1;
            assert!(n < 1000);
        }
        let st = fc.next_state();
        assert_eq!(st[0], BlockSpec::ManifestAndData(None));
        assert!(st[1..].iter().all(|s| *s == BlockSpec::Padding));
    }

    // --- Sessions à types mêlés (révision FF1-H § 1.3 et § 3, lot A5). ---

    /// G-A et G-C du registre (ADR 0013, révision après C0), P-C (5 types, cellule de 12 px).
    const G_A: &str = "c2:3x10,c2:0x6";
    const G_C: &str = "c2:3x4,c2:2x3,c4:3x4,c8:0x5";
    const P_C: &str = "c2:3x10,c3:3x3,c4:3x1,c8:3x1,c12:3x1";

    /// Programme du carrousel : table `T` de la règle de disposition (`Ff1Program`) et formes
    /// `(m_t, B_t)` données (réduites pour la durée des tests, `m_t` celui du code).
    fn fast_program(text: &str, shapes: &[(u32, u32)]) -> FastProgram {
        let p = Ff1Program::parse(text, Ff1CodeSet::Decided).unwrap();
        assert_eq!(p.len(), shapes.len());
        FastProgram {
            types: shapes
                .iter()
                .map(|&(m, b)| TypeShape {
                    m,
                    blocks_per_state: b,
                })
                .collect(),
            slots: p.slots().to_vec(),
        }
    }

    fn cfg(eps: u32, w: u32, rho: u32) -> FastConfig {
        FastConfig {
            epsilon_ppm: eps,
            window: w,
            catchup_permille: rho,
            max_tours: None,
        }
    }

    /// Programmes d'essai : (texte, formes, nom).
    fn programs() -> Vec<(FastProgram, &'static str)> {
        vec![
            (fast_program(G_A, &[(6, 12), (3, 10)]), "G-A"),
            (
                fast_program(G_C, &[(6, 14), (5, 11), (6, 5), (3, 2)]),
                "G-C",
            ),
            (
                fast_program(P_C, &[(6, 16), (6, 7), (6, 4), (6, 2), (6, 1)]),
                "P-C",
            ),
        ]
    }

    /// Aucun ESI répété pour N types et des `m` différents : sur trois tours (plusieurs
    /// fenêtres, avec et sans rattrapage), chaque couple (chunk, ESI) n'est émis qu'une fois ;
    /// chaque état a le type `T[compteur mod p]`, `B_t` blocs, des groupes de `m_t` symboles
    /// (`m_t − 1` au bloc 0) ; les cases de rattrapage portent `m_t` symboles au-delà de 2²³.
    #[test]
    fn mixed_tours_never_repeat_an_esi() {
        for (prog, name) in programs() {
            for (c, w, rho) in [(1u32, 64u32, 0u32), (5, 64, 0), (33, 16, 0), (40, 16, 100)] {
                let c0 = 0xFFFF_FFF0u32;
                let mut fc =
                    FastCarousel::new_mixed(c, 40, cfg(100_000, w, rho), prog.clone(), c0).unwrap();
                let mut seen: HashSet<(u32, u32)> = HashSet::new();
                let mut out = Vec::new();
                let mut counter = c0;
                let mut catchups = 0usize;
                while fc.tour() < 3 {
                    let t = fc.next_state_at(counter, &mut out);
                    assert_eq!(
                        t,
                        usize::from(prog.slots[counter as usize % prog.slots.len()])
                    );
                    let shape = prog.types[t];
                    assert_eq!(out.len(), shape.blocks_per_state as usize, "{name}");
                    let slots: HashSet<usize> = fc.catchup_slots_of(t).collect();
                    for (j, s) in out.iter().enumerate() {
                        let g = s
                            .group()
                            .copied()
                            .expect("aucun bourrage en régime continu");
                        assert!(g.chunk < c);
                        let want = if j == 0 { shape.m - 1 } else { shape.m };
                        assert_eq!(g.count, want, "{name} bloc {j}");
                        assert_eq!(g.catchup, slots.contains(&j));
                        if g.catchup {
                            catchups += 1;
                            assert!(g.first_esi >= CATCHUP_ESI_BASE);
                        } else {
                            assert!(g.first_esi + g.count <= CATCHUP_ESI_BASE || rho == 0);
                        }
                        assert!(u64::from(g.first_esi) + u64::from(g.count) <= 1 << 24);
                        for e in g.first_esi..g.first_esi + g.count {
                            assert!(seen.insert((g.chunk, e)), "{name} : ESI {e} répété");
                        }
                    }
                    counter = counter.wrapping_add(1);
                    assert!(fc.states() < 1_000_000);
                }
                assert_eq!(catchups > 0, rho > 0, "{name}");
            }
        }
    }

    /// Quota commun en symboles : à chaque passage, chaque chunk reçoit de `Q = ⌈(K + 2)(1 +
    /// ε)⌉` à `Q + m_max − 1` symboles, quel que soit le mélange de types ; pas `E = Q + m_max`.
    #[test]
    fn mixed_quota_is_counted_in_symbols_for_every_chunk() {
        for (prog, name) in programs() {
            for (c, w) in [(7u32, 64u32), (20, 8)] {
                let mut fc =
                    FastCarousel::new_mixed(c, 1025, cfg(100_000, w, 0), prog.clone(), 12_345)
                        .unwrap();
                let q = fc.quota_symbols();
                assert_eq!(q, 1130, "⌈1 027 × 1,1⌉ = ⌈1 129,7⌉");
                let m_max = prog.types.iter().map(|t| t.m).max().unwrap();
                assert_eq!(fc.stride(), q + m_max);
                assert_eq!(fc.params().m, m_max);
                let e = u64::from(fc.stride());
                let mut per: HashMap<(u64, u32), u32> = HashMap::new();
                let mut out = Vec::new();
                let mut counter = 7u32;
                while fc.tour() < 2 {
                    fc.next_state_at(counter, &mut out);
                    counter = counter.wrapping_add(1);
                    for g in out.iter().filter_map(|s| s.group()) {
                        *per.entry((u64::from(g.first_esi) / e, g.chunk))
                            .or_default() += g.count;
                    }
                }
                let wrap = fc.tours_before_wrap();
                for tour in 0..2u64 {
                    let bucket = (fc.tour_offset() + tour) % wrap;
                    for chunk in 0..c {
                        let got = per[&(bucket, chunk)];
                        assert!(
                            got >= q && got < q + m_max,
                            "{name} : tour {tour}, chunk {chunk} : {got} / {q}"
                        );
                    }
                }
            }
        }
    }

    /// Rang (état) auquel un récepteur qui ne lit que le type `t` a reçu au moins `K + 2`
    /// symboles distincts de chaque chunk, et rang idéal `C·(K + 2) / (symboles par état du
    /// type)` à 0 % de pertes ; `None` si non atteint en `limit` états.
    fn type_alone_completion(
        fc: &mut FastCarousel,
        t: usize,
        k: u32,
        c0: u32,
        limit: u64,
    ) -> (Option<u64>, f64) {
        let prog = fc.program().unwrap().clone();
        let shape = prog.types[t];
        let share = prog.slots.iter().filter(|&&s| usize::from(s) == t).count() as f64
            / prog.slots.len() as f64;
        let per_state = f64::from(shape.blocks_per_state * shape.m - 1) * share;
        let c = fc.params().chunk_count;
        let ideal = f64::from(c) * f64::from(k + 2) / per_state;
        let mut got: Vec<HashSet<u32>> = vec![HashSet::new(); c as usize];
        let mut done = 0u32;
        let mut out = Vec::new();
        for i in 0..limit {
            let counter = c0.wrapping_add(i as u32);
            if fc.next_state_at(counter, &mut out) != t {
                continue;
            }
            for g in out.iter().filter_map(|s| s.group()) {
                let set = &mut got[g.chunk as usize];
                let before = set.len() >= (k + 2) as usize;
                set.extend(g.first_esi..g.first_esi + g.count);
                if !before && set.len() >= (k + 2) as usize {
                    done += 1;
                }
            }
            if done == c {
                return (Some(i + 1), ideal);
            }
        }
        (None, ideal)
    }

    /// Couverture de chaque type par chunk (révision FF1-H § 1.3) : avec le carrousel continu,
    /// un récepteur qui ne lit qu'UN type (même le plus rare : 1 état sur 16) accumule `K + 2`
    /// symboles de chaque chunk et reconstruirait le fichier, sur 2, 32 et 64 chunks, une et
    /// deux fenêtres ; cas de résonance (`Σ k_t·B_t` d'une période multiple de la taille de la
    /// fenêtre) compris. `K = 40` pour la durée du test : le rapport à la durée idéale (publié
    /// avec `--nocapture`) n'y est borné que largement (3 × l'idéal + une période ; 2,1 au pire
    /// relevé, P-C sur 64 chunks, type c8 de 2 blocs).
    #[test]
    fn every_type_alone_reaches_k_plus_2_symbols_on_every_chunk() {
        let k = 40u32;
        let mut cases: Vec<(FastProgram, &str, u32, u32)> = Vec::new();
        for (prog, name) in programs() {
            for (c, w) in [(2u32, 64u32), (32, 64), (64, 64), (64, 32)] {
                cases.push((prog.clone(), name, c, w));
            }
        }
        // Résonance : période de 16 états, 8·4 + 8·4 = 64 blocs = 8 × la fenêtre de 8 chunks.
        let res = FastProgram {
            types: vec![
                TypeShape {
                    m: 4,
                    blocks_per_state: 4,
                },
                TypeShape {
                    m: 4,
                    blocks_per_state: 4,
                },
            ],
            slots: (0..16u8).map(|r| r % 2).collect(),
        };
        cases.push((res.clone(), "résonance", 8, 64));
        cases.push((res, "résonance, 2 fenêtres", 16, 8));
        let mut worst = 0.0f64;
        for (prog, name, c, w) in cases {
            for t in 0..prog.types.len() {
                let c0 = 0xFFFF_FF00u32;
                let mut fc =
                    FastCarousel::new_mixed(c, k, cfg(100_000, w, 0), prog.clone(), c0).unwrap();
                let (n, ideal) = type_alone_completion(&mut fc, t, k, c0, 400_000);
                let n = n.unwrap_or_else(|| panic!("{name}, C = {c}, W = {w}, type {t} : jamais"));
                let p = prog.slots.len() as f64;
                if ideal >= 4.0 * p {
                    worst = worst.max(n as f64 / ideal);
                }
                // À K = 40, la granularité des passages est grossière : borne large, une période
                // d'états de marge (l'efficacité est jugée aux formes réelles, test suivant).
                assert!(
                    n as f64 <= 3.0 * ideal + p,
                    "{name}, C = {c}, W = {w}, type {t} : {n} états, idéal {ideal:.1}"
                );
            }
        }
        eprintln!("pire rapport à la durée idéale : {worst:.3}");
    }

    /// Critère (e) du § 6 bis au niveau du carrousel (0 % de pertes, formes réelles de
    /// 3200 × 2000 à M = 20, K = 1 025) : un récepteur limité au type le plus RARE du programme
    /// (G-A : c2:0, 6 états sur 16 ; G-C : c2:2, 3 sur 16 ; P-C : c12:3, 1 sur 16, un bloc
    /// par état) finit en au plus 1,15 fois la durée idéale `C·(K + 2) / (symboles du type par
    /// état)`, sur 2, 32 et 64 chunks, une et deux fenêtres, pour deux compteurs initiaux.
    /// Rapports relevés (TEST, 2026-12-05) : une fenêtre 0,90 à 1,03 ; deux fenêtres 1,13 (G-A),
    /// 1,06 (G-C), 1,09 (P-C). Le quota commun est donc gardé ; le jugement du critère reste
    /// celui de la simulation (`fast-logical`, lot A5 ligne 12).
    #[test]
    fn rarest_type_alone_finishes_within_criterion_e() {
        let k = 1025u32;
        let progs = [
            (fast_program(G_A, &[(6, 59), (3, 58)]), "G-A", 1usize),
            (
                fast_program(G_C, &[(6, 59), (5, 60), (6, 14), (3, 3)]),
                "G-C",
                1,
            ),
            (
                fast_program(P_C, &[(6, 59), (6, 26), (6, 14), (6, 3), (6, 1)]),
                "P-C",
                4,
            ),
        ];
        for (prog, name, rarest) in progs {
            let share = |t: usize| prog.slots.iter().filter(|&&s| usize::from(s) == t).count();
            assert!((0..prog.types.len()).all(|t| share(t) >= share(rarest)));
            for (c, w) in [(2u32, 128u32), (32, 128), (64, 128), (64, 32)] {
                for c0 in [0xFFFF_FF00u32, 12_345] {
                    let mut fc =
                        FastCarousel::new_mixed(c, k, cfg(100_000, w, 0), prog.clone(), c0)
                            .unwrap();
                    let (n, ideal) = type_alone_completion(&mut fc, rarest, k, c0, 900_000);
                    let n = n.unwrap_or_else(|| panic!("{name}, C = {c}, W = {w} : jamais"));
                    eprintln!(
                        "{name}, C = {c}, W = {w}, compteur {c0} : rapport {:.3}",
                        n as f64 / ideal
                    );
                    assert!(
                        n as f64 <= 1.15 * ideal,
                        "{name}, C = {c}, W = {w}, compteur {c0} : {n} états, idéal {ideal:.1}"
                    );
                }
            }
        }
    }

    /// Critère (e) AU-DELÀ de deux fenêtres (relecture A5, constat publié dans les Précisions du
    /// lot A5 de l'ADR 0012) : avec le quota commun, un type dont la part de symboles vérifie
    /// `s_t·(1 + ε)` juste sous `1/n` demande `n + 1` visites de chaque fenêtre au lieu de `n`.
    /// G-A (c2:0 : `s_t·(1 + ε)` = 0,2497 < 1/4) dépasse 1,15 dès trois fenêtres et tend vers
    /// `5 × 0,2497` ≈ 1,25 ; G-C (c2:2, c8:0) reste sous 1,15. Ce test PUBLIE ces rapports et
    /// borne la dérive (G-A ≤ 1,30, G-C ≤ 1,15). Tranché par le lot G0 (tâche « critère (e) ») :
    /// aucune règle de fin de passage essayée ne ramène chaque type sous 1,15 sans dégrader le
    /// récepteur de tous les types ou les bornes de mémoire (le type DENSE de G-A, c2:3, est le
    /// pire : 1,47 à 3 fenêtres, 1,65 à 13 ; tableau des variantes : `tests/criterion_e.rs`) ;
    /// le carrousel est gardé et l'émetteur avertit ([`FastCarousel::criterion_e_prediction`]).
    #[test]
    fn criterion_e_beyond_two_windows_is_published() {
        let k = 1025u32;
        let ga = fast_program(G_A, &[(6, 59), (3, 58)]);
        let gc = fast_program(G_C, &[(6, 59), (5, 60), (6, 14), (3, 3)]);
        let cases = [
            (&ga, "G-A", 1usize, 1.30),
            (&gc, "G-C", 1, 1.15),
            (&gc, "G-C", 3, 1.15),
        ];
        let mut worst_ga = 0.0f64;
        for (prog, name, t, bound) in cases {
            for (c, w) in [(96u32, 32u32), (160, 32), (400, 32), (48, 16)] {
                for c0 in [11u32, 123_456] {
                    let mut fc =
                        FastCarousel::new_mixed(c, k, cfg(100_000, w, 0), prog.clone(), c0)
                            .unwrap();
                    assert!(fc.windows() >= 3);
                    let (n, ideal) = type_alone_completion(&mut fc, t, k, c0, 2_000_000);
                    let n = n.unwrap_or_else(|| panic!("{name}, C = {c}, W = {w} : jamais"));
                    let ratio = n as f64 / ideal;
                    eprintln!(
                        "{name} type {t}, C = {c}, W = {w} ({} fenêtres), compteur {c0} : \
                         rapport {ratio:.3}",
                        fc.windows()
                    );
                    assert!(ratio <= bound, "{name}, C = {c}, W = {w} : {ratio:.3}");
                    if name == "G-A" {
                        worst_ga = worst_ga.max(ratio);
                    }
                }
            }
        }
        // Le défaut publié existe bien (sinon ce test et les Précisions sont à revoir).
        assert!(
            worst_ga > 1.15,
            "G-A au-delà de deux fenêtres : {worst_ga:.3}"
        );
    }

    /// Tour initial tiré du compteur initial (révision FF1-H § 3) : le carrousel part du tour
    /// `compteur initial mod tours_before_wrap` ; deux émissions de compteurs initiaux
    /// différents n'émettent pas les mêmes ESI ; une session à un type part toujours du tour 0.
    #[test]
    fn mixed_initial_tour_comes_from_the_initial_counter() {
        let (prog, _) = programs().remove(1);
        let mk = |c0: u32| {
            FastCarousel::new_mixed(5, 1025, cfg(100_000, 64, 0), prog.clone(), c0).unwrap()
        };
        let a = mk(123_456_789);
        let wrap = a.tours_before_wrap();
        assert_eq!(wrap, (1u64 << 24) / u64::from(a.stride()));
        assert_eq!(a.tour_offset(), 123_456_789 % wrap);
        assert_eq!(mk(0).tour_offset(), 0);
        assert_eq!(mk(u32::MAX).tour_offset(), u64::from(u32::MAX) % wrap);
        let esis = |mut fc: FastCarousel, c0: u32| {
            let mut set = HashSet::new();
            let mut out = Vec::new();
            let mut counter = c0;
            let first = {
                fc.next_state_at(counter, &mut out);
                counter = counter.wrapping_add(1);
                out[0].group().unwrap().first_esi
            };
            assert_eq!(
                u64::from(first),
                fc.tour_offset() * u64::from(fc.stride()),
                "premier ESI du tour de départ"
            );
            while fc.tour() < 1 {
                fc.next_state_at(counter, &mut out);
                counter = counter.wrapping_add(1);
                for g in out.iter().filter_map(|s| s.group()) {
                    set.extend((g.first_esi..g.first_esi + g.count).map(|e| (g.chunk, e)));
                }
            }
            set
        };
        let first = esis(mk(1000), 1000);
        let second = esis(mk(1000 + 7 * 16), 1000 + 7 * 16);
        assert!(
            first.is_disjoint(&second),
            "émetteur relancé : symboles neufs"
        );
        // Une session à un type n'a pas de tour de départ (identité avec FF1 d'avant A5).
        let single = FastCarousel::new(params(5, 1025, 4, 66, 100_000, 64, 0)).unwrap();
        assert_eq!(single.tour_offset(), 0);
        assert!(single.program().is_none());
    }

    /// Rebouclage de l'espace des ESI en session mêlée : le dernier tour avant le rebouclage
    /// reste sous 2²⁴ (2²³ avec rattrapage), puis la suite reprend au tour de base 0 ; les
    /// visites de rattrapage rebouclent avant 2²⁴ au pas `m_max`.
    #[test]
    fn mixed_esi_space_wraps_like_single_type() {
        for rho in [0u32, 100] {
            let (prog, _) = programs().remove(1);
            let c0 = 4_000_000_000u32;
            let mut fc = FastCarousel::new_mixed(3, 1025, cfg(50_000, 64, rho), prog, c0).unwrap();
            let wrap = fc.tours_before_wrap();
            let space = if rho == 0 { 1u64 << 24 } else { 1u64 << 23 };
            assert_eq!(wrap, space / u64::from(fc.stride()));
            // Tour dont la base est la dernière avant le rebouclage.
            let tour = (wrap - 1 + wrap - fc.tour_offset()) % wrap;
            fc.set_tour_for_tests(tour);
            let mut out = Vec::new();
            let mut counter = c0;
            let mut last = 0u64;
            while fc.tour() == tour {
                fc.next_state_at(counter, &mut out);
                counter = counter.wrapping_add(1);
                for g in out.iter().filter_map(|s| s.group()).filter(|g| !g.catchup) {
                    last = last.max(u64::from(g.first_esi) + u64::from(g.count) - 1);
                }
            }
            assert!(last < space, "{last:#x}");
            assert!(last >= (wrap - 1) * u64::from(fc.stride()), "{last:#x}");
            fc.next_state_at(counter, &mut out);
            let g = out[0].group().unwrap();
            assert!(g.first_esi < fc.stride(), "rebouclage : {}", g.first_esi);
            if rho > 0 {
                let vmax = fc.visits_before_wrap;
                fc.set_visit_for_tests(vmax - 1);
                let (mut top, mut wrapped) = (0u64, false);
                for _ in 0..200 {
                    counter = counter.wrapping_add(1);
                    fc.next_state_at(counter, &mut out);
                    for g in out.iter().filter_map(|s| s.group()).filter(|g| g.catchup) {
                        let end = u64::from(g.first_esi) + u64::from(g.count) - 1;
                        assert!(end <= 0xFF_FFFF);
                        top = top.max(end);
                        wrapped |= g.first_esi == CATCHUP_ESI_BASE;
                    }
                }
                assert!(top > 0xFF_FF00 && wrapped, "{top:#x}");
            }
        }
    }

    /// Sauvegarde et reprise d'un carrousel mêlé : même suite d'états (tourniquets par type,
    /// tour de départ) ; refus d'un autre programme, d'un état de session à un type (et
    /// inversement), d'un état tronqué ou hors bornes ; un refus ne change rien.
    #[test]
    fn mixed_save_and_restore_reproduce_the_sequence() {
        let (prog, _) = programs().remove(1);
        let mk = |p: FastProgram, c0: u32| {
            FastCarousel::new_mixed(150, 1026, cfg(80_000, 64, 50), p, c0).unwrap()
        };
        let mut a = mk(prog.clone(), 99);
        let mut out = Vec::new();
        let mut counter = 99u32;
        for _ in 0..777 {
            a.next_state_at(counter, &mut out);
            counter = counter.wrapping_add(1);
        }
        let saved = a.save_state();
        assert_eq!(&saved[..8], b"VQFCSM01");
        let run = |fc: &mut FastCarousel, mut counter: u32| -> Vec<Vec<BlockSpec>> {
            (0..300)
                .map(|_| {
                    let mut v = Vec::new();
                    fc.next_state_at(counter, &mut v);
                    counter = counter.wrapping_add(1);
                    v
                })
                .collect()
        };
        let want = run(&mut a, counter);
        // Autre compteur initial : le tour de départ vient de l'état restauré.
        let mut b = mk(prog.clone(), 5);
        b.restore_state(&saved).unwrap();
        assert_eq!(b.tour_offset(), a.tour_offset());
        assert_eq!(run(&mut b, counter), want);
        // Autre table T, autres formes, session à un type : autres paramètres.
        let mut other_slots = prog.clone();
        other_slots.slots.swap(0, 1);
        assert_ne!(other_slots.slots, prog.slots);
        assert_eq!(
            mk(other_slots, 99).restore_state(&saved),
            Err(SchedError::StateMismatch)
        );
        let mut other_shape = prog.clone();
        other_shape.types[3].blocks_per_state += 1;
        assert_eq!(
            mk(other_shape, 99).restore_state(&saved),
            Err(SchedError::StateMismatch)
        );
        let mut single = FastCarousel::new(params(150, 1026, 6, 14, 80_000, 64, 50)).unwrap();
        assert_eq!(single.restore_state(&saved), Err(SchedError::StateMismatch));
        let single_state = single.save_state();
        let mut c = mk(prog.clone(), 99);
        assert_eq!(
            c.restore_state(&single_state),
            Err(SchedError::StateMismatch)
        );
        let before = c.save_state();
        for cut in [0, 7, 20, 60, saved.len() - 1] {
            assert!(c.restore_state(&saved[..cut]).is_err(), "coupé à {cut}");
        }
        let mut longer = saved.clone();
        longer.push(0);
        assert!(c.restore_state(&longer).is_err());
        // Tour de départ hors bornes (juste après le tour, en tête de l'état).
        let mut fp = Vec::new();
        c.fingerprint(&mut fp);
        let off = 8 + fp.len() + 8;
        let mut bad = saved.clone();
        bad[off..off + 8].copy_from_slice(&u64::MAX.to_be_bytes());
        assert!(c.restore_state(&bad).is_err());
        let mut bad = saved.clone();
        let last = bad.len() - 4;
        bad[last..].copy_from_slice(&u32::MAX.to_be_bytes());
        assert!(c.restore_state(&bad).is_err());
        assert_eq!(c.save_state(), before, "un refus ne change rien");
    }

    /// Programmes refusés par le carrousel : aucun type, plus de 6, forme hors bornes, période
    /// hors de {16, 32, 64}, indice de type hors bornes, type absent de la table.
    #[test]
    fn mixed_program_bounds_are_checked() {
        let shape = TypeShape {
            m: 4,
            blocks_per_state: 3,
        };
        let mk = |types: Vec<TypeShape>, slots: Vec<u8>| {
            FastCarousel::new_mixed(4, 1025, cfg(0, 64, 0), FastProgram { types, slots }, 0)
        };
        let alt: Vec<u8> = (0..16u8).map(|r| r % 2).collect();
        assert!(mk(vec![shape; 2], alt.clone()).is_ok());
        assert!(mk(vec![shape; 1], vec![0; 16]).is_ok());
        assert!(mk(vec![], vec![0; 16]).is_err());
        assert!(mk(vec![shape; 7], (0..16u8).map(|r| r % 7).collect()).is_err());
        for bad in [
            TypeShape { m: 1, ..shape },
            TypeShape { m: 65, ..shape },
            TypeShape {
                blocks_per_state: 0,
                ..shape
            },
            TypeShape {
                blocks_per_state: 65_537,
                ..shape
            },
        ] {
            assert!(mk(vec![shape, bad], alt.clone()).is_err(), "{bad:?}");
        }
        for n in [0usize, 8, 15, 17, 48, 128] {
            let slots: Vec<u8> = (0..n).map(|r| (r % 2) as u8).collect();
            assert!(mk(vec![shape; 2], slots).is_err(), "période {n}");
        }
        let mut out_of_range = alt.clone();
        out_of_range[3] = 2;
        assert!(mk(vec![shape; 2], out_of_range).is_err());
        assert!(mk(vec![shape; 2], vec![0; 16]).is_err(), "type absent");
        assert!(mk(vec![shape; 2], vec![1; 32]).is_err(), "type absent");
    }

    /// Producteur d'une session mêlée (G-A et G-C sur 3200 × 2000, M = 20) : type de chaque état
    /// `T[compteur mod p]`, `B_t` charges de `8 + 256·m_t` octets, drapeaux de session mêlée,
    /// reprise ; un programme à un type produit exactement les états de [`Ff1StateProducer::new`].
    #[cfg(feature = "fs")]
    #[test]
    fn producer_follows_the_program_table() {
        let path = test_file("prog", 700_000);
        let config = FastConfig::default();
        for text in [G_A, G_C, "c2:3x16"] {
            let program = Ff1Program::parse(text, Ff1CodeSet::Decided).unwrap();
            let caps = program.capacities(3200, 2000, 20).unwrap();
            let c0 = u32::MAX - 20;
            let mut p = Ff1StateProducer::with_program(
                TxSession::open_default(&path).unwrap(),
                &program,
                3200,
                2000,
                20,
                config,
                c0,
            )
            .unwrap();
            if !program.is_mixed() {
                assert!(p.program().is_none() && p.flags() == 0 && p.type_count() == 1);
                let mut q = Ff1StateProducer::new(
                    TxSession::open_default(&path).unwrap(),
                    program.formats(3200, 2000, 20)[0],
                    Ff1CodeSet::Decided,
                    config,
                    c0,
                )
                .unwrap();
                for _ in 0..40 {
                    let a = p.next_state().unwrap();
                    let (ac, ap) = (a.counter, a.payloads.to_vec());
                    let b = q.next_state().unwrap();
                    assert_eq!((ac, ap), (b.counter, b.payloads.to_vec()));
                }
                continue;
            }
            assert_eq!(p.flags(), program.flags());
            assert_eq!(p.type_count(), program.len());
            assert_eq!(p.format_of(program.len()), None);
            let mut seen = vec![0usize; program.len()];
            for i in 0..80u32 {
                let st = p.next_state().unwrap();
                let counter = c0.wrapping_add(i);
                assert_eq!(st.counter, counter);
                let t = program.type_index_at(counter);
                assert_eq!(st.kind, t);
                assert_eq!(st.format, program.formats(3200, 2000, 20)[t]);
                assert_eq!(st.payloads.len(), caps[t].blocks);
                assert_eq!(st.specs.len(), caps[t].blocks);
                let plen = payload_len(caps[t].symbols_per_block);
                assert!(st.payloads.iter().all(|pl| pl.len() == plen));
                seen[t] += 1;
            }
            assert!(seen.iter().all(|&n| n > 0), "{text} : {seen:?}");
            // Reprise : même suite d'états.
            let saved = p.save_state();
            let next = p.next_counter();
            let want: Vec<(u32, usize, Vec<Vec<u8>>)> = (0..20)
                .map(|_| {
                    let s = p.next_state().unwrap();
                    (s.counter, s.kind, s.payloads.to_vec())
                })
                .collect();
            let mut r = Ff1StateProducer::with_program(
                TxSession::open_default(&path).unwrap(),
                &program,
                3200,
                2000,
                20,
                config,
                7,
            )
            .unwrap();
            r.restore_state(&saved, next).unwrap();
            let got: Vec<(u32, usize, Vec<Vec<u8>>)> = (0..20)
                .map(|_| {
                    let s = r.next_state().unwrap();
                    (s.counter, s.kind, s.payloads.to_vec())
                })
                .collect();
            assert!(want == got, "{text} : reprise");
        }
        // Programme dont un type n'a aucun bloc sur l'écran : refusé.
        let program = Ff1Program::parse("c2:3x8,c12:0x8", Ff1CodeSet::Decided).unwrap();
        let e = Ff1StateProducer::with_program(
            TxSession::open_default(&path).unwrap(),
            &program,
            1280,
            800,
            8,
            config,
            0,
        )
        .unwrap_err();
        assert!(e.to_string().contains("c12:0"), "{e}");
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }
}
