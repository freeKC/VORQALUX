//! Progression en temps réel (écran Recevoir) et durée estimée (écran Envoyer) du parcours
//! simple : calculs purs, sans horloge ni fichier.
//!
//! Format (lu dans vq-wire `ManifestV1` et vq-content `merkle`, sans les modifier) : un fichier de
//! S octets a C = max(1, ⌈S / 262 144⌉) chunks ; chaque chunk est transporté comme un
//! enregistrement de F = 262 144 + 32·d octets (d = ⌈log2 C⌉, preuve Merkle comprise), le MÊME
//! pour tous les chunks (le dernier est complété par des zéros), découpé en K = ⌈F / 256⌉
//! symboles de 256 octets. Il faut K symboles distincts d'un chunk pour le reconstruire (RaptorQ :
//! K suffisent presque toujours, rarement K + 1 ou K + 2) : il en faut donc C·K pour le fichier.
//! C'est ce que l'émetteur annonce (durée minimale d'envoi). Le récepteur des sources connaît le
//! bourrage du dernier chunk et le déduit (ADR 0022) : ses comptes exacts peuvent demander moins.
//!
//! Recevoir : les octets vérifiés ne montent qu'au moment où un chunk a tous ses symboles ;
//! l'émission répartissant les symboles sur tous les chunks de sa fenêtre, une barre fondée sur
//! eux reste à 0 % puis saute à 100 %. La barre suit donc aussi les symboles collectés :
//! fraction = max(octets vérifiés / S, min(0,99, symboles utiles / symboles nécessaires)), jamais
//! en recul, jamais 100 % avant « Fichier reçu ». Symboles EXACTS quand le cœur les publie (ABI
//! 2.5 : `progress.symbols_useful` et `progress.symbols_needed`, reprise comprise) ; sinon
//! ESTIMATION d'avant : symboles nouveaux du handle (`symbols_unique`) sur C·K calculé ici.

use vq_webcam_rx::rx::ProgressSample;

/// Taille d'un chunk (octets).
pub const CHUNK_SIZE: u64 = 262_144;
/// Taille d'un symbole (octets).
pub const SYMBOL_SIZE: u64 = 256;
/// Plafond de la barre tant que le fichier n'est pas reçu.
pub const CEILING: f64 = 0.99;
/// Sans symbole reçu depuis plus de ce délai (s) : signal perdu.
pub const SIGNAL_LOST_S: f64 = 3.0;
/// Fenêtre (s) du rythme récent des symboles nouveaux (temps restant).
pub const RATE_WINDOW_S: f64 = 10.0;
/// Historique minimal (s) pour estimer un rythme.
pub const MIN_RATE_SPAN_S: f64 = 3.0;
/// Fenêtre (s) de la part des blocs décodés parmi les blocs montrés.
pub const DECODE_WINDOW_S: f64 = 3.0;

/// Nombre de chunks C d'un fichier de `file_size` octets.
pub fn chunk_count(file_size: u64) -> u64 {
    file_size.div_ceil(CHUNK_SIZE).max(1)
}

/// Symboles K par chunk pour `chunks` chunks : ⌈(262 144 + 32·d) / 256⌉, d = ⌈log2 C⌉.
pub fn symbols_per_chunk(chunks: u64) -> u64 {
    let depth = if chunks <= 1 {
        0
    } else {
        u64::from(u64::BITS - (chunks - 1).leading_zeros())
    };
    (CHUNK_SIZE + 32 * depth).div_ceil(SYMBOL_SIZE)
}

/// Symboles nécessaires (C·K) pour un fichier de `file_size` octets.
pub fn symbols_needed(file_size: u64) -> u64 {
    let c = chunk_count(file_size);
    c * symbols_per_chunk(c)
}

/// Symboles exacts du cœur (utiles, nécessaires), s'il les publie (ABI 2.5).
fn exact(s: &ProgressSample) -> Option<(u64, u64)> {
    match (s.symbols_useful, s.symbols_needed) {
        (Some(u), Some(n)) if n > 0 => Some((u, n)),
        _ => None,
    }
}

/// Symboles collectés et nécessaires d'un relevé pour un fichier de `size` octets : exacts si
/// le cœur les publie, sinon estimés (symboles nouveaux du handle, C·K d'après le format).
fn collected(s: &ProgressSample, size: u64) -> (u64, u64) {
    exact(s).unwrap_or((s.symbols_unique, symbols_needed(size)))
}

/// Fraction brute (non plafonnée par l'historique) d'un relevé, si un fichier est annoncé.
pub fn raw_fraction(s: &ProgressSample) -> Option<f64> {
    let size = s.file_size?;
    let verified = s.verified_bytes.unwrap_or(0) as f64 / size.max(1) as f64;
    let (got, needed) = collected(s, size);
    let collected = got as f64 / needed as f64;
    Some(verified.max(collected.min(CEILING)).clamp(0.0, 1.0))
}

/// Qualité du signal, en langage courant à l'écran.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Signal {
    Good,
    /// Aucun symbole reçu depuis plus de [`SIGNAL_LOST_S`].
    Lost,
    /// Moins de la moitié des blocs montrés décodés récemment.
    TooFar,
}

/// Lecture de la progression pour l'écran.
#[derive(Debug, Clone, PartialEq)]
pub struct Reading {
    /// Fraction affichée : jamais en recul, au plus [`CEILING`].
    pub fraction: f64,
    /// Temps restant estimé au rythme récent des symboles nouveaux (s).
    pub remaining_s: Option<f64>,
    pub signal: Signal,
}

/// Premier relevé d'au moins `span` secondes avant le dernier (sinon le plus ancien).
fn window_start(history: &[ProgressSample], span: f64) -> Option<&ProgressSample> {
    let last = history.last()?;
    history
        .iter()
        .rev()
        .find(|s| last.t_s - s.t_s >= span)
        .or_else(|| history.first())
}

/// Lecture d'après l'historique des relevés (du plus ancien au plus récent) et la fraction déjà
/// affichée `shown` (la barre ne recule jamais).
pub fn read(history: &[ProgressSample], shown: f64) -> Option<Reading> {
    let last = history.last()?;
    let size = last.file_size?;
    let fraction = raw_fraction(last).unwrap_or(0.0).max(shown).min(CEILING);
    // Rythme récent des symboles : utiles exacts si les deux relevés les portent (reste exact :
    // nécessaires − utiles), sinon symboles nouveaux du handle (reste estimé d'après la fraction).
    let remaining_s = window_start(history, RATE_WINDOW_S).and_then(|first| {
        let dt = last.t_s - first.t_s;
        let (ds, rest) = match (exact(first), exact(last)) {
            (Some((u0, _)), Some((u1, n))) => {
                (u1.saturating_sub(u0) as f64, n.saturating_sub(u1) as f64)
            }
            _ => (
                last.symbols_unique.saturating_sub(first.symbols_unique) as f64,
                (1.0 - fraction).max(0.0) * symbols_needed(size) as f64,
            ),
        };
        // Tout est réuni sans que le fichier soit reçu : aucun reste à estimer (pas de « 0 s »).
        (dt >= MIN_RATE_SPAN_S && ds > 0.0 && rest > 0.0).then(|| rest / (ds / dt))
    });
    // Signal : dernier relevé où des symboles sont arrivés.
    let mut since = history.first().map_or(last.t_s, |s| s.t_s);
    for w in history.windows(2) {
        if w[1].symbols_received > w[0].symbols_received {
            since = w[1].t_s;
        }
    }
    let signal = if last.t_s - since > SIGNAL_LOST_S {
        Signal::Lost
    } else {
        match window_start(history, DECODE_WINDOW_S) {
            Some(first) => {
                let shown_blocks = last.blocks_shown.saturating_sub(first.blocks_shown);
                let decoded = last.blocks_decoded.saturating_sub(first.blocks_decoded);
                if shown_blocks > 0 && 2 * decoded < shown_blocks {
                    Signal::TooFar
                } else {
                    Signal::Good
                }
            }
            None => Signal::Good,
        }
    };
    Some(Reading {
        fraction,
        remaining_s,
        signal,
    })
}

/// Durée minimale (s) pour émettre les C·K symboles d'un fichier de `file_size` octets au débit
/// NET `net_kio_s` (Kio/s, celui de la trame rendue par `fit_surface`) : sans aucune perte. Un
/// minimum : l'émetteur ne sait rien de la réception.
pub fn min_duration_s(file_size: u64, net_kio_s: f64) -> Option<f64> {
    (net_kio_s.is_finite() && net_kio_s > 0.0)
        .then(|| (symbols_needed(file_size) * SYMBOL_SIZE) as f64 / (net_kio_s * 1024.0))
}

#[cfg(test)]
mod tests {
    use super::*;
    use vorqalux_rx::interne::ManifestV1;

    /// K et C·K : la formule est celle du format (contrôle croisé avec `ManifestV1`).
    #[test]
    fn symbols_needed_follow_the_format() {
        for size in [
            1u64,
            1000,
            262_144,
            262_145,
            1_933_548,
            25_529_991,
            3 * 1024 * 1024 * 1024,
        ] {
            let m = ManifestV1::new(size, [0; 32], [0; 32], "f").unwrap();
            assert_eq!(chunk_count(size), u64::from(m.chunk_count), "{size}");
            assert_eq!(
                symbols_per_chunk(chunk_count(size)),
                u64::from(m.symbols_per_block()),
                "{size}"
            );
        }
        // Mesure du téléphone : 25 529 991 octets, 98 chunks, K = 1025.
        assert_eq!(chunk_count(25_529_991), 98);
        assert_eq!(symbols_needed(25_529_991), 98 * 1025);
        assert_eq!(chunk_count(1_933_548), 8);
        assert_eq!(symbols_needed(1_933_548), 8 * 1025);
        assert_eq!(symbols_per_chunk(1), 1024);
    }

    fn sample(t: f64, size: u64, verified: u64, unique: u64, received: u64) -> ProgressSample {
        ProgressSample {
            t_s: t,
            images: 0,
            images_last_s: 30,
            lost: 0,
            refused: 0,
            processed_last_s: 30,
            locked_last_s: 30,
            banner_last_s: 30,
            states: 0,
            states_last_s: 0,
            types: Vec::new(),
            blocks_decoded: 0,
            blocks_shown: 0,
            verified_bytes: Some(verified),
            file_size: Some(size),
            file_name: Some("f".into()),
            symbols_unique: unique,
            symbols_received: received,
            symbols_needed: None,
            symbols_useful: None,
            fraction: Some(verified as f64 / size as f64),
            rate_bytes_per_s: None,
            y_mean: 120.0,
            complete: false,
            pending_file: None,
        }
    }

    /// Valeurs réelles : 52 020 symboles d'un fichier de 98 chunks, aucun octet vérifié : environ
    /// la moitié (et non 0 %) ; plafond à 99 % ; octets vérifiés pris s'ils sont devant.
    #[test]
    fn fraction_counts_collected_symbols() {
        let s = sample(240.0, 25_529_991, 0, 52_020, 60_000);
        let f = raw_fraction(&s).unwrap();
        assert!((f - 52_020.0 / 100_450.0).abs() < 1e-12, "{f}");
        assert!(f > 0.51 && f < 0.52);
        let s = sample(10.0, 1_933_548, 0, 4_100, 4_200);
        assert!((raw_fraction(&s).unwrap() - 0.5).abs() < 1e-12);
        // Plus de symboles que nécessaires, rien de vérifié : 99 %.
        let s = sample(10.0, 1_933_548, 0, 9_000, 9_000);
        assert_eq!(raw_fraction(&s), Some(CEILING));
        // Octets vérifiés devant les symboles (reprise depuis le disque).
        let s = sample(10.0, 1_933_548, 1_000_000, 0, 10);
        assert!((raw_fraction(&s).unwrap() - 1_000_000.0 / 1_933_548.0).abs() < 1e-12);
        // Sans manifeste : aucune fraction.
        let mut s = sample(1.0, 1, 0, 0, 0);
        s.file_size = None;
        assert_eq!(raw_fraction(&s), None);
    }

    /// La barre ne recule jamais et reste sous 100 % tant que le fichier n'est pas reçu.
    #[test]
    fn reading_never_goes_back_and_stops_at_99() {
        let size = 1_933_548;
        let mut h = vec![sample(1.0, size, 0, 4_000, 4_000)];
        let r = read(&h, 0.0).unwrap();
        // Relevé plus bas (compteur remis à zéro par une nouvelle session) : pas de recul.
        h.push(sample(2.0, size, 0, 100, 4_100));
        let r2 = read(&h, r.fraction).unwrap();
        assert_eq!(r2.fraction, r.fraction);
        h.push(sample(3.0, size, size, 9_000, 9_000));
        assert_eq!(read(&h, r2.fraction).unwrap().fraction, CEILING);
    }

    /// Temps restant au rythme récent : 100 symboles nouveaux par seconde, 50 % de 8 200.
    #[test]
    fn remaining_time_from_the_recent_rate() {
        let size = 1_933_548;
        let h: Vec<_> = (0..=10)
            .map(|i| {
                sample(
                    f64::from(i),
                    size,
                    0,
                    3_100 + 100 * i as u64,
                    5_000 + 200 * i as u64,
                )
            })
            .collect();
        let r = read(&h, 0.0).unwrap();
        assert!((r.fraction - 0.5).abs() < 1e-12);
        let t = r.remaining_s.unwrap();
        assert!((t - 41.0).abs() < 1e-9, "{t}");
        // Moins de 3 s d'historique : pas encore d'estimation.
        assert!(read(&h[..2], 0.0).unwrap().remaining_s.is_none());
        // Aucun symbole nouveau : pas d'estimation.
        let flat: Vec<_> = (0..5)
            .map(|i| sample(f64::from(i), size, 0, 3_000, 5_000 + i as u64))
            .collect();
        assert!(read(&flat, 0.0).unwrap().remaining_s.is_none());
    }

    /// ABI 2.5 : les symboles exacts du cœur priment sur l'estimation (reprise comprise) ; sans
    /// eux, ou avec un seul des deux champs, l'estimation d'avant.
    #[test]
    fn exact_symbols_take_precedence_over_the_estimate() {
        let size = 1_933_548; // 8 chunks, 8 200 symboles.
        let estimate = 100.0 / 8_200.0;
        let mut s = sample(10.0, size, 0, 100, 200);
        // Session reprise : 100 symboles nouveaux pour ce handle, 4 100 utiles pour le cœur.
        s.symbols_needed = Some(8_200);
        s.symbols_useful = Some(4_100);
        assert!((raw_fraction(&s).unwrap() - 0.5).abs() < 1e-12);
        assert!((raw_fraction(&sample(10.0, size, 0, 100, 200)).unwrap() - estimate).abs() < 1e-12);
        // Tout réuni mais fichier pas encore reçu : 99 %.
        s.symbols_useful = Some(8_200);
        assert_eq!(raw_fraction(&s), Some(CEILING));
        // Octets vérifiés devant les symboles : ils l'emportent.
        let mut v = sample(10.0, size, 1_000_000, 0, 10);
        v.symbols_needed = Some(8_200);
        v.symbols_useful = Some(100);
        assert!((raw_fraction(&v).unwrap() - 1_000_000.0 / 1_933_548.0).abs() < 1e-12);
        // Un seul champ, ou zéro symbole nécessaire : estimation.
        s.symbols_needed = None;
        assert!((raw_fraction(&s).unwrap() - estimate).abs() < 1e-12);
        s.symbols_needed = Some(0);
        assert!((raw_fraction(&s).unwrap() - estimate).abs() < 1e-12);
    }

    /// Petit fichier (ADR 0022) : son seul symbole est réuni mais rien n'est prouvé : 99 %, aucun temps
    /// restant annoncé, et le signal reste surveillé.
    #[test]
    fn small_file_with_all_symbols_but_no_proof() {
        let h: Vec<_> = (0..=8u32)
            .map(|i| {
                let mut s = sample(f64::from(i), 55, 0, 1, u64::from(i.min(4)));
                s.symbols_needed = Some(1);
                s.symbols_useful = Some(u64::from(i > 0));
                s
            })
            .collect();
        let r = read(&h[..5], 0.0).unwrap();
        assert_eq!((r.fraction, r.remaining_s), (CEILING, None));
        assert_eq!(r.signal, Signal::Good);
        assert_eq!(read(&h, r.fraction).unwrap().signal, Signal::Lost);
        // Durée annoncée à l'envoi : toujours C·K symboles, quel que soit le récepteur.
        assert_eq!(symbols_needed(55), 1024);
        assert_eq!(min_duration_s(55, 256.0), Some(1.0));
    }

    /// Temps restant exact : (nécessaires − utiles) au rythme récent des symboles utiles ; la
    /// barre ne recule pas si la valeur exacte baisse (chunk mis en quarantaine).
    #[test]
    fn remaining_time_and_monotony_from_exact_symbols() {
        let size = 1_933_548;
        let exact = |t: u32, useful: u64| {
            let mut s = sample(
                f64::from(t),
                size,
                0,
                10 * u64::from(t),
                5_000 + 200 * u64::from(t),
            );
            s.symbols_needed = Some(8_200);
            s.symbols_useful = Some(useful);
            s
        };
        let mut h: Vec<_> = (0..=10u32)
            .map(|i| exact(i, 3_100 + 100 * u64::from(i)))
            .collect();
        let r = read(&h, 0.0).unwrap();
        assert!((r.fraction - 0.5).abs() < 1e-12);
        // 4 100 symboles restants à 100 par seconde.
        let t = r.remaining_s.unwrap();
        assert!((t - 41.0).abs() < 1e-9, "{t}");
        h.push(exact(11, 2_000));
        assert_eq!(read(&h, r.fraction).unwrap().fraction, r.fraction);
    }

    /// Signal perdu après plus de 3 s sans symbole reçu ; trop loin si moins de la moitié des
    /// blocs montrés sont décodés.
    #[test]
    fn signal_messages() {
        let size = 1_933_548;
        let mut h: Vec<_> = (0..4)
            .map(|i| sample(f64::from(i), size, 0, 100 * i as u64, 100 * i as u64))
            .collect();
        assert_eq!(read(&h, 0.0).unwrap().signal, Signal::Good);
        for t in 4..=6 {
            h.push(sample(f64::from(t), size, 0, 300, 300));
        }
        assert_eq!(read(&h, 0.0).unwrap().signal, Signal::Good, "3 s seulement");
        h.push(sample(7.0, size, 0, 300, 300));
        assert_eq!(read(&h, 0.0).unwrap().signal, Signal::Lost);
        // Symboles reçus, mais un bloc décodé sur trois montrés.
        let far: Vec<_> = (0..5)
            .map(|i| {
                let mut s = sample(f64::from(i), size, 0, 10 * i as u64, 10 * i as u64);
                s.blocks_shown = 30 * i as u64;
                s.blocks_decoded = 10 * i as u64;
                s
            })
            .collect();
        assert_eq!(read(&far, 0.0).unwrap().signal, Signal::TooFar);
        let near: Vec<_> = far
            .iter()
            .map(|s| ProgressSample {
                blocks_decoded: s.blocks_shown * 2 / 3,
                ..s.clone()
            })
            .collect();
        assert_eq!(read(&near, 0.0).unwrap().signal, Signal::Good);
    }

    /// Durée minimale : C·K·256 octets au débit NET.
    #[test]
    fn minimum_duration_from_the_net_rate() {
        // 98 chunks à 380,1 Kio/s (plein écran 3200 × 2000 à 60 Hz) puis à 57,3 (1280 × 720).
        let full = min_duration_s(25_529_991, 380.1).unwrap();
        assert!((full - 100_450.0 * 256.0 / (380.1 * 1024.0)).abs() < 1e-9);
        assert!(full > 66.0 && full < 67.0, "{full}");
        let win = min_duration_s(25_529_991, 57.3).unwrap();
        assert!(win > 438.0 && win < 439.0, "{win}");
        assert!(min_duration_s(1, 0.0).is_none());
        assert!(min_duration_s(1, f64::NAN).is_none());
    }
}
