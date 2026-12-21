//! Réglages de l'émission Web : ceux du parcours simple « Envoyer » de l'application Android,
//! sans aucun choix laissé au visiteur.
//!
//! Source des valeurs : `crates/ffi-tx/src/settings.rs` (`EmitSettings::default`, `resolve`,
//! `hold_for`) et `apps/android/.../tx/TxSettings.kt` (marge de 8 pixels physiques autour de la
//! zone). Le cœur Android n'est pas atteignable ici (sa crate tire JNI) : les valeurs sont
//! recopiées et le test natif `reglages_egaux_a_ceux_d_android` (tests/natif.rs) vérifie qu'elles
//! sont ÉGALES à celles de `vq_ffi_tx::settings` (réglages résolus identiques champ par champ,
//! même tenue pour une grille de fréquences). Aucun format, aucun identifiant ni aucun défaut de
//! l'ADR 0012 n'est changé.

use vorqalux_tx::ff1::{Ff1CodeSet, Ff1Program};
use vorqalux_tx::runtime::fast_settings::{FastSettings, DEFAULT_EPSILON};

/// Programme de types émis par défaut par le téléphone (`DEFAULT_PROGRAM` de
/// `crates/ffi-tx/src/settings.rs`) : FF1 à types mêlés, codes décidés 0 à 3 seulement.
pub const DEFAULT_PROGRAM: &str = "c2:3x4,c2:2x3,c4:3x4,c6:0x5";

/// Programme du mode « Rapide » : G-A « prudent » des séances (`c2:3x10,c2:0x6`, ADR 0012
/// § 3 et ADR 0013 § 4 ; cellules de 2 px seulement, codes DÉCIDÉS 3 et 0), même module et même
/// durée d'état. MESURE hors ligne de la séance G (`research/reports/G_seance.md` § 3.2, prise GA-E1,
/// caméra 3840 × 2160 de près) : fichier de 12 Mio reconstruit, c2:3 et c2:0 sans perte. Jamais
/// décodé EN TEMPS RÉEL sur le téléphone (la séance H l'a fait avec G-C) ; une webcam ou une
/// caméra 1080p ne lit pas c2:3 (séance G, E3 ; séance I, bloc 2). Aucun format nouveau : un
/// programme de types FF1-H que le récepteur lit dans le bandeau de chaque état.
pub const FAST_PROGRAM: &str = "c2:3x10,c2:0x6";

/// Programme de la vitesse « webcam » (IND-I3-06, demande R4 d'un intégrateur) : un seul type,
/// c6:0 (cellules de 6 px, code DÉCIDÉ 0), donc une session FF1 À UN TYPE, comme l'émission
/// Android du même programme (`resolve` la ramène à `single_type_program`). D'où il vient :
/// étape 5 de la séance du 2026-12-13 (`research/reports/SEANCE_webcam_2026-12-13.md`), où
/// l'APPLICATION ANDROID émettait ce programme vers la webcam intégrée d'un portable (récepteur :
/// application Windows). Jamais émis par un navigateur vers une webcam : NOT RUN ; aucun débit
/// n'est annoncé pour cette vitesse. Aucun format nouveau.
pub const WEBCAM_PROGRAM: &str = "c6:0x16";

/// Seul type que la vitesse « webcam » accepte d'émettre après ajustement à la zone : si la règle
/// partagée `fit_surface` le remplace (zone réduite : c2:0, c2:1…), le démarrage est REFUSÉ
/// (`moteur::plan_zone`), car la webcam de la séance du 2026-12-13 ne lisait que c8:0 et c6:0.
pub const WEBCAM_TYPE: &str = "c6:0";

/// Vitesse d'émission choisie par le visiteur (ou la page).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Speed {
    /// Réglages du parcours simple « Envoyer » d'Android ([`DEFAULT_PROGRAM`]).
    Standard,
    /// Programme G-A des séances ([`FAST_PROGRAM`]).
    Fast,
    /// Programme à un type pour un récepteur webcam ([`WEBCAM_PROGRAM`]).
    Webcam,
}

impl Speed {
    /// Code de l'interface : 0 = standard, 1 = rapide, 2 = webcam.
    pub fn from_code(code: u32) -> Option<Speed> {
        match code {
            0 => Some(Speed::Standard),
            1 => Some(Speed::Fast),
            2 => Some(Speed::Webcam),
            _ => None,
        }
    }

    /// Programme de types demandé.
    pub fn program(self) -> &'static str {
        match self {
            Speed::Standard => DEFAULT_PROGRAM,
            Speed::Fast => FAST_PROGRAM,
            Speed::Webcam => WEBCAM_PROGRAM,
        }
    }

    /// Nom dans les réponses JSON.
    pub fn name(self) -> &'static str {
        match self {
            Speed::Standard => "standard",
            Speed::Fast => "fast",
            Speed::Webcam => "webcam",
        }
    }
}

/// Durée d'un état (ms), en TEMPS quelle que soit la fréquence de l'écran (`REFERENCE_STATE_MS`).
pub const STATE_MS: f64 = 50.0;

/// Module demandé (pixels physiques, `DEFAULT_PHONE_MODULE`) ; la règle partagée le réduit si la
/// zone est trop petite.
pub const REQUESTED_MODULE: u8 = 20;

/// Marge autour de la zone d'émission (pixels physiques, `marginPx` de `TxSettings.kt`), retirée
/// de chaque bord de la surface par le composant avant l'appel à la règle.
pub const MARGIN_PX: u32 = 8;

/// Borne de la tenue en rafraîchissements (`MAX_HOLD`).
pub const MAX_HOLD: u32 = 240;

/// Tenue (rafraîchissements par état) qui donne au moins `state_ms` à `hz` : le multiple entier
/// le plus proche s'il est à moins de 2 % d'une période, sinon l'arrondi supérieur ; au moins 1.
/// Même règle que `hold_for` du cœur Android (60 Hz : 3 ; 120 Hz : 6 ; 90 Hz : 5 ; 144 Hz : 8).
pub fn hold_for(state_ms: f64, hz: f64) -> Result<u32, String> {
    if !(state_ms.is_finite() && state_ms > 0.0) {
        return Err(format!("durée d'état {state_ms} ms invalide"));
    }
    if !(hz.is_finite() && hz > 1.0 && hz <= 1000.0) {
        return Err(format!("fréquence d'écran {hz} Hz hors de ]1, 1000]"));
    }
    let x = state_ms * hz / 1000.0;
    let r = x.round();
    let hold = if (x - r).abs() < 0.02 { r } else { x.ceil() }.max(1.0);
    if hold > f64::from(MAX_HOLD) {
        return Err(format!(
            "durée d'état {state_ms} ms à {hz} Hz : {hold} rafraîchissements, au-delà de {MAX_HOLD}"
        ));
    }
    Ok(hold as u32)
}

/// Réglages DEMANDÉS à `hz` (cadence mesurée) : ceux que `resolve(&EmitSettings::default(), hz)`
/// rend sur Android, compteur initial `initial_counter` (tiré au hasard par le composant, ADR 0012
/// D1) et un seul fil de rendu (le module WebAssembly n'en a pas d'autre ; le nombre de fils ne
/// change pas les images, il ne sert qu'au pool de rendu natif).
pub fn requested(hz: f64, initial_counter: Option<u32>) -> Result<FastSettings, String> {
    requested_for(Speed::Standard, hz, initial_counter)
}

/// Réglages DEMANDÉS de la vitesse `speed` : ceux de [`requested`], programme de la vitesse
/// (identiques à `resolve(&EmitSettings { program: Some(programme), .. }, hz)` d'Android, test
/// natif). Comme `resolve`, un programme à UN type ([`WEBCAM_PROGRAM`]) donne une session FF1 à
/// un type : `program` vide, code et cellule du type, forme canonique dans
/// `single_type_program`.
pub fn requested_for(
    speed: Speed,
    hz: f64,
    initial_counter: Option<u32>,
) -> Result<FastSettings, String> {
    let text = speed.program();
    let program = Ff1Program::parse(text, Ff1CodeSet::Decided)
        .map_err(|e| format!("programme « {text} » refusé : {e}"))?;
    let first = program.entries()[0].kind;
    let (program, single_type_program) = if program.is_mixed() {
        (Some(program), None)
    } else {
        (None, Some(program.to_string()))
    };
    Ok(FastSettings {
        code: first.code,
        codes: Ff1CodeSet::Decided,
        hold: hold_for(STATE_MS, hz)?,
        epsilon: DEFAULT_EPSILON,
        rho: 0.0,
        window: None,
        module: REQUESTED_MODULE,
        cell: first.cell_px,
        program,
        single_type_program,
        max_states: None,
        max_seconds: None,
        looped: true,
        initial_counter,
        render_threads: 1,
        offscreen: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tenue_en_temps() {
        assert_eq!(hold_for(50.0, 60.0).unwrap(), 3);
        assert_eq!(hold_for(50.0, 120.0).unwrap(), 6);
        assert_eq!(hold_for(50.0, 90.0).unwrap(), 5);
        assert_eq!(hold_for(50.0, 144.0).unwrap(), 8);
        assert_eq!(hold_for(50.0, 59.94).unwrap(), 3);
        assert!(hold_for(50.0, 0.5).is_err());
        assert!(hold_for(f64::NAN, 60.0).is_err());
    }

    #[test]
    fn programme_mele_aux_codes_decides() {
        let s = requested(60.0, Some(7)).unwrap();
        assert!(s.program.as_ref().unwrap().is_mixed());
        assert_eq!((s.code, s.cell, s.module, s.hold), (3, 2, 20, 3));
        assert!(s.looped);
        let f = requested_for(Speed::Fast, 60.0, Some(7)).unwrap();
        assert_eq!(f.program.as_ref().unwrap().to_string(), FAST_PROGRAM);
        assert_eq!((f.code, f.cell, f.module, f.hold), (3, 2, 20, 3));
        // Vitesse webcam : session à un type c6:0, comme `resolve` d'Android.
        let w = requested_for(Speed::Webcam, 60.0, Some(7)).unwrap();
        assert!(w.program.is_none());
        assert_eq!(w.single_type_program.as_deref(), Some(WEBCAM_PROGRAM));
        assert_eq!((w.code, w.cell, w.module, w.hold), (0, 6, 20, 3));
        assert_eq!(Speed::from_code(2), Some(Speed::Webcam));
        assert_eq!(Speed::Webcam.name(), "webcam");
        assert_eq!(Speed::from_code(3), None);
    }
}
