//! Réglages annoncés d'une trame FF1 et géométrie qui s'en déduit (ADR 0012 D1, D3, D4).
//!
//! Un [`Ff1Format`] (largeur `L`, hauteur `H`, module `M`, cellule `c`, identifiant de code) est
//! tout ce que le bandeau annonce de la géométrie ; [`Ff1Geometry`] en dérive, sans aucune
//! autre donnée : la trame lab-frame v2 à bandeaux ANCRÉS à `x = 10M` ([`FrameLayout`]), la
//! grille de cellules de `c` px centrée dans la zone de données avec ses pilotes au pas 8
//! ([`CellGrid`]), le nombre de blocs par état `B = ⌊D / n⌋` (`D` cellules de données, `n` bits
//! par bloc), les `D − B·n` cellules de bourrage connues, et la permutation π des cellules.
//!
//! Flux d'un état (`D` bits) : `flux[i]` est porté par la cellule de données de rang `π[i]`
//! (ordre ligne-major des cellules de données) ; le bloc `j` occupe `flux[j·n .. (j+1)·n]`
//! (bits émis = mot de code brouillé, `vq_softfec::BlockCodec`) ; `flux[B·n + k]` est le bit de
//! bourrage `k` ([`super::pad_bit`]), connu du récepteur.
//!
//! Toutes les tailles sont bornées AVANT toute allocation ([`Ff1Format::validate`]) : un
//! bandeau hostile ne peut pas faire allouer plus que [`MAX_DATA_CELLS`] cellules (π, π⁻¹ :
//! 32 Mo au plus).
//!
//! Identifiants de code : par défaut, seuls ceux que l'ADR 0012 a décidés (0 à 3,
//! [`Ff1CodeSet::Decided`] ; 3 décidé le 2026-12-03, « Décisions après le lot des hauts
//! rendements ») ; les codes EXPÉRIMENTAUX 4 à 6 du lot « hauts rendements » ne sont admis que
//! sur demande explicite (`*_in(…, Ff1CodeSet::WithExperimental)`, outils de labo, bancs, tests,
//! option `--experimental-codes`), jamais par [`Ff1Format::validate`], [`Ff1Geometry::new`] ni le
//! récepteur par défaut.

use std::fmt;
use std::sync::{Arc, Weak};

pub use vq_softfec::Ff1CodeSet;
use vq_softfec::{BlockCodec, LdpcCode};

use crate::interleave;
use crate::layout::{CellGrid, CondFormat, FrameLayout, HeaderPlacement};

/// Largeur ou hauteur d'écran maximale acceptée (pixels).
pub const MAX_SCREEN: u16 = 8192;
/// Module minimal (côté d'un module de marqueur, pixels écran).
pub const MIN_MODULE: u8 = 6;
/// Module maximal.
pub const MAX_MODULE: u8 = 64;
/// Côté de cellule minimal (pixels écran).
pub const MIN_CELL_PX: u8 = 2;
/// Côté de cellule maximal.
pub const MAX_CELL_PX: u8 = 12;
/// Côtés de cellule admis (révision FF1-H § 1.1 : 2 px par défaut, 3 px en repli, 4 à 12 px
/// pour les types robustes d'une session mêlée ; 5, 7, 9 à 11 refusés).
pub const CELLS_PX: [u8; 6] = [2, 3, 4, 6, 8, 12];
/// Module par défaut de FF1 v1 (ADR 0012 D1 : M = 20, le seul filmé).
pub const DEFAULT_MODULE: u8 = 20;
/// Cellule par défaut (2 px ; 3 px en repli robuste).
pub const DEFAULT_CELL_PX: u8 = 2;
/// Cellules de données au plus par état (4 Mi : 5120 × 2880 en 2 px tient, 8K en 2 px non).
pub const MAX_DATA_CELLS: usize = 1 << 22;
/// Borne des permutations (π et π⁻¹, octets) des géométries d'UNE session de `(L, H, M)` fixés,
/// une π par cellule admise (révision FF1-H § 6, CALC § 10 : « ≤ 64,5 Mio », calcul approché
/// `D(c) ≈ D(c₀)·(c₀/c)²`) : le balayage exact des écrans au pas de 8 px et de tous les modules
/// donne 64,51 Mio au plus (5592 × 7224, M = 8 ; 3 px au plafond, 2 px refusé) ; borne écrite
/// et testée : 65 Mio.
pub const SESSION_PERM_BYTES_BOUND: usize = 65 << 20;
/// Borne des permutations d'une géométrie seule (la géométrie « étrangère ») : 32 Mio.
pub const GEOMETRY_PERM_BYTES_BOUND: usize = 8 * MAX_DATA_CELLS;

/// Réglages géométriques annoncés par le bandeau.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Ff1Format {
    /// Largeur de l'écran `L` (pixels).
    pub width: u16,
    /// Hauteur `H`.
    pub height: u16,
    /// Module `M` (pixels).
    pub module: u8,
    /// Côté de cellule de données `c` (pixels).
    pub cell_px: u8,
    /// Identifiant de code (`vq_softfec::FF1_CODES` ; expérimentaux : `FF1_EXPERIMENTAL_CODES`).
    pub code: u8,
}

/// Réglages refusés (aucune allocation n'a eu lieu).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FormatError {
    /// Identifiant de code réservé.
    Code(u8),
    /// Module hors de `[MIN_MODULE, MAX_MODULE]`.
    Module(u8),
    /// Cellule hors de [`CELLS_PX`].
    CellPx(u8),
    /// Écran plus grand que [`MAX_SCREEN`] ou nul.
    ScreenOutOfRange {
        /// Largeur annoncée.
        width: u16,
        /// Hauteur annoncée.
        height: u16,
    },
    /// Écran trop petit pour le module (`L ≥ 84M`, `H ≥ 30M`).
    ScreenTooSmall,
    /// Plus de [`MAX_DATA_CELLS`] cellules de données.
    TooManyCells(u64),
    /// Zone de données trop petite pour un seul bloc.
    NoBlock,
}

impl fmt::Display for FormatError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            FormatError::Code(c) => write!(f, "identifiant de code réservé : {c}"),
            FormatError::Module(m) => write!(f, "module hors limites : {m}"),
            FormatError::CellPx(c) => write!(f, "cellule hors limites : {c} px"),
            FormatError::ScreenOutOfRange { width, height } => {
                write!(f, "écran hors limites : {width} × {height}")
            }
            FormatError::ScreenTooSmall => write!(f, "écran trop petit pour le module"),
            FormatError::TooManyCells(n) => write!(f, "trop de cellules de données : {n}"),
            FormatError::NoBlock => write!(f, "zone de données plus petite qu'un bloc"),
        }
    }
}

impl std::error::Error for FormatError {}

/// `(n, k)` du code FF1 `id` du jeu `set`, sans le construire.
fn code_dims(id: u8, set: Ff1CodeSet) -> Option<(usize, usize)> {
    set.params(id)
        .map(|(n, a, b)| (n, n / b as usize * a as usize))
}

impl Ff1Format {
    /// Réglages par défaut pour un écran `width × height` : M = 20 s'il tient (sinon le plus
    /// grand module qui tient, au moins 6), cellule de 2 px, code 0 (réglage S).
    pub fn default_for(width: u16, height: u16) -> Ff1Format {
        let fit = (width / 84).min(height / 30).min(u16::from(DEFAULT_MODULE));
        Ff1Format {
            width,
            height,
            module: fit.max(u16::from(MIN_MODULE)) as u8,
            cell_px: DEFAULT_CELL_PX,
            code: 0,
        }
    }

    /// Contrôle des réglages, sans allocation ; rend le nombre de cellules de données. Seuls les
    /// identifiants de code décidés (0 à 3) sont admis.
    pub fn validate(&self) -> Result<usize, FormatError> {
        self.validate_in(Ff1CodeSet::Decided)
    }

    /// [`Self::validate`] avec le jeu de codes `set` (`WithExperimental` : outils de labo).
    pub fn validate_in(&self, set: Ff1CodeSet) -> Result<usize, FormatError> {
        let (n, _) = code_dims(self.code, set).ok_or(FormatError::Code(self.code))?;
        if !(MIN_MODULE..=MAX_MODULE).contains(&self.module) {
            return Err(FormatError::Module(self.module));
        }
        if !CELLS_PX.contains(&self.cell_px) {
            return Err(FormatError::CellPx(self.cell_px));
        }
        let (w, h) = (u64::from(self.width), u64::from(self.height));
        if w == 0 || h == 0 || self.width > MAX_SCREEN || self.height > MAX_SCREEN {
            return Err(FormatError::ScreenOutOfRange {
                width: self.width,
                height: self.height,
            });
        }
        let m = u64::from(self.module);
        if w < 84 * m || h < 30 * m {
            return Err(FormatError::ScreenTooSmall);
        }
        // Borne AVANT allocation : cellules de la zone de données (pilotes compris).
        let c = u64::from(self.cell_px);
        let cells = ((w - 20 * m) / c) * ((h - 20 * m) / c);
        if cells > MAX_DATA_CELLS as u64 + MAX_DATA_CELLS as u64 / 32 {
            return Err(FormatError::TooManyCells(cells));
        }
        let grid = self.grid().ok_or(FormatError::ScreenTooSmall)?;
        let d = grid.data_cells();
        if d > MAX_DATA_CELLS {
            return Err(FormatError::TooManyCells(d as u64));
        }
        if d < n {
            return Err(FormatError::NoBlock);
        }
        Ok(d)
    }

    /// Géométrie de trame (bandeaux ancrés à `10M`).
    pub fn layout(&self) -> Option<FrameLayout> {
        FrameLayout::with_module(
            u32::from(self.width),
            u32::from(self.height),
            u32::from(self.module),
            HeaderPlacement::Anchored,
        )
    }

    /// Grille des cellules de données (pilotes au pas 8).
    pub fn grid(&self) -> Option<CellGrid> {
        CellGrid::new(
            self.layout()?.data,
            u32::from(self.cell_px),
            super::PILOT_SPACING,
        )
    }

    /// Blocs par état, bits de bourrage, symboles RaptorQ par état (bloc 0 : manifeste + `m − 1`
    /// symboles) ; sans construire le code ni π. Codes décidés seulement.
    pub fn capacity(&self) -> Result<Capacity, FormatError> {
        self.capacity_in(Ff1CodeSet::Decided)
    }

    /// [`Self::capacity`] avec le jeu de codes `set`.
    pub fn capacity_in(&self, set: Ff1CodeSet) -> Result<Capacity, FormatError> {
        let d = self.validate_in(set)?;
        let (n, k) = code_dims(self.code, set).ok_or(FormatError::Code(self.code))?;
        let m = set
            .symbols_per_block(self.code)
            .ok_or(FormatError::Code(self.code))?;
        let blocks = d / n;
        Ok(Capacity {
            data_cells: d,
            pilots: self.grid().map_or(0, |g| g.pilot_count()),
            n,
            k,
            symbols_per_block: m,
            blocks,
            padding: d - blocks * n,
            data_symbols: blocks * m - 1,
        })
    }
}

/// Tailles d'un état (CALCUL exact, voir [`Ff1Format::capacity`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Capacity {
    /// Cellules de données `D`.
    pub data_cells: usize,
    /// Pilotes.
    pub pilots: usize,
    /// Bits par bloc `n`.
    pub n: usize,
    /// Bits d'information par bloc `k`.
    pub k: usize,
    /// Symboles de 256 octets par bloc `m`.
    pub symbols_per_block: usize,
    /// Blocs par état `B`.
    pub blocks: usize,
    /// Bits de bourrage connus `D − B·n`.
    pub padding: usize,
    /// Symboles de données par état (`B·m − 1` : la case 0 du bloc 0 porte le manifeste).
    pub data_symbols: usize,
}

/// π et π⁻¹ des `D` cellules de données d'un état. Elles ne dépendent que de `D`
/// (`interleave::ff1`, graine = constante ⊕ `D`) : les géométries d'une même (L, H, M, cellule)
/// (les codes d'une même cellule dans une session mêlée) les partagent (`Arc`, révision
/// FF1-H § 1.1 et § 4.3). Construite seulement par [`Ff1Geometry`], après validation du format
/// (`D ≤ MAX_DATA_CELLS`).
#[derive(Debug, PartialEq, Eq)]
pub struct Ff1Permutation {
    perm: Vec<u32>,
    inverse: Vec<u32>,
}

impl Ff1Permutation {
    /// `d` : nombre de cellules de données d'un format VALIDÉ.
    fn build(d: usize) -> Ff1Permutation {
        Ff1Permutation::from_perm(interleave::ff1(d))
    }

    /// π donnée (permutation de `0..perm.len()`), avec son inverse.
    pub(crate) fn from_perm(perm: Vec<u32>) -> Ff1Permutation {
        let mut inverse = vec![0u32; perm.len()];
        for (i, &p) in perm.iter().enumerate() {
            inverse[p as usize] = i as u32;
        }
        Ff1Permutation { perm, inverse }
    }

    /// Nombre de cellules de données `D`.
    pub fn len(&self) -> usize {
        self.perm.len()
    }

    /// Vrai si `D = 0` (jamais pour un format validé).
    pub fn is_empty(&self) -> bool {
        self.perm.is_empty()
    }

    /// π.
    pub fn perm(&self) -> &[u32] {
        &self.perm
    }

    /// π⁻¹.
    pub fn inverse(&self) -> &[u32] {
        &self.inverse
    }

    /// Octets occupés par π et π⁻¹ (`8·D`).
    pub fn bytes(&self) -> usize {
        (self.perm.len() + self.inverse.len()) * std::mem::size_of::<u32>()
    }
}

/// Cellule de données dont le bit émis est connu du récepteur par le format (bourrage FF1).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KnownCell {
    /// Rang de la cellule parmi les cellules de données (ordre ligne-major de la grille).
    pub cell: u32,
    /// Bit émis (1 = blanc).
    pub bit: u8,
}

/// Géométrie complète d'un format (code construit, π et π⁻¹ calculées) : à construire une fois
/// par format et à partager (`Arc`) entre rendu, front et décodeur.
#[derive(Clone, Debug)]
pub struct Ff1Geometry {
    /// Réglages.
    pub format: Ff1Format,
    /// Trame.
    pub layout: FrameLayout,
    /// Grille.
    pub grid: CellGrid,
    /// Tailles.
    pub capacity: Capacity,
    /// Codec des blocs (CRC32C, LDPC, brouillage).
    pub codec: BlockCodec,
    cond: CondFormat,
    perm: Arc<Ff1Permutation>,
}

impl Ff1Geometry {
    /// Géométrie du format `format` (validé ; aucune allocation avant validation ; codes
    /// décidés seulement).
    pub fn new(format: Ff1Format) -> Result<Ff1Geometry, FormatError> {
        Ff1Geometry::new_in(format, Ff1CodeSet::Decided)
    }

    /// [`Self::new`] avec le jeu de codes `set` (`WithExperimental` : outils de labo, bancs,
    /// tests).
    pub fn new_in(format: Ff1Format, set: Ff1CodeSet) -> Result<Ff1Geometry, FormatError> {
        Ff1Geometry::new_sharing(format, set, None)
    }

    /// [`Self::new_in`] qui reprend la permutation `shared` si elle a exactement `D` cellules
    /// (π ne dépend que de `D`) ; sinon (ou `None`), π est calculée. Le format est validé avant
    /// toute allocation.
    pub fn new_sharing(
        format: Ff1Format,
        set: Ff1CodeSet,
        shared: Option<&Arc<Ff1Permutation>>,
    ) -> Result<Ff1Geometry, FormatError> {
        let capacity = format.capacity_in(set)?;
        let layout = format.layout().ok_or(FormatError::ScreenTooSmall)?;
        let grid = format.grid().ok_or(FormatError::ScreenTooSmall)?;
        let code = LdpcCode::ff1_in(format.code, set).ok_or(FormatError::Code(format.code))?;
        let codec = BlockCodec::new(code).ok_or(FormatError::Code(format.code))?;
        let perm = match shared {
            Some(p) if p.len() == capacity.data_cells => Arc::clone(p),
            _ => Arc::new(Ff1Permutation::build(capacity.data_cells)),
        };
        Ok(Ff1Geometry {
            format,
            layout,
            grid,
            capacity,
            codec,
            cond: super::cond_format(u32::from(format.cell_px)),
            perm,
        })
    }

    /// π : `flux[i]` est porté par la cellule de données de rang `perm()[i]`.
    pub fn perm(&self) -> &[u32] {
        self.perm.perm()
    }

    /// π⁻¹ : rang dans le flux du bit porté par la cellule de données `c`.
    pub fn inverse(&self) -> &[u32] {
        self.perm.inverse()
    }

    /// π et π⁻¹, partageables entre les géométries de même `D`.
    pub fn permutation(&self) -> &Arc<Ff1Permutation> {
        &self.perm
    }

    /// Format de condition (niveaux, rampe, pilotes) pour le front.
    pub fn cond(&self) -> &CondFormat {
        &self.cond
    }

    /// Bits codés par état (`B·n`).
    pub fn coded_bits(&self) -> usize {
        self.capacity.blocks * self.capacity.n
    }

    /// Octets de charge utile d'un bloc (`8 + 256·m`).
    pub fn payload_len(&self) -> usize {
        self.codec.payload_len()
    }

    /// Cellules de données de bourrage (rangs), dans l'ordre du flux.
    pub fn padding_cells(&self) -> &[u32] {
        &self.perm()[self.coded_bits()..]
    }

    /// Bits de bourrage de l'état `counter`, dans l'ordre du flux.
    pub fn padding_bits(&self, tag: &[u8; 8], counter: u32) -> Vec<u8> {
        let key = super::stream_key(tag, counter, super::STREAM_PAD);
        (0..self.capacity.padding as u64)
            .map(|k| super::pad_bit(key, k))
            .collect()
    }

    /// Cellules de données connues du récepteur (bourrage) de l'état `counter`.
    pub fn known_cells(&self, tag: &[u8; 8], counter: u32) -> Vec<KnownCell> {
        self.padding_cells()
            .iter()
            .zip(self.padding_bits(tag, counter))
            .map(|(&cell, bit)| KnownCell { cell, bit })
            .collect()
    }
}

/// Géométries d'UNE session (révision FF1-H § 4.3 et § 6) : au plus `capacity` formats
/// ([`super::program::MAX_TYPES`] pour les types d'une session, 1 pour la géométrie
/// « étrangère » des demi-images d'une autre session), tous de mêmes `(L, H, M)`, π partagée
/// entre les formats de même `D` (même cellule). Un format d'un autre écran ou d'un autre module
/// vide le cache ; au-delà de `capacity` formats, le moins récemment servi sort.
///
/// Borne de mémoire des permutations (CALC § 10) : au plus une π par cellule admise, à
/// `(L, H, M)` fixés ; [`Self::permutation_bytes`] la mesure. Le cache se souvient aussi (sans les
/// retenir, références faibles) des π qu'il a construites : une géométrie reconstruite après une
/// éviction reprend la π encore tenue ailleurs (géométrie adoptée du front, géométrie étrangère,
/// décodeurs de cellule, travaux en vol) au lieu d'en allouer une seconde de même `D` (relecture
/// A5). Toutes les π vivantes issues du cache sont donc DISTINCTES par `D` ;
/// [`Self::live_permutation_bytes`] les mesure, où qu'elles soient tenues.
#[derive(Debug)]
pub struct Ff1GeometryCache {
    set: Ff1CodeSet,
    capacity: usize,
    /// Du moins récemment servi au plus récent.
    entries: Vec<Arc<Ff1Geometry>>,
    /// π construites ou rangées par ce cache (références faibles, [`PERMUTATION_POOL`] au plus).
    pool: Vec<Weak<Ff1Permutation>>,
}

/// Références faibles gardées au plus par un [`Ff1GeometryCache`] (les π mortes sortent d'abord ;
/// au-delà, la plus ancienne : seul un partage est alors manqué, jamais de la mémoire tenue).
pub const PERMUTATION_POOL: usize = 32;

impl Ff1GeometryCache {
    /// Cache vide de `capacity` géométries (ramené à [1, MAX_TYPES]) pour le jeu de codes `set`.
    pub fn new(set: Ff1CodeSet, capacity: usize) -> Ff1GeometryCache {
        let capacity = capacity.clamp(1, super::program::MAX_TYPES);
        Ff1GeometryCache {
            set,
            capacity,
            entries: Vec::with_capacity(capacity),
            pool: Vec::new(),
        }
    }

    /// Se souvient de la π `p` (référence faible).
    fn remember(&mut self, p: &Arc<Ff1Permutation>) {
        self.pool.retain(|w| w.strong_count() > 0);
        if self
            .pool
            .iter()
            .any(|w| w.upgrade().is_some_and(|q| Arc::ptr_eq(&q, p)))
        {
            return;
        }
        if self.pool.len() >= PERMUTATION_POOL {
            self.pool.remove(0);
        }
        self.pool.push(Arc::downgrade(p));
    }

    /// Géométrie du format `format`, construite SANS être rangée dans le cache (format validé
    /// avant toute allocation) ; sa π est reprise d'une géométrie du cache ou d'une π encore
    /// vivante construite par ce cache, de même `D`, sinon calculée (et retenue pour la suite).
    pub fn build(&mut self, format: Ff1Format) -> Result<Arc<Ff1Geometry>, FormatError> {
        let d = format.validate_in(self.set)?;
        let shared = self
            .entries
            .iter()
            .map(|g| Arc::clone(g.permutation()))
            .chain(self.pool.iter().filter_map(Weak::upgrade))
            .find(|p| p.len() == d);
        let geo = Arc::new(Ff1Geometry::new_sharing(format, self.set, shared.as_ref())?);
        self.remember(geo.permutation());
        Ok(geo)
    }

    /// Géométrie du format `format` : servie par le cache, sinon construite (format validé
    /// avant toute allocation ; π reprise d'une géométrie de même `D` du cache ou d'une π
    /// encore vivante issue du cache, voir [`Self::build`]).
    pub fn get(&mut self, format: Ff1Format) -> Result<Arc<Ff1Geometry>, FormatError> {
        if let Some(i) = self.entries.iter().position(|g| g.format == format) {
            let g = self.entries.remove(i);
            self.entries.push(Arc::clone(&g));
            return Ok(g);
        }
        format.validate_in(self.set)?;
        let screen = |f: &Ff1Format| (f.width, f.height, f.module);
        if self
            .entries
            .first()
            .is_some_and(|g| screen(&g.format) != screen(&format))
        {
            self.entries.clear();
        }
        let geo = self.build(format)?;
        if self.entries.len() == self.capacity {
            self.entries.remove(0);
        }
        self.entries.push(Arc::clone(&geo));
        Ok(geo)
    }

    /// Range la géométrie `geo`, déjà construite (reprise d'un autre cache), comme la plus
    /// récemment servie ; mêmes règles que [`Self::get`] : un autre écran ou un autre module
    /// vide le cache, au-delà de la capacité le moins récemment servi sort. Une géométrie de
    /// même `D` dont la π n'est pas celle de `geo` sort aussi (une π par cellule au plus : la
    /// borne de mémoire tient).
    pub fn insert(&mut self, geo: Arc<Ff1Geometry>) {
        let screen = |f: &Ff1Format| (f.width, f.height, f.module);
        if self
            .entries
            .first()
            .is_some_and(|g| screen(&g.format) != screen(&geo.format))
        {
            self.entries.clear();
        }
        self.remember(geo.permutation());
        let p = geo.permutation();
        self.entries.retain(|g| {
            g.format != geo.format
                && (g.permutation().len() != p.len() || Arc::ptr_eq(g.permutation(), p))
        });
        if self.entries.len() >= self.capacity {
            self.entries.remove(0);
        }
        self.entries.push(geo);
    }

    /// Géométrie du format `format` si elle est en cache (sans construire ni réordonner).
    pub fn peek(&self, format: &Ff1Format) -> Option<&Arc<Ff1Geometry>> {
        self.entries.iter().find(|g| g.format == *format)
    }

    /// Géométries en cache, de la moins récemment servie à la plus récente.
    pub fn geometries(&self) -> &[Arc<Ff1Geometry>] {
        &self.entries
    }

    /// Nombre de géométries en cache.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Vrai si le cache est vide.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Capacité (géométries au plus).
    pub fn capacity(&self) -> usize {
        self.capacity
    }

    /// Vide le cache (nouvelle session) ; le souvenir des π encore vivantes est gardé.
    pub fn clear(&mut self) {
        self.entries.clear();
    }

    /// Octets des permutations DISTINCTES tenues par le cache (π partagées comptées une fois).
    pub fn permutation_bytes(&self) -> usize {
        let mut seen: Vec<&Arc<Ff1Permutation>> = Vec::with_capacity(self.entries.len());
        for g in &self.entries {
            let p = g.permutation();
            if !seen.iter().any(|q| Arc::ptr_eq(q, p)) {
                seen.push(p);
            }
        }
        seen.iter().map(|p| p.bytes()).sum()
    }

    /// Octets des permutations DISTINCTES encore vivantes construites ou rangées par ce cache,
    /// où qu'elles soient tenues (cache, géométrie adoptée, géométrie étrangère, décodeurs,
    /// travaux en vol).
    pub fn live_permutation_bytes(&self) -> usize {
        let mut seen: Vec<Arc<Ff1Permutation>> = Vec::with_capacity(self.pool.len());
        let live = self
            .entries
            .iter()
            .map(|g| Arc::clone(g.permutation()))
            .chain(self.pool.iter().filter_map(Weak::upgrade));
        for p in live {
            if !seen.iter().any(|q| Arc::ptr_eq(q, &p)) {
                seen.push(p);
            }
        }
        seen.iter().map(|p| p.bytes()).sum()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Table D4 de l'ADR 0012 (CALCUL sur 1 102 500 et 1 282 050 cellules de données), plus le
    /// code 3 (décidé le 2026-12-03) et les codes expérimentaux 4 à 6 (jeu `WithExperimental` ;
    /// refusés par le jeu du produit). Feature `experimental` : la table mêle les deux jeux.
    #[cfg(feature = "experimental")]
    #[test]
    fn adr_table_d4_blocks_and_padding() {
        let f = |module, code| Ff1Format {
            width: 3200,
            height: 2000,
            module,
            cell_px: 2,
            code,
        };
        let want = [
            (20, 0, 1_102_500, 58, 16_740, 173),
            (20, 1, 1_102_500, 66, 8_484, 263),
            (20, 2, 1_102_500, 60, 17_220, 299),
            (12, 0, 1_282_050, 68, 9_090, 203),
            (12, 1, 1_282_050, 77, 5_698, 307),
            (12, 2, 1_282_050, 70, 15_890, 349),
            // Codes de rendement élevé (lot « hauts rendements ») : 3 décidé (réglage T),
            // 4 à 6 EXPÉRIMENTAUX.
            (20, 3, 1_102_500, 59, 6_516, 353),
            (20, 4, 1_102_500, 66, 12_708, 395),
            (20, 5, 1_102_500, 61, 2_060, 426),
            (20, 6, 1_102_500, 55, 14_820, 439),
            (12, 3, 1_282_050, 69, 306, 413),
            (12, 4, 1_282_050, 77, 10_626, 461),
            (12, 5, 1_282_050, 71, 1_210, 496),
            (12, 6, 1_282_050, 64, 16_386, 511),
        ];
        for (m, code, d, b, pad, sym) in want {
            let c = f(m, code)
                .capacity_in(Ff1CodeSet::WithExperimental)
                .unwrap();
            assert_eq!(
                (c.data_cells, c.blocks, c.padding, c.data_symbols),
                (d, b, pad, sym),
                "M = {m}, code {code}"
            );
            if code <= 3 {
                assert_eq!(f(m, code).capacity(), Ok(c));
            } else {
                assert_eq!(f(m, code).capacity(), Err(FormatError::Code(code)));
            }
        }
        assert_eq!(f(20, 0).capacity().unwrap().pilots, 17_500);
    }

    #[test]
    fn hostile_formats_are_refused_before_allocation() {
        let ok = Ff1Format::default_for(3200, 2000);
        assert_eq!(ok.module, 20);
        assert!(ok.validate().is_ok());
        // Code 3 (décidé le 2026-12-03) : admis par le jeu du produit.
        assert!(Ff1Format { code: 3, ..ok }.validate().is_ok());
        let bad = [
            (Ff1Format { code: 4, ..ok }, FormatError::Code(4)),
            (Ff1Format { code: 6, ..ok }, FormatError::Code(6)),
            (Ff1Format { code: 7, ..ok }, FormatError::Code(7)),
            (Ff1Format { code: 15, ..ok }, FormatError::Code(15)),
            (Ff1Format { module: 5, ..ok }, FormatError::Module(5)),
            (Ff1Format { module: 65, ..ok }, FormatError::Module(65)),
            (Ff1Format { cell_px: 1, ..ok }, FormatError::CellPx(1)),
            (Ff1Format { cell_px: 15, ..ok }, FormatError::CellPx(15)),
            // Révision FF1-H § 1.1 : seules 2, 3, 4, 6, 8 et 12 px sont admises.
            (Ff1Format { cell_px: 0, ..ok }, FormatError::CellPx(0)),
            (Ff1Format { cell_px: 5, ..ok }, FormatError::CellPx(5)),
            (Ff1Format { cell_px: 7, ..ok }, FormatError::CellPx(7)),
            (Ff1Format { cell_px: 9, ..ok }, FormatError::CellPx(9)),
            (Ff1Format { cell_px: 10, ..ok }, FormatError::CellPx(10)),
            (Ff1Format { cell_px: 11, ..ok }, FormatError::CellPx(11)),
            (Ff1Format { cell_px: 13, ..ok }, FormatError::CellPx(13)),
            (Ff1Format { cell_px: 14, ..ok }, FormatError::CellPx(14)),
            (
                Ff1Format { width: 0, ..ok },
                FormatError::ScreenOutOfRange {
                    width: 0,
                    height: 2000,
                },
            ),
            (
                Ff1Format {
                    width: u16::MAX,
                    ..ok
                },
                FormatError::ScreenOutOfRange {
                    width: u16::MAX,
                    height: 2000,
                },
            ),
            (Ff1Format { width: 1600, ..ok }, FormatError::ScreenTooSmall),
            (Ff1Format { height: 590, ..ok }, FormatError::ScreenTooSmall),
        ];
        for (f, e) in bad {
            assert_eq!(f.validate(), Err(e), "{f:?}");
            assert_eq!(Ff1Geometry::new(f).err(), Some(e));
        }
        // Codes expérimentaux : admis seulement sur demande explicite ; 7 à 15 jamais (feature
        // `experimental`).
        #[cfg(feature = "experimental")]
        let x = Ff1CodeSet::WithExperimental;
        #[cfg(feature = "experimental")]
        for code in 0u8..=6 {
            assert!(
                Ff1Format { code, ..ok }.validate_in(x).is_ok(),
                "code {code}"
            );
        }
        #[cfg(feature = "experimental")]
        for code in 7u8..=15 {
            let f = Ff1Format { code, ..ok };
            assert_eq!(f.validate_in(x), Err(FormatError::Code(code)));
            assert_eq!(
                Ff1Geometry::new_in(f, x).err(),
                Some(FormatError::Code(code))
            );
        }
        // 8192 × 8192 en 2 px : trop de cellules (refusé par le calcul, sans allocation).
        let big = Ff1Format::default_for(8192, 8192);
        assert!(matches!(big.validate(), Err(FormatError::TooManyCells(_))));
        // Le plus petit écran au module 6 n'a pas la place d'un bloc.
        let tiny = Ff1Format {
            width: 504,
            height: 180,
            module: 6,
            cell_px: 4,
            code: 0,
        };
        assert_eq!(tiny.validate(), Err(FormatError::NoBlock));
    }

    #[test]
    fn padding_cells_are_the_tail_of_the_permutation() {
        let g = Ff1Geometry::new(Ff1Format {
            width: 1280,
            height: 800,
            module: 8,
            cell_px: 2,
            code: 0,
        })
        .unwrap();
        let d = g.capacity.data_cells;
        assert_eq!(g.perm().len(), d);
        for (i, &p) in g.perm().iter().enumerate().step_by(997) {
            assert_eq!(g.inverse()[p as usize] as usize, i);
        }
        assert_eq!(g.padding_cells().len(), g.capacity.padding);
        let k = g.known_cells(b"TAG-0001", 3);
        assert_eq!(k.len(), g.capacity.padding);
        assert!(k.iter().all(|c| (c.cell as usize) < d && c.bit <= 1));
        assert_ne!(
            g.padding_bits(b"TAG-0001", 3),
            g.padding_bits(b"TAG-0001", 4)
        );
    }

    /// Table de capacité de la révision FF1-H § 1.1 (CALCUL, 3200 × 2000, M = 20 ;
    /// `apres_c0_ff1h_programmes.out` § 2) : `D`, pilotes, B / S aux codes 0, 1, 3, bourrage au
    /// code 3.
    #[test]
    fn revision_ff1h_capacity_table() {
        #[allow(clippy::type_complexity)]
        let want: [(u8, usize, usize, [(usize, usize); 3], usize); 6] = [
            (
                2,
                1_102_500,
                17_500,
                [(58, 173), (66, 263), (59, 353)],
                6_516,
            ),
            (3, 489_450, 7_839, [(26, 77), (29, 115), (26, 155)], 6_474),
            (4, 275_650, 4_350, [(14, 41), (16, 63), (14, 83)], 15_586),
            (6, 122_042, 1_914, [(6, 17), (7, 27), (6, 35)], 10_586),
            (8, 68_900, 1_100, [(3, 8), (4, 15), (3, 17)], 13_172),
            (12, 30_496, 493, [(1, 2), (1, 3), (1, 5)], 11_920),
        ];
        for (cell_px, d, pilots, bs, pad3) in want {
            for (code, (b, s)) in [0u8, 1, 3].into_iter().zip(bs) {
                let c = Ff1Format {
                    width: 3200,
                    height: 2000,
                    module: 20,
                    cell_px,
                    code,
                }
                .capacity()
                .unwrap();
                assert_eq!(
                    (c.data_cells, c.pilots, c.blocks, c.data_symbols),
                    (d, pilots, b, s),
                    "c = {cell_px}, code {code}"
                );
                if code == 3 {
                    assert_eq!(c.padding, pad3, "c = {cell_px}");
                }
            }
        }
    }

    /// Capacité par écran (révision FF1-H § 6 bis ; CALC § 9) : à M = 20, la cellule de 8 px n'a
    /// aucun bloc sur 1920 × 1080 (D = 15 886), celle de 12 px aucun sur 2560 × 1440
    /// (D = 15 238) ; sur 3840 × 2160, la cellule de 12 px a 2 blocs.
    #[test]
    fn large_cells_depend_on_the_screen() {
        let f = |width, height, cell_px| Ff1Format {
            width,
            height,
            module: 20,
            cell_px,
            code: 0,
        };
        for (w, h, c, d) in [(1920, 1080, 8, 15_886), (2560, 1440, 12, 15_238)] {
            assert_eq!(f(w, h, c).grid().unwrap().data_cells(), d);
            for code in 0..=3 {
                assert_eq!(
                    Ff1Format { code, ..f(w, h, c) }.validate(),
                    Err(FormatError::NoBlock),
                    "{w} × {h}, c = {c}, code {code}"
                );
            }
        }
        assert_eq!(f(3840, 2160, 12).capacity().unwrap().blocks, 2);
        assert!(f(1920, 1080, 6).capacity().unwrap().blocks >= 1);
    }

    /// π ne dépend que de `D` : les codes d'une même cellule partagent la MÊME π (`Arc`), égale
    /// à celle d'une géométrie construite seule ; une π de longueur fausse n'est jamais reprise.
    #[test]
    fn codes_of_one_cell_share_the_permutation() {
        let f = |cell_px, code| Ff1Format {
            width: 1280,
            height: 800,
            module: 8,
            cell_px,
            code,
        };
        let alone = Ff1Geometry::new(f(2, 3)).unwrap();
        let mut cache = Ff1GeometryCache::new(Ff1CodeSet::Decided, 6);
        let a = cache.get(f(2, 0)).unwrap();
        let b = cache.get(f(2, 3)).unwrap();
        let c = cache.get(f(3, 3)).unwrap();
        assert!(Arc::ptr_eq(a.permutation(), b.permutation()));
        assert!(!Arc::ptr_eq(a.permutation(), c.permutation()));
        assert_eq!(b.perm(), alone.perm());
        assert_eq!(b.inverse(), alone.inverse());
        assert_eq!(b.capacity, alone.capacity);
        assert_eq!(
            cache.permutation_bytes(),
            8 * (a.capacity.data_cells + c.capacity.data_cells)
        );
        // Reprise explicite : seulement à `D` égal.
        let d =
            Ff1Geometry::new_sharing(f(3, 0), Ff1CodeSet::Decided, Some(a.permutation())).unwrap();
        assert!(!Arc::ptr_eq(d.permutation(), a.permutation()));
        assert_eq!(d.perm(), c.perm());
        let e =
            Ff1Geometry::new_sharing(f(3, 1), Ff1CodeSet::Decided, Some(c.permutation())).unwrap();
        assert!(Arc::ptr_eq(e.permutation(), c.permutation()));
    }

    /// Cache d'une session : servi sans reconstruction, moins récemment servi évincé au-delà de
    /// la capacité, vidé par un autre écran ou un autre module, intact après un format refusé.
    #[test]
    fn session_cache_is_bounded_and_follows_the_screen() {
        let f = |width, module, cell_px, code| Ff1Format {
            width,
            height: 800,
            module,
            cell_px,
            code,
        };
        let mut cache = Ff1GeometryCache::new(Ff1CodeSet::Decided, 6);
        assert!(cache.is_empty());
        assert_eq!(cache.capacity(), 6);
        assert_eq!(Ff1GeometryCache::new(Ff1CodeSet::Decided, 0).capacity(), 1);
        assert_eq!(Ff1GeometryCache::new(Ff1CodeSet::Decided, 99).capacity(), 6);
        let types = [(2, 0), (2, 3), (3, 0), (3, 3), (4, 0), (4, 3)];
        let first: Vec<_> = types
            .iter()
            .map(|&(c, k)| cache.get(f(1280, 8, c, k)).unwrap())
            .collect();
        assert_eq!(cache.len(), 6);
        // Servie par le cache : même `Arc`.
        assert!(Arc::ptr_eq(
            &cache.get(f(1280, 8, 2, 0)).unwrap(),
            &first[0]
        ));
        // Format refusé : erreur, cache intact.
        assert_eq!(
            cache.get(f(1280, 8, 5, 0)).err(),
            Some(FormatError::CellPx(5))
        );
        assert_eq!(
            cache.get(f(1280, 8, 2, 9)).err(),
            Some(FormatError::Code(9))
        );
        assert_eq!(cache.len(), 6);
        // Septième format : le moins récemment servi (2, 3) sort ; (2, 0) vient d'être servi.
        cache.get(f(1280, 8, 6, 0)).unwrap();
        assert_eq!(cache.len(), 6);
        assert!(cache.peek(&f(1280, 8, 2, 3)).is_none());
        assert!(cache.peek(&f(1280, 8, 2, 0)).is_some());
        // Autre module, puis autre écran : nouvelle session, cache vidé.
        cache.get(f(1280, 10, 2, 0)).unwrap();
        assert_eq!(cache.len(), 1);
        cache.get(f(1920, 10, 2, 0)).unwrap();
        assert_eq!(cache.len(), 1);
        assert_eq!(cache.geometries()[0].format, f(1920, 10, 2, 0));
        cache.clear();
        assert!(cache.is_empty());
        assert_eq!(cache.permutation_bytes(), 0);
    }

    /// Non-régression (relecture A5) : une géométrie évincée mais encore tenue ailleurs garde
    /// sa π ; la reconstruire (même format ou autre code de la même cellule) reprend cette π au
    /// lieu d'en allouer une seconde de même `D`. Une π que plus personne ne tient est libérée.
    #[test]
    fn rebuilt_geometry_reuses_a_permutation_still_held_elsewhere() {
        let f = |cell_px, code| Ff1Format {
            width: 1280,
            height: 800,
            module: 8,
            cell_px,
            code,
        };
        let mut cache = Ff1GeometryCache::new(Ff1CodeSet::Decided, 2);
        let held = cache.get(f(2, 3)).unwrap();
        // Rotation : (2, 3) est évincé, mais tenu par `held`.
        for (c, k) in [(3, 0), (4, 0), (3, 1), (4, 1)] {
            cache.get(f(c, k)).unwrap();
        }
        assert!(cache.peek(&f(2, 3)).is_none());
        let again = cache.get(f(2, 0)).unwrap();
        assert!(Arc::ptr_eq(again.permutation(), held.permutation()));
        let same = cache.get(f(2, 3)).unwrap();
        assert!(!Arc::ptr_eq(&same, &held), "géométrie reconstruite");
        assert!(Arc::ptr_eq(same.permutation(), held.permutation()));
        // `build` (géométrie adoptée hors cache) partage aussi.
        let built = cache.build(f(2, 1)).unwrap();
        assert!(Arc::ptr_eq(built.permutation(), held.permutation()));
        // Mesure : chaque π vivante une fois ; celles de 3 et 4 px, évincées et tenues par
        // personne, sont libérées et ne comptent pas.
        let d2 = held.permutation().bytes();
        assert_eq!(cache.len(), 2);
        assert_eq!(cache.permutation_bytes(), d2);
        assert_eq!(cache.live_permutation_bytes(), d2);
        // Plus personne ne tient rien : tout est libéré.
        drop((held, again, same, built));
        cache.clear();
        assert_eq!(cache.live_permutation_bytes(), 0);
        assert!(cache.pool.len() <= PERMUTATION_POOL);
    }

    /// Borne de mémoire des permutations (révision FF1-H § 6 ; CALC § 10) : à `(L, H, M)` fixés,
    /// la somme des π des cellules admises reste sous [`SESSION_PERM_BYTES_BOUND`] (pire cas :
    /// 3 px au plafond de `MAX_DATA_CELLS`, 2 px refusé) ; balayage des écrans (pas de 64 px,
    /// plus les deux pires cas connus) et des modules, sans allocation, puis construction réelle
    /// du pire cas ; avec la géométrie « étrangère » (1 au plus), 97 Mio.
    #[test]
    fn permutation_memory_stays_under_the_written_bound() {
        const SESSION_BOUND: usize = SESSION_PERM_BYTES_BOUND;
        const FOREIGN_BOUND: usize = GEOMETRY_PERM_BYTES_BOUND;
        assert_eq!(FOREIGN_BOUND, 32 << 20);
        let set = Ff1CodeSet::Decided;
        let sum = |w: u16, h: u16, m: u8| -> usize {
            CELLS_PX
                .iter()
                .filter_map(|&c| {
                    Ff1Format {
                        width: w,
                        height: h,
                        module: m,
                        cell_px: c,
                        code: 0,
                    }
                    .validate_in(set)
                    .ok()
                })
                .map(|d| 8 * d)
                .sum()
        };
        let mut worst = (0usize, 0u16, 0u16, 0u8);
        let mut check = |w: u16, h: u16, m: u8| {
            let s = sum(w, h, m);
            assert!(s <= SESSION_BOUND, "{w} × {h}, M = {m} : {s}");
            if s > worst.0 {
                worst = (s, w, h, m);
            }
        };
        for m in [6u8, 7, 8, 10, 12, 16, 20, 24, 32, 48, 64] {
            for w in (504..=8192u16).step_by(64) {
                for h in (180..=8192u16).step_by(64) {
                    check(w, h, m);
                }
            }
        }
        // Pires cas trouvés par un balayage au pas de 8 px de tous les modules (hors suite :
        // 17 s) et par celui-ci ; tous deux au-dessus des 64,5 Mio approchés du CALC § 10.
        check(8120, 5044, 10);
        check(5592, 7224, 8);
        assert_eq!(sum(5592, 7224, 8), 67_643_384);
        assert!(sum(8120, 5044, 10) > 129 << 19);
        let (s, w, h, m) = worst;
        assert_eq!((w, h, m), (5592, 7224, 8));
        // Construction réelle : un type par cellule admise (code 0), complété au code 3 des
        // plus petites cellules jusqu'à six types ; la mesure du cache égale la somme balayée.
        let mut cache = Ff1GeometryCache::new(set, 6);
        let fmt = |cell_px, code| Ff1Format {
            width: w,
            height: h,
            module: m,
            cell_px,
            code,
        };
        let admitted: Vec<u8> = CELLS_PX
            .into_iter()
            .filter(|&c| fmt(c, 0).validate_in(set).is_ok())
            .collect();
        for &c in &admitted {
            cache.get(fmt(c, 0)).unwrap();
        }
        for &c in admitted.iter().take(6 - admitted.len()) {
            cache.get(fmt(c, 3)).unwrap();
        }
        assert_eq!(cache.len(), 6);
        assert_eq!(cache.permutation_bytes(), s);
        assert!(cache.permutation_bytes() <= SESSION_BOUND);
        // Géométrie étrangère (cache de 1), grand format (5120 × 2880 en 2 px, module 6) ; sa
        // borne de 32 Mio vient de `MAX_DATA_CELLS`.
        let mut foreign = Ff1GeometryCache::new(set, 1);
        let big = Ff1Format {
            width: 5120,
            height: 2880,
            module: 6,
            cell_px: 2,
            code: 0,
        };
        foreign.get(big).unwrap();
        assert!(foreign.permutation_bytes() <= FOREIGN_BOUND);
        assert!(
            cache.permutation_bytes() + foreign.permutation_bytes()
                <= SESSION_BOUND + FOREIGN_BOUND
        );
        assert_eq!(SESSION_BOUND + FOREIGN_BOUND, 97 << 20);
        // Alternance hostile de formats concordants (écrans, modules, cellules) : jamais plus
        // de six géométries ni plus que la borne.
        let mut hostile = Ff1GeometryCache::new(set, 6);
        for i in 0..60usize {
            let f = Ff1Format {
                width: [1280, 1920][i % 2],
                height: 1200,
                module: [8, 8, 10][i % 3],
                cell_px: CELLS_PX[i % 6],
                code: (i % 4) as u8,
            };
            let _ = hostile.get(f);
            assert!(hostile.len() <= 6);
            assert!(hostile.permutation_bytes() <= SESSION_BOUND);
        }
    }
}
