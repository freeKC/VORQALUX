//! Outils partagés des sous-commandes : erreurs, hexadécimal, voies, pertes, SHA-256 de
//! fichier, mesure du pic de mémoire résidente.

use std::fs::File;
use std::io::Read;
use std::path::Path;

use sha2::{Digest, Sha256};
use vq_phy::Lane;
use vq_sched::{LaneSet, PolicyChoice, TxConfig, TxSession};

/// Erreur d'une sous-commande. Les messages sont destinés à l'utilisateur.
#[derive(Debug, thiserror::Error)]
pub enum CliError {
    #[error("entrée/sortie ({context}) : {source}")]
    Io {
        context: String,
        #[source]
        source: std::io::Error,
    },
    #[error("émission : {0}")]
    Tx(#[from] vq_sched::TxError),
    #[error("réception : {0}")]
    Rx(#[from] vq_rx::RxError),
    #[error("acquisition : {0}")]
    Frame(#[from] vq_phy::frame::FrameError),
    #[error("simulateur : {0}")]
    Sim(#[from] vq_sim::SimError),
    #[error("mise en page : {0}")]
    Layout(#[from] vq_phy::LayoutError),
    #[error("format filaire : {0}")]
    Wire(#[from] vq_wire::WireError),
    #[error("JSON : {0}")]
    Json(#[from] serde_json::Error),
    #[error("argument invalide : {0}")]
    Usage(String),
    #[error("{0}")]
    Other(String),
}

/// Ajoute un contexte lisible à une erreur d'E/S.
pub trait IoCtx<T> {
    fn ctx(self, context: impl Into<String>) -> Result<T, CliError>;
}

impl<T> IoCtx<T> for std::io::Result<T> {
    fn ctx(self, context: impl Into<String>) -> Result<T, CliError> {
        self.map_err(|source| CliError::Io {
            context: context.into(),
            source,
        })
    }
}

/// Erreurs du lecteur et de l'écrivain de jeux (`vq-replay`, MIG-9f) : même variante et même
/// message qu'avant le déplacement (`Io` avec son contexte, `Other`, `Usage`, `Json`).
impl From<vq_replay::ReplayError> for CliError {
    fn from(e: vq_replay::ReplayError) -> CliError {
        match e {
            vq_replay::ReplayError::Io { context, source } => CliError::Io { context, source },
            vq_replay::ReplayError::Invalid(s) => CliError::Other(s),
            vq_replay::ReplayError::Usage(s) => CliError::Usage(s),
            vq_replay::ReplayError::Json(e) => CliError::Json(e),
        }
    }
}

/// Hexadécimal minuscule.
pub fn hex(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut s = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        s.push(char::from(DIGITS[usize::from(b >> 4)]));
        s.push(char::from(DIGITS[usize::from(b & 15)]));
    }
    s
}

/// Lettre normative d'une voie.
pub fn lane_name(lane: Lane) -> &'static str {
    match lane {
        Lane::B => "B",
        Lane::H => "H",
        Lane::V => "V",
        Lane::D => "D",
    }
}

/// Analyse une liste de voies (`b`, `bhvd`, `B,H`…). La voie B n'est pas imposée : une voie
/// de détail seule reste un objet complet (DOSSIER §7.1), utile en laboratoire.
pub fn parse_lanes(s: &str) -> Result<LaneSet, String> {
    let mut lanes = Vec::new();
    for c in s.chars() {
        let lane = match c.to_ascii_lowercase() {
            'b' => Lane::B,
            'h' => Lane::H,
            'v' => Lane::V,
            'd' => Lane::D,
            ',' | '+' | ' ' => continue,
            other => return Err(format!("voie inconnue « {other} » (attendu b, h, v, d)")),
        };
        if lanes.contains(&lane) {
            return Err(format!("voie {} répétée", lane_name(lane)));
        }
        lanes.push(lane);
    }
    if lanes.is_empty() {
        return Err("aucune voie".into());
    }
    Ok(LaneSet::from_lanes(&lanes))
}

/// Forme compacte d'un ensemble de voies (`B`, `BHVD`).
pub fn lanes_label(lanes: LaneSet) -> String {
    lanes.iter().map(lane_name).collect()
}

/// Analyse `LARGEURxHAUTEUR`.
pub fn parse_resolution(s: &str) -> Result<(u32, u32), String> {
    let (w, h) = s
        .split_once(['x', 'X'])
        .ok_or_else(|| format!("résolution « {s} » : format LARGEURxHAUTEUR attendu"))?;
    let w: u32 = w.trim().parse().map_err(|_| format!("largeur « {w} »"))?;
    let h: u32 = h.trim().parse().map_err(|_| format!("hauteur « {h} »"))?;
    if w == 0 || h == 0 || w > 16_384 || h > 16_384 {
        return Err(format!("résolution {w}x{h} hors de 1..=16384"));
    }
    Ok((w, h))
}

/// Ordonnancement d'émission : `p0`, `r1s`, `interleaved:W`, `staggered:W`, `joint[:W]`
/// (ADR 0010). Les commandes de laboratoire gardent `p0` par défaut pour que les commandes
/// exactes des rapports antérieurs restent reproductibles ; l'émetteur `vorqalux-tx` utilise
/// `joint:64` par défaut.
pub fn parse_schedule(s: &str) -> Result<PolicyChoice, String> {
    PolicyChoice::parse(s)
}

/// Ouvre la session d'émission avec l'ordonnancement demandé (configuration par défaut pour le
/// reste).
pub fn open_tx(path: &Path, schedule: PolicyChoice) -> Result<TxSession, CliError> {
    Ok(TxSession::open(
        path,
        &TxConfig {
            policy: schedule,
            ..TxConfig::default()
        },
        &mut |_, _| {},
        &std::sync::atomic::AtomicBool::new(false),
    )?)
}

/// Probabilité dans [0, 1[ (une perte de 100 % ne termine jamais).
pub fn parse_probability(s: &str) -> Result<f64, String> {
    let p: f64 = s
        .trim()
        .parse()
        .map_err(|_| format!("« {s} » n'est pas un nombre"))?;
    if !(0.0..1.0).contains(&p) {
        return Err(format!("{p} hors de [0, 1["));
    }
    Ok(p)
}

/// Pourcentage dans ]0, 100].
pub fn parse_percent(s: &str) -> Result<f64, String> {
    let p: f64 = s
        .trim()
        .parse()
        .map_err(|_| format!("« {s} » n'est pas un nombre"))?;
    if !(p > 0.0 && p <= 100.0) {
        return Err(format!("{p} hors de ]0, 100]"));
    }
    Ok(p)
}

/// SplitMix64 : générateur déterministe sans dépendance (pertes simulées, fichiers de test).
#[derive(Debug, Clone)]
pub struct SplitMix64(pub u64);

impl SplitMix64 {
    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Uniforme dans [0, 1[ sur 53 bits.
    pub fn unit(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 / (1u64 << 53) as f64
    }

    pub fn fill(&mut self, out: &mut [u8]) {
        for chunk in out.chunks_mut(8) {
            let v = self.next_u64().to_le_bytes();
            chunk.copy_from_slice(&v[..chunk.len()]);
        }
    }
}

/// Modèle de pertes de paquets du transport logique.
#[derive(Debug, Clone)]
pub struct LossModel {
    /// Taux moyen de pertes visé.
    rate: f64,
    /// `Some(L)` : pertes en rafales (Gilbert à état « mauvais » entièrement perdu) de longueur
    /// moyenne L paquets ; `None` : pertes indépendantes.
    burst_len: Option<f64>,
    rng: SplitMix64,
    in_burst: bool,
}

impl LossModel {
    /// `rate` dans [0, 1[ ; `burst_len` ≥ 1.
    ///
    /// En rafales, la probabilité d'entrée `s` est choisie pour que le taux moyen stationnaire
    /// `s·L / (1 + s·L)` égale `rate` : le paramètre utilisateur reste « le taux de pertes »,
    /// seule sa structure temporelle change.
    ///
    /// Une rafale se termine toujours par un paquet reçu, donc `s ≤ 1` borne le taux
    /// atteignable à `L / (L + 1)` : au-delà, les paramètres sont refusés (sinon le canal
    /// simulé serait différent de celui annoncé dans le rapport et la trace).
    pub fn new(rate: f64, burst_len: Option<f64>, seed: u64) -> Result<LossModel, String> {
        if !(0.0..1.0).contains(&rate) {
            return Err(format!("taux de pertes {rate} hors de [0, 1["));
        }
        if let Some(l) = burst_len {
            if !(l.is_finite() && l >= 1.0) {
                return Err(format!("longueur de rafale {l} < 1"));
            }
            if rate / (l * (1.0 - rate)) > 1.0 {
                return Err(format!(
                    "taux de pertes {rate} inatteignable en rafales de longueur moyenne {l} : \
                     chaque rafale est suivie d'au moins un paquet reçu, le taux maximal est \
                     L/(L+1) = {:.6} ; allonger --burst ou baisser --loss",
                    l / (l + 1.0)
                ));
            }
        }
        Ok(LossModel {
            rate,
            burst_len,
            // Graine décorrélée de celle des autres usages du même `seed`.
            rng: SplitMix64(seed ^ 0x4C4F_5353_4D4F_4445),
            in_burst: false,
        })
    }

    pub fn lost(&mut self) -> bool {
        if self.rate <= 0.0 {
            return false;
        }
        match self.burst_len {
            None => self.rng.unit() < self.rate,
            Some(l) => {
                let start = self.rate / (l * (1.0 - self.rate));
                self.in_burst = if self.in_burst {
                    self.rng.unit() >= 1.0 / l
                } else {
                    self.rng.unit() < start
                };
                self.in_burst
            }
        }
    }
}

/// SHA-256 d'un fichier, lu en flux (tampon de 1 Mio).
pub fn sha256_file(path: &Path) -> Result<[u8; 32], CliError> {
    let mut f = File::open(path).ctx(format!("ouverture de {}", path.display()))?;
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 1 << 20];
    loop {
        let n = match f.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => n,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e).ctx(format!("lecture de {}", path.display())),
        };
        h.update(&buf[..n]);
    }
    let mut out = [0u8; 32];
    out.copy_from_slice(&h.finalize());
    Ok(out)
}

/// Pic de mémoire résidente du processus courant et méthode de mesure.
///
/// `unsafe` est interdit dans le workspace : l'appel direct à `GetProcessMemoryInfo` n'est
/// donc pas possible. Sous Windows, on interroge le compteur `PeakWorkingSet64` du processus
/// (même valeur que `PROCESS_MEMORY_COUNTERS::PeakWorkingSetSize`) par PowerShell, outil
/// local sans réseau ; sous Linux/Android, `VmHWM` de `/proc/self/status`.
pub fn peak_rss() -> (Option<u64>, &'static str) {
    if let Ok(status) = std::fs::read_to_string("/proc/self/status") {
        let v = status
            .lines()
            .find(|l| l.starts_with("VmHWM:"))
            .and_then(|l| l.split_whitespace().nth(1))
            .and_then(|kb| kb.parse::<u64>().ok())
            .map(|kb| kb * 1024);
        return (v, "/proc/self/status VmHWM");
    }
    if cfg!(windows) {
        let out = std::process::Command::new("powershell")
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-Command",
                &format!("(Get-Process -Id {}).PeakWorkingSet64", std::process::id()),
            ])
            .output();
        let v = out.ok().filter(|o| o.status.success()).and_then(|o| {
            String::from_utf8_lossy(&o.stdout)
                .trim()
                .parse::<u64>()
                .ok()
        });
        return (
            v,
            "PowerShell (Get-Process -Id <pid>).PeakWorkingSet64, lu par le processus lui-même en fin d'exécution",
        );
    }
    (None, "aucune méthode disponible sur cette plateforme")
}

/// Taille cumulée des fichiers d'un répertoire (récursif, liens ignorés).
pub fn dir_size(path: &Path) -> u64 {
    let Ok(rd) = std::fs::read_dir(path) else {
        return 0;
    };
    rd.filter_map(Result::ok)
        .map(|e| match e.file_type() {
            Ok(t) if t.is_dir() => dir_size(&e.path()),
            Ok(t) if t.is_file() => e.metadata().map(|m| m.len()).unwrap_or(0),
            _ => 0,
        })
        .sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lanes_parse_and_label() {
        assert_eq!(lanes_label(parse_lanes("b").unwrap()), "B");
        assert_eq!(lanes_label(parse_lanes("BHVD").unwrap()), "BHVD");
        assert_eq!(lanes_label(parse_lanes("d,b").unwrap()), "BD");
        assert!(parse_lanes("").is_err());
        assert!(parse_lanes("bb").is_err());
        assert!(parse_lanes("x").is_err());
    }

    #[test]
    fn resolution_and_probability() {
        assert_eq!(parse_resolution("1920x1080"), Ok((1920, 1080)));
        assert!(parse_resolution("0x10").is_err());
        assert!(parse_resolution("abc").is_err());
        assert!(parse_probability("1").is_err());
        assert_eq!(parse_probability("0.3"), Ok(0.3));
        assert!(parse_percent("0").is_err());
        assert_eq!(parse_percent("95"), Ok(95.0));
    }

    #[test]
    fn hex_encoding() {
        assert_eq!(hex(&[0x00, 0xab, 0x7f]), "00ab7f");
    }

    #[test]
    fn loss_model_rates() {
        for burst in [None, Some(40.0)] {
            let mut m = LossModel::new(0.2, burst, 7).unwrap();
            let n = 400_000;
            let lost = (0..n).filter(|_| m.lost()).count();
            let rate = lost as f64 / n as f64;
            assert!((rate - 0.2).abs() < 0.02, "{burst:?} : {rate}");
        }
        let mut none = LossModel::new(0.0, Some(10.0), 1).unwrap();
        assert!((0..1000).all(|_| !none.lost()));
        assert!(LossModel::new(1.0, None, 0).is_err());
        assert!(LossModel::new(0.1, Some(0.5), 0).is_err());
    }

    /// Taux moyen de pertes mesuré sur `n` tirages.
    fn measured_rate(m: &mut LossModel, n: usize) -> f64 {
        (0..n).filter(|_| m.lost()).count() as f64 / n as f64
    }

    /// Une rafale est toujours suivie d'au moins un paquet reçu : avec une longueur moyenne
    /// L, le taux stationnaire ne peut dépasser L/(L+1). Au-delà, le modèle doit refuser les
    /// paramètres plutôt que simuler en silence un autre canal que celui annoncé.
    #[test]
    fn loss_model_rejects_unreachable_burst_rate() {
        // Cas signalé : 90 % demandés en rafales de 1 (plafond 50 %).
        match LossModel::new(0.9, Some(1.0), 7) {
            Ok(mut m) => {
                let rate = measured_rate(&mut m, 400_000);
                panic!("paramètres acceptés alors que le taux mesuré vaut {rate} au lieu de 0,9");
            }
            Err(e) => assert!(e.contains("inatteignable"), "{e}"),
        }
        assert!(LossModel::new(0.7, Some(2.0), 7).is_err());
        // Juste sous le plafond : accepté, et le taux demandé est bien celui simulé.
        for (rate, l) in [(0.5, 1.0), (0.66, 2.0), (0.9, 10.0), (0.95, 40.0)] {
            let mut m = LossModel::new(rate, Some(l), 7).unwrap();
            let got = measured_rate(&mut m, 400_000);
            assert!(
                (got - rate).abs() < 0.02,
                "rafales {l} : {got} au lieu de {rate}"
            );
        }
    }
}
