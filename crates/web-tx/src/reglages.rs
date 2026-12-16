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
    let program = Ff1Program::parse(DEFAULT_PROGRAM, Ff1CodeSet::Decided)
        .map_err(|e| format!("programme « {DEFAULT_PROGRAM} » refusé : {e}"))?;
    let first = program.entries()[0].kind;
    Ok(FastSettings {
        code: first.code,
        codes: Ff1CodeSet::Decided,
        hold: hold_for(STATE_MS, hz)?,
        epsilon: DEFAULT_EPSILON,
        rho: 0.0,
        window: None,
        module: REQUESTED_MODULE,
        cell: first.cell_px,
        program: Some(program),
        single_type_program: None,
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
    }
}
