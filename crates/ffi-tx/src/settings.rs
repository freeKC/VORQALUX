//! Réglages d'une émission Android du profil rapide FF1 (EXPÉRIMENTAL) et leur résolution en
//! réglages du runtime de la façade (`vorqalux_tx::runtime::fast_settings::FastSettings`).
//!
//! L'émission par défaut part de l'émission de référence de l'émetteur Windows prévue pour une
//! webcam (`vorqalux send FICHIER --profile fast --program "c2:3x4,c2:2x3,c4:3x4,c8:0x5"
//! --hold 6 --module 20 --loop`) : même carrousel continu, même code et mêmes ε et ρ par défaut,
//! mêmes types rapides ; seul le type robuste du programme diffère : c6:0 au lieu de c8:0, à parts
//! égales ([`DEFAULT_PROGRAM`], décision du 2026-12-13). La tenue y est exprimée en TEMPS (50 ms,
//! soit 6 rafraîchissements à 120 Hz) et convertie en rafraîchissements d'après la cadence
//! MESURÉE de l'écran du téléphone ([`hold_for`]). Le module demandé ([`DEFAULT_PHONE_MODULE`] par défaut) n'est PAS ajusté ici :
//! la trame, le module et au besoin le programme émis sont décidés pour la zone d'émission par la
//! règle partagée de la façade (`vorqalux_tx::runtime::surface::fit_surface`, appelée par
//! [`crate::engine::fit_zone`]), la même que celle de l'application Windows.
//!
//! Les contrôles reprennent ceux de l'analyse de la ligne de commande de l'émetteur de bureau
//! (`apps/desktop/src/fast_args.rs`, fonction `resolve`), qui vit dans l'application et n'est donc
//! pas atteignable depuis cette crate ; aucun format, aucun identifiant ni aucun défaut de l'ADR
//! 0012 n'est changé : les valeurs viennent des constantes de la façade.

use serde::{Deserialize, Serialize};
use vorqalux_tx::ff1::{Ff1CodeSet, Ff1Program, ProgramError, MAX_FAST_WINDOW};
use vorqalux_tx::runtime::fast_settings::{
    FastSettings, DECIDED_CODES, DEFAULT_CODE, DEFAULT_EPSILON, EXPERIMENTAL_CODES,
    MAX_RENDER_THREADS,
};

use crate::error::TxCoreError;

/// Programme de types de l'émission de référence (séance G-C, retour du lot webcam § 9) ; il
/// reste celui des tests et outils qui rejouent la référence, mais n'est plus le défaut du
/// téléphone ([`DEFAULT_PROGRAM`]).
pub const REFERENCE_PROGRAM: &str = "c2:3x4,c2:2x3,c4:3x4,c8:0x5";
/// Programme de types émis PAR DÉFAUT par le téléphone : celui de la référence où le type robuste
/// c8:0 est remplacé par c6:0, à parts égales (5 états sur 16) ; types rapides inchangés.
/// Décision du propriétaire du 2026-12-13 au soir (option A), d'après la séance du même jour
/// (`docs/reports/SEANCE_webcam_2026-12-13.md`) : une webcam de portable ne lit, dans le
/// programme de référence, que c8:0 (2 symboles par état, environ 3 Kio/s), alors qu'elle lit
/// c6:0 (8 symboles par état en plein écran, 96 % des blocs décodés). Aucun format ne change.
pub const DEFAULT_PROGRAM: &str = "c2:3x4,c2:2x3,c4:3x4,c6:0x5";
/// Durée d'état de l'émission de référence : tenue 6 à 120 Hz, soit 50 ms (20 états/s).
pub const REFERENCE_STATE_MS: f64 = 50.0;
/// Module demandé par défaut (pixels physiques) : celui de la référence (M = 20, ADR 0012 D1, le
/// seul filmé) ; si la zone d'émission est trop petite, la règle partagée de la façade
/// (`fit_surface`) le réduit (module proportionnel `⌊min(L, H)/100⌋`, plancher 6). CALCUL pour
/// l'écran du S24+ en paysage (3120 × 1440, pas de pixel ≈ 0,0495 mm ; trame d'environ
/// 3072 × 1392 après marges) reçu par une webcam 1280 × 720 (champ horizontal SUPPOSÉ de 65°) :
/// M = 20 fait ≈ 0,99 mm, soit ≈ 3,3 px de webcam à 30 cm et 2,0 px à 50 cm (prise G-C de la
/// séance G, 640 × 360 sur l'écran 3200 × 2000 à M = 20 : au plus 4 px par module, type c8:0
/// décodé au rejeu). Un module plus grand grossirait marqueurs et bandeau, mais la limite de la
/// webcam est la cellule de données (c8 : 0,40 mm, ≈ 1,3 px à 30 cm, indépendante de M) et le
/// type robuste c8:0 du programme de référence perd un bloc sur deux dès M = 23 sur cette trame
/// (test `robust_type_blocks_on_the_phone_frame`). Avec le programme par défaut
/// ([`DEFAULT_PROGRAM`]), c6:0 a 2 blocs par état à M = 20 dans la zone sous l'habillage de
/// l'appareil d'essai (2528 × 1344) et 3 en plein écran (2938 × 1344) (test
/// `default_program_keeps_its_robust_type_in_the_test_phone_zones`). Valeur de DÉPART : seul
/// M = 20 a été filmé (téléphone à 30 cm au plus de la webcam).
pub const DEFAULT_PHONE_MODULE: u8 = 20;
/// Fils de rendu par défaut sur un téléphone (HYPOTHÈSE, à mesurer : le défaut de bureau est 8).
pub const PHONE_RENDER_THREADS: usize = 4;
/// Borne de la tenue en rafraîchissements (une demi-seconde à 120 Hz au plus par état est déjà
/// très lent ; au-delà, refus explicite).
pub const MAX_HOLD: u32 = 240;
/// Taille maximale du journal par défaut (Mo = 10⁶ octets).
pub const DEFAULT_TXLOG_MAX_MB: u64 = 256;

/// Réglages demandés par l'application (JSON, champs facultatifs : défauts du téléphone).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct EmitSettings {
    /// Programme de types (`c2:3x4,…`) ; `None` : session à un type (`code`, `cell`).
    pub program: Option<String>,
    /// Code d'une session à un type (défaut : réglage R, code 1).
    pub code: Option<u8>,
    /// Cellule d'une session à un type (défaut : 2 px).
    pub cell: Option<u8>,
    /// Module demandé (pixels physiques) ; `None` : [`DEFAULT_PHONE_MODULE`]. La règle partagée
    /// le garde s'il tient dans la zone, le réduit sinon.
    pub module: Option<u8>,
    /// Durée d'un état (ms), convertie en rafraîchissements par [`hold_for`].
    pub state_ms: f64,
    /// Réserve ε du carrousel.
    pub epsilon: f64,
    /// Part de rattrapage ρ.
    pub rho: f64,
    /// Fenêtre (chunks) ; `None` : choix de la façade (`window_for`).
    pub window: Option<u32>,
    /// Carrousel continu (défaut) ; faux : un seul tour (refusé avec un programme mêlé).
    pub looped: bool,
    /// Admet les codes EXPÉRIMENTAUX 4 à 6.
    pub experimental_codes: bool,
    /// Compteur initial ; `None` : tiré au hasard (ADR 0012 D1), comme sur le bureau.
    pub initial_counter: Option<u32>,
    /// Fils du pool de rendu (1 : rendu sur le fil de pré-calcul).
    pub render_threads: usize,
    /// Nombre d'états au plus (essais) ; `None` : sans borne.
    pub max_states: Option<u64>,
    /// Taille maximale du journal d'émission (Mo).
    pub txlog_max_mb: u64,
}

impl Default for EmitSettings {
    fn default() -> EmitSettings {
        EmitSettings {
            program: Some(DEFAULT_PROGRAM.into()),
            code: None,
            cell: None,
            module: None,
            state_ms: REFERENCE_STATE_MS,
            epsilon: DEFAULT_EPSILON,
            rho: 0.0,
            window: None,
            looped: true,
            experimental_codes: false,
            initial_counter: None,
            render_threads: PHONE_RENDER_THREADS,
            max_states: None,
            txlog_max_mb: DEFAULT_TXLOG_MAX_MB,
        }
    }
}

/// Tenue (rafraîchissements par état) qui donne au moins `state_ms` à `hz` : le multiple entier
/// le plus proche s'il est à moins de 2 % d'une période (60 Hz et 50 ms : 3 ; 119,88 Hz : 6),
/// sinon l'arrondi supérieur (90 Hz et 50 ms : 4,5 → 5, soit 55,6 ms) ; au moins 1.
pub fn hold_for(state_ms: f64, hz: f64) -> Result<u32, TxCoreError> {
    if !(state_ms.is_finite() && state_ms > 0.0) {
        return Err(TxCoreError::InvalidArgument(format!(
            "durée d'état {state_ms} ms invalide"
        )));
    }
    if !(hz.is_finite() && hz > 1.0 && hz <= 1000.0) {
        return Err(TxCoreError::InvalidArgument(format!(
            "fréquence d'écran {hz} Hz hors de ]1, 1000]"
        )));
    }
    let x = state_ms * hz / 1000.0;
    let r = x.round();
    let hold = if (x - r).abs() < 0.02 { r } else { x.ceil() }.max(1.0);
    if hold > f64::from(MAX_HOLD) {
        return Err(TxCoreError::InvalidArgument(format!(
            "durée d'état {state_ms} ms à {hz} Hz : {hold} rafraîchissements, au-delà de {MAX_HOLD}"
        )));
    }
    Ok(hold as u32)
}

/// Résout les réglages DEMANDÉS à `hz` (cadence mesurée, ou fréquence du mode pour une
/// prévisualisation) : réglages du runtime de la façade, tenue en rafraîchissements comprise,
/// module demandé tel quel. Aucune E/S. La trame et le module émis viennent ensuite de la règle
/// partagée ([`crate::engine::fit_zone`]).
pub fn resolve(s: &EmitSettings, hz: f64) -> Result<FastSettings, TxCoreError> {
    let bad = |m: String| Err(TxCoreError::InvalidArgument(m));
    let codes = if s.experimental_codes {
        Ff1CodeSet::WithExperimental
    } else {
        Ff1CodeSet::Decided
    };
    let (code, cell, program, single_type_program) = match &s.program {
        None => (
            s.code.unwrap_or(DEFAULT_CODE),
            s.cell.unwrap_or(vorqalux_tx::ff1::DEFAULT_CELL_PX),
            None,
            None,
        ),
        Some(text) => {
            if s.code.is_some() || s.cell.is_some() {
                return bad(
                    "programme, code et cellule s'excluent : chaque type du programme porte sa \
                     cellule et son code"
                        .into(),
                );
            }
            let p = Ff1Program::parse(text, codes).map_err(|e| {
                TxCoreError::InvalidArgument(match e {
                    ProgramError::Code(c)
                        if !s.experimental_codes
                            && u8::try_from(c).is_ok_and(|c| EXPERIMENTAL_CODES.contains(&c)) =>
                    {
                        format!(
                            "programme : code FF1 {c} EXPÉRIMENTAL, refusé sans les codes \
                             expérimentaux (codes du produit : 0 à 3)"
                        )
                    }
                    e => format!("programme « {text} » refusé : {e}"),
                })
            })?;
            if p.is_mixed() && !s.looped {
                return bad(
                    "programme mêlé et tour unique s'excluent : un seul tour ne donne au type le \
                     plus robuste qu'une part de chaque chunk"
                        .into(),
                );
            }
            let first = p.entries()[0].kind;
            if p.is_mixed() {
                (first.code, first.cell_px, Some(p), None)
            } else {
                (first.code, first.cell_px, None, Some(p.to_string()))
            }
        }
    };
    if !DECIDED_CODES.contains(&code) && !EXPERIMENTAL_CODES.contains(&code) {
        return bad(format!(
            "code FF1 {code} inconnu : 0 à 3 (décidés), 4 à 6 (expérimentaux)"
        ));
    }
    if EXPERIMENTAL_CODES.contains(&code) && !s.experimental_codes {
        return bad(format!(
            "code FF1 {code} EXPÉRIMENTAL : refusé sans les codes expérimentaux"
        ));
    }
    let hold = hold_for(s.state_ms, hz)?;
    if !(s.epsilon.is_finite() && (0.0..=1.0).contains(&s.epsilon)) {
        return bad(format!("ε = {} hors de [0, 1]", s.epsilon));
    }
    if !(s.rho.is_finite() && (0.0..=0.5).contains(&s.rho)) {
        return bad(format!("ρ = {} hors de [0, 0,5]", s.rho));
    }
    if let Some(w) = s.window {
        if w == 0 || w > MAX_FAST_WINDOW {
            return bad(format!("fenêtre {w} hors de 1..={MAX_FAST_WINDOW} chunks"));
        }
    }
    if s.max_states == Some(0) {
        return bad("nombre d'états 0 : au moins un état".into());
    }
    if s.render_threads == 0 || s.render_threads > MAX_RENDER_THREADS {
        return bad(format!(
            "fils de rendu {} hors de 1..={MAX_RENDER_THREADS}",
            s.render_threads
        ));
    }
    if s.txlog_max_mb == 0 {
        return bad("journal : taille maximale 0 Mo".into());
    }
    Ok(FastSettings {
        code,
        codes,
        hold,
        epsilon: s.epsilon,
        rho: s.rho,
        window: s.window,
        module: s.module.unwrap_or(DEFAULT_PHONE_MODULE),
        cell,
        program,
        single_type_program,
        max_states: s.max_states,
        max_seconds: None,
        looped: s.looped,
        initial_counter: s.initial_counter,
        render_threads: s.render_threads,
        offscreen: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Tenue en TEMPS : 50 ms font 6 rafraîchissements à 120 Hz (référence), 3 à 60 Hz, 6 à
    /// 119,88 Hz (cadence mesurée légèrement basse), 5 à 90 Hz (jamais plus court que demandé).
    #[test]
    fn hold_follows_the_state_duration_in_time() {
        assert_eq!(hold_for(50.0, 120.0).unwrap(), 6);
        assert_eq!(hold_for(50.0, 60.0).unwrap(), 3);
        assert_eq!(hold_for(50.0, 119.88).unwrap(), 6);
        assert_eq!(hold_for(50.0, 60.0000001).unwrap(), 3);
        assert_eq!(hold_for(50.0, 90.0).unwrap(), 5);
        assert_eq!(hold_for(1.0, 60.0).unwrap(), 1);
        assert_eq!(hold_for(66.7, 120.0).unwrap(), 8);
        assert!(hold_for(0.0, 60.0).is_err());
        assert!(hold_for(50.0, f64::NAN).is_err());
        assert!(hold_for(50.0, 1.0).is_err());
        assert!(hold_for(10_000.0, 120.0).is_err());
    }

    /// CALCUL du choix du module (voir [`DEFAULT_PHONE_MODULE`]) : blocs par état de chaque type
    /// du programme de référence sur la trame du S24+ en paysage (3072 × 1392 après marges) ; le
    /// type robuste c8:0 garde deux blocs jusqu'à M = 22 et n'en a plus qu'un au-delà. Le
    /// programme par défaut a lui aussi un bloc au moins par type à M = 20 sur cette trame.
    #[test]
    fn robust_type_blocks_on_the_phone_frame() {
        let p = Ff1Program::parse(REFERENCE_PROGRAM, Ff1CodeSet::Decided).unwrap();
        let blocks = |m: u8| -> Vec<usize> {
            p.capacities(3072, 1392, m)
                .unwrap()
                .iter()
                .map(|c| c.blocks)
                .collect()
        };
        let robust = p.entries().len() - 1;
        assert_eq!(p.entries()[robust].kind.to_string(), "c8:0");
        for m in [20u8, 22] {
            assert_eq!(blocks(m)[robust], 2, "M = {m} : {:?}", blocks(m));
        }
        for m in [23u8, 30, 36] {
            assert_eq!(blocks(m)[robust], 1, "M = {m} : {:?}", blocks(m));
        }
        // Chaque type a au moins un bloc au module par défaut, avec la référence et le défaut.
        assert!(blocks(DEFAULT_PHONE_MODULE).iter().all(|&b| b >= 1));
        let d = Ff1Program::parse(DEFAULT_PROGRAM, Ff1CodeSet::Decided).unwrap();
        assert!(d
            .capacities(3072, 1392, DEFAULT_PHONE_MODULE)
            .unwrap()
            .iter()
            .all(|c| c.blocks >= 1));
    }

    /// Défauts : programme mêlé du téléphone (celui de la référence, c6:0 à la place de c8:0 à
    /// parts égales), carrousel continu, code des types, tenue 6 à 120 Hz ; JSON partiel complété
    /// par les défauts ; champ inconnu refusé.
    #[test]
    fn defaults_are_the_phone_emission() {
        let s = EmitSettings::default();
        let f = resolve(&s, 120.0).unwrap();
        assert_eq!(f.hold, 6);
        assert_eq!(f.module, 20);
        assert!(f.looped);
        let p = f.program.as_ref().unwrap();
        assert_eq!(p.to_string(), DEFAULT_PROGRAM);
        assert_eq!((f.code, f.cell), (3, 2));
        assert_eq!(f.epsilon, DEFAULT_EPSILON);
        assert_eq!(f.render_threads, PHONE_RENDER_THREADS);
        // Même période et mêmes parts que la référence ; seul le type robuste change.
        let r = Ff1Program::parse(REFERENCE_PROGRAM, Ff1CodeSet::Decided).unwrap();
        let counts = |p: &Ff1Program| p.entries().iter().map(|e| e.count).collect::<Vec<_>>();
        assert_eq!(counts(p), counts(&r));
        let kinds = |p: &Ff1Program| {
            p.entries()
                .iter()
                .map(|e| e.kind.to_string())
                .collect::<Vec<_>>()
        };
        assert_eq!(kinds(p), ["c2:3", "c2:2", "c4:3", "c6:0"]);
        assert_eq!(kinds(&r), ["c2:3", "c2:2", "c4:3", "c8:0"]);
        let partial: EmitSettings = serde_json::from_str(r#"{"state_ms": 66.7}"#).unwrap();
        assert_eq!(partial.program.as_deref(), Some(DEFAULT_PROGRAM));
        assert_eq!(resolve(&partial, 120.0).unwrap().hold, 8);
        assert!(serde_json::from_str::<EmitSettings>(r#"{"holdd": 6}"#).is_err());
        let at60 = resolve(&s, 60.0).unwrap();
        assert_eq!(at60.hold, 3);
    }

    /// Refus explicites : codes expérimentaux sans l'option, programme avec code, tour unique
    /// avec un programme mêlé, bornes numériques.
    #[test]
    fn refusals_are_explicit() {
        let base = EmitSettings::default;
        let r = |s: EmitSettings| resolve(&s, 120.0).unwrap_err().to_string();
        assert!(r(EmitSettings {
            program: Some("c2:4x2,c8:0x2".into()),
            ..base()
        })
        .contains("EXPÉRIMENTAL"));
        assert!(r(EmitSettings {
            code: Some(1),
            ..base()
        })
        .contains("s'excluent"));
        assert!(r(EmitSettings {
            looped: false,
            ..base()
        })
        .contains("tour unique"));
        assert!(r(EmitSettings {
            program: None,
            code: Some(9),
            ..base()
        })
        .contains("inconnu"));
        assert!(r(EmitSettings {
            epsilon: 2.0,
            ..base()
        })
        .contains("ε"));
        assert!(r(EmitSettings {
            window: Some(0),
            ..base()
        })
        .contains("fenêtre"));
        assert!(r(EmitSettings {
            render_threads: 0,
            ..base()
        })
        .contains("fils de rendu"));
        assert!(r(EmitSettings {
            max_states: Some(0),
            ..base()
        })
        .contains("au moins un état"));
        // Session à un type : code et cellule donnés, tour unique admis.
        let one = resolve(
            &EmitSettings {
                program: None,
                code: Some(0),
                cell: Some(3),
                looped: false,
                ..base()
            },
            60.0,
        )
        .unwrap();
        assert_eq!((one.code, one.cell, one.looped), (0, 3, false));
        assert!(one.program.is_none());
        // Programme à un seul type : ramené à une session à un type.
        let single = resolve(
            &EmitSettings {
                program: Some("c8:0x16".into()),
                ..base()
            },
            60.0,
        )
        .unwrap();
        assert_eq!((single.code, single.cell), (0, 8));
        assert!(single.program.is_none());
        assert_eq!(single.single_type_program.as_deref(), Some("c8:0x16"));
    }
}
