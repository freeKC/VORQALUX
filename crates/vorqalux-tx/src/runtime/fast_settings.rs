//! Réglages résolus du profil rapide FF1 (ADR 0012) employés par le runtime d'émission :
//! réglages du carrousel et du chemin hors écran, trame de l'émission sur l'écran réel,
//! défauts décidés, compteur initial. Aucune dépendance à clap : l'analyse de la ligne de
//! commande (options de `send --profile fast`, refus des combinaisons invalides, conversion
//! vers ces réglages) reste dans le module `fast_args` de l'application, qui dépend de celui-ci
//! et jamais l'inverse.
//!
//! Scission de l'étape MIG-8a (docs/product/SDK_ARCHITECTURE.md § 17) : ce module a suivi le
//! runtime d'émission dans sa descente dans `vorqalux-tx` (MIG-8c). Contenu déplacé tel
//! quel depuis `fast_args.rs` ; seul [`Store`] y perd la dérivation de clap (l'application
//! garde son type d'argument `StoreArg`, mêmes valeurs, converti en [`Store`]).

use std::path::PathBuf;

use vq_ff1::geometry::Capacity;
use vq_ff1::{Ff1CodeSet, Ff1Format, Ff1Program, FormatError, ProgramError};
use vq_sched::{FastConfig, DEFAULT_FAST_WINDOW, MAX_FAST_WINDOW};

/// Ce que le chemin hors écran conserve de chaque état.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Store {
    /// Empreinte SHA-256 de chaque état (index `states.jsonl`), sans les images.
    Hashes,
    /// Images brutes concaténées (`states.raw`, L × H octets par état) en plus des empreintes.
    Raw,
}

/// Plus petit et plus grand identifiant de code décidé (`vq_softfec::FF1_CODES`).
pub const DECIDED_CODES: std::ops::RangeInclusive<u8> = 0..=3;
/// Identifiants expérimentaux (`vq_softfec::FF1_EXPERIMENTAL_CODES`).
pub const EXPERIMENTAL_CODES: std::ops::RangeInclusive<u8> = 4..=6;
/// Code par défaut : réglage R (1/2), décision 2 de l'ADR 0012.
pub const DEFAULT_CODE: u8 = 1;
/// Tenue par défaut (rafraîchissements par état), décision 3.
pub const DEFAULT_HOLD: u32 = 8;
/// Tenue expérimentale admise.
pub const EXPERIMENTAL_HOLD: u32 = 6;
/// ε par défaut (décision 4).
pub const DEFAULT_EPSILON: f64 = 0.10;
/// Écran simulé par défaut du chemin hors écran (écran A).
pub const DEFAULT_SCREEN: (u16, u16) = (3200, 2000);
/// Fréquence simulée par défaut du chemin hors écran.
pub const DEFAULT_HZ: f64 = 120.0;
/// Borne par défaut de `states.raw` (Mo = 10⁶ octets).
pub const DEFAULT_MAX_RAW_MB: u64 = 1024;
/// Fils de rendu au plus.
pub const MAX_RENDER_THREADS: usize = 32;
/// Fils de rendu par défaut : pool borné de 8 fils. Choisi sur la campagne hors écran du lot L5
/// (3200 × 2000, PC partagé chargé à 57-73 %) : fil unique p50 133 à 145 ms, pool de 4 fils
/// p99 ≈ 75 ms, pool de 8 fils p99 ≈ 52 à 60 ms (research/reports/FF1_L5_emetteur.md §4). Le
/// lot L3 avait trouvé l'inverse sous une autre charge (fil unique le plus régulier) : à
/// remesurer sur le PC émetteur au repos.
pub const DEFAULT_RENDER_THREADS: usize = 8;

/// Réglages du chemin hors écran.
#[derive(Debug, Clone, PartialEq)]
pub struct OffscreenSettings {
    pub dir: PathBuf,
    pub width: u16,
    pub height: u16,
    pub hz: f64,
    pub store: Store,
    pub max_raw_bytes: u64,
    pub paced: bool,
    pub verify: bool,
}

/// Réglages résolus et contrôlés du profil rapide.
#[derive(Debug, Clone, PartialEq)]
pub struct FastSettings {
    pub code: u8,
    pub codes: Ff1CodeSet,
    pub hold: u32,
    pub epsilon: f64,
    pub rho: f64,
    /// `None` : choix automatique d'après le nombre de chunks ([`window_for`]).
    pub window: Option<u32>,
    pub module: u8,
    pub cell: u8,
    /// Programme d'une session mêlée (au moins deux types) ; `None` : session à un type
    /// (`code`, `cell`).
    pub program: Option<Ff1Program>,
    /// Programme à un seul type donné par `--program` (forme canonique), ramené à FF1 à un
    /// type : `code` et `cell` sont les siens.
    pub single_type_program: Option<String>,
    pub max_states: Option<u64>,
    pub max_seconds: Option<f64>,
    /// Carrousel continu (défaut) ; faux seulement avec `--single-pass`.
    pub looped: bool,
    pub initial_counter: Option<u32>,
    pub render_threads: usize,
    pub offscreen: Option<OffscreenSettings>,
}

impl FastSettings {
    /// Vrai si la tenue demandée est expérimentale.
    pub fn experimental_hold(&self) -> bool {
        self.hold == EXPERIMENTAL_HOLD
    }

    /// Vrai si le code demandé (ou l'un des codes du programme) est expérimental.
    pub fn experimental_code(&self) -> bool {
        match &self.program {
            Some(p) => p.types().any(|t| EXPERIMENTAL_CODES.contains(&t.code)),
            None => EXPERIMENTAL_CODES.contains(&self.code),
        }
    }

    /// Avertissements à afficher (et à journaliser) avant l'émission.
    pub fn warnings(&self) -> Vec<String> {
        let mut w = Vec::new();
        if self.experimental_code() {
            let codes = match &self.program {
                Some(p) => p
                    .types()
                    .filter(|t| EXPERIMENTAL_CODES.contains(&t.code))
                    .map(|t| t.code.to_string())
                    .collect::<Vec<_>>()
                    .join(", "),
                None => self.code.to_string(),
            };
            w.push(format!(
                "code {codes} EXPÉRIMENTAL (admis par --experimental-codes) : jamais filmé en \
                 trame FF1, refusé par le récepteur du produit sans la même option"
            ));
        }
        if let Some(text) = &self.single_type_program {
            w.push(format!(
                "--program « {text} » n'a qu'un type : session FF1 à un type (bandeau sans \
                 FLAG_MIXED, cellule {} px, code {})",
                self.cell, self.code
            ));
        }
        if self.experimental_hold() {
            w.push(
                "tenue 6 EXPÉRIMENTALE (20 états/s à 120 Hz) : 160 états rejoués seulement, à \
                 rejouer sur ≥ 500 états avant adoption"
                    .into(),
            );
        }
        if !self.looped {
            w.push(
                "--single-pass : émission bornée à UN tour ; un récepteur arrivé après le début \
                 de l'émission (au-delà de la réserve ε d'un tour) ne pourra pas finir"
                    .into(),
            );
        }
        w
    }
}

/// Format FF1 pour un écran `width × height` (pixels physiques) et ses tailles ; refus
/// explicite si l'écran est trop petit pour le module, la cellule et le code demandés.
pub fn format_for(
    width: u32,
    height: u32,
    s: &FastSettings,
) -> Result<(Ff1Format, Capacity), String> {
    let (Ok(w), Ok(h)) = (u16::try_from(width), u16::try_from(height)) else {
        return Err(format!("écran {width}×{height} hors limites du format FF1"));
    };
    let f = Ff1Format {
        width: w,
        height: h,
        module: s.module,
        cell_px: s.cell,
        code: s.code,
    };
    match f.capacity_in(s.codes) {
        Ok(c) => Ok((f, c)),
        Err(e @ (FormatError::ScreenTooSmall | FormatError::NoBlock)) => Err(format!(
            "écran {width}×{height} trop petit pour le format FF1 (M = {}, c = {}, code {}) : {e}",
            s.module, s.cell, s.code
        )),
        Err(e) => Err(format!(
            "format FF1 refusé (écran {width}×{height}, M = {}, c = {}, code {}) : {e}",
            s.module, s.cell, s.code
        )),
    }
}

/// Trame de l'émission sur l'écran réel : un format (session à un type, FF1 d'avant A5) ou un
/// programme de types (session mêlée, révision FF1-H), même écran et même module.
#[derive(Debug, Clone, PartialEq)]
pub enum Framing {
    /// Session à un type.
    Single(Ff1Format),
    /// Session à types mêlés : programme et capacité de chaque type sur l'écran.
    Mixed {
        program: Ff1Program,
        formats: Vec<Ff1Format>,
        capacities: Vec<Capacity>,
    },
}

impl Framing {
    /// Format du premier type (seul type d'une session à un type) : écran, module.
    pub fn first_format(&self) -> Ff1Format {
        match self {
            Framing::Single(f) => *f,
            Framing::Mixed { formats, .. } => formats[0],
        }
    }
}

/// Trame de l'émission sur l'écran `width × height` : [`format_for`] en session à un type ;
/// programme validé type par type sur cet écran en session mêlée (refus si un type n'a aucun
/// bloc, révision FF1-H § 3 : la capacité dépend de l'écran).
pub fn framing_for(width: u32, height: u32, s: &FastSettings) -> Result<Framing, String> {
    let Some(program) = &s.program else {
        return format_for(width, height, s).map(|(f, _)| Framing::Single(f));
    };
    let (Ok(w), Ok(h)) = (u16::try_from(width), u16::try_from(height)) else {
        return Err(format!("écran {width}×{height} hors limites du format FF1"));
    };
    match program.capacities(w, h, s.module) {
        Ok(capacities) => Ok(Framing::Mixed {
            program: program.clone(),
            formats: program.formats(w, h, s.module),
            capacities,
        }),
        Err(
            e @ ProgramError::Format {
                error: FormatError::ScreenTooSmall | FormatError::NoBlock,
                ..
            },
        ) => Err(format!(
            "écran {width}×{height} trop petit pour le programme {program} (M = {}) : {e}",
            s.module
        )),
        Err(e) => Err(format!(
            "programme {program} refusé (écran {width}×{height}, M = {}) : {e}",
            s.module
        )),
    }
}

/// NET D5 d'un type (Kio/s ; révision FF1-H § 4.6 et § 6 bis) :
/// `S_t · 256 · f_t / (1 + ε) · 0,998 / 1 024`, `f_t` = cadence des états du type.
pub fn net_d5_kio_s(data_symbols: usize, type_states_per_s: f64, epsilon: f64) -> f64 {
    data_symbols as f64 * 256.0 * type_states_per_s / (1.0 + epsilon) * 0.998 / 1024.0
}

/// Lignes affichées avant l'émission d'une session mêlée : par type, B, m, S et NET D5 à la
/// cadence d'états `states_per_s` (tenue choisie), puis la table `T`.
pub fn program_lines(
    program: &Ff1Program,
    capacities: &[Capacity],
    epsilon: f64,
    states_per_s: f64,
) -> Vec<String> {
    let p = f64::from(program.period());
    let fr = |v: f64, d: usize| format!("{v:.d$}").replace('.', ",");
    let mut lines = vec![format!(
        "programme {program} : {} types, période {} états (bandeau : session mêlée)",
        program.len(),
        program.period()
    )];
    for (i, (e, c)) in program.entries().iter().zip(capacities).enumerate() {
        let f = states_per_s * f64::from(e.count) / p;
        lines.push(format!(
            "  type {i} {} : {} états sur {}, B = {} blocs, m = {}, S = {} symboles par état, \
             NET D5 {} Kio/s à {} états/s du type",
            e.kind,
            e.count,
            program.period(),
            c.blocks,
            c.symbols_per_block,
            c.data_symbols,
            fr(net_d5_kio_s(c.data_symbols, f, epsilon), 1),
            fr(f, 3)
        ));
    }
    let table: Vec<String> = program.slots().iter().map(u8::to_string).collect();
    lines.push(format!(
        "  table T (compteur mod {}) : {}",
        program.period(),
        table.join(" ")
    ));
    lines
}

/// Fenêtre effective : celle demandée, sinon une seule fenêtre couvrant le fichier s'il a au
/// plus [`MAX_FAST_WINDOW`] chunks (précision du lot L4 : W = 64 coûte 2,3 à 4,9 % de débit
/// utile à un passage unique), sinon [`DEFAULT_FAST_WINDOW`].
pub fn window_for(s: &FastSettings, chunk_count: u32) -> u32 {
    s.window.unwrap_or(if chunk_count <= MAX_FAST_WINDOW {
        MAX_FAST_WINDOW
    } else {
        DEFAULT_FAST_WINDOW
    })
}

/// Réglages du carrousel : ε, W, ρ, sans fin (défaut) ou un seul tour (`--single-pass`).
pub fn fast_config(s: &FastSettings, chunk_count: u32) -> FastConfig {
    FastConfig {
        epsilon_ppm: (s.epsilon * 1e6).round() as u32,
        window: window_for(s, chunk_count),
        catchup_permille: (s.rho * 1000.0).round() as u32,
        max_tours: if s.looped { None } else { Some(1) },
    }
}

/// Compteur initial tiré au hasard (ADR 0012 D1) sans dépendance : graine aléatoire du
/// processus (`RandomState`), heure et identifiant du processus.
pub fn random_counter() -> u32 {
    use std::hash::BuildHasher;
    let t = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    std::collections::hash_map::RandomState::new().hash_one((t, std::process::id())) as u32
}
