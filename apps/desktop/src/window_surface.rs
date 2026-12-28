//! Surface d'émission FF1 de l'écran Envoyer : plein écran (chemin d'origine) ou FENÊTRE
//! redimensionnable. Ce module porte la logique SANS fenêtre, testée : choix et préréglages,
//! cible observée (taille de la zone cliente en pixels physiques, écran, fréquence, HDR),
//! anti-rebond et transitions (émission, transition sombre, construction, suspension), plan de
//! la trame par la règle de la façade (`vorqalux_tx::runtime::surface::fit_surface`), cumul
//! des comptes de présentation d'un segment à l'autre. Le fil de présentation de la fenêtre
//! (`fast_resizable`) l'applique.
//!
//! Principe (sans canal retour, l'émetteur reste aveugle) : un changement de taille de la
//! fenêtre (ou un passage sur un écran d'une autre échelle ou d'une autre fréquence) arrête
//! AUSSITÔT l'image FF1 (image fixe sombre), attend que la taille soit stable
//! ([`DEBOUNCE`]), puis reprend l'émission du MÊME fichier (même manifeste, même étiquette) dans
//! la plus grande trame de la règle qui tient dans la nouvelle zone cliente, centrée, le reste
//! sombre. Jamais d'image étirée ni mise à l'échelle par l'application : la trame n'est
//! dessinée que si la chaîne d'échange a exactement la taille de la zone cliente.

use std::time::{Duration, Instant};

use vorqalux_tx::runtime::fast_present::PresentSummary;
use vorqalux_tx::runtime::surface::SurfaceFit;

use crate::displays::DisplayInfo;
use crate::fast_args::FastRequest;

/// Surface choisie sur l'écran Envoyer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SurfaceMode {
    /// Plein écran sans bordure (chemin d'origine, seul filmé ; défaut).
    #[default]
    FullScreen,
    /// Fenêtre redimensionnable.
    Window,
}

/// Préréglages de taille de la fenêtre (zone cliente, pixels physiques).
pub const WINDOW_PRESETS: [(u32, u32); 3] = [(1280, 720), (960, 540), (640, 360)];

/// Taille libre de la fenêtre : bornes des champs.
pub const FREE_MIN: (u32, u32) = (320, 180);
pub const FREE_MAX: (u32, u32) = (7680, 4320);

/// Politique de surface du parcours simple (aucun choix n'est demandé à l'utilisateur), en un
/// seul endroit : PLEIN ÉCRAN, seul mode validé par des réceptions réelles (séances G à I ; essais
/// du propriétaire du 2026-12-13 : trois fichiers reçus sur le téléphone). Pour passer à la
/// fenêtre redimensionnable quand elle aura été mesurée (états prolongés au plus 2 % et réception
/// physique, procédure B du retour WINSURFACE), changer cette seule constante : la fenêtre
/// s'ouvrira alors à [`AUTO_WINDOW_SIZE`], bornée à l'écran ([`surface_for`]).
pub const AUTO_SURFACE: SurfaceMode = SurfaceMode::FullScreen;

/// Taille initiale (zone cliente, pixels physiques) de la fenêtre si [`AUTO_SURFACE`] devient
/// [`SurfaceMode::Window`].
pub const AUTO_WINDOW_SIZE: (u32, u32) = WINDOW_PRESETS[0];

/// Surface et taille (pixels physiques) de l'émission du parcours simple sur l'écran `d`.
pub fn auto_surface(d: &DisplayInfo) -> (SurfaceMode, (u32, u32)) {
    surface_for(AUTO_SURFACE, d)
}

/// Taille de la surface `mode` sur l'écran `d` : l'écran entier en plein écran ; en fenêtre,
/// [`AUTO_WINDOW_SIZE`] bornée à l'écran et au minimum [`FREE_MIN`].
pub fn surface_for(mode: SurfaceMode, d: &DisplayInfo) -> (SurfaceMode, (u32, u32)) {
    let size = match mode {
        SurfaceMode::FullScreen => (d.width, d.height),
        SurfaceMode::Window => (
            AUTO_WINDOW_SIZE.0.min(d.width).max(FREE_MIN.0),
            AUTO_WINDOW_SIZE.1.min(d.height).max(FREE_MIN.1),
        ),
    };
    (mode, size)
}

/// Délai sans changement de taille avant de reprendre l'émission : un glissement à la souris
/// produit un événement par pixel ; on ne recalcule qu'une fois la taille stable.
pub const DEBOUNCE: Duration = Duration::from_millis(400);

/// Cible de l'émission : zone cliente et écran qui l'affiche.
#[derive(Debug, Clone)]
pub struct Target {
    /// Zone cliente (pixels physiques).
    pub size: (u32, u32),
    pub display: DisplayInfo,
}

/// Ce qui, dans une cible, oblige à refaire la trame.
#[derive(Debug, Clone, PartialEq)]
pub struct TargetKey {
    pub size: (u32, u32),
    pub display: String,
    /// Fréquence en mHz (exacte si connue).
    pub millihertz: Option<u64>,
    pub hdr: Option<bool>,
    /// Échelle Windows en millièmes.
    pub scale_milli: u64,
}

impl Target {
    pub fn key(&self) -> TargetKey {
        TargetKey {
            size: self.size,
            display: self.display.gdi_name.clone(),
            millihertz: self
                .display
                .refresh_hz()
                .map(|h| (h * 1000.0).round() as u64),
            hdr: self.display.hdr_enabled,
            scale_milli: (self.display.scale_factor * 1000.0).round() as u64,
        }
    }
}

/// Trame de l'émission sur une cible : contrôles de l'écran (HDR coupé, fréquence connue), puis
/// la règle de la façade sur la zone cliente, à la tenue demandée pour cette fréquence.
pub fn plan(target: &Target, requested: &FastRequest) -> Result<SurfaceFit, String> {
    let d = &target.display;
    if d.hdr_enabled == Some(true) {
        return Err(format!(
            "HDR actif sur l'écran {} : le profil rapide exige HDR coupé (les niveaux affichés ne \
             seraient pas les octets émis)",
            d.index
        ));
    }
    let hz = d.refresh_hz().ok_or("fréquence de l'écran inconnue")?;
    requested.fit(target.size.0, target.size.1, hz)
}

/// Phase de la surface fenêtrée.
#[derive(Debug, Clone, PartialEq)]
pub enum Phase {
    /// Image fixe sombre : on attend une taille stable.
    Waiting,
    /// Trame en construction (préparation du fichier, producteur, géométrie) pour `key`.
    Building(TargetKey),
    /// Émission de la trame de `key`.
    Running(TargetKey),
    /// Image sombre : la cible `key` est refusée (trop petite, HDR, fréquence inconnue).
    Suspended(TargetKey, String),
}

/// Décisions de la fenêtre redimensionnable (sans fenêtre ni horloge propre : l'instant est
/// fourni).
#[derive(Debug)]
pub struct Driver {
    debounce: Duration,
    latest: Target,
    since: Instant,
    phase: Phase,
}

impl Driver {
    /// Première cible : construite sans attendre l'anti-rebond.
    pub fn new(initial: Target, now: Instant, debounce: Duration) -> Driver {
        Driver {
            debounce,
            since: now.checked_sub(debounce).unwrap_or(now),
            latest: initial,
            phase: Phase::Waiting,
        }
    }

    pub fn phase(&self) -> &Phase {
        &self.phase
    }

    /// Dernière cible observée.
    pub fn latest(&self) -> &Target {
        &self.latest
    }

    /// Nouvelle observation. Rend vrai si l'émission (ou la construction) en cours doit cesser
    /// AUSSITÔT (image sombre) : la cible a changé.
    pub fn observe(&mut self, t: Target, now: Instant) -> bool {
        let key = t.key();
        if key != self.latest.key() {
            self.since = now;
        }
        self.latest = t;
        let current = match &self.phase {
            Phase::Waiting => return false,
            Phase::Building(k) | Phase::Running(k) | Phase::Suspended(k, _) => k,
        };
        if *current == key {
            return false;
        }
        let stop = matches!(self.phase, Phase::Building(_) | Phase::Running(_));
        self.phase = Phase::Waiting;
        stop
    }

    /// Cible stable depuis l'anti-rebond, à construire maintenant (phase `Waiting` seulement).
    pub fn due(&self, now: Instant) -> Option<&Target> {
        (self.phase == Phase::Waiting && now.saturating_duration_since(self.since) >= self.debounce)
            .then_some(&self.latest)
    }

    /// Construction lancée pour la cible `key`.
    pub fn building(&mut self, key: TargetKey) {
        self.phase = Phase::Building(key);
    }

    /// Construction finie : vrai si elle vaut encore pour la dernière cible (émission), faux
    /// sinon (retour à l'attente ; le résultat est abandonné).
    pub fn built(&mut self) -> bool {
        match &self.phase {
            Phase::Building(k) if *k == self.latest.key() => {
                self.phase = Phase::Running(k.clone());
                true
            }
            _ => {
                self.phase = Phase::Waiting;
                false
            }
        }
    }

    /// Construction abandonnée : attente d'une taille stable (aussitôt si elle l'est déjà).
    pub fn wait(&mut self) {
        self.phase = Phase::Waiting;
    }

    /// Cible refusée : image sombre jusqu'au prochain changement.
    pub fn suspend(&mut self, key: TargetKey, reason: String) {
        self.phase = Phase::Suspended(key, reason);
    }

    /// Émission arrêtée par une erreur du segment : on attend un changement de cible.
    pub fn fail(&mut self, reason: String) {
        self.phase = Phase::Suspended(self.latest.key(), reason);
    }
}

/// Ajoute les comptes d'un segment à ceux de l'émission : sommes des compteurs et des durées,
/// part d'états prolongés et cadence recalculées ; les quantiles de durée restent ceux du
/// segment le plus long (en états).
pub fn merge_presents(total: &mut PresentSummary, seg: &PresentSummary) {
    let longest = seg.states_presented > total.states_presented;
    total.presents += seg.presents;
    total.underflow_presents += seg.underflow_presents;
    total.late_presents += seg.late_presents;
    total.missed_refreshes_est += seg.missed_refreshes_est;
    total.states_presented += seg.states_presented;
    total.states_complete += seg.states_complete;
    total.states_prolonged += seg.states_prolonged;
    total.states_prolonged_uncertain += seg.states_prolonged_uncertain;
    total.states_truncated += seg.states_truncated;
    total.span_s += seg.span_s;
    total.prolonged_ratio = (total.states_complete > 0)
        .then(|| total.states_prolonged as f64 / total.states_complete as f64);
    total.states_per_s = (total.span_s > 0.0).then(|| total.states_presented as f64 / total.span_s);
    total.lead_ms_min = match (total.lead_ms_min, seg.lead_ms_min) {
        (Some(a), Some(b)) => Some(a.min(b)),
        (a, b) => a.or(b),
    };
    if longest {
        total.prep_ms = seg.prep_ms.clone();
        total.symbols_ms = seg.symbols_ms.clone();
        total.render_ms = seg.render_ms.clone();
        total.upload_ms = seg.upload_ms.clone();
    }
}

/// État de la fenêtre d'émission, publié pour l'écran Envoyer (côté émetteur seulement).
#[derive(Debug, Clone, Default)]
pub struct SurfaceLive {
    /// Phase en clair.
    pub state: String,
    /// Zone cliente (pixels physiques).
    pub client: (u32, u32),
    /// Écran et fréquence.
    pub display: String,
    /// Trame effective (résumé) et lignes par type.
    pub fit: Option<String>,
    pub types: Vec<String>,
    /// Replis appliqués.
    pub fallbacks: Vec<String>,
    /// Segments émis (une trame par segment) et transitions.
    pub segments: u32,
    pub transitions: u32,
    /// Dernière raison de suspension ou d'erreur.
    pub note: Option<String>,
}

/// Lignes par type d'une trame (affichage).
pub fn type_lines(fit: &SurfaceFit) -> Vec<String> {
    let fr = |v: f64, d: usize| format!("{v:.d$}").replace('.', ",");
    fit.types
        .iter()
        .map(|t| {
            format!(
                "{} : {} états sur {}, {} blocs, {} symboles par état, {} états/s, brut {} Kio/s",
                t.kind,
                t.count,
                fit.period,
                t.blocks,
                t.data_symbols,
                fr(t.states_per_s, 3),
                fr(t.raw_kio_s, 1)
            )
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use vorqalux_tx::runtime::surface::FitLevel;

    fn display(index: usize, hz: f64, scale: f64) -> DisplayInfo {
        DisplayInfo {
            index,
            gdi_name: format!("\\\\.\\DISPLAY{}", index + 1),
            friendly_name: String::new(),
            width: 3200,
            height: 2000,
            x: 0,
            y: 0,
            scale_factor: scale,
            primary: index == 0,
            refresh_hz_winit: Some(hz),
            refresh_hz_exact: Some(hz),
            signal_vsync_hz: Some(hz),
            hdr_enabled: Some(false),
            hdr_supported: Some(false),
            wide_color_enforced: Some(false),
            max_scale: 7,
            adapter_pci: None,
        }
    }

    fn target(w: u32, h: u32) -> Target {
        Target {
            size: (w, h),
            display: display(0, 120.0, 2.0),
        }
    }

    fn request() -> FastRequest {
        crate::fast_form::FastForm::default().resolve().unwrap()
    }

    /// Parcours simple : plein écran, l'écran entier ; la fenêtre (si la politique change) est
    /// bornée à l'écran.
    #[test]
    fn auto_surface_is_full_screen_on_the_whole_display() {
        let d = display(0, 120.0, 2.0);
        assert_eq!(AUTO_SURFACE, SurfaceMode::FullScreen);
        assert_eq!(auto_surface(&d), (SurfaceMode::FullScreen, (3200, 2000)));
        assert_eq!(
            surface_for(SurfaceMode::Window, &d),
            (SurfaceMode::Window, AUTO_WINDOW_SIZE)
        );
        let small = DisplayInfo {
            width: 1024,
            height: 600,
            ..d
        };
        assert_eq!(
            surface_for(SurfaceMode::Window, &small),
            (SurfaceMode::Window, (1024, 600))
        );
    }

    /// Taille de zone cliente vers trame : la plus grande trame de la règle, centrée.
    #[test]
    fn client_size_to_frame() {
        let f = plan(&target(1280, 720), &request()).unwrap();
        assert_eq!((f.surface, f.frame), ((1280, 720), (1264, 704)));
        assert_eq!(f.origin, (8, 8));
        assert_eq!(f.states_per_s, 20.0);
        let f = plan(&target(7680, 4320), &request()).unwrap();
        assert_eq!(f.origin, ((7680 - 5120) / 2, (4320 - 2880) / 2));
        assert_eq!(
            plan(&target(3200, 2000), &request()).unwrap().level,
            FitLevel::Requested
        );
        assert!(plan(&target(400, 220), &request()).is_err());
        let mut hdr = target(1280, 720);
        hdr.display.hdr_enabled = Some(true);
        assert!(plan(&hdr, &request()).unwrap_err().contains("HDR"));
        let mut unknown = target(1280, 720);
        unknown.display.refresh_hz_exact = None;
        unknown.display.refresh_hz_winit = None;
        assert!(plan(&unknown, &request()).is_err());
    }

    /// Glissement à la souris : un événement par pixel ; l'émission cesse au premier, la trame
    /// n'est refaite qu'une fois, sur la taille finale, après l'anti-rebond.
    #[test]
    fn drag_stops_at_once_and_rebuilds_once_after_debounce() {
        let t0 = Instant::now();
        let mut d = Driver::new(target(1280, 720), t0, DEBOUNCE);
        // Première cible : construite aussitôt.
        let first = d.due(t0).expect("première cible due").key();
        d.building(first.clone());
        assert!(d.built());
        assert_eq!(d.phase(), &Phase::Running(first.clone()));
        // Même taille : rien.
        assert!(!d.observe(target(1280, 720), t0 + Duration::from_millis(5)));
        // Glissement : 200 événements à 5 ms d'écart.
        let mut stops = 0;
        let mut builds = 0;
        let mut now = t0 + Duration::from_millis(10);
        for i in 0..200u32 {
            if d.observe(target(1280 - i, 720 - i / 2), now) {
                stops += 1;
            }
            if d.due(now).is_some() {
                builds += 1;
            }
            now += Duration::from_millis(5);
        }
        assert_eq!(stops, 1, "l'image FF1 cesse au premier pixel de glissement");
        assert_eq!(builds, 0, "aucune trame pendant le glissement");
        assert_eq!(d.phase(), &Phase::Waiting);
        // Taille stable : une seule construction, sur la taille finale.
        assert!(d.due(now + DEBOUNCE / 2).is_none());
        let due = d.due(now + DEBOUNCE).expect("taille stable").clone();
        assert_eq!(due.size, (1081, 621));
        d.building(due.key());
        assert!(d.built());
        assert!(matches!(d.phase(), Phase::Running(k) if k.size == (1081, 621)));
    }

    /// Changement pendant la construction : le résultat est abandonné, nouvelle attente.
    #[test]
    fn change_during_build_discards_the_build() {
        let t0 = Instant::now();
        let mut d = Driver::new(target(1280, 720), t0, DEBOUNCE);
        let k = d.due(t0).unwrap().key();
        d.building(k);
        assert!(d.observe(target(960, 540), t0 + Duration::from_millis(50)));
        assert!(!d.built());
        assert_eq!(d.phase(), &Phase::Waiting);
        assert!(d.due(t0 + Duration::from_millis(50) + DEBOUNCE).is_some());
    }

    /// Fenêtre trop petite : suspendue (image sombre) jusqu'au changement suivant, puis reprise.
    #[test]
    fn too_small_suspends_then_resumes() {
        let t0 = Instant::now();
        let mut d = Driver::new(target(400, 220), t0, DEBOUNCE);
        let t = d.due(t0).unwrap().clone();
        let e = plan(&t, &request()).unwrap_err();
        d.suspend(t.key(), e);
        assert!(matches!(d.phase(), Phase::Suspended(..)));
        assert!(d.due(t0 + DEBOUNCE * 10).is_none());
        // Même taille : reste suspendue ; plus grande : attente puis construction.
        assert!(!d.observe(target(400, 220), t0 + Duration::from_millis(10)));
        assert!(!d.observe(target(960, 540), t0 + Duration::from_millis(20)));
        assert_eq!(d.phase(), &Phase::Waiting);
        let t = d
            .due(t0 + Duration::from_millis(20) + DEBOUNCE)
            .unwrap()
            .clone();
        assert!(plan(&t, &request()).is_ok());
    }

    /// Passage sur un autre écran (autre échelle ou autre fréquence, même taille physique) :
    /// nouvelle trame à la cadence du nouvel écran.
    #[test]
    fn moving_to_another_display_rebuilds_with_its_cadence() {
        let t0 = Instant::now();
        let mut d = Driver::new(target(1280, 720), t0, DEBOUNCE);
        let k = d.due(t0).unwrap().key();
        d.building(k);
        assert!(d.built());
        let other = Target {
            size: (1280, 720),
            display: display(1, 60.0, 1.0),
        };
        assert!(d.observe(other, t0 + Duration::from_millis(30)));
        let t = d
            .due(t0 + Duration::from_millis(30) + DEBOUNCE)
            .unwrap()
            .clone();
        let f = plan(&t, &request()).unwrap();
        assert_eq!(f.hz, 60.0);
        // 50 ms par état sur les deux écrans : la tenue suit la fréquence.
        assert_eq!((f.settings.hold, f.states_per_s), (3, 20.0));
        // Seule l'échelle change : nouvelle cible aussi (la taille physique suit en général).
        let mut scaled = t.clone();
        scaled.display.scale_factor = 1.5;
        assert_ne!(scaled.key(), t.key());
    }

    #[test]
    fn present_counts_add_up_across_segments() {
        let a = PresentSummary {
            presents: 600,
            states_presented: 100,
            states_complete: 99,
            states_prolonged: 1,
            states_truncated: 1,
            span_s: 5.0,
            ..Default::default()
        };
        let b = PresentSummary {
            presents: 1200,
            states_presented: 200,
            states_complete: 199,
            states_prolonged: 3,
            states_truncated: 1,
            span_s: 10.0,
            missed_refreshes_est: 2,
            ..Default::default()
        };
        let mut t = PresentSummary::default();
        merge_presents(&mut t, &a);
        merge_presents(&mut t, &b);
        assert_eq!(t.presents, 1800);
        assert_eq!(t.states_presented, 300);
        assert_eq!(t.states_prolonged, 4);
        assert_eq!(t.missed_refreshes_est, 2);
        assert_eq!(t.span_s, 15.0);
        assert_eq!(t.prolonged_ratio, Some(4.0 / 298.0));
        assert_eq!(t.states_per_s, Some(20.0));
    }
}
