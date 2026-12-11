//! Cadences de diffusion calculées d'après la fréquence RÉELLE de l'écran choisi.
//!
//! DOSSIER §4.3 : B est tenue de façon à produire 10 états/s, les détails H/V/D 20 états/s ;
//! le mode « lent » (premiers essais) vise 5/10. Une tenue est un nombre entier de
//! rafraîchissements : sur un écran dont la fréquence n'est pas multiple de la cible, la
//! cadence effective (affichée) diffère légèrement de la cible.

use std::sync::OnceLock;
use std::time::Instant;

use vq_p0::profile::TILE_COUNT;
use vq_sched::{
    joint_slice, BroadcastConfig, Geometry, Lane, LaneSet, PolicyChoice, MANIFEST_CYCLE_SLOTS,
};

/// Profondeur de pré-calcul (DOSSIER §9 : 2 à 4 états préparés au maximum).
pub const PIPELINE_DEPTH: usize = 4;

/// Fil de calcul du runtime d'émission signalé à l'hôte à son démarrage
/// ([`TxPlatform::on_thread_start`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TxThread {
    /// Fil de pré-calcul des états FF1 (`vq-ff1-precalc`), un par émission.
    Precalc,
    /// Fil du pool de rendu FF1 (`vq-ff1-render-N`, seulement si `render_threads` > 1), un
    /// appel par fil du pool.
    Render,
}

/// Services de l'hôte injectés dans le runtime d'émission (étape MIG-8b) : horloge monotone,
/// fréquence de son compteur et libellé, crochet de démarrage des fils de calcul, identité du
/// logiciel. Pointeurs de fonction et chaînes statiques : valeur `Copy`, sans état ni
/// allocation. L'application fournit la sienne et la passe à chaque
/// point d'entrée ; [`TxPlatform::PORTABLE`] ne sert qu'aux tests et aux hôtes sans horloge
/// propre.
///
/// Cohérence de base exigée : `now_ns` doit être l'horloge que l'hôte lit lui-même sur son fil
/// de présentation, car l'instant d'acquisition qu'il y lit est comparé à
/// `PreparedState::ready_ns` (horloge injectée) pour `lead_ms`.
#[derive(Debug, Clone, Copy)]
pub struct TxPlatform {
    /// Horloge monotone (ns) : fin de préparation de chaque état FF1, ancres des journaux,
    /// origine des horloges simulées hors écran, attente des chemins cadencés (`--paced`) et
    /// mesure du coût d'instrumentation de `simulate`.
    pub now_ns: fn() -> u64,
    /// Fréquence (Hz) du compteur sous-jacent, `None` si elle n'a pas de sens : champ
    /// `qpc_frequency_hz` de la ligne `start` du journal P0.
    pub frequency_hz: fn() -> Option<u64>,
    /// Libellé de l'horloge `now_ns` : champ `clock` des lignes `start` des journaux FF1 et P0
    /// et de l'objet `emission` du bilan P0.
    pub clock_label: &'static str,
    /// Appelé au début de chaque fil de calcul du runtime, sur ce fil ; rend vrai si l'hôte a
    /// relevé sa priorité (`precalc_priority_raised` pour [`TxThread::Precalc`], valeur
    /// ignorée pour [`TxThread::Render`]). Aucun autre fil du runtime ne l'appelle.
    pub on_thread_start: fn(TxThread) -> bool,
    /// Identité du logiciel hôte : objet `software` de la ligne `start` du journal FF1.
    pub software: TxSoftware,
}

/// Nom et version du logiciel qui emploie le runtime d'émission.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TxSoftware {
    pub name: &'static str,
    pub version: &'static str,
}

impl TxPlatform {
    /// Défaut portable : temps écoulé depuis la première lecture (`Instant`), fréquence
    /// absente, crochet de fil sans effet (rend faux), identité du paquet qui porte le runtime.
    pub const PORTABLE: TxPlatform = TxPlatform {
        now_ns: portable_now_ns,
        frequency_hz: no_frequency,
        clock_label: "Instant (ns depuis la première lecture)",
        on_thread_start: no_thread_hook,
        software: TxSoftware {
            name: env!("CARGO_PKG_NAME"),
            version: env!("CARGO_PKG_VERSION"),
        },
    };
}

impl Default for TxPlatform {
    fn default() -> TxPlatform {
        TxPlatform::PORTABLE
    }
}

/// Horloge de [`TxPlatform::PORTABLE`] : nanosecondes écoulées depuis le premier appel.
fn portable_now_ns() -> u64 {
    static ORIGIN: OnceLock<Instant> = OnceLock::new();
    ORIGIN.get_or_init(Instant::now).elapsed().as_nanos() as u64
}

fn no_frequency() -> Option<u64> {
    None
}

fn no_thread_hook(_: TxThread) -> bool {
    false
}

/// Mode de cadence choisi par l'utilisateur.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CadenceMode {
    /// B 10 états/s, détails 20 états/s.
    #[default]
    Normal,
    /// B 5 états/s, détails 10 états/s (premiers essais).
    Slow,
}

impl CadenceMode {
    /// Cibles (états/s) de B et des détails.
    pub fn targets(self) -> (f64, f64) {
        match self {
            CadenceMode::Normal => (10.0, 20.0),
            CadenceMode::Slow => (5.0, 10.0),
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            CadenceMode::Normal => "normale (B 10/s, détails 20/s)",
            CadenceMode::Slow => "lente (B 5/s, détails 10/s)",
        }
    }

    /// Symboles émis par seconde par `lanes` aux cadences CIBLES (slots manifeste compris) :
    /// 157,5 pour les 4 voies en cadence normale, 22,5 pour B seule, moitié en cadence lente.
    /// Sert avant de connaître l'écran ; sur l'écran réel, voir [`Cadence::symbols_per_s`].
    pub fn nominal_symbols_per_s(self, lanes: LaneSet) -> f64 {
        let (b, detail) = self.targets();
        lanes
            .iter()
            .map(|l| TILE_COUNT as f64 * if l == Lane::B { b } else { detail })
            .sum::<f64>()
            / 8.0
    }

    /// Minimum théorique (s) sans aucune perte pour `lanes` aux cadences cibles : C·K symboles
    /// distincts à [`CadenceMode::nominal_symbols_per_s`].
    pub fn nominal_min_seconds(self, geom: &Geometry, lanes: LaneSet) -> f64 {
        let rate = self.nominal_symbols_per_s(lanes);
        if rate <= 0.0 {
            return f64::INFINITY;
        }
        f64::from(geom.chunk_count()) * f64::from(geom.k()) / rate
    }
}

/// Tenues et cadences effectives pour une fréquence d'écran.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cadence {
    /// Fréquence d'écran utilisée pour le calcul (Hz).
    pub refresh_hz: f64,
    pub mode: CadenceMode,
    /// Rafraîchissements par état de B.
    pub hold_b: u32,
    /// Rafraîchissements par état de H, V, D.
    pub hold_detail: u32,
}

/// Erreur de calcul de cadence.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum CadenceError {
    #[error("fréquence d'écran inconnue ou invalide ({0} Hz)")]
    BadRefresh(f64),
}

impl Cadence {
    /// Tenues entières les plus proches des cibles (au moins 1 rafraîchissement).
    pub fn for_refresh(refresh_hz: f64, mode: CadenceMode) -> Result<Cadence, CadenceError> {
        if !(refresh_hz.is_finite() && (10.0..=1000.0).contains(&refresh_hz)) {
            return Err(CadenceError::BadRefresh(refresh_hz));
        }
        let (tb, td) = mode.targets();
        let hold = |target: f64| ((refresh_hz / target).round() as u32).max(1);
        Ok(Cadence {
            refresh_hz,
            mode,
            hold_b: hold(tb),
            hold_detail: hold(td),
        })
    }

    /// Tenues utilisées avec l'ordonnancement `schedule`.
    ///
    /// Le carrousel P0 garde les tenues arrondies indépendamment ([`Cadence::for_refresh`]).
    /// Les autres ordonnancements, en particulier la fenêtre conjointe (ADR 0010), supposent
    /// des cadences exactement 1:2:2:2 : les quatre voies doivent quitter une fenêtre de blocs
    /// ensemble. Avec des tenues arrondies séparément (165 Hz : 17 / 8, 90 Hz : 9 / 5, 50 Hz :
    /// 5 / 3), les voies dérivent d'une fenêtre à l'autre et finissent sur des fenêtres
    /// différentes : l'émetteur reconstruit alors 2278 à 2523 encodeurs en 10 min de diffusion
    /// simulée au lieu de 64 à 128 (`tx_bench`, étape 7, fichier de 32 Mio), et l'écart croît
    /// avec la durée (effet côté récepteur non mesuré). La tenue de B devient donc 2 × celle
    /// des détails (165 Hz : 16 / 8, soit B 10,3 états/s au lieu de 9,7).
    pub fn for_schedule(self, schedule: PolicyChoice) -> Cadence {
        if schedule.is_reference_p0() {
            self
        } else {
            Cadence {
                hold_b: 2 * self.hold_detail,
                ..self
            }
        }
    }

    /// États par seconde effectifs de la voie.
    pub fn states_per_s(&self, lane: Lane) -> f64 {
        self.refresh_hz / f64::from(self.hold(lane))
    }

    pub fn hold(&self, lane: Lane) -> u32 {
        if lane == Lane::B {
            self.hold_b
        } else {
            self.hold_detail
        }
    }

    /// Configuration du diffuseur.
    pub fn broadcast_config(&self, lanes: LaneSet) -> BroadcastConfig {
        BroadcastConfig {
            hold_b: self.hold_b,
            hold_detail: self.hold_detail,
            lanes,
            nominal_hz: self.refresh_hz,
        }
    }

    /// Paquets par seconde d'une voie active (18 tuiles par état).
    pub fn packets_per_s(&self, lane: Lane) -> f64 {
        TILE_COUNT as f64 * self.states_per_s(lane)
    }

    /// Durée théorique (s) d'un cycle complet de la voie : C blocs × (K + R) symboles × 8
    /// fragments, plus un slot manifeste tous les 16 slots, sans aucune perte.
    pub fn cycle_seconds(&self, geom: &Geometry, lane: Lane) -> f64 {
        let slots = cycle_slots(geom);
        slots as f64 / self.packets_per_s(lane)
    }

    /// Durée théorique (s) pour que le manifeste complet passe une fois sur la voie.
    pub fn manifest_seconds(&self, lane: Lane) -> f64 {
        MANIFEST_CYCLE_SLOTS as f64 / self.packets_per_s(lane)
    }

    /// Symboles émis par seconde par les voies `lanes`, slots manifeste compris (paquets/s
    /// divisés par 8), comme les « 157,5 symboles/s » des rapports M3 à 120 Hz.
    pub fn symbols_per_s(&self, lanes: LaneSet) -> f64 {
        lanes.iter().map(|l| self.packets_per_s(l)).sum::<f64>() / 8.0
    }

    /// Minimum théorique (s) pour un récepteur qui voit `lanes` sans aucune perte : C·K
    /// symboles distincts à [`Cadence::symbols_per_s`]. Aucun ordonnancement ne peut faire
    /// mieux ; ce n'est pas une prévision de durée réelle.
    pub fn min_seconds(&self, geom: &Geometry, lanes: LaneSet) -> f64 {
        let rate = self.symbols_per_s(lanes);
        if rate <= 0.0 {
            return f64::INFINITY;
        }
        f64::from(geom.chunk_count()) * f64::from(geom.k()) / rate
    }

    /// Durée théorique (s) d'un tour de la fenêtre conjointe (ADR 0010) : pendant ce tour,
    /// chaque bloc reçoit des quatre voies réunies au moins K+R symboles distincts ; la voie B
    /// y émet C·ceil((K+R)/7) symboles (8 fragments chacun, plus 1 slot manifeste sur 16).
    /// La voie B seule couvre tous les symboles en 7 tours.
    pub fn joint_round_seconds(&self, geom: &Geometry) -> f64 {
        let data = u64::from(geom.chunk_count()) * u64::from(joint_slice(geom, Lane::B)) * 8;
        (data * 16).div_ceil(15) as f64 / self.packets_per_s(Lane::B)
    }
}

/// Slots d'un cycle de voie (carrousel P0) : fragments de données + slots manifeste
/// intercalés (1 sur 16).
pub fn cycle_slots(geom: &Geometry) -> u64 {
    let data = u64::from(geom.chunk_count()) * u64::from(geom.symbols_per_visit()) * 8;
    // Sur 16 slots consécutifs, 15 portent des données : slots = ceil(data · 16 / 15).
    (data * 16).div_ceil(15)
}

/// Durée lisible en français : « 3 h 05 min », « 12 min 04 s », « 8,3 s ».
pub fn human_duration(seconds: f64) -> String {
    if !seconds.is_finite() || seconds < 0.0 {
        return "indéterminée".into();
    }
    if seconds < 60.0 {
        return format!("{:.1} s", seconds).replace('.', ",");
    }
    let total = seconds.round() as u64;
    let (d, h, m, s) = (
        total / 86_400,
        (total / 3600) % 24,
        (total / 60) % 60,
        total % 60,
    );
    if d > 0 {
        format!("{d} j {h:02} h {m:02} min")
    } else if h > 0 {
        format!("{h} h {m:02} min")
    } else {
        format!("{m} min {s:02} s")
    }
}

/// Nombre décimal à la française (virgule), `n` décimales.
pub fn fr(v: f64, n: usize) -> String {
    format!("{v:.n$}").replace('.', ",")
}

/// Taille lisible (unités binaires).
pub fn human_size(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["octets", "Kio", "Mio", "Gio", "Tio"];
    if bytes < 1024 {
        return format!("{bytes} octets");
    }
    let mut v = bytes as f64;
    let mut u = 0;
    while v >= 1024.0 && u + 1 < UNITS.len() {
        v /= 1024.0;
        u += 1;
    }
    format!("{:.2} {} ({bytes} octets)", v, UNITS[u]).replacen('.', ",", 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn holds_follow_real_refresh() {
        let c = Cadence::for_refresh(120.0, CadenceMode::Normal).unwrap();
        assert_eq!((c.hold_b, c.hold_detail), (12, 6));
        let c = Cadence::for_refresh(60.0, CadenceMode::Normal).unwrap();
        assert_eq!((c.hold_b, c.hold_detail), (6, 3));
        let c = Cadence::for_refresh(60.0, CadenceMode::Slow).unwrap();
        assert_eq!((c.hold_b, c.hold_detail), (12, 6));
        let c = Cadence::for_refresh(120.0, CadenceMode::Slow).unwrap();
        assert_eq!((c.hold_b, c.hold_detail), (24, 12));
        // 59,94 Hz : mêmes tenues, cadences effectives légèrement inférieures.
        let c = Cadence::for_refresh(59.94, CadenceMode::Normal).unwrap();
        assert_eq!((c.hold_b, c.hold_detail), (6, 3));
        assert!((c.states_per_s(Lane::B) - 9.99).abs() < 1e-9);
        // 144 Hz : 14,4 → 14 (10,29 états/s), 7,2 → 7.
        let c = Cadence::for_refresh(144.0, CadenceMode::Normal).unwrap();
        assert_eq!((c.hold_b, c.hold_detail), (14, 7));
        assert!(Cadence::for_refresh(0.0, CadenceMode::Normal).is_err());
        assert!(Cadence::for_refresh(f64::NAN, CadenceMode::Normal).is_err());
    }

    #[test]
    fn broadcast_config_matches() {
        let c = Cadence::for_refresh(120.0, CadenceMode::Normal).unwrap();
        let b = c.broadcast_config(LaneSet::ALL);
        assert_eq!(b, BroadcastConfig::p0_120hz(LaneSet::ALL));
        let c = Cadence::for_refresh(60.0, CadenceMode::Normal).unwrap();
        assert_eq!(
            c.broadcast_config(LaneSet::B_ONLY),
            BroadcastConfig::p0_60hz(LaneSet::B_ONLY)
        );
    }

    /// Essai 2 (M3) : 4 Mio, C = 16, K = 1025 à 120 Hz : 157,5 symboles/s toutes voies,
    /// minimum 16 × 1025 / 157,5 = 104,1 s ; tour de fenêtre conjointe : n_B = ceil(1282/7) =
    /// 184, 16 × 184 × 8 = 23 552 slots de données, ceil(23 552 × 16 / 15) = 25 123 slots de B
    /// à 180 paquets/s = 139,57 s.
    #[test]
    fn theoretical_times_for_essai2_file() {
        let c = Cadence::for_refresh(120.0, CadenceMode::Normal).unwrap();
        let g = Geometry::new(16, 1025).unwrap();
        assert!((c.symbols_per_s(LaneSet::ALL) - 157.5).abs() < 1e-9);
        assert!((c.symbols_per_s(LaneSet::B_ONLY) - 22.5).abs() < 1e-9);
        assert!((c.min_seconds(&g, LaneSet::ALL) - 16.0 * 1025.0 / 157.5).abs() < 1e-9);
        assert!((c.joint_round_seconds(&g) - 25_123.0 / 180.0).abs() < 1e-9);
    }

    /// Minimum théorique affiché par la ligne de commande avant de connaître l'écran : il
    /// dépend des voies et du mode de cadence (pas seulement des 4 voies à 157,5 symboles/s).
    #[test]
    fn nominal_minimum_follows_lanes_and_mode() {
        let g = Geometry::new(16, 1025).unwrap();
        let ck = 16.0 * 1025.0;
        let n = CadenceMode::Normal;
        let s = CadenceMode::Slow;
        assert!((n.nominal_symbols_per_s(LaneSet::ALL) - 157.5).abs() < 1e-9);
        assert!((n.nominal_symbols_per_s(LaneSet::B_ONLY) - 22.5).abs() < 1e-9);
        assert!((s.nominal_symbols_per_s(LaneSet::ALL) - 78.75).abs() < 1e-9);
        assert!((n.nominal_min_seconds(&g, LaneSet::ALL) - ck / 157.5).abs() < 1e-9);
        // Voie B seule : 7 fois plus long ; cadence lente : 2 fois plus long.
        assert!((n.nominal_min_seconds(&g, LaneSet::B_ONLY) - ck / 22.5).abs() < 1e-9);
        assert!((s.nominal_min_seconds(&g, LaneSet::ALL) - ck / 78.75).abs() < 1e-9);
        // Même valeur que le calcul de l'interface sur un écran à 120 Hz.
        for mode in [n, s] {
            let c = Cadence::for_refresh(120.0, mode).unwrap();
            for lanes in [LaneSet::ALL, LaneSet::B_ONLY] {
                assert!(
                    (mode.nominal_min_seconds(&g, lanes) - c.min_seconds(&g, lanes)).abs() < 1e-9
                );
            }
        }
    }

    /// La fenêtre conjointe suppose des cadences exactement 1:2:2:2 (les quatre voies quittent
    /// une fenêtre ensemble). Les tenues arrondies indépendamment ne le sont pas à 165, 90 ou
    /// 50 Hz : hors P0, la tenue de B est alors 2 × celle des détails. Le carrousel P0 garde
    /// ses tenues.
    #[test]
    fn non_p0_schedules_lock_the_1_2_ratio() {
        let joint = PolicyChoice::default();
        let p0 = PolicyChoice::P0Carousel;
        for hz in [
            30.0, 50.0, 59.94, 60.0, 75.0, 90.0, 100.0, 120.0, 144.0, 165.0, 240.0,
        ] {
            for mode in [CadenceMode::Normal, CadenceMode::Slow] {
                let c = Cadence::for_refresh(hz, mode).unwrap();
                let j = c.for_schedule(joint);
                assert_eq!(j.hold_b, 2 * j.hold_detail, "{hz} Hz {mode:?}");
                assert_eq!(j.hold_detail, c.hold_detail);
                assert_eq!(c.for_schedule(p0), c);
            }
        }
        // 165 Hz : tenues arrondies 17 / 8 (rapport 2,125) ; fenêtre conjointe 16 / 8.
        let c = Cadence::for_refresh(165.0, CadenceMode::Normal).unwrap();
        assert_eq!((c.hold_b, c.hold_detail), (17, 8));
        let j = c.for_schedule(joint);
        assert_eq!((j.hold_b, j.hold_detail), (16, 8));
        // Écrans usuels déjà au rapport 2 : rien ne change.
        for hz in [60.0, 120.0, 144.0, 240.0] {
            let c = Cadence::for_refresh(hz, CadenceMode::Normal).unwrap();
            assert_eq!(c.for_schedule(joint), c);
        }
    }

    #[test]
    fn cycle_duration() {
        // C = 1 bloc de K = 1025 symboles (fichier de 256 Kio : F = 262144 + 0), R = 257.
        let g = Geometry::new(1, 1025).unwrap();
        let slots = cycle_slots(&g);
        assert_eq!(slots, ((1025u64 + 257) * 8 * 16).div_ceil(15));
        let c = Cadence::for_refresh(60.0, CadenceMode::Normal).unwrap();
        // B : 18 tuiles × 10 états/s = 180 paquets/s.
        assert!((c.cycle_seconds(&g, Lane::B) - slots as f64 / 180.0).abs() < 1e-9);
        assert!((c.cycle_seconds(&g, Lane::H) - slots as f64 / 360.0).abs() < 1e-9);
        assert!((c.manifest_seconds(Lane::B) - 128.0 / 180.0).abs() < 1e-9);
    }

    #[test]
    fn human_formats() {
        assert_eq!(human_duration(8.34), "8,3 s");
        assert_eq!(human_duration(724.0), "12 min 04 s");
        assert_eq!(human_duration(3.0 * 3600.0 + 300.0), "3 h 05 min");
        assert_eq!(human_duration(f64::INFINITY), "indéterminée");
        assert_eq!(human_size(10), "10 octets");
        assert_eq!(human_size(1536), "1,50 Kio (1536 octets)");
    }
}
