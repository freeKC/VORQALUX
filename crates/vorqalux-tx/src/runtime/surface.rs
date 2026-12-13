//! Règle d'ajustement de la trame FF1 à une SURFACE d'émission de taille quelconque (fenêtre
//! redimensionnable de l'application de bureau, plein écran d'un petit écran, zone d'une
//! application Android sous son habillage, élément HTML d'un émetteur WebAssembly).
//!
//! Fonction PURE ([`fit_surface`]) : ni horloge, ni fil, ni fichier, ni allocation au-delà des
//! résultats ; elle ne dépend que du format FF1 (`vq-ff1`) et des réglages résolus
//! ([`FastSettings`]). Aucun format nouveau : la trame rendue est une trame FF1 (ou FF1-H) dont
//! le bandeau annonce, comme toujours, `L`, `H`, `M`, la cellule et le code de chaque état ; une
//! trame plus petite est un format EXISTANT avec d'autres paramètres. La validation finale est
//! celle du runtime ([`framing_for`], appelée sur le résultat) : la règle ne rend jamais une
//! trame que l'émission refuserait.
//!
//! # Énoncé
//!
//! Entrées : surface disponible `W × H` en pixels PHYSIQUES, fréquence de l'écran `hz`, réglages
//! demandés (programme de types ou type unique, module `M₀`, tenue, jeu de codes, ε).
//!
//! 1. **Trame** : `L × Hf = min(W, 8192) × min(H, 8192)` ([`MAX_SCREEN`] du format), placée au
//!    centre de la surface (décalage entier, le reste est sombre). Si un type demandé y a trop
//!    de cellules ([`FormatError::TooManyCells`], au-delà de 5K en cellule de 2 px), la trame est
//!    ramenée à [`MAX_FRAME`] (5120 × 2880, que le format admet en 2 px quel que soit `M`).
//! 2. **Réglages demandés** : gardés tels quels s'ils tiennent (chaque type a au moins un bloc).
//! 3. **Module** : sinon, module visé `Mp = ⌊min(L, Hf)/100⌋` (règle du module de la trame
//!    lab-frame v2, `FrameLayout::new` de `vq-ff1` : 20 sur 3200 × 2000, le module des séances
//!    filmées ; même proportion de modules par trame que celles-ci), borné par
//!    `[plancher, M₀]`, puis le plus grand `M ≤ Mp` où TOUS les types demandés tiennent ;
//!    plancher [`MODULE_FLOOR`] = 6 px (minimum du format, `MIN_MODULE`, et plancher de la même
//!    règle lab-frame v2), ou `M₀` s'il est plus petit. Repli dit : « module réduit ».
//! 4. **Types** : si aucun module ne garde tout le programme, on retire les types qui n'ont
//!    aucun bloc au plancher ; leurs états par période passent au type le plus robuste qui
//!    reste (plus grande cellule, puis plus petit rendement : `most_robust_of`, révision FF1-H
//!    § 4.5), de sorte que la période (16, 32 ou 64) ne change pas ; s'il ne reste qu'un type,
//!    la session devient une session FF1 à un type. Le module est ensuite remonté au plus grand
//!    `M ≤ Mp` qui garde tous les types restants. Replis dits : « types retirés », « type
//!    unique ».
//! 5. **Type unique de repli** : si aucun type demandé n'a de bloc au plancher, premier type de
//!    [`FALLBACK_TYPES`] qui tient : `c2:0` (réglage S de l'ADR 0012, rendement 1/3, « repli »
//!    de la table des codes, défaut de `Ff1Format::default_for`), puis `c2:1` (réglage R,
//!    rendement 1/2, défaut du produit, le plus petit bloc des codes décidés : 16 576 cellules).
//!    Module remonté comme au point 4. Repli dit : « type unique de repli ».
//! 6. **Refus** motivé sinon (surface sous la taille minimale ; voir [`MIN_SURFACE_EXAMPLE`]).
//!
//! La tenue, ε, ρ, la fenêtre du carrousel, le compteur initial et le jeu de codes ne changent
//! jamais. États par seconde : `hz / tenue`. Débit brut : `Σ S_t · 256 · f_t` (octets de
//! symboles par seconde, `f_t` = cadence des états du type `t`) ; débit NET D5 : même somme
//! divisée par `1 + ε` et multipliée par 0,998 ([`net_d5_kio_s`]).
//!
//! # Monotonie
//!
//! La règle préfère la robustesse et les réglages demandés au débit : à surface croissante
//! (largeur ET hauteur au moins égales), le palier (type de repli, programme réduit, types
//! demandés) ne baisse jamais ; à palier égal, l'ensemble des types gardés ne diminue pas ; à
//! types égaux, le module ne diminue pas ; à types et module égaux, aucun type ne perd de bloc
//! (TEST, balayage au pas de 8 px de 480 × 270 à 3200 × 2000 et au pixel près sur trois
//! lignes). Le DÉBIT BRUT, lui, peut baisser quand la surface grandit : quand le module
//! demandé devient possible (il est alors gardé, au lieu du module proportionnel plus petit),
//! quand `Mp` monte d'un cran (marge de `10M` de chaque côté), ou quand un type robuste revient
//! au programme (ses cases rendent moins de symboles que celles du type qui les avait reçues).
//! Pire recul relevé (CALCUL, balayage) : voir `larger_surface_is_never_served_worse`. Un débit
//! brut strictement croissant exigerait de ne jamais garder le module demandé.
//!
//! # Lisibilité (HYPOTHÈSE)
//!
//! Seules des trames M = 20 ont été filmées (séances physiques sur 3200 × 2000). Les modules
//! 12 et 8 ne sont relus qu'en simulation (amorçage à M = 12, rapport FF1 L3 ; chaîne croisée à
//! M = 8) et les modules 6 et 7 qu'en image directe (tests de l'application de bureau). Une
//! trame plus petite filmée de plus près donne les mêmes pixels capteur par module qu'une
//! grande trame filmée de loin (rapport `L/M` voisin : 3200/20 = 160 modules de large,
//! 1280/8 = 160) ; c'est une hypothèse de proportion, pas une mesure.

use vq_ff1::geometry::{FormatError, MAX_SCREEN, MIN_MODULE};
use vq_ff1::program::{most_robust_of, ProgramEntry};
use vq_ff1::{Ff1CodeSet, Ff1Program, Ff1Type};

use super::fast_settings::{framing_for, net_d5_kio_s, FastSettings, Framing};

/// Module plancher de la règle (pixels) : minimum du format FF1 (`MIN_MODULE`).
pub const MODULE_FLOOR: u8 = MIN_MODULE;

/// Trame maximale quand la surface entière dépasse le nombre de cellules admis par le format
/// (`MAX_DATA_CELLS` : « 5120 × 2880 en 2 px tient, 8K en 2 px non »).
pub const MAX_FRAME: (u16, u16) = (5120, 2880);

/// Types uniques de repli, dans l'ordre d'essai : `c2:0` (réglage S, rendement 1/3, repli de
/// l'ADR 0012) puis `c2:1` (réglage R, rendement 1/2, défaut du produit, plus petit bloc).
pub const FALLBACK_TYPES: [Ff1Type; 2] = [
    Ff1Type {
        cell_px: 2,
        code: 0,
    },
    Ff1Type {
        cell_px: 2,
        code: 1,
    },
];

/// Plus petite surface 16:9 au pixel près que la règle accepte (TEST
/// `smallest_accepted_surface_is_stated`), citée par le refus.
pub const MIN_SURFACE_EXAMPLE: (u32, u32) = (518, 291);

/// Palier de la règle (ordre croissant de préférence).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FitLevel {
    /// Type unique de repli ([`FALLBACK_TYPES`]).
    Fallback,
    /// Programme demandé privé de ses types sans bloc.
    Reduced,
    /// Types demandés au complet (module éventuellement réduit).
    Requested,
}

/// Repli appliqué, dans l'ordre de la règle.
#[derive(Debug, Clone, PartialEq)]
pub enum Fallback {
    /// Trame ramenée à [`MAX_FRAME`] (trop de cellules sur la surface entière).
    FrameCapped { from: (u32, u32), to: (u16, u16) },
    /// Module réduit de `from` à `to`.
    ModuleReduced { from: u8, to: u8 },
    /// Types retirés (aucun bloc au plancher) ; leurs états vont au type `to`.
    TypesRemoved {
        removed: Vec<Ff1Type>,
        to: Ff1Type,
        states: u32,
    },
    /// Il ne reste qu'un type : session FF1 à un type.
    SingleType(Ff1Type),
    /// Aucun type demandé ne tient : type unique de repli.
    FallbackType(Ff1Type),
}

/// Un type de la trame émise.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TypeFit {
    pub kind: Ff1Type,
    /// États du type par période (1 pour une session à un type).
    pub count: u32,
    /// Blocs par état `B`.
    pub blocks: usize,
    /// Symboles par bloc `m`.
    pub symbols_per_block: usize,
    /// Symboles de données par état `S = B·m − 1`.
    pub data_symbols: usize,
    /// États par seconde de ce type.
    pub states_per_s: f64,
    /// Débit brut du type (Kio/s) : `S · 256 · f / 1024`.
    pub raw_kio_s: f64,
    /// Débit NET D5 du type (Kio/s).
    pub net_kio_s: f64,
}

/// Trame à émettre sur une surface.
#[derive(Debug, Clone, PartialEq)]
pub struct SurfaceFit {
    /// Surface disponible (pixels physiques).
    pub surface: (u32, u32),
    /// Trame émise `L × H` (pixels physiques, 1 pixel de trame = 1 pixel physique).
    pub frame: (u16, u16),
    /// Coin haut gauche de la trame dans la surface (trame centrée, reste sombre).
    pub origin: (u32, u32),
    /// Module émis.
    pub module: u8,
    /// Palier de la règle.
    pub level: FitLevel,
    /// Réglages émis : ceux demandés, module, programme ou type éventuellement changés.
    pub settings: FastSettings,
    /// Trame contrôlée par le runtime ([`framing_for`]).
    pub framing: Framing,
    /// Types émis, dans l'ordre du programme.
    pub types: Vec<TypeFit>,
    /// Période du programme (1 pour une session à un type).
    pub period: u32,
    /// Fréquence de l'écran (Hz).
    pub hz: f64,
    /// États par seconde (`hz / tenue`).
    pub states_per_s: f64,
    /// Débit brut calculé (Kio/s, symboles de 256 octets).
    pub raw_kio_s: f64,
    /// Débit NET D5 calculé (Kio/s).
    pub net_kio_s: f64,
    /// Replis appliqués, dans l'ordre.
    pub fallbacks: Vec<Fallback>,
    /// Replis en phrases (affichage, journal).
    pub warnings: Vec<String>,
}

impl SurfaceFit {
    /// Vrai si les réglages demandés sont émis tels quels sur la surface entière.
    pub fn as_requested(&self) -> bool {
        self.fallbacks.is_empty()
    }

    /// Programme émis en texte canonique (`c2:3x4,…`), ou le type unique (`c2:1`).
    pub fn program_text(&self) -> String {
        match &self.settings.program {
            Some(p) => p.to_string(),
            None => Ff1Type {
                cell_px: self.settings.cell,
                code: self.settings.code,
            }
            .to_string(),
        }
    }

    /// Résumé d'une ligne (français, nombres à virgule).
    pub fn summary(&self) -> String {
        let fr = |v: f64, d: usize| format!("{v:.d$}").replace('.', ",");
        format!(
            "trame {} × {} (M = {}), {} {}, {} états/s, débit brut {} Kio/s (NET D5 {} Kio/s)",
            self.frame.0,
            self.frame.1,
            self.module,
            if self.settings.program.is_some() {
                "programme"
            } else {
                "type unique"
            },
            self.program_text(),
            fr(self.states_per_s, 2),
            fr(self.raw_kio_s, 1),
            fr(self.net_kio_s, 1)
        )
    }
}

/// Types demandés : programme (types et états par période) ou type unique.
fn requested_entries(s: &FastSettings) -> Vec<ProgramEntry> {
    match &s.program {
        Some(p) => p.entries().to_vec(),
        None => vec![ProgramEntry {
            kind: Ff1Type {
                cell_px: s.cell,
                code: s.code,
            },
            count: 1,
        }],
    }
}

/// Erreur de format du type `kind` sur `w × h` au module `m` (`None` : il tient).
fn type_error(kind: Ff1Type, w: u16, h: u16, m: u8, set: Ff1CodeSet) -> Option<FormatError> {
    kind.format(w, h, m).capacity_in(set).err()
}

/// Erreurs liées à la seule taille (la règle s'y adapte) ; les autres sont des réglages
/// refusés en eux-mêmes (code, cellule, module hors limites) et refusés tels quels.
fn size_error(e: FormatError) -> bool {
    matches!(
        e,
        FormatError::ScreenTooSmall | FormatError::NoBlock | FormatError::TooManyCells(_)
    )
}

/// Plus grand module de `[floor, top]` où tous les `kinds` tiennent.
fn largest_module(
    kinds: &[Ff1Type],
    w: u16,
    h: u16,
    floor: u8,
    top: u8,
    set: Ff1CodeSet,
) -> Option<u8> {
    (floor..=top)
        .rev()
        .find(|&m| kinds.iter().all(|&k| type_error(k, w, h, m, set).is_none()))
}

/// Module visé quand le module demandé `m0` ne tient pas : celui de la trame lab-frame v2,
/// `⌊min(L, H)/100⌋` (`vq_ff1::layout::FrameLayout::new` ; 20 sur 3200 × 2000, le module des
/// séances filmées), borné par `[floor, m0]`.
pub fn proportional_module(width: u16, height: u16, floor: u8, m0: u8) -> u8 {
    let p = (width.min(height) / 100).min(u16::from(u8::MAX)) as u8;
    p.clamp(floor, m0.max(floor))
}

/// Réglages émis : `base` avec le module `m` et les entrées `entries` (programme si au moins
/// deux types, type unique sinon).
fn settings_with(
    base: &FastSettings,
    m: u8,
    entries: &[ProgramEntry],
) -> Result<FastSettings, String> {
    let mut s = base.clone();
    s.module = m;
    if entries.len() == 1 {
        s.program = None;
        s.code = entries[0].kind.code;
        s.cell = entries[0].kind.cell_px;
        if base.program.is_some() {
            // Programme demandé réduit à un type : la phrase de `--program` à un type ne
            // s'applique pas, le repli le dit.
            s.single_type_program = None;
        }
    } else {
        let p = Ff1Program::new(entries, base.codes)
            .map_err(|e| format!("programme réduit refusé : {e}"))?;
        s.code = p.entries()[0].kind.code;
        s.cell = p.entries()[0].kind.cell_px;
        s.program = Some(p);
    }
    Ok(s)
}

fn kinds_text(kinds: &[Ff1Type]) -> String {
    kinds
        .iter()
        .map(Ff1Type::to_string)
        .collect::<Vec<_>>()
        .join(", ")
}

/// Trame à émettre sur une surface `width × height` (pixels physiques) d'un écran à `hz`,
/// pour les réglages demandés `requested` (résolus et contrôlés : `fast_args::resolve` de
/// l'application, ou équivalent) ; refus motivé sinon. Voir l'énoncé du module.
pub fn fit_surface(
    width: u32,
    height: u32,
    hz: f64,
    requested: &FastSettings,
) -> Result<SurfaceFit, String> {
    if !(hz.is_finite() && hz > 0.0) {
        return Err(format!("fréquence d'écran {hz} Hz invalide"));
    }
    if width == 0 || height == 0 {
        return Err(format!("surface {width} × {height} vide"));
    }
    let set = requested.codes;
    let m0 = requested.module;
    let entries = requested_entries(requested);
    let kinds: Vec<Ff1Type> = entries.iter().map(|e| e.kind).collect();
    // Réglages refusés en eux-mêmes : la taille n'y peut rien.
    for &k in &kinds {
        if let Some(e) = type_error(k, 8192, 8192, m0, set).filter(|&e| !size_error(e)) {
            return Err(format!("réglages FF1 refusés ({k}, M = {m0}) : {e}"));
        }
    }
    let floor = MODULE_FLOOR.min(m0);
    let mut fallbacks = Vec::new();

    // 1. Trame.
    let mut w = width.min(u32::from(MAX_SCREEN)) as u16;
    let mut h = height.min(u32::from(MAX_SCREEN)) as u16;
    let too_many = |w: u16, h: u16| {
        kinds.iter().any(|&k| {
            matches!(
                type_error(k, w, h, m0, set),
                Some(FormatError::TooManyCells(_))
            )
        })
    };
    if too_many(w, h) {
        let to = (w.min(MAX_FRAME.0), h.min(MAX_FRAME.1));
        fallbacks.push(Fallback::FrameCapped {
            from: (width, height),
            to,
        });
        (w, h) = to;
    }

    // 2. Réglages demandés au complet ; 3. sinon module proportionnel ou plus petit.
    let top = proportional_module(w, h, floor, m0);
    let requested_fits = largest_module(&kinds, w, h, m0, m0, set).is_some();
    let (level, module, emitted) = if let Some(m) = requested_fits
        .then_some(m0)
        .or_else(|| largest_module(&kinds, w, h, floor, top, set))
    {
        (FitLevel::Requested, m, entries.clone())
    } else {
        // 4. Types qui ont au moins un bloc au plancher.
        let kept: Vec<ProgramEntry> = entries
            .iter()
            .copied()
            .filter(|e| type_error(e.kind, w, h, floor, set).is_none())
            .collect();
        if !kept.is_empty() {
            let kept_kinds: Vec<Ff1Type> = kept.iter().map(|e| e.kind).collect();
            let removed: Vec<Ff1Type> = kinds
                .iter()
                .copied()
                .filter(|k| !kept_kinds.contains(k))
                .collect();
            let states: u32 = entries
                .iter()
                .filter(|e| removed.contains(&e.kind))
                .map(|e| e.count)
                .sum();
            let to = most_robust_of(&kept_kinds, set);
            let mut reduced = kept.clone();
            reduced[to].count += states;
            fallbacks.push(Fallback::TypesRemoved {
                removed,
                to: kept_kinds[to],
                states,
            });
            if reduced.len() == 1 && entries.len() > 1 {
                fallbacks.push(Fallback::SingleType(reduced[0].kind));
            }
            let m = largest_module(&kept_kinds, w, h, floor, top, set)
                .ok_or("programme réduit sans module admis")?;
            (FitLevel::Reduced, m, reduced)
        } else {
            // 5. Type unique de repli.
            let found = FALLBACK_TYPES
                .iter()
                .find_map(|&k| largest_module(&[k], w, h, floor, top, set).map(|m| (k, m)));
            let Some((k, m)) = found else {
                let (ew, eh) = MIN_SURFACE_EXAMPLE;
                return Err(format!(
                    "surface {width} × {height} px trop petite pour une trame FF1 : même au \
                     module plancher ({floor} px) et avec le type unique de repli ({}), aucun \
                     bloc ne tient (il faut L ≥ {} px, H ≥ {} px et au moins un bloc de \
                     données ; plus petite surface 16:9 admise : {ew} × {eh} px)",
                    kinds_text(&FALLBACK_TYPES),
                    84 * u32::from(floor),
                    30 * u32::from(floor),
                ));
            };
            fallbacks.push(Fallback::FallbackType(k));
            (
                FitLevel::Fallback,
                m,
                vec![ProgramEntry { kind: k, count: 1 }],
            )
        }
    };
    if module < m0 {
        // Le module vient avant les types dans l'ordre de la règle.
        let at = usize::from(matches!(
            fallbacks.first(),
            Some(Fallback::FrameCapped { .. })
        ));
        fallbacks.insert(
            at,
            Fallback::ModuleReduced {
                from: m0,
                to: module,
            },
        );
    }

    let settings = settings_with(requested, module, &emitted)?;
    // Contrôle du runtime : la trame émise est celle que l'émission accepte.
    let framing = framing_for(u32::from(w), u32::from(h), &settings)
        .map_err(|e| format!("trame ajustée refusée par le runtime : {e}"))?;
    let states_per_s = hz / f64::from(settings.hold);
    let (period, types) = match &framing {
        Framing::Single(f) => {
            let c = f
                .capacity_in(settings.codes)
                .map_err(|e| format!("trame ajustée : {e}"))?;
            (1u32, vec![(Ff1Type::of(f), 1u32, c)])
        }
        Framing::Mixed {
            program,
            capacities,
            ..
        } => (
            program.period(),
            program
                .entries()
                .iter()
                .zip(capacities)
                .map(|(e, &c)| (e.kind, e.count, c))
                .collect(),
        ),
    };
    let types: Vec<TypeFit> = types
        .into_iter()
        .map(|(kind, count, c)| {
            let f = states_per_s * f64::from(count) / f64::from(period);
            TypeFit {
                kind,
                count,
                blocks: c.blocks,
                symbols_per_block: c.symbols_per_block,
                data_symbols: c.data_symbols,
                states_per_s: f,
                raw_kio_s: c.data_symbols as f64 * 256.0 * f / 1024.0,
                net_kio_s: net_d5_kio_s(c.data_symbols, f, settings.epsilon),
            }
        })
        .collect();
    let raw_kio_s = types.iter().map(|t| t.raw_kio_s).sum();
    let net_kio_s = types.iter().map(|t| t.net_kio_s).sum();
    let warnings = fallbacks
        .iter()
        .map(|f| fallback_text(f, (w, h), module))
        .collect();
    Ok(SurfaceFit {
        surface: (width, height),
        frame: (w, h),
        origin: ((width - u32::from(w)) / 2, (height - u32::from(h)) / 2),
        module,
        level,
        settings,
        framing,
        types,
        period,
        hz,
        states_per_s,
        raw_kio_s,
        net_kio_s,
        fallbacks,
        warnings,
    })
}

/// Phrase d'un repli.
fn fallback_text(f: &Fallback, frame: (u16, u16), module: u8) -> String {
    match f {
        Fallback::FrameCapped { from, to } => format!(
            "trame ramenée de {} × {} à {} × {} (cellules de données au-delà de la borne du \
             format)",
            from.0, from.1, to.0, to.1
        ),
        Fallback::ModuleReduced { from, to } => format!(
            "module réduit de {from} à {to} px pour tenir dans {} × {} (seul M = 20 a été \
             filmé ; les modules plus petits ne sont relus qu'en simulation)",
            frame.0, frame.1
        ),
        Fallback::TypesRemoved {
            removed,
            to,
            states,
        } => format!(
            "types {} retirés du programme (aucun bloc dans {} × {} même au module plancher) ; \
             leurs {states} états par période passent au type {to}",
            kinds_text(removed),
            frame.0,
            frame.1
        ),
        Fallback::SingleType(k) => format!(
            "un seul type reste : session FF1 à un type {k} (bandeau sans types mêlés), M = \
             {module}"
        ),
        Fallback::FallbackType(k) => format!(
            "aucun type demandé ne tient dans {} × {} : type unique de repli {k}, M = {module}",
            frame.0, frame.1
        ),
    }
}

#[cfg(test)]
mod tests;
