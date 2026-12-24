//! Ligne de commande (sans dépendance d'analyse : le paquet ne tire que la façade, serde_json et,
//! sous Windows, le paquet `windows`).

use std::path::PathBuf;

use crate::mode::{parse_size, ModeRequest};

/// Usage complet.
pub const USAGE: &str = "\
vq-webcam-rx : récepteur VORQALUX EXPÉRIMENTAL par webcam (Windows, Media Foundation)

  vq-webcam-rx --list
  vq-webcam-rx [SOURCE] [RÉCEPTION] [SORTIES]
  vq-webcam-rx --probe [SOURCE] [--seconds S]

SOURCE (webcam par défaut) :
  --camera N|NOM          caméra par son rang dans --list (défaut 0) ou par une partie de son
                          nom ; avec --list, seule cette caméra est activée
  --size LxH              taille exigée (par exemple 1280x720)
  --fps F                 cadence exigée (à 0,5 i/s près)
  --format nv12|yuy2|mjpg sous-type natif exigé (MJPG : décodé par le système en YUY2 ou NV12)
  --exposure auto|LOG2    pose : automatique, ou manuelle en log2 secondes (-7 = 7,8 ms)
  --gain auto|V           gain (unités du pilote)
  --focus auto|V          mise au point (unités du pilote)
  --max-buffers N         tampons de la source Media Foundation (MAX_BUFFERS)
  --timestamps auto|device|sample
                          origine des horodatages passés à la session (auto : horodatage du
                          pilote s'il est présent à la première image, sinon temps d'échantillon)
  --sim DOSSIER           source simulée : rejoue un jeu vqlab-capture-1 par le même chemin
  --sim-speed X           cadence du rejeu (défaut ×1) ; --sim-free : au plus vite

RÉCEPTION :
  --store DOSSIER         magasin persistant (défaut magasin-vq-webcam-rx) ; reprise automatique
                          d'une session interrompue sur le même magasin
  --config JSON           réglages de la session fusionnés aux défauts, par exemple
                          '{\"ruler_purity\":0.70}' (défauts : ceux du produit, consentement
                          \"first\", empreintes de décodage)
  --seconds S             arrêt propre après S secondes (Ctrl+C aussi)
  --keep-running          ne s'arrête pas quand le fichier est reconstruit

SORTIES :
  --out DOSSIER           copie du fichier reconstruit (défaut recus), SHA-256 relu
  --expect-sha256 HEX     SHA-256 attendu, comparé au fichier relu (jamais passé à la session)
  --bilan FICHIER         bilan final JSON (défaut <out>/bilan-vq-webcam-rx.json)
  --journal FICHIER       journal par image (JSONL)
  --trace FICHIER         trace JSONL de la session (états, débits)
  --record DOSSIER        enregistre aussi un jeu vqlab-capture-1 (relisible par
                          vorqalux-lab fast-decode --capture)
  --quiet                 pas de ligne de progression

ESSAI :
  --test-abort-at F       arrêt brutal du processus (abort) dès que la fraction F du fichier est
                          prouvée (essai de reprise)
";

/// Commande d'une propriété de la caméra.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Ctl {
    /// Laissée telle que le pilote la donne.
    #[default]
    Unchanged,
    /// Automatique.
    Auto,
    /// Valeur manuelle (unités du pilote).
    Manual(i32),
    /// Valeur manuelle `target` si la plage du pilote l'admet, sinon la valeur admise la plus
    /// proche de `target` parmi celles qui ne dépassent pas `at_most` ; laissée telle quelle si
    /// le pilote n'expose pas de réglage manuel ou si aucune valeur admise ne convient
    /// (résolution : [`crate::controls::resolve`]).
    ManualNear {
        /// Valeur visée.
        target: i32,
        /// Plus grande valeur acceptable.
        at_most: i32,
    },
    /// Valeur manuelle au maximum de la plage annoncée par le pilote ; laissée telle quelle si
    /// le pilote n'expose pas de réglage manuel.
    ManualMax,
}

impl Ctl {
    fn parse(k: &str, v: &str) -> Result<Ctl, String> {
        if v.eq_ignore_ascii_case("auto") {
            return Ok(Ctl::Auto);
        }
        v.parse::<i32>()
            .map(Ctl::Manual)
            .map_err(|_| format!("{k} {v} : auto ou entier attendu"))
    }

    /// Texte publié.
    pub fn label(self) -> String {
        match self {
            Ctl::Unchanged => "inchangée".into(),
            Ctl::Auto => "auto".into(),
            Ctl::Manual(v) => format!("manuelle {v}"),
            Ctl::ManualNear { target, at_most } => {
                format!(
                    "manuelle {target} (sinon la valeur admise la plus proche, au plus {at_most})"
                )
            }
            Ctl::ManualMax => "manuelle au maximum de la plage".into(),
        }
    }
}

/// Choix de la caméra.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CameraSel {
    /// Rang dans l'énumération.
    Index(usize),
    /// Partie du nom convivial (sans distinction de casse).
    Name(String),
}

impl Default for CameraSel {
    fn default() -> CameraSel {
        CameraSel::Index(0)
    }
}

impl CameraSel {
    /// Rang de la caméra choisie parmi les noms énumérés.
    pub fn pick(&self, names: &[String]) -> Result<usize, String> {
        let seen = || {
            if names.is_empty() {
                "aucune caméra vue".to_string()
            } else {
                format!("caméras vues : {}", names.join(", "))
            }
        };
        match self {
            CameraSel::Index(i) if *i < names.len() => Ok(*i),
            CameraSel::Index(i) => Err(format!("--camera {i} : {}", seen())),
            CameraSel::Name(s) => {
                let s = s.to_lowercase();
                names
                    .iter()
                    .position(|n| n.to_lowercase().contains(&s))
                    .ok_or_else(|| {
                        format!("--camera « {s} » : aucun nom ne le contient ; {}", seen())
                    })
            }
        }
    }
}

/// Origine des horodatages.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TsChoice {
    /// Pilote s'il est présent à la première image, sinon temps d'échantillon.
    #[default]
    Auto,
    /// Horodatage du pilote seulement (`None` s'il manque).
    Device,
    /// Temps d'échantillon seulement.
    Sample,
}

/// Demande faite à la capture.
#[derive(Debug, Clone, Default)]
pub struct CaptureRequest {
    /// Caméra.
    pub camera: CameraSel,
    /// Mode.
    pub mode: ModeRequest,
    /// Modes de repli, essayés dans l'ordre si `mode` n'est pas annoncé (vide : refus motivé,
    /// comme la ligne de commande ; l'écran Recevoir en donne, voir
    /// [`crate::recommended`] et [`crate::mode::choose_with_fallbacks`]).
    pub mode_fallbacks: Vec<ModeRequest>,
    /// Pose.
    pub exposure: Ctl,
    /// Gain.
    pub gain: Ctl,
    /// Mise au point.
    pub focus: Ctl,
    /// `MAX_BUFFERS` de la source.
    pub max_buffers: Option<u32>,
    /// Origine des horodatages.
    pub timestamps: TsChoice,
}

/// Arguments.
#[derive(Debug, Clone)]
pub struct Args {
    /// `--list`.
    pub list: bool,
    /// `--probe`.
    pub probe: bool,
    /// `--camera` donné explicitement.
    pub camera_given: bool,
    /// Capture.
    pub capture: CaptureRequest,
    /// Source simulée.
    pub sim: Option<PathBuf>,
    /// Cadence du rejeu (`None` : au plus vite).
    pub sim_speed: Option<f64>,
    /// Magasin.
    pub store: PathBuf,
    /// Dossier de sortie.
    pub out: PathBuf,
    /// Configuration JSON donnée.
    pub config: Option<String>,
    /// SHA-256 attendu.
    pub expect_sha256: Option<String>,
    /// Durée maximale.
    pub seconds: Option<f64>,
    /// Ne s'arrête pas à la reconstruction.
    pub keep_running: bool,
    /// Bilan JSON.
    pub bilan: Option<PathBuf>,
    /// Journal par image.
    pub journal: Option<PathBuf>,
    /// Trace de la session.
    pub trace: Option<PathBuf>,
    /// Enregistrement d'un jeu.
    pub record: Option<PathBuf>,
    /// Pas de progression.
    pub quiet: bool,
    /// Arrêt brutal à cette fraction prouvée.
    pub test_abort_at: Option<f64>,
}

impl Default for Args {
    fn default() -> Args {
        Args {
            list: false,
            probe: false,
            camera_given: false,
            capture: CaptureRequest::default(),
            sim: None,
            sim_speed: Some(1.0),
            store: PathBuf::from("magasin-vq-webcam-rx"),
            out: PathBuf::from("recus"),
            config: None,
            expect_sha256: None,
            seconds: None,
            keep_running: false,
            bilan: None,
            journal: None,
            trace: None,
            record: None,
            quiet: false,
            test_abort_at: None,
        }
    }
}

fn positive(k: &str, v: &str) -> Result<f64, String> {
    v.parse::<f64>()
        .ok()
        .filter(|x| x.is_finite() && *x > 0.0)
        .ok_or_else(|| format!("{k} {v} : nombre positif attendu"))
}

/// Analyse `argv` (sans le nom du programme). `Err` : message (usage compris pour `--help`).
pub fn parse(argv: impl IntoIterator<Item = String>) -> Result<Args, String> {
    let mut a = Args::default();
    let mut it = argv.into_iter();
    while let Some(k) = it.next() {
        let mut val = || it.next().ok_or_else(|| format!("{k} : valeur manquante"));
        match k.as_str() {
            "--list" => a.list = true,
            "--probe" => a.probe = true,
            "--camera" => {
                let v = val()?;
                a.capture.camera = match v.parse::<usize>() {
                    Ok(i) => CameraSel::Index(i),
                    Err(_) if !v.trim().is_empty() => CameraSel::Name(v),
                    Err(_) => return Err("--camera : rang ou partie du nom attendu".into()),
                };
                a.camera_given = true;
            }
            "--size" => a.capture.mode.size = Some(parse_size(&val()?)?),
            "--fps" => a.capture.mode.fps = Some(positive("--fps", &val()?)?),
            "--format" => {
                let v = val()?.to_ascii_lowercase();
                let known = crate::camera::FORMATS;
                if !known.contains(&v.as_str()) {
                    let (last, first) = known.split_last().expect("liste non vide");
                    return Err(format!("--format {v} : {} ou {last}", first.join(", ")));
                }
                a.capture.mode.format = Some(v);
            }
            "--exposure" => a.capture.exposure = Ctl::parse("--exposure", &val()?)?,
            "--gain" => a.capture.gain = Ctl::parse("--gain", &val()?)?,
            "--focus" => a.capture.focus = Ctl::parse("--focus", &val()?)?,
            "--max-buffers" => {
                let v = val()?;
                a.capture.max_buffers = Some(
                    v.parse()
                        .ok()
                        .filter(|n| (1..=64).contains(n))
                        .ok_or_else(|| format!("--max-buffers {v} : 1 à 64"))?,
                );
            }
            "--timestamps" => {
                a.capture.timestamps = match val()?.as_str() {
                    "auto" => TsChoice::Auto,
                    "device" => TsChoice::Device,
                    "sample" => TsChoice::Sample,
                    v => return Err(format!("--timestamps {v} : auto, device ou sample")),
                }
            }
            "--sim" => a.sim = Some(PathBuf::from(val()?)),
            "--sim-speed" => a.sim_speed = Some(positive("--sim-speed", &val()?)?),
            "--sim-free" => a.sim_speed = None,
            "--store" => a.store = PathBuf::from(val()?),
            "--out" => a.out = PathBuf::from(val()?),
            "--config" => a.config = Some(val()?),
            "--expect-sha256" => {
                let v = val()?.to_ascii_lowercase();
                if v.len() != 64 || !v.bytes().all(|c| c.is_ascii_hexdigit()) {
                    return Err(format!("--expect-sha256 {v} : 64 chiffres hexadécimaux"));
                }
                a.expect_sha256 = Some(v);
            }
            "--seconds" => a.seconds = Some(positive("--seconds", &val()?)?),
            "--keep-running" => a.keep_running = true,
            "--bilan" => a.bilan = Some(PathBuf::from(val()?)),
            "--journal" => a.journal = Some(PathBuf::from(val()?)),
            "--trace" => a.trace = Some(PathBuf::from(val()?)),
            "--record" => a.record = Some(PathBuf::from(val()?)),
            "--quiet" => a.quiet = true,
            "--test-abort-at" => {
                let v = positive("--test-abort-at", &val()?)?;
                if v >= 1.0 {
                    return Err("--test-abort-at : fraction entre 0 et 1 exclus".into());
                }
                a.test_abort_at = Some(v);
            }
            "-h" | "--help" => return Err(format!("{USAGE}{}", crate::camera::HELP_NOTE)),
            other => return Err(format!("argument inconnu : {other} (--help)")),
        }
    }
    if a.list && a.probe {
        return Err("--list et --probe s'excluent".into());
    }
    Ok(a)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(v: &[&str]) -> Result<Args, String> {
        parse(v.iter().map(|s| s.to_string()))
    }

    #[test]
    fn options_parse_and_errors_are_explicit() {
        let a = p(&[
            "--camera",
            "1",
            "--size",
            "1280x720",
            "--fps",
            "30",
            "--format",
            "MJPG",
            "--exposure",
            "-7",
            "--gain",
            "auto",
            "--config",
            r#"{"ruler_purity":0.70}"#,
            "--sim-free",
        ])
        .unwrap();
        assert_eq!(a.capture.camera, CameraSel::Index(1));
        assert!(a.camera_given);
        assert_eq!(a.capture.mode.size, Some((1280, 720)));
        assert_eq!(a.capture.mode.format.as_deref(), Some("mjpg"));
        assert_eq!(a.capture.exposure, Ctl::Manual(-7));
        assert_eq!(a.capture.gain, Ctl::Auto);
        assert_eq!(a.capture.focus, Ctl::Unchanged);
        assert_eq!(a.sim_speed, None);
        assert!(p(&["--fps", "-1"]).is_err());
        let e = p(&["--format", "rgb"]).unwrap_err();
        assert!(e.starts_with("--format rgb : nv12, yuy2"), "{e}");
        assert!(e.ends_with(" ou mjpg"), "{e}");
        assert!(p(&["--expect-sha256", "12"]).is_err());
        assert!(p(&["--bidule"]).is_err());
        assert!(p(&["--store"]).is_err());
        assert!(p(&["--test-abort-at", "1.5"]).is_err());
        assert!(p(&["--help"]).unwrap_err().contains("--record"));
    }

    #[test]
    fn a_camera_is_picked_by_rank_or_by_part_of_its_name() {
        let names = vec!["USB2.0 FHD UVC WebCam".to_string(), "IR Camera".to_string()];
        assert_eq!(CameraSel::Index(1).pick(&names).unwrap(), 1);
        assert!(CameraSel::Index(2).pick(&names).is_err());
        assert_eq!(CameraSel::Name("fhd uvc".into()).pick(&names).unwrap(), 0);
        let e = CameraSel::Name("logitech".into()).pick(&names).unwrap_err();
        assert!(e.contains("IR Camera"), "{e}");
        assert!(CameraSel::default().pick(&[]).is_err());
        let a = p(&["--camera", "USB2.0 FHD"]).unwrap();
        assert_eq!(a.capture.camera, CameraSel::Name("USB2.0 FHD".into()));
    }
}
