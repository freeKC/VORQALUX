//! Rendu d'un état FF1 en image luma (côté émission, ADR 0012 D1, D3, D4), sans fenêtre ni E/S.
//!
//! [`Ff1Renderer::render_state`] : `B` charges utiles (une par bloc, `8 + 256·m` octets) →
//! `BlockCodec::encode_into` (CRC32C, LDPC, brouillage de graine
//! [`super::scramble_seed`]`(étiquette, compteur, j)`) dans le flux, bits de bourrage connus en
//! fin de flux, permutation π (cellule de données `c` ← `flux[π⁻¹(c)]`), puis peinture de
//! l'image `L × H` (un octet par pixel, codes sRGB : la luminance R = V = B de l'émetteur).
//!
//! Éléments communs avec lab-frame v2 (`FORMAT.md` §3 à §5), peints exactement comme le labo
//! (contrôle par `ff1-labreplay render-check`) : fond 188, anneaux blancs et marqueurs ArUco
//! 0..3 (`vq_p0::aruco`), rampes (noir, niveau 0, niveau 1, blanc), règles (12 bandes,
//! `gray(compteur mod 64)`), grille centrée et pilotes au pas 8. Seuls changent : la position des
//! bandeaux (ancrés à `x = 10M`), leur contenu (bandeau FF1), les niveaux des pilotes et le
//! contenu des cellules de données.
//!
//! Le gabarit fixe (fond, marqueurs, rampes) est peint une fois ; chaque état réécrit bandeaux,
//! règles et grille dans le même tampon. Tampons réutilisés d'un état à l'autre : image, flux,
//! cellules, niveaux des pilotes et (mode mire) charges : aucune allocation proportionnelle à
//! l'image ou au flux par état (contrôlé par lecture du code ; un allocateur compteur exigerait
//! `unsafe`, interdit dans le dépôt). Restent celles que `rayon` peut faire en interne en mode
//! parallèle.
//!
//! Coût (TEST, `ff1_bench render`, `research/reports/FF1_L3_format.md` §5.7) : le mode parallèle
//! sur le pool global de `rayon` (un fil par cœur) est le plus rapide au repos mais le plus
//! exposé à la charge de la machine (un fil retardé retarde l'état : p99 jusqu'à 282 ms sous
//! charge) ; un seul fil ([`Ff1Renderer::set_parallel`]) est le plus lent en médiane mais le
//! seul resté sous 66 ms au p99 dans tous les réglages mesurés ; un pool borné
//! ([`Ff1Renderer::set_thread_pool`]) est entre les deux.
//!
//! Features (MIG-9a, `docs/product/SDK_ARCHITECTURE.md` § 17), actives par défaut : `rayon`
//! (mode parallèle et pool dédié ; sans elle, rendu sur le fil appelant par le chemin séquentiel
//! existant, `set_parallel` sans effet, pas de `set_thread_pool`) et `timing` (durées
//! [`Ff1Renderer::last`] ; sans elle, aucune lecture d'horloge et `last` reste à
//! `RenderTimes::default()`). Les images rendues sont les mêmes avec et sans ces features.
//!
//! Session à types mêlés (ADR 0012, révision FF1-H § 2 et § 3 ; lot A5) :
//! [`Ff1Renderer::new_typed`] prend une géométrie par type (même écran, même module ; π
//! partagée par cellule si les géométries ont été construites avec
//! [`Ff1Geometry::new_sharing`] ou un [`super::Ff1GeometryCache`]) et les drapeaux de session
//! mêlée ([`super::FLAG_MIXED`] et la période) ; [`Ff1Renderer::render_typed`] rend l'état d'un
//! type donné, son bandeau annonçant SA cellule et SON code. Les tampons sont dimensionnés au
//! plus grand type (aucune allocation par état).

use std::fmt;
use std::sync::Arc;
#[cfg(feature = "timing")]
use std::time::Instant;

#[cfg(feature = "rayon")]
use rayon::prelude::*;
use vq_softfec::EncodeError;

use super::banner::Ff1Header;
use super::geometry::{Ff1Geometry, FormatError};
use super::program::MAX_TYPES;
use super::{
    flags_valid, mire_payload_into, pad_bit, pilot_levels_into, scramble_seed, stream_key,
    FLAG_MIRE, FLAG_MIXED, LEVEL_CODES, RAMP, STREAM_PAD,
};
use crate::header::HEADER_BITS;
use crate::labgen;
use crate::layout::{FrameLayout, Rect, HEADER_COLS, RULER_BITS};

/// Fond de la trame (`FORMAT.md` §3).
pub const BACKGROUND: u8 = 188;

/// Rendu refusé.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RenderError {
    /// Nombre de charges différent du nombre de blocs par état.
    BlockCount {
        /// Blocs par état.
        expected: usize,
        /// Charges reçues.
        got: usize,
    },
    /// Charge de longueur fausse.
    Payload {
        /// Bloc.
        block: usize,
        /// Erreur du codec.
        error: EncodeError,
    },
    /// Drapeaux inconnus ou incohérents, ou mode mire avec une étiquette non nulle.
    Session,
    /// Format refusé.
    Format(FormatError),
    /// Types refusés : aucune géométrie, plus de [`MAX_TYPES`], écrans ou modules différents,
    /// type répété, plusieurs types sans `FLAG_MIXED`, ou indice de type hors bornes.
    Types,
}

impl fmt::Display for RenderError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RenderError::BlockCount { expected, got } => {
                write!(f, "{got} charges au lieu de {expected} blocs par état")
            }
            RenderError::Payload { block, error } => write!(f, "bloc {block} : {error}"),
            RenderError::Session => write!(f, "drapeaux ou étiquette refusés"),
            RenderError::Format(e) => write!(f, "{e}"),
            RenderError::Types => write!(f, "types de la session refusés"),
        }
    }
}

impl std::error::Error for RenderError {}

/// Durées du dernier rendu (ms, horloge murale).
#[derive(Clone, Copy, Debug, Default)]
pub struct RenderTimes {
    /// Codage LDPC des blocs et bourrage.
    pub encode_ms: f64,
    /// Permutation π.
    pub interleave_ms: f64,
    /// Peinture (gabarit, bandeaux, règles, grille).
    pub paint_ms: f64,
    /// Total.
    pub total_ms: f64,
}

/// Rendu des états d'une session d'émission (format ou types, drapeaux, étiquette fixés).
pub struct Ff1Renderer {
    /// Une géométrie par type (indice = rang du type dans le programme) ; une seule à un type.
    geos: Vec<Arc<Ff1Geometry>>,
    flags: u8,
    tag: [u8; 8],
    #[cfg_attr(not(feature = "rayon"), allow(dead_code))]
    parallel: bool,
    #[cfg(feature = "rayon")]
    pool: Option<Arc<rayon::ThreadPool>>,
    template: Vec<u8>,
    image: Vec<u8>,
    stream: Vec<u8>,
    cells: Vec<u8>,
    levels: Vec<u8>,
    mire: Vec<u8>,
    /// Durées du dernier rendu.
    pub last: RenderTimes,
}

fn fill(img: &mut [u8], w: usize, r: Rect, v: u8) {
    for y in r.y0 as usize..r.y1 as usize {
        img[y * w + r.x0 as usize..y * w + r.x1 as usize].fill(v);
    }
}

/// Gabarit fixe de la trame `l` : fond, anneaux blancs, marqueurs, rampes.
pub(crate) fn template(l: &FrameLayout) -> Vec<u8> {
    let (w, h) = (l.width as usize, l.height as usize);
    let mut t = vec![BACKGROUND; w * h];
    let m = l.module;
    for id in 0..4 {
        fill(&mut t, w, l.marker_quiet[id], 255);
        let r = l.marker[id];
        for j in 0..6u32 {
            for i in 0..6u32 {
                let white =
                    vq_p0::aruco::marker_cell_white(id, i as usize, j as usize).unwrap_or(true);
                let (x0, y0) = (r.x0 + i * m, r.y0 + j * m);
                fill(
                    &mut t,
                    w,
                    Rect::new(x0, y0, x0 + m, y0 + m),
                    if white { 255 } else { 0 },
                );
            }
        }
    }
    for band in 0..2 {
        for (j, e) in RAMP.iter().enumerate() {
            fill(
                &mut t,
                w,
                l.ramp_patch(band, RAMP.len() as u32, j as u32),
                e.0,
            );
        }
    }
    t
}

impl Ff1Renderer {
    /// Rendu pour la géométrie `geo`, les drapeaux `flags` et l'étiquette `tag` (nulle en mode
    /// mire). Drapeaux admis : ceux que le bandeau admet ([`super::flags_valid`]) ; avec
    /// [`FLAG_MIXED`], ce rendu ne produit que les états du seul type de `geo`.
    pub fn new(geo: Arc<Ff1Geometry>, flags: u8, tag: [u8; 8]) -> Result<Ff1Renderer, RenderError> {
        Ff1Renderer::new_typed(vec![geo], flags, tag)
    }

    /// Rendu d'une session à types mêlés : une géométrie par type (ordre du programme ; de 1 à
    /// [`MAX_TYPES`], même écran et même module, types distincts), drapeaux `flags` (au moins
    /// deux types exigent [`FLAG_MIXED`]) et étiquette `tag`.
    pub fn new_typed(
        geos: Vec<Arc<Ff1Geometry>>,
        flags: u8,
        tag: [u8; 8],
    ) -> Result<Ff1Renderer, RenderError> {
        if !flags_valid(flags) || (flags & FLAG_MIRE != 0 && tag != [0; 8]) {
            return Err(RenderError::Session);
        }
        let Some(geo) = geos.first().map(Arc::clone) else {
            return Err(RenderError::Types);
        };
        let screen = |g: &Ff1Geometry| (g.format.width, g.format.height, g.format.module);
        let distinct = geos.iter().enumerate().all(|(i, g)| {
            geos[..i]
                .iter()
                .all(|h| (h.format.cell_px, h.format.code) != (g.format.cell_px, g.format.code))
        });
        if geos.len() > MAX_TYPES
            || (geos.len() > 1 && flags & FLAG_MIXED == 0)
            || !distinct
            || geos.iter().any(|g| screen(g) != screen(&geo))
        {
            return Err(RenderError::Types);
        }
        let l = &geo.layout;
        let t = template(l);
        // Tampons au plus grand type (cellules de données, pilotes).
        let d = geos
            .iter()
            .map(|g| g.capacity.data_cells)
            .max()
            .unwrap_or(0);
        let pilots = geos.iter().map(|g| g.grid.pilot_count()).max().unwrap_or(0);
        Ok(Ff1Renderer {
            image: t.clone(),
            template: t,
            stream: vec![0; d],
            cells: vec![0; d],
            levels: vec![0; pilots],
            mire: Vec::new(),
            geos,
            flags,
            tag,
            parallel: true,
            #[cfg(feature = "rayon")]
            pool: None,
            last: RenderTimes::default(),
        })
    }

    /// Codage et peinture en parallèle (`rayon`, défaut) ou sur le seul fil appelant. Sans la
    /// feature `rayon` : sans effet, rendu sur le fil appelant.
    pub fn set_parallel(&mut self, parallel: bool) {
        self.parallel = parallel;
    }

    /// Pool de fils du mode parallèle : `None` (défaut) = pool global de `rayon` ; un pool
    /// dédié et borné isole le rendu des autres calculs du processus et limite le nombre de
    /// fils qu'un retard de l'ordonnanceur peut bloquer. Feature `rayon`.
    #[cfg(feature = "rayon")]
    pub fn set_thread_pool(&mut self, pool: Option<Arc<rayon::ThreadPool>>) {
        self.pool = pool;
    }

    /// Géométrie (celle du premier type en session mêlée).
    pub fn geometry(&self) -> &Arc<Ff1Geometry> {
        &self.geos[0]
    }

    /// Géométrie du type `t` (ordre du programme).
    pub fn geometry_of(&self, t: usize) -> Option<&Arc<Ff1Geometry>> {
        self.geos.get(t)
    }

    /// Nombre de types (1 à un type).
    pub fn type_count(&self) -> usize {
        self.geos.len()
    }

    /// Drapeaux du bandeau.
    pub fn flags(&self) -> u8 {
        self.flags
    }

    /// Bandeau de l'état `counter` (premier type en session mêlée).
    pub fn header(&self, counter: u32) -> Ff1Header {
        self.header_of(0, counter)
    }

    /// Bandeau de l'état `counter` du type `t` : SA cellule et SON code (octet [7]) ; premier
    /// type si `t` est hors bornes.
    pub fn header_of(&self, t: usize, counter: u32) -> Ff1Header {
        Ff1Header {
            format: self.geos.get(t).unwrap_or(&self.geos[0]).format,
            flags: self.flags,
            counter,
            tag: self.tag,
        }
    }

    /// Dernière image rendue (`L × H` octets, ligne-major, sans bourrage).
    pub fn image(&self) -> &[u8] {
        &self.image
    }

    /// Image de l'état `counter` portant les charges `payloads` (exactement `B` charges de
    /// `8 + 256·m` octets ; voir [`super::packet`]). Rend le tampon interne, réécrit à chaque
    /// appel. En session mêlée : état du premier type ([`Self::render_typed`]).
    pub fn render_state(&mut self, counter: u32, payloads: &[&[u8]]) -> Result<&[u8], RenderError> {
        self.render_typed(0, counter, payloads)
    }

    /// Image de l'état `counter` du type `t` (ordre du programme) portant les charges
    /// `payloads` (exactement `B_t` charges de `8 + 256·m_t` octets).
    pub fn render_typed(
        &mut self,
        t: usize,
        counter: u32,
        payloads: &[&[u8]],
    ) -> Result<&[u8], RenderError> {
        let cap = self.geos.get(t).ok_or(RenderError::Types)?.capacity;
        if payloads.len() != cap.blocks {
            return Err(RenderError::BlockCount {
                expected: cap.blocks,
                got: payloads.len(),
            });
        }
        self.render_with(t, counter, |j| payloads[j])?;
        Ok(&self.image)
    }

    /// Image de l'état `counter` du mode mire (charges publiques [`super::mire_payload`],
    /// écrites dans un tampon réutilisé).
    pub fn render_mire(&mut self, counter: u32) -> Result<&[u8], RenderError> {
        if self.flags & FLAG_MIRE == 0 {
            return Err(RenderError::Session);
        }
        let (b, p) = (self.geos[0].capacity.blocks, self.geos[0].payload_len());
        let mut mire = std::mem::take(&mut self.mire);
        // Alloué au premier état seulement.
        mire.resize(b * p, 0);
        for (j, chunk) in mire.chunks_mut(p).enumerate() {
            mire_payload_into(&self.tag, counter, j as u16, chunk);
        }
        let r = self.render_with(0, counter, |j| &mire[j * p..(j + 1) * p]);
        self.mire = mire;
        r?;
        Ok(&self.image)
    }

    /// Rendu (type `t`, indice déjà contrôlé) sur le pool choisi ([`Self::set_thread_pool`]).
    #[cfg(feature = "rayon")]
    fn render_with<'p, F>(&mut self, t: usize, counter: u32, payload: F) -> Result<(), RenderError>
    where
        F: Fn(usize) -> &'p [u8] + Sync,
    {
        let geo = Arc::clone(&self.geos[t]);
        match self.pool.clone() {
            Some(pool) if self.parallel => {
                pool.install(|| self.render_inner(&geo, counter, &payload))
            }
            _ => self.render_inner(&geo, counter, &payload),
        }
    }

    /// Rendu (type `t`, indice déjà contrôlé) sur le fil appelant (sans la feature `rayon`).
    #[cfg(not(feature = "rayon"))]
    fn render_with<'p, F>(&mut self, t: usize, counter: u32, payload: F) -> Result<(), RenderError>
    where
        F: Fn(usize) -> &'p [u8] + Sync,
    {
        let geo = Arc::clone(&self.geos[t]);
        self.render_inner(&geo, counter, &payload)
    }

    fn render_inner<'p, F>(
        &mut self,
        geo: &Ff1Geometry,
        counter: u32,
        payload: &F,
    ) -> Result<(), RenderError>
    where
        F: Fn(usize) -> &'p [u8] + Sync,
    {
        #[cfg(feature = "timing")]
        let t0 = Instant::now();
        let cap = geo.capacity;
        let n = cap.n;
        let d = cap.data_cells;
        let codec = &geo.codec;
        let tag = self.tag;
        let coded = &mut self.stream[..cap.blocks * n];
        let enc = |(j, out): (usize, &mut [u8])| {
            codec
                .encode_into(payload(j), scramble_seed(&tag, counter, j as u16), out)
                .map_err(|error| RenderError::Payload { block: j, error })
        };
        #[cfg(feature = "rayon")]
        if self.parallel {
            coded.par_chunks_mut(n).enumerate().try_for_each(enc)?;
        } else {
            coded.chunks_mut(n).enumerate().try_for_each(enc)?;
        }
        #[cfg(not(feature = "rayon"))]
        {
            coded.chunks_mut(n).enumerate().try_for_each(enc)?;
        }
        let key = stream_key(&self.tag, counter, STREAM_PAD);
        for (k, b) in self.stream[cap.blocks * n..d].iter_mut().enumerate() {
            *b = pad_bit(key, k as u64);
        }
        #[cfg(feature = "timing")]
        let t1 = Instant::now();
        let (stream, inv) = (&self.stream[..d], geo.inverse());
        #[cfg(feature = "rayon")]
        if self.parallel {
            self.cells[..d]
                .par_iter_mut()
                .zip(inv.par_iter())
                .for_each(|(c, &i)| *c = stream[i as usize]);
        } else {
            for (c, &i) in self.cells[..d].iter_mut().zip(inv) {
                *c = stream[i as usize];
            }
        }
        #[cfg(not(feature = "rayon"))]
        for (c, &i) in self.cells[..d].iter_mut().zip(inv) {
            *c = stream[i as usize];
        }
        #[cfg(feature = "timing")]
        let t2 = Instant::now();
        self.paint(geo, counter);
        #[cfg(feature = "timing")]
        let t3 = Instant::now();
        #[cfg(feature = "timing")]
        {
            self.last = RenderTimes {
                encode_ms: (t1 - t0).as_secs_f64() * 1e3,
                interleave_ms: (t2 - t1).as_secs_f64() * 1e3,
                paint_ms: (t3 - t2).as_secs_f64() * 1e3,
                total_ms: (t3 - t0).as_secs_f64() * 1e3,
            };
        }
        Ok(())
    }

    fn paint(&mut self, geo: &Ff1Geometry, counter: u32) {
        let bits = Ff1Header {
            format: geo.format,
            flags: self.flags,
            counter,
            tag: self.tag,
        }
        .bits();
        let pilots = geo.grid.pilot_count();
        pilot_levels_into(&self.tag, counter, &mut self.levels[..pilots]);
        self.image.copy_from_slice(&self.template);
        paint_state(
            &mut self.image,
            &StatePaint {
                geo,
                bits: &bits,
                counter,
                levels: &self.levels[..pilots],
                cells: &self.cells,
                parallel: self.parallel,
            },
        );
    }
}

/// Ce qui change d'un état à l'autre, pour [`paint_state`].
pub(crate) struct StatePaint<'a> {
    /// Trame et grille de l'état.
    pub geo: &'a Ff1Geometry,
    /// 256 bits des bandeaux.
    pub bits: &'a [bool; HEADER_BITS],
    /// Compteur (règles).
    pub counter: u32,
    /// Niveaux des pilotes.
    pub levels: &'a [u8],
    /// Bits des cellules de données (au moins `D`).
    pub cells: &'a [u8],
    /// Peinture en parallèle (sans effet sans la feature `rayon`).
    #[cfg_attr(not(feature = "rayon"), allow(dead_code))]
    pub parallel: bool,
}

/// Peint bandeaux, règles et grille de l'état `s` dans `img`, qui contient le gabarit ([`template`]).
pub(crate) fn paint_state(img: &mut [u8], s: &StatePaint<'_>) {
    let (geo, bits, counter) = (s.geo, s.bits, s.counter);
    let (levels, cells) = (s.levels, s.cells);
    let l = &geo.layout;
    let w = l.width as usize;
    let m = l.module;
    // Bandeaux (haut et bas, même message).
    for r in l.header {
        for row in 0..4u32 {
            let y0 = (r.y0 + row * m) as usize;
            for col in 0..HEADER_COLS {
                let b = bits[(row * HEADER_COLS + col) as usize];
                let x0 = (r.x0 + col * m) as usize;
                for y in y0..y0 + m as usize {
                    img[y * w + x0..y * w + x0 + m as usize].fill(if b { 255 } else { 0 });
                }
            }
        }
    }
    // Règles : gray(compteur mod 64), bande 2i = bit 5 − i, bande 2i + 1 = complément.
    let code = labgen::gray(counter % 64);
    let (stripe, off) = l.ruler_stripe();
    for r in l.ruler {
        let y = r.y0 as usize;
        for k in 0..2 * RULER_BITS {
            let bit = (code >> (RULER_BITS - 1 - k / 2)) & 1 == 1;
            let white = if k % 2 == 0 { bit } else { !bit };
            let x0 = (r.x0 + off + k * stripe) as usize;
            img[y * w + x0..y * w + x0 + stripe as usize].fill(if white { 255 } else { 0 });
        }
        let (a, b) = (r.x0 as usize, r.x1 as usize);
        for yy in r.y0 as usize + 1..r.y1 as usize {
            img.copy_within(y * w + a..y * w + b, yy * w + a);
        }
    }
    // Grille : pilotes et cellules de données, rangée de cellules par rangée.
    let g = geo.grid;
    let c = g.cell_px as usize;
    let (gx0, gy0) = (g.x0 as usize, g.y0 as usize);
    let span = g.cols as usize * c;
    let region = &mut img[gy0 * w..(gy0 + g.rows as usize * c) * w];
    let paint_row = |(cy, chunk): (usize, &mut [u8])| {
        let cy32 = cy as u32;
        let mut ord = g.data_row_start(cy32);
        let row = &mut chunk[gx0..gx0 + span];
        for cx in 0..g.cols {
            let bit = match g.pilot_at(cx, cy32) {
                Some(p) => levels[p as usize],
                None => {
                    ord += 1;
                    cells[ord - 1]
                }
            };
            let x = cx as usize * c;
            row[x..x + c].fill(LEVEL_CODES[usize::from(bit & 1)]);
        }
        for r in 1..c {
            chunk.copy_within(gx0..gx0 + span, r * w + gx0);
        }
    };
    #[cfg(feature = "rayon")]
    if s.parallel {
        region.par_chunks_mut(c * w).enumerate().for_each(paint_row);
    } else {
        region.chunks_mut(c * w).enumerate().for_each(paint_row);
    }
    #[cfg(not(feature = "rayon"))]
    {
        region.chunks_mut(c * w).enumerate().for_each(paint_row);
    }
}

/// Rendu unique (sans tampon réutilisé) de l'état décrit par `header` portant `payloads` :
/// construit la géométrie, puis [`Ff1Renderer::render_state`].
pub fn render_state(header: &Ff1Header, payloads: &[&[u8]]) -> Result<Vec<u8>, RenderError> {
    let geo = Arc::new(Ff1Geometry::new(header.format).map_err(RenderError::Format)?);
    let mut r = Ff1Renderer::new(geo, header.flags, header.tag)?;
    r.render_state(header.counter, payloads).map(<[u8]>::to_vec)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::{Ff1CodeSet, Ff1Format};
    use crate::{mixed_flags, Ff1Program};

    const TAG: [u8; 8] = *b"A5-MIXTE";

    /// Charges de longueur exacte, contenu dépendant du type, du compteur et du bloc.
    fn payloads(geo: &Ff1Geometry, counter: u32, t: usize) -> Vec<Vec<u8>> {
        (0..geo.capacity.blocks)
            .map(|j| {
                (0..geo.payload_len())
                    .map(|i| (i as u32 ^ counter.rotate_left(j as u32) ^ (t as u32 * 77)) as u8)
                    .collect()
            })
            .collect()
    }

    /// Bandeau du haut relu au centre de ses cellules de module.
    fn read_banner(img: &[u8], geo: &Ff1Geometry) -> Ff1Header {
        let l = &geo.layout;
        let (w, m) = (l.width as usize, l.module);
        let r = l.header[0];
        let mut bits = Vec::new();
        for row in 0..4u32 {
            for col in 0..HEADER_COLS {
                let (x, y) = (r.x0 + col * m + m / 2, r.y0 + row * m + m / 2);
                bits.push(img[y as usize * w + x as usize] > 128);
            }
        }
        Ff1Header::decode_bits(&bits).expect("bandeau lisible")
    }

    /// Géométries des types d'un programme sur 1280 × 800, M = 8, π partagée par cellule.
    fn geos(text: &str) -> (Ff1Program, Vec<Arc<Ff1Geometry>>) {
        let p = Ff1Program::parse(text, Ff1CodeSet::Decided).unwrap();
        let mut cache = crate::Ff1GeometryCache::new(Ff1CodeSet::Decided, p.len());
        let g = p
            .formats(1280, 800, 8)
            .into_iter()
            .map(|f| cache.get(f).unwrap())
            .collect();
        (p, g)
    }

    /// Révision FF1-H § 2 et § 3 (ligne 6 bis) : chaque état d'une session mêlée est l'image
    /// exacte du rendu unique de SON bandeau (sa cellule, son code, les drapeaux de session
    /// mêlée), en alternant des types de capacités différentes dans les mêmes tampons ; le
    /// bandeau relu porte le type de l'état ; π est partagée entre les codes d'une cellule.
    #[test]
    fn mixed_session_renders_each_state_with_its_own_type() {
        let (prog, g) = geos("c2:3x8,c3:0x4,c2:0x4");
        assert!(Arc::ptr_eq(g[0].permutation(), g[2].permutation()));
        let flags = prog.flags();
        assert_eq!(flags, mixed_flags(16).unwrap());
        let mut r = Ff1Renderer::new_typed(g.clone(), flags, TAG).unwrap();
        assert_eq!((r.type_count(), r.flags()), (3, flags));
        r.set_parallel(false);
        for counter in [u32::MAX - 1, u32::MAX, 0, 1, 2, 3, 17, 40] {
            let t = prog.type_index_at(counter);
            let pl = payloads(&g[t], counter, t);
            let refs: Vec<&[u8]> = pl.iter().map(Vec::as_slice).collect();
            let header = r.header_of(t, counter);
            assert_eq!((header.format, header.flags), (g[t].format, flags));
            let img = r.render_typed(t, counter, &refs).unwrap().to_vec();
            assert_eq!(img, render_state(&header, &refs).unwrap(), "état {counter}");
            assert_eq!(read_banner(&img, &g[t]), header);
        }
        // Mode parallèle : mêmes images.
        let mut par = Ff1Renderer::new_typed(g.clone(), flags, TAG).unwrap();
        par.set_parallel(true);
        for counter in [5u32, 6, 7] {
            let t = prog.type_index_at(counter);
            let pl = payloads(&g[t], counter, t);
            let refs: Vec<&[u8]> = pl.iter().map(Vec::as_slice).collect();
            let a = par.render_typed(t, counter, &refs).unwrap().to_vec();
            assert_eq!(a, r.render_typed(t, counter, &refs).unwrap());
        }
    }

    /// Une session à un type ne change pas : même image avec `new` et `new_typed` d'une seule
    /// géométrie ; les drapeaux mêlés ne changent que le bandeau.
    #[test]
    fn single_type_rendering_is_unchanged() {
        let f = Ff1Format {
            width: 1280,
            height: 800,
            module: 8,
            cell_px: 2,
            code: 1,
        };
        let geo = Arc::new(Ff1Geometry::new(f).unwrap());
        let pl = payloads(&geo, 9, 0);
        let refs: Vec<&[u8]> = pl.iter().map(Vec::as_slice).collect();
        let mut a = Ff1Renderer::new(Arc::clone(&geo), 0, TAG).unwrap();
        let mut b = Ff1Renderer::new_typed(vec![Arc::clone(&geo)], 0, TAG).unwrap();
        let ia = a.render_state(9, &refs).unwrap().to_vec();
        assert_eq!(ia, b.render_typed(0, 9, &refs).unwrap());
        let mut m = Ff1Renderer::new(Arc::clone(&geo), mixed_flags(64).unwrap(), TAG).unwrap();
        let im = m.render_state(9, &refs).unwrap().to_vec();
        let l = &geo.layout;
        let w = l.width as usize;
        let in_banner = |i: usize| {
            let (x, y) = ((i % w) as u32, (i / w) as u32);
            l.header
                .iter()
                .any(|r| x >= r.x0 && x < r.x1 && y >= r.y0 && y < r.y1)
        };
        let diff: Vec<usize> = (0..ia.len()).filter(|&i| ia[i] != im[i]).collect();
        assert!(!diff.is_empty() && diff.iter().all(|&i| in_banner(i)));
    }

    /// Drapeaux et types refusés (révision FF1-H § 6) : drapeaux incohérents, plusieurs types
    /// sans `FLAG_MIXED`, aucun type, plus de 6, type répété, écrans ou modules différents,
    /// indice de type hors bornes, nombre de charges d'un autre type.
    #[test]
    fn incoherent_flags_and_types_are_refused() {
        let (prog, g) = geos("c2:3x8,c3:0x4,c2:0x4");
        let flags = prog.flags();
        for bad in [0x04u8, 0x08, 0x0E, 0x03, 0x07, 0x10, 0x80, 0xFF] {
            assert_eq!(
                Ff1Renderer::new(Arc::clone(&g[0]), bad, TAG).err(),
                Some(RenderError::Session),
                "{bad:#04x}"
            );
        }
        for good in [0x00u8, 0x02, 0x06, 0x0A] {
            assert!(
                Ff1Renderer::new(Arc::clone(&g[0]), good, TAG).is_ok(),
                "{good:#04x}"
            );
        }
        assert_eq!(
            Ff1Renderer::new_typed(g.clone(), 0, TAG).err(),
            Some(RenderError::Types)
        );
        assert_eq!(
            Ff1Renderer::new_typed(Vec::new(), flags, TAG).err(),
            Some(RenderError::Types)
        );
        let seven: Vec<Arc<Ff1Geometry>> =
            [(2u8, 0u8), (2, 1), (2, 2), (2, 3), (3, 0), (3, 1), (4, 0)]
                .iter()
                .map(|&(cell_px, code)| {
                    Arc::new(
                        Ff1Geometry::new(Ff1Format {
                            cell_px,
                            code,
                            ..g[0].format
                        })
                        .unwrap(),
                    )
                })
                .collect();
        assert!(Ff1Renderer::new_typed(seven[..6].to_vec(), flags, TAG).is_ok());
        assert_eq!(
            Ff1Renderer::new_typed(seven, flags, TAG).err(),
            Some(RenderError::Types)
        );
        assert_eq!(
            Ff1Renderer::new_typed(vec![Arc::clone(&g[0]), Arc::clone(&g[0])], flags, TAG).err(),
            Some(RenderError::Types)
        );
        for other in [
            Ff1Format {
                module: 10,
                ..g[1].format
            },
            Ff1Format {
                width: 1282,
                ..g[1].format
            },
        ] {
            let o = Arc::new(Ff1Geometry::new(other).unwrap());
            assert_eq!(
                Ff1Renderer::new_typed(vec![Arc::clone(&g[0]), o], flags, TAG).err(),
                Some(RenderError::Types)
            );
        }
        let mut r = Ff1Renderer::new_typed(g.clone(), flags, TAG).unwrap();
        let pl = payloads(&g[1], 3, 1);
        let refs: Vec<&[u8]> = pl.iter().map(Vec::as_slice).collect();
        assert_eq!(r.render_typed(3, 3, &refs).err(), Some(RenderError::Types));
        assert!(matches!(
            r.render_typed(0, 3, &refs),
            Err(RenderError::BlockCount { .. }) | Err(RenderError::Payload { .. })
        ));
        assert!(r.render_typed(1, 3, &refs).is_ok());
        // La mire reste à un type et sans session mêlée.
        assert!(r.render_mire(0).is_err());
    }
}
