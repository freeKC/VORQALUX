//! Options du profil rapide FF1 de `send` (ADR 0012, lot L5) : analyse, refus des combinaisons
//! invalides, réglages résolus.
//!
//! Le profil P0 reste le défaut de `send` et n'est pas modifié : toutes les options ci-dessous
//! sont facultatives (`Option` ou drapeau) et REFUSÉES sans `--profile fast`, de sorte qu'une
//! ligne de commande P0 valide avant ce lot se comporte exactement comme avant.
//!
//! Réglages par défaut (décisions de l'ADR 0012 du 2026-12-03) : code 1 (réglage R, 1/2), tenue
//! 8, ε = 10 %, ρ = 0, M = 20, c = 2, fenêtre unique si le fichier a au plus 128 chunks (sinon
//! W = 64), carrousel CONTINU (réparations neuves à chaque tour) jusqu'à Échap, `--states` ou
//! `--duration`. Le protocole est strictement unidirectionnel : l'émetteur ne peut pas savoir
//! quand la caméra démarre, et un récepteur arrivé après la réserve ε d'un tour ne finirait jamais
//! une émission bornée (relecture adverse du lot L5) ; l'émission en un seul tour n'est donc
//! qu'une option explicite (`--single-pass`, avertissement affiché). `--loop` reste accepté
//! (c'est le défaut). Les codes 4 à 6 et la tenue 6 sont EXPÉRIMENTAUX : codes admis seulement
//! avec `--experimental-codes`, tenue 6 signalée.
//!
//! Session à types mêlés (ADR 0012, révision FF1-H § 3 ; lot A5) : `--program
//! "c2:3x10,c2:0x6"` (entrées `c<cellule>:<code>x<nombre>` séparées par des virgules, période
//! Σ nombres ∈ {16, 32, 64}, 6 types au plus). Refusés avant toute préparation (code 2) : un
//! programme mal formé, `--program` avec `--code`, `--cell` ou `--single-pass`, et un type sans
//! bloc sur l'écran RÉEL de l'émission ([`crate::fast_settings::framing_for`]). Un programme à
//! un seul type est ramené à FF1 à un type (bandeau inchangé), ce que les avertissements
//! signalent.
//!
//! Scission de l'étape MIG-8a (docs/product/SDK_ARCHITECTURE.md § 17) : ce module ne garde que
//! l'analyse de la ligne de commande (structures clap, [`StoreArg`], [`resolve`]) ; les réglages
//! résolus, les défauts de l'ADR 0012 et la trame employés par le runtime d'émission sont dans
//! [`crate::fast_settings`], sans clap.

use std::path::PathBuf;

use clap::{Args, ValueEnum};
use vq_fast::ff1::{Ff1CodeSet, Ff1Program, ProgramError};
use vq_sched::MAX_FAST_WINDOW;

use crate::fast_settings::{
    FastSettings, OffscreenSettings, Store, DECIDED_CODES, DEFAULT_CODE, DEFAULT_EPSILON,
    DEFAULT_HOLD, DEFAULT_HZ, DEFAULT_MAX_RAW_MB, DEFAULT_RENDER_THREADS, DEFAULT_SCREEN,
    EXPERIMENTAL_CODES, EXPERIMENTAL_HOLD, MAX_RENDER_THREADS,
};

/// Profil d'émission de `send`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, ValueEnum)]
pub enum Profile {
    /// Profil universel P0 (défaut, inchangé).
    #[default]
    P0,
    /// Profil rapide FF1 (ADR 0012) : trame binaire dense à la résolution native de l'écran.
    Fast,
}

/// Valeurs de `--store` : ce que le chemin hors écran conserve de chaque état, converti en
/// [`Store`] du runtime d'émission (mêmes valeurs, même aide qu'avant la scission MIG-8a).
#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub enum StoreArg {
    /// Empreinte SHA-256 de chaque état (index `states.jsonl`), sans les images.
    Hashes,
    /// Images brutes concaténées (`states.raw`, L × H octets par état) en plus des empreintes.
    Raw,
}

impl From<StoreArg> for Store {
    fn from(s: StoreArg) -> Self {
        match s {
            StoreArg::Hashes => Store::Hashes,
            StoreArg::Raw => Store::Raw,
        }
    }
}

/// Options de `send --profile fast`.
#[derive(Args, Debug, Default, Clone, PartialEq)]
#[command(next_help_heading = "Profil rapide FF1 (avec --profile fast seulement, ADR 0012)")]
pub struct FastArgs {
    /// Code FF1 : 0 = réglage S (1/3, repli si le cadrage est inconnu), 1 = réglage R (1/2,
    /// défaut), 2 (4/7, réservé), 3 = réglage T (2/3, « 1 Mio/s ») ; 4 à 6 : EXPÉRIMENTAUX,
    /// refusés sans --experimental-codes.
    #[arg(long, value_name = "ID")]
    pub code: Option<u8>,
    /// Admet les codes EXPÉRIMENTAUX 4 à 6 (3/4, 4/5, 5/6) : option de labo, pour les essayer
    /// sur trame réelle ; le produit les refuse par défaut.
    #[arg(long)]
    pub experimental_codes: bool,
    /// Tenue en rafraîchissements par état : 8 (défaut, 15 états/s à 120 Hz) ou 6
    /// (EXPÉRIMENTAL : 20 états/s, à rejouer sur ≥ 500 états avant adoption).
    #[arg(long, value_name = "8|6")]
    pub hold: Option<u32>,
    /// Réserve ε de la fontaine par passage, en fraction (défaut 0.10).
    #[arg(long, value_name = "ε")]
    pub epsilon: Option<f64>,
    /// Rattrapage ρ : part des blocs de chaque état servant les fenêtres déjà passées, en
    /// fraction de 0 à 0.5 (défaut 0).
    #[arg(long, value_name = "ρ")]
    pub rho: Option<f64>,
    /// Fenêtre W en chunks (défaut : une seule fenêtre si le fichier a au plus 128 chunks,
    /// soit 32 Mio, sinon 64).
    #[arg(long, value_name = "W")]
    pub window: Option<u32>,
    /// Module M en pixels (marqueurs, bandeaux ; défaut 20).
    #[arg(long, value_name = "M")]
    pub module: Option<u8>,
    /// Côté c d'une cellule de données en pixels : 2, 3, 4, 6, 8 ou 12 (défaut 2 ; les grandes
    /// cellules exigent un écran assez grand pour un bloc, contrôlé avant l'émission).
    #[arg(long, value_name = "c")]
    pub cell: Option<u8>,
    /// Programme de types d'une session mêlée (ADR 0012, révision FF1-H), par exemple
    /// "c2:3x10,c2:0x6" : entrées c<cellule>:<code>x<nombre> séparées par des virgules ;
    /// cellules 2, 3, 4, 6, 8, 12 ; somme des nombres 16, 32 ou 64 ; 6 types au plus.
    /// Incompatible avec --code, --cell et --single-pass.
    #[arg(long, value_name = "PROGRAMME")]
    pub program: Option<String>,
    /// Arrêt après N états présentés.
    #[arg(long, value_name = "N")]
    pub states: Option<u64>,
    /// Arrêt après T secondes depuis la première présentation (même sens que --seconds).
    #[arg(long, value_name = "T")]
    pub duration: Option<f64>,
    /// Carrousel continu, réparations neuves à chaque tour (diffusion sans fin, arrêt par
    /// Échap, --states ou --duration). C'EST LE DÉFAUT : l'option est gardée pour les scripts
    /// existants ; incompatible avec --single-pass.
    #[arg(long = "loop", conflicts_with = "single_pass")]
    pub looped: bool,
    /// Émission BORNÉE à un seul tour (chaque chunk reçoit son quota K + 2 symboles plus la
    /// réserve ε), puis arrêt. Un récepteur arrivé après le début de l'émission (au-delà de la
    /// réserve ε d'un tour, ≈ 3 s pour 30 Mio) ne pourra pas finir : réservé aux mesures hors
    /// écran et aux essais où la caméra filme dès la première image.
    #[arg(long = "single-pass")]
    pub single_pass: bool,
    /// Compteur d'état initial du bandeau (défaut : tiré au hasard à chaque démarrage, ADR
    /// 0012 D1) ; le fixer rend l'émission reproductible.
    #[arg(long, value_name = "N")]
    pub initial_counter: Option<u32>,
    /// Fils du rendu des états : pool borné dédié de N fils (défaut 8), ou 1 (rendu sur le seul
    /// fil de pré-calcul).
    #[arg(long, value_name = "N")]
    pub render_threads: Option<usize>,
    /// Chemin HORS ÉCRAN : même producteur d'états et même rendu que la fenêtre, sans fenêtre
    /// ni GPU, horloge de présentation simulée ; écrit dans DOSSIER l'index `states.jsonl`
    /// (SHA-256 de chaque état), le bilan `summary.json` et, avec --store raw, `states.raw`.
    #[arg(long, value_name = "DOSSIER")]
    pub offscreen: Option<PathBuf>,
    /// Hors écran : écran simulé L×H (défaut 3200x2000).
    #[arg(long, value_name = "LxH")]
    pub screen: Option<String>,
    /// Hors écran : fréquence de rafraîchissement simulée en Hz (défaut 120).
    #[arg(long, value_name = "HZ")]
    pub hz: Option<f64>,
    /// Hors écran : hashes (défaut, empreintes seules) ou raw (images brutes en plus, exige
    /// --states ; un état 3200×2000 = 6,4 Mo).
    #[arg(long, value_enum)]
    pub store: Option<StoreArg>,
    /// Hors écran : taille maximale de `states.raw` en Mo (10⁶ octets ; défaut 1024).
    #[arg(long, value_name = "N")]
    pub max_raw_mb: Option<u64>,
    /// Hors écran : cadencé en temps réel (attend l'instant simulé de chaque présentation ;
    /// un état non prêt à temps est alors prolongé, comme à l'écran).
    #[arg(long)]
    pub paced: bool,
    /// Hors écran : après l'émission, recalcule chaque état par un rendu de référence direct
    /// de la bibliothèque (nouvelle session, nouveau producteur, rendu séquentiel) et compte
    /// les octets d'écart (exige --states) ; contrôle de plomberie (même producteur, même
    /// rendu), pas une vérification indépendante.
    #[arg(long)]
    pub verify: bool,
}

impl FastArgs {
    /// Options effectivement données (pour refuser leur usage hors du profil rapide).
    pub fn used(&self) -> Vec<&'static str> {
        let mut v = Vec::new();
        let mut on = |cond: bool, name: &'static str| {
            if cond {
                v.push(name);
            }
        };
        on(self.code.is_some(), "--code");
        on(self.experimental_codes, "--experimental-codes");
        on(self.hold.is_some(), "--hold");
        on(self.epsilon.is_some(), "--epsilon");
        on(self.rho.is_some(), "--rho");
        on(self.window.is_some(), "--window");
        on(self.module.is_some(), "--module");
        on(self.cell.is_some(), "--cell");
        on(self.program.is_some(), "--program");
        on(self.states.is_some(), "--states");
        on(self.duration.is_some(), "--duration");
        on(self.looped, "--loop");
        on(self.single_pass, "--single-pass");
        on(self.initial_counter.is_some(), "--initial-counter");
        on(self.render_threads.is_some(), "--render-threads");
        on(self.offscreen.is_some(), "--offscreen");
        on(self.screen.is_some(), "--screen");
        on(self.hz.is_some(), "--hz");
        on(self.store.is_some(), "--store");
        on(self.max_raw_mb.is_some(), "--max-raw-mb");
        on(self.paced, "--paced");
        on(self.verify, "--verify");
        v
    }
}

/// Analyse `L×H` (`x`, `X` ou `×`).
pub fn parse_screen(s: &str) -> Result<(u16, u16), String> {
    let t = s.trim();
    let (a, b) = t
        .split_once(['x', 'X', '×'])
        .ok_or_else(|| format!("écran « {s} » : attendu L×H, par exemple 3200x2000"))?;
    let p = |v: &str| -> Result<u16, String> {
        v.trim()
            .parse::<u16>()
            .ok()
            .filter(|&n| n > 0)
            .ok_or_else(|| format!("écran « {s} » : dimension « {v} » invalide"))
    };
    Ok((p(a)?, p(b)?))
}

/// Contrôle les options et rend les réglages (aucune E/S). `seconds` : `--seconds` de `send`,
/// synonyme de `--duration`.
pub fn resolve(a: &FastArgs, seconds: Option<f64>) -> Result<FastSettings, String> {
    let codes = if a.experimental_codes {
        Ff1CodeSet::WithExperimental
    } else {
        Ff1CodeSet::Decided
    };
    let (code, cell, program, single_type_program) = match &a.program {
        None => (
            a.code.unwrap_or(DEFAULT_CODE),
            a.cell.unwrap_or(vq_fast::ff1::geometry::DEFAULT_CELL_PX),
            None,
            None,
        ),
        Some(text) => {
            if a.code.is_some() || a.cell.is_some() {
                return Err(
                    "--program s'exclut avec --code et --cell : chaque type du programme porte \
                     sa cellule et son code"
                        .into(),
                );
            }
            if a.single_pass {
                return Err(
                    "--program et --single-pass s'excluent : un seul tour ne donne au type le \
                     plus robuste qu'une part de chaque chunk, un récepteur limité à ce type ne \
                     finirait jamais"
                        .into(),
                );
            }
            let p = Ff1Program::parse(text, codes).map_err(|e| match e {
                ProgramError::Code(c)
                    if !a.experimental_codes
                        && u8::try_from(c).is_ok_and(|c| EXPERIMENTAL_CODES.contains(&c)) =>
                {
                    format!(
                        "--program : code FF1 {c} EXPÉRIMENTAL : refusé sans \
                         --experimental-codes (codes du produit : 0 à 3)"
                    )
                }
                e => format!("--program « {text} » refusé : {e}"),
            })?;
            let first = p.entries()[0].kind;
            if p.is_mixed() {
                (first.code, first.cell_px, Some(p), None)
            } else {
                (first.code, first.cell_px, None, Some(p.to_string()))
            }
        }
    };
    if !DECIDED_CODES.contains(&code) && !EXPERIMENTAL_CODES.contains(&code) {
        return Err(format!(
            "code FF1 {code} inconnu : 0 à 3 (décidés), 4 à 6 (expérimentaux, avec \
             --experimental-codes)"
        ));
    }
    if EXPERIMENTAL_CODES.contains(&code) && !a.experimental_codes {
        return Err(format!(
            "code FF1 {code} EXPÉRIMENTAL : refusé sans --experimental-codes (codes du produit : \
             0 à 3)"
        ));
    }
    let hold = a.hold.unwrap_or(DEFAULT_HOLD);
    if hold != DEFAULT_HOLD && hold != EXPERIMENTAL_HOLD {
        return Err(format!(
            "tenue {hold} refusée : 8 (défaut) ou 6 (expérimentale)"
        ));
    }
    let epsilon = a.epsilon.unwrap_or(DEFAULT_EPSILON);
    if !(epsilon.is_finite() && (0.0..=1.0).contains(&epsilon)) {
        return Err(format!("ε = {epsilon} hors de [0, 1]"));
    }
    let rho = a.rho.unwrap_or(0.0);
    if !(rho.is_finite() && (0.0..=0.5).contains(&rho)) {
        return Err(format!("ρ = {rho} hors de [0, 0,5]"));
    }
    if let Some(w) = a.window {
        if w == 0 || w > MAX_FAST_WINDOW {
            return Err(format!("fenêtre {w} hors de 1..={MAX_FAST_WINDOW} chunks"));
        }
    }
    if a.states == Some(0) {
        return Err("--states 0 : au moins un état".into());
    }
    if a.looped && a.single_pass {
        return Err("--loop et --single-pass s'excluent (--loop est le défaut)".into());
    }
    let looped = !a.single_pass;
    let max_seconds = match (a.duration, seconds) {
        (Some(_), Some(_)) => {
            return Err("--duration et --seconds sont synonymes : n'en donner qu'un".into())
        }
        (Some(t), None) | (None, Some(t)) => {
            if !(t.is_finite() && t > 0.0) {
                return Err(format!("durée {t} s invalide"));
            }
            Some(t)
        }
        (None, None) => None,
    };
    let render_threads = a.render_threads.unwrap_or(DEFAULT_RENDER_THREADS);
    if render_threads == 0 || render_threads > MAX_RENDER_THREADS {
        return Err(format!(
            "--render-threads {render_threads} hors de 1..={MAX_RENDER_THREADS}"
        ));
    }
    let offscreen = match &a.offscreen {
        None => {
            let only = [
                (a.screen.is_some(), "--screen"),
                (a.hz.is_some(), "--hz"),
                (a.store.is_some(), "--store"),
                (a.max_raw_mb.is_some(), "--max-raw-mb"),
                (a.paced, "--paced"),
                (a.verify, "--verify"),
            ];
            if let Some((_, name)) = only.iter().find(|(set, _)| *set) {
                return Err(format!(
                    "{name} est réservée au chemin hors écran (--offscreen DOSSIER)"
                ));
            }
            None
        }
        Some(dir) => {
            let (width, height) = match &a.screen {
                Some(s) => parse_screen(s)?,
                None => DEFAULT_SCREEN,
            };
            let hz = a.hz.unwrap_or(DEFAULT_HZ);
            if !(hz.is_finite() && hz > 1.0 && hz <= 1000.0) {
                return Err(format!("fréquence simulée {hz} Hz hors de ]1, 1000]"));
            }
            let store = a.store.map_or(Store::Hashes, Store::from);
            let max_mb = a.max_raw_mb.unwrap_or(DEFAULT_MAX_RAW_MB);
            if max_mb == 0 {
                return Err("--max-raw-mb 0 : au moins 1".into());
            }
            let max_raw_bytes = max_mb.saturating_mul(1_000_000);
            if store == Store::Raw {
                let Some(n) = a.states else {
                    return Err(format!(
                        "--store raw exige --states N (un état {width}×{height} = {} octets)",
                        u64::from(width) * u64::from(height)
                    ));
                };
                let need = n.saturating_mul(u64::from(width) * u64::from(height));
                if need > max_raw_bytes {
                    return Err(format!(
                        "--store raw : {n} états {width}×{height} = {need} octets, au-delà de \
                         --max-raw-mb {max_mb}"
                    ));
                }
            }
            if a.verify && a.states.is_none() {
                return Err("--verify exige --states N".into());
            }
            if looped && a.states.is_none() && max_seconds.is_none() {
                return Err(
                    "hors écran, le carrousel continu (défaut) exige une borne : \
                     --states N ou --duration T (ou --single-pass pour un seul tour)"
                        .into(),
                );
            }
            Some(OffscreenSettings {
                dir: dir.clone(),
                width,
                height,
                hz,
                store,
                max_raw_bytes,
                paced: a.paced,
                verify: a.verify,
            })
        }
    };
    Ok(FastSettings {
        code,
        codes,
        hold,
        epsilon,
        rho,
        window: a.window,
        module: a.module.unwrap_or(vq_fast::ff1::geometry::DEFAULT_MODULE),
        cell,
        program,
        single_type_program,
        max_states: a.states,
        max_seconds,
        looped,
        initial_counter: a.initial_counter,
        render_threads,
        offscreen,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fast_settings::{
        fast_config, format_for, framing_for, net_d5_kio_s, program_lines, window_for, Framing,
    };

    fn args() -> FastArgs {
        FastArgs::default()
    }

    #[test]
    fn defaults_follow_the_adr_decisions() {
        let s = resolve(&args(), None).unwrap();
        assert_eq!(s.code, 1);
        assert_eq!(s.codes, Ff1CodeSet::Decided);
        assert_eq!(s.hold, 8);
        assert_eq!(s.epsilon, 0.10);
        assert_eq!(s.rho, 0.0);
        assert_eq!((s.module, s.cell), (20, 2));
        // Carrousel continu par défaut (relecture adverse : un récepteur en retard doit pouvoir
        // finir) ; aucun avertissement.
        assert!(s.looped && s.offscreen.is_none() && s.render_threads == 8);
        assert!(s.warnings().is_empty());
        // Fenêtre automatique : une seule jusqu'à 128 chunks, 64 au-delà.
        assert_eq!(window_for(&s, 120), 128);
        assert_eq!(window_for(&s, 128), 128);
        assert_eq!(window_for(&s, 129), 64);
        let c = fast_config(&s, 400);
        assert_eq!(
            (c.epsilon_ppm, c.window, c.catchup_permille, c.max_tours),
            (100_000, 64, 0, None)
        );
        let looped = resolve(
            &FastArgs {
                looped: true,
                ..args()
            },
            None,
        )
        .unwrap();
        assert_eq!(fast_config(&looped, 10).max_tours, None);
        // Émission bornée seulement sur demande explicite, avec avertissement.
        let single = resolve(
            &FastArgs {
                single_pass: true,
                ..args()
            },
            None,
        )
        .unwrap();
        assert!(!single.looped);
        assert_eq!(fast_config(&single, 10).max_tours, Some(1));
        assert!(single
            .warnings()
            .iter()
            .any(|w| w.contains("--single-pass")));
        assert!(resolve(
            &FastArgs {
                single_pass: true,
                looped: true,
                ..args()
            },
            None
        )
        .is_err());
    }

    #[test]
    fn codes_decided_experimental_and_unknown() {
        for c in 0..=3u8 {
            let s = resolve(
                &FastArgs {
                    code: Some(c),
                    ..args()
                },
                None,
            )
            .unwrap();
            assert_eq!((s.code, s.codes), (c, Ff1CodeSet::Decided));
        }
        for c in 4..=6u8 {
            let e = resolve(
                &FastArgs {
                    code: Some(c),
                    ..args()
                },
                None,
            )
            .unwrap_err();
            assert!(
                e.contains("EXPÉRIMENTAL") && e.contains("--experimental-codes"),
                "{e}"
            );
            let s = resolve(
                &FastArgs {
                    code: Some(c),
                    experimental_codes: true,
                    ..args()
                },
                None,
            )
            .unwrap();
            assert_eq!(s.codes, Ff1CodeSet::WithExperimental);
            assert!(s.experimental_code() && !s.warnings().is_empty());
        }
        for c in [7u8, 15, 255] {
            let e = resolve(
                &FastArgs {
                    code: Some(c),
                    experimental_codes: true,
                    ..args()
                },
                None,
            )
            .unwrap_err();
            assert!(e.contains("inconnu"), "{e}");
        }
    }

    #[test]
    fn hold_and_numeric_bounds() {
        let s = resolve(
            &FastArgs {
                hold: Some(6),
                ..args()
            },
            None,
        )
        .unwrap();
        assert!(s.experimental_hold());
        assert!(s.warnings()[0].contains("EXPÉRIMENTALE"));
        for h in [0u32, 1, 4, 7, 9, 16] {
            let e = resolve(
                &FastArgs {
                    hold: Some(h),
                    ..args()
                },
                None,
            )
            .unwrap_err();
            assert!(e.contains("tenue"), "{e}");
        }
        let bad: Vec<FastArgs> = vec![
            FastArgs {
                epsilon: Some(-0.1),
                ..args()
            },
            FastArgs {
                epsilon: Some(f64::NAN),
                ..args()
            },
            FastArgs {
                epsilon: Some(1.5),
                ..args()
            },
            FastArgs {
                rho: Some(0.6),
                ..args()
            },
            FastArgs {
                window: Some(0),
                ..args()
            },
            FastArgs {
                window: Some(129),
                ..args()
            },
            FastArgs {
                states: Some(0),
                ..args()
            },
            FastArgs {
                duration: Some(0.0),
                ..args()
            },
            FastArgs {
                render_threads: Some(0),
                ..args()
            },
        ];
        for a in bad {
            assert!(resolve(&a, None).is_err(), "{a:?}");
        }
        // --seconds est synonyme de --duration ; les deux ensemble sont refusés.
        let s = resolve(&args(), Some(31.0)).unwrap();
        assert_eq!(s.max_seconds, Some(31.0));
        assert!(resolve(
            &FastArgs {
                duration: Some(31.0),
                ..args()
            },
            Some(31.0)
        )
        .is_err());
    }

    #[test]
    fn offscreen_only_options_and_bounds() {
        for a in [
            FastArgs {
                screen: Some("1920x1080".into()),
                ..args()
            },
            FastArgs {
                paced: true,
                ..args()
            },
            FastArgs {
                store: Some(StoreArg::Raw),
                ..args()
            },
            FastArgs {
                verify: true,
                ..args()
            },
            FastArgs {
                hz: Some(60.0),
                ..args()
            },
        ] {
            let e = resolve(&a, None).unwrap_err();
            assert!(e.contains("hors écran"), "{e}");
        }
        let off = |a: FastArgs| FastArgs {
            offscreen: Some(PathBuf::from("o")),
            ..a
        };
        let s = resolve(
            &off(FastArgs {
                states: Some(10),
                ..args()
            }),
            None,
        )
        .unwrap();
        let o = s.offscreen.unwrap();
        assert_eq!(
            (o.width, o.height, o.hz, o.store),
            (3200, 2000, 120.0, Store::Hashes)
        );
        // Images brutes : bornées par --states et --max-raw-mb.
        let e = resolve(
            &off(FastArgs {
                store: Some(StoreArg::Raw),
                ..args()
            }),
            None,
        )
        .unwrap_err();
        assert!(e.contains("--states"), "{e}");
        let e = resolve(
            &off(FastArgs {
                store: Some(StoreArg::Raw),
                states: Some(1000),
                ..args()
            }),
            None,
        )
        .unwrap_err();
        assert!(e.contains("--max-raw-mb"), "{e}");
        assert!(resolve(
            &off(FastArgs {
                store: Some(StoreArg::Raw),
                states: Some(100),
                ..args()
            }),
            None
        )
        .is_ok());
        // Hors écran, le carrousel continu (défaut, ou --loop) exige une borne ; un seul tour
        // s'arrête de lui-même.
        assert!(resolve(
            &off(FastArgs {
                looped: true,
                ..args()
            }),
            None
        )
        .is_err());
        assert!(resolve(
            &off(FastArgs {
                single_pass: true,
                ..args()
            }),
            None
        )
        .is_ok());
        assert!(resolve(
            &off(FastArgs {
                verify: true,
                single_pass: true,
                ..args()
            }),
            None
        )
        .is_err());
        assert_eq!(parse_screen("3200×2000").unwrap(), (3200, 2000));
        assert_eq!(parse_screen(" 1920X1080 ").unwrap(), (1920, 1080));
        for bad in ["", "3200", "0x10", "ax2", "70000x10"] {
            assert!(parse_screen(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn screen_too_small_is_refused_with_the_format() {
        let s = resolve(&args(), None).unwrap();
        let (f, c) = format_for(3200, 2000, &s).unwrap();
        assert_eq!(
            (f.width, f.height, f.module, f.cell_px, f.code),
            (3200, 2000, 20, 2, 1)
        );
        assert_eq!(c.symbols_per_block, 4);
        assert!(c.blocks > 0 && c.data_symbols == c.blocks * 4 - 1);
        let e = format_for(1000, 500, &s).unwrap_err();
        assert!(e.contains("trop petit"), "{e}");
        assert!(format_for(70_000, 2000, &s).is_err());
        let e = format_for(9000, 2000, &s).unwrap_err();
        assert!(e.contains("refusé"), "{e}");
    }

    fn prog(text: &str) -> FastArgs {
        FastArgs {
            program: Some(text.into()),
            ..args()
        }
    }

    /// `--program` (révision FF1-H § 3) : programme de session mêlée analysé, période et table
    /// `T` ; un programme à un seul type est ramené à FF1 à un type, avec avertissement.
    #[test]
    fn program_is_parsed_and_single_type_is_reduced() {
        let s = resolve(&prog("c2:3x10,c2:0x6"), None).unwrap();
        let p = s.program.as_ref().unwrap();
        assert_eq!(
            (p.len(), p.period(), p.to_string()),
            (2, 16, "c2:3x10,c2:0x6".into())
        );
        assert_eq!(p.flags(), vq_fast::ff1::FLAG_MIXED);
        // Résidus de c2:0 (registre G-A, CALC § 6).
        let rare: Vec<usize> = (0..16).filter(|&r| p.slots()[r] == 1).collect();
        assert_eq!(rare, vec![0, 2, 5, 8, 10, 13]);
        assert!(s.single_type_program.is_none() && s.warnings().is_empty());
        assert!(!s.experimental_code());
        // Un seul type : FF1 à un type (code et cellule du type), signalé.
        let s = resolve(&prog("c3:0x16"), None).unwrap();
        assert!(s.program.is_none());
        assert_eq!((s.code, s.cell), (0, 3));
        assert_eq!(s.single_type_program.as_deref(), Some("c3:0x16"));
        assert!(
            s.warnings().iter().any(|w| w.contains("un type")),
            "{:?}",
            s.warnings()
        );
        // Codes expérimentaux : admis avec l'option seulement.
        let e = resolve(&prog("c2:4x8,c3:0x8"), None).unwrap_err();
        assert!(
            e.contains("EXPÉRIMENTAL") && e.contains("--experimental-codes"),
            "{e}"
        );
        let s = resolve(
            &FastArgs {
                experimental_codes: true,
                ..prog("c2:4x8,c3:0x8")
            },
            None,
        )
        .unwrap();
        assert!(s.experimental_code());
        assert!(
            s.warnings()[0].contains("code 4 EXPÉRIMENTAL"),
            "{:?}",
            s.warnings()
        );
    }

    /// Refus avant toute préparation : grammaire et bornes du programme, `--program` avec
    /// `--code`, `--cell` ou `--single-pass` (révision FF1-H § 3, test (8) du § 7).
    #[test]
    fn program_refusals() {
        for (a, want) in [
            (prog(""), "vide"),
            (prog("c2:3x10,c2:0x5"), "période 15"),
            (prog("c2:3x10;c2:0x6"), "mal formée"),
            (prog("c5:3x16"), "cellule"),
            (prog("c2:7x16"), "code refusé"),
            (prog("c2:3x8,c2:3x8"), "répété"),
            (prog("c2:3x0,c2:0x16"), "nul"),
            (
                prog("c2:0x2,c2:1x2,c2:2x2,c2:3x2,c3:0x2,c3:1x2,c3:2x2,c3:3x2"),
                "8 types",
            ),
            (
                FastArgs {
                    code: Some(3),
                    ..prog("c2:3x10,c2:0x6")
                },
                "--code",
            ),
            (
                FastArgs {
                    cell: Some(2),
                    ..prog("c2:3x10,c2:0x6")
                },
                "--cell",
            ),
            (
                FastArgs {
                    single_pass: true,
                    ..prog("c2:3x10,c2:0x6")
                },
                "--single-pass",
            ),
            (
                FastArgs {
                    single_pass: true,
                    ..prog("c2:3x16")
                },
                "--single-pass",
            ),
        ] {
            let e = resolve(&a, None).unwrap_err();
            assert!(e.contains(want), "{a:?} : {e}");
        }
        assert_eq!(prog("c2:3x16").used(), vec!["--program"]);
    }

    /// Validation sur l'écran RÉEL (CALC § 9) : à M = 20, c8 n'a aucun bloc sur 1920 × 1080 et
    /// c12 aucun sur 2560 × 1440 ; G-C passe sur 3200 × 2000. Une session à un type garde le
    /// format de [`format_for`].
    #[test]
    fn program_is_validated_on_the_real_screen() {
        let gc = resolve(&prog("c2:3x4,c2:2x3,c4:3x4,c8:0x5"), None).unwrap();
        let Framing::Mixed {
            program,
            formats,
            capacities,
        } = framing_for(3200, 2000, &gc).unwrap()
        else {
            panic!("session mêlée attendue");
        };
        assert_eq!(formats.len(), 4);
        assert!(formats
            .iter()
            .all(|f| (f.width, f.height, f.module) == (3200, 2000, 20)));
        assert_eq!(
            formats
                .iter()
                .map(|f| (f.cell_px, f.code))
                .collect::<Vec<_>>(),
            vec![(2, 3), (2, 2), (4, 3), (8, 0)]
        );
        // Table du § 1.1 (3200 × 2000, M = 20) : c2 code 3 59 / 353, c4 code 3 14 / 83, c8
        // code 0 3 / 8.
        let bs: Vec<(usize, usize)> = capacities
            .iter()
            .map(|c| (c.blocks, c.data_symbols))
            .collect();
        assert_eq!((bs[0], bs[2], bs[3]), ((59, 353), (14, 83), (3, 8)));
        let lines = program_lines(&program, &capacities, 0.10, 15.0);
        assert_eq!(lines.len(), 6);
        assert!(
            lines[4].contains("c8:0") && lines[4].contains("S = 8"),
            "{lines:?}"
        );
        assert!(
            lines[5].starts_with("  table T (compteur mod 16) : "),
            "{lines:?}"
        );
        let e = framing_for(1920, 1080, &gc).unwrap_err();
        assert!(e.contains("trop petit") && e.contains("c8:0"), "{e}");
        let c12 = resolve(&prog("c2:3x8,c12:3x8"), None).unwrap();
        assert!(framing_for(2560, 1440, &c12).unwrap_err().contains("c12:3"));
        assert!(framing_for(3840, 2160, &c12).is_ok());
        assert!(framing_for(70_000, 2000, &c12).is_err());
        let s = resolve(&args(), None).unwrap();
        assert_eq!(
            framing_for(3200, 2000, &s).unwrap(),
            Framing::Single(format_for(3200, 2000, &s).unwrap().0)
        );
    }

    /// Lot A5-2 : `--cell 6|8|12` en session à un type, validé sur l'écran réel (CALC § 9 de
    /// la révision FF1-H : à M = 20, c8 sans bloc sur 1920 × 1080, c12 sans bloc sur
    /// 2560 × 1440) ; une cellule hors de {2, 3, 4, 6, 8, 12} est refusée.
    #[test]
    fn large_cells_are_validated_on_the_real_screen() {
        let with = |cell: u8, code: u8| FastArgs {
            cell: Some(cell),
            code: Some(code),
            ..args()
        };
        let c6 = resolve(&with(6, 3), None).unwrap();
        let (f, cap) = format_for(3200, 2000, &c6).unwrap();
        assert_eq!((f.cell_px, cap.blocks, cap.data_symbols), (6, 6, 35));
        let c8 = resolve(&with(8, 0), None).unwrap();
        assert!(format_for(1920, 1080, &c8)
            .unwrap_err()
            .contains("trop petit"));
        let (_, cap) = format_for(3200, 2000, &c8).unwrap();
        assert_eq!((cap.blocks, cap.data_symbols), (3, 8));
        let c12 = resolve(&with(12, 3), None).unwrap();
        assert!(format_for(2560, 1440, &c12).is_err());
        assert_eq!(format_for(3840, 2160, &c12).unwrap().1.blocks, 2);
        for bad in [5u8, 7, 10, 16] {
            let r = resolve(&with(bad, 1), None).and_then(|s| format_for(3200, 2000, &s));
            assert!(r.is_err(), "cellule {bad}");
        }
    }

    /// NET D5 (révision FF1-H § 4.6) : `S · 256 · f / (1 + ε) · 0,998 / 1 024`.
    #[test]
    fn net_d5_formula() {
        // c2 code 3 à 3200 × 2000 : 353 symboles, 15 états/s, ε = 10 % → 1 201,0 Kio/s.
        let v = net_d5_kio_s(353, 15.0, 0.10);
        assert!((v - 1201.0).abs() < 0.01, "{v}");
        assert_eq!(net_d5_kio_s(0, 15.0, 0.1), 0.0);
    }

    #[test]
    fn used_lists_every_given_option() {
        assert!(args().used().is_empty());
        let a = FastArgs {
            code: Some(3),
            looped: true,
            offscreen: Some(PathBuf::from("d")),
            ..args()
        };
        assert_eq!(a.used(), vec!["--code", "--loop", "--offscreen"]);
    }

    /// Scission MIG-8a : `--store` garde ses valeurs et leur aide ; chacune est convertie vers
    /// le [`Store`] du runtime, `hashes` par défaut.
    #[test]
    fn store_argument_keeps_its_values_and_maps_to_the_runtime_type() {
        let values: Vec<(String, String)> = StoreArg::value_variants()
            .iter()
            .map(|v| {
                let p = v.to_possible_value().unwrap();
                let help = p.get_help().map(ToString::to_string).unwrap_or_default();
                (p.get_name().to_owned(), help)
            })
            .collect();
        assert_eq!(
            values,
            [
                (
                    "hashes".to_owned(),
                    "Empreinte SHA-256 de chaque état (index `states.jsonl`), sans les images"
                        .to_owned()
                ),
                (
                    "raw".to_owned(),
                    "Images brutes concaténées (`states.raw`, L × H octets par état) en plus \
                     des empreintes"
                        .to_owned()
                ),
            ]
        );
        assert_eq!(Store::from(StoreArg::Hashes), Store::Hashes);
        assert_eq!(Store::from(StoreArg::Raw), Store::Raw);
        let store = |store: Option<StoreArg>| {
            let a = FastArgs {
                offscreen: Some(PathBuf::from("o")),
                states: Some(1),
                store,
                ..args()
            };
            resolve(&a, None).unwrap().offscreen.unwrap().store
        };
        assert_eq!(store(None), Store::Hashes);
        assert_eq!(store(Some(StoreArg::Hashes)), Store::Hashes);
        assert_eq!(store(Some(StoreArg::Raw)), Store::Raw);
    }
}
