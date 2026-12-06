//! vq-sim — canal optique synthétique écran -> caméra (DOSSIER §3 et §12, RECHERCHE_V2 §5.2-5.3).
//!
//! Modèle, pour un pixel capteur :
//! `y = Q(g(intégrale d'exposition de [PSF * L(H(x,y), t) + A(x,y,t)]) + n)`.
//!
//! Chaîne réellement simulée, dans cet ordre :
//! 1. l'émetteur fournit une suite de présentations (images en lumière linéaire voulue) ;
//! 2. l'écran les convertit en lumière émise (encodage TX, quantification 8 bits facultative,
//!    décodage du panneau, pic et niveau de noir) avec un temps de réponse exponentiel des pixels ;
//! 3. chaque ligne capteur intègre sa propre fenêtre d'exposition `[t0 + y*readout/H, + t_exp]`
//!    (rolling shutter) : la ligne mélange donc les présentations qu'elle recouvre ;
//! 4. l'homographie écran -> capteur est appliquée avec intégration surfacique exacte de l'écran
//!    (pixels émissifs constants par morceaux) sur l'empreinte de chaque pixel capteur ;
//! 5. PSF gaussienne en lumière linéaire, lumière ambiante additive, vignettage/gain spatial ;
//! 6. bruit de grenaille + bruit de lecture, saturation, courbe de réponse caméra, quantification 8 bits.
//!
//! Mécanismes non idéaux facultatifs (DOSSIER §3 et §12 : moiré, PWM, mouvements, ISP), tous
//! désactivés par défaut et dans les préréglages historiques, réunis dans
//! [`ChannelParams::handheld_structured`] :
//! - structure de sous-pixels RGB et matrice noire ([`SubpixelLayout`]) ;
//! - échantillonnage physique par photosites, mono ou mosaïque de Bayer réduite 2 × 2
//!   ([`PhotositeSampling`]) : la PSF est alors appliquée AVANT l'échantillonnage (noyau
//!   boîte ⊗ gaussienne intégré analytiquement), ce qui laisse apparaître le moiré par repliement
//!   sans le surestimer. Sans ces options, l'étape 4 est un préfiltre boîte idéal (pixels pleins) :
//!   le moiré y est structurellement absent ;
//! - modulation PWM de l'émission ([`PwmParams`]) : bandes horizontales sous rolling shutter ;
//! - bougé à vitesse constante pendant l'exposition et la lecture ([`MotionParams`]) ;
//! - débruitage et accentuation de l'ISP sur les codes non linéaires ([`IspParams`]).
//!
//! Tous les tirages aléatoires passent par ChaCha seedé ; deux exécutions avec la même seed
//! produisent les mêmes octets, quel que soit le nombre de threads rayon (un flux par ligne).

mod channel;
mod clock;
mod display;
mod error;
mod homography;
mod image;
mod optics;
mod png_io;
mod rng;
mod tone;

pub use channel::{
    AmbientParams, Cfa, Channel, ChannelParams, FrameTruth, Geometry, IspParams, MotionParams,
    OpticsParams, PhotositeSampling, PresentationCache, SensorParams, SimFrame, Simulator,
};
pub use clock::{CameraClock, CaptureEvent, CaptureKind, ClockParams};
pub use display::{
    DisplayModel, DisplayParams, FnScreen, FrameSequence, PwmParams, ScreenSource, SequenceEnd,
    StaticScreen, SubpixelLayout, SubpixelOrder,
};
pub use error::SimError;
pub use homography::{Homography, ScreenView};
pub use image::{LinearImage, LumaFrame};
pub use optics::gaussian_kernel;
pub use png_io::{
    decode_png_gray, encode_png_gray, read_png_gray, write_linear_png, write_png_gray, GrayImage,
};
pub use rng::{GilbertElliott, GilbertElliottState};
pub use tone::{Quantizer, TransferCurve};
