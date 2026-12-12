//! `vq-webcam-rx` : récepteur VORQALUX EXPÉRIMENTAL par webcam sous Windows (étape O-5, voie B
//! de `docs/reports/RX_DESKTOP_webcam_etude.md` § 5, réduite au chemin le plus court).
//!
//! Capture Media Foundation (module `mf`, seul module à code non sûr, Windows seulement), ou
//! source simulée qui rejoue un jeu `vqlab-capture-1` par la même interface (module `sim`) ;
//! réception par la session rapide native de la façade `vorqalux-rx` (module `rx`), la même que
//! celle du téléphone. Aucun canal retour, aucun accès réseau. Hors Windows, le programme compile
//! et la source simulée fonctionne ; la capture répond « capture non disponible sur cette
//! plateforme ».
//!
//! Usage : `vq-webcam-rx --help` ; page `apps/webcam-rx/README.md`.

mod args;
// Conversion de luminance et choix du mode : employés par la capture (Windows), éprouvés par
// les tests sur toute plateforme.
#[cfg_attr(not(windows), allow(dead_code))]
mod luma;
#[cfg(windows)]
mod mf;
#[cfg_attr(not(windows), allow(dead_code))]
mod mode;
mod record;
mod rx;
mod sim;
mod source;
mod timing;

use std::process::ExitCode;
use std::sync::atomic::AtomicBool;

use source::FrameSource;

/// Arrêt demandé (Ctrl+C, durée maximale, fichier reconstruit).
static STOP: AtomicBool = AtomicBool::new(false);

/// Message hors Windows.
#[cfg(not(windows))]
const NO_CAPTURE: &str = "capture non disponible sur cette plateforme (Windows seulement) ; \
                          --sim DOSSIER rejoue un jeu vqlab-capture-1";

fn open_source(a: &args::Args) -> Result<Box<dyn FrameSource>, String> {
    if let Some(d) = &a.sim {
        return Ok(Box::new(sim::SimSource::open(d, a.sim_speed)?));
    }
    #[cfg(windows)]
    {
        Ok(Box::new(mf::WebcamSource::open(&a.capture)?))
    }
    #[cfg(not(windows))]
    {
        Err(NO_CAPTURE.into())
    }
}

fn install_ctrl_c() {
    #[cfg(windows)]
    if let Err(e) = mf::install_ctrl_c(&STOP) {
        eprintln!("avertissement : {e} (arrêt par --seconds seulement)");
    }
}

fn main() -> ExitCode {
    let a = match args::parse(std::env::args().skip(1)) {
        Ok(a) => a,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::from(2);
        }
    };
    if a.list {
        #[cfg(windows)]
        return match mf::list(a.camera_given.then_some(&a.capture.camera)) {
            Ok(_) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("erreur : {e}");
                ExitCode::from(rx::exit::ERROR)
            }
        };
        #[cfg(not(windows))]
        {
            eprintln!("{NO_CAPTURE}");
            return ExitCode::from(rx::exit::ERROR);
        }
    }
    install_ctrl_c();
    let mut src = match open_source(&a) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("erreur : {e}");
            return ExitCode::from(rx::exit::ERROR);
        }
    };
    let r = if a.probe {
        rx::probe(src.as_mut(), a.seconds.unwrap_or(5.0), &STOP)
    } else {
        rx::run(&a, src.as_mut(), &STOP)
    };
    drop(src);
    match r {
        Ok(code) => ExitCode::from(code),
        Err(e) => {
            eprintln!("erreur : {e}");
            ExitCode::from(rx::exit::ERROR)
        }
    }
}
