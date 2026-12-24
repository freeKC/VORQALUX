//! Choix du type de média natif de la caméra (portable, éprouvé sans matériel).
//!
//! Sous-types admis : NV12 et YUY2 (luminance lue sans conversion) et MJPG (décodé par le
//! système, voir le module `mf`). Filtres : `--format`, `--size LxH`, `--fps F` (à 0,5 i/s près).
//! Préférence sans `--size` : les modes d'au moins 24,5 i/s s'il y en a (la cadence d'images
//! doit couvrir la cadence d'états de l'émetteur, étude § 2.4), puis la plus grande surface ;
//! ensuite le sous-type (NV12, puis YUY2, puis MJPG : moins de traitement en amont du plan Y),
//! puis la cadence la plus haute.

/// Type de média natif annoncé par la caméra.
#[derive(Debug, Clone, PartialEq)]
pub struct NativeMode {
    /// Rang dans l'énumération de la caméra.
    pub index: u32,
    /// Sous-type (`NV12`, `YUY2`, `MJPG`, autre).
    pub subtype: String,
    /// Largeur (pixels).
    pub width: u32,
    /// Hauteur (pixels).
    pub height: u32,
    /// Cadence nominale (numérateur, dénominateur).
    pub fps_num: u32,
    /// Dénominateur de la cadence.
    pub fps_den: u32,
}

impl NativeMode {
    /// Cadence nominale (images par seconde).
    pub fn fps(&self) -> f64 {
        if self.fps_den == 0 {
            0.0
        } else {
            f64::from(self.fps_num) / f64::from(self.fps_den)
        }
    }

    /// Rang de préférence du sous-type (`None` : non admis).
    pub fn subtype_rank(&self) -> Option<u8> {
        match self.subtype.as_str() {
            "NV12" => Some(0),
            "YUY2" => Some(1),
            "MJPG" => Some(2),
            _ => None,
        }
    }

    /// Libellé (`MJPG 1280x720 @ 30.00 i/s`).
    pub fn label(&self) -> String {
        format!(
            "{} {}x{} @ {:.2} i/s",
            self.subtype,
            self.width,
            self.height,
            self.fps()
        )
    }
}

/// Demande de mode.
#[derive(Debug, Clone, Default)]
pub struct ModeRequest {
    /// Taille exigée.
    pub size: Option<(u32, u32)>,
    /// Cadence exigée (à 0,5 i/s près).
    pub fps: Option<f64>,
    /// Sous-type exigé (`nv12`, `yuy2`, `mjpg`).
    pub format: Option<String>,
}

/// Mode retenu parmi `modes`, ou refus motivé.
pub fn choose<'a>(modes: &'a [NativeMode], req: &ModeRequest) -> Result<&'a NativeMode, String> {
    choose_by(modes, req, NativeMode::subtype_rank)
}

/// [`choose`] avec les sous-types admis et préférés par `rank` (`None` : non admis).
fn choose_by<'a>(
    modes: &'a [NativeMode],
    req: &ModeRequest,
    rank: impl Fn(&NativeMode) -> Option<u8>,
) -> Result<&'a NativeMode, String> {
    let ok: Vec<&NativeMode> = modes
        .iter()
        .filter(|m| rank(m).is_some())
        .filter(|m| {
            req.format
                .as_ref()
                .is_none_or(|f| m.subtype.eq_ignore_ascii_case(f))
        })
        .filter(|m| req.size.is_none_or(|(w, h)| m.width == w && m.height == h))
        .filter(|m| req.fps.is_none_or(|f| (m.fps() - f).abs() <= 0.5))
        .collect();
    if ok.is_empty() {
        let dispo: Vec<String> = modes.iter().map(NativeMode::label).collect();
        return Err(format!(
            "aucun type de média annoncé ne répond à la demande (format {}, taille {}, cadence \
             {}) ; annoncés : {}",
            req.format.as_deref().unwrap_or("libre"),
            req.size.map_or("libre".into(), |(w, h)| format!("{w}x{h}")),
            req.fps.map_or("libre".into(), |f| format!("{f}")),
            if dispo.is_empty() {
                "aucun".into()
            } else {
                dispo.join(", ")
            }
        ));
    }
    let fast: Vec<&NativeMode> = ok.iter().copied().filter(|m| m.fps() >= 24.5).collect();
    let pool = if req.size.is_none() && !fast.is_empty() {
        fast
    } else {
        ok
    };
    let best = pool
        .into_iter()
        .max_by(|a, b| {
            let area = |m: &NativeMode| u64::from(m.width) * u64::from(m.height);
            let key_a = (
                if req.size.is_none() { area(a) } else { 0 },
                std::cmp::Reverse(rank(a)),
            );
            let key_b = (
                if req.size.is_none() { area(b) } else { 0 },
                std::cmp::Reverse(rank(b)),
            );
            key_a
                .cmp(&key_b)
                .then(a.fps().total_cmp(&b.fps()))
                .then(b.index.cmp(&a.index))
        })
        .expect("liste non vide");
    Ok(best)
}

impl ModeRequest {
    /// Libellé publié (`1920x1080 à 30 i/s, format libre`, `automatique`).
    pub fn label(&self) -> String {
        if self.size.is_none() && self.fps.is_none() && self.format.is_none() {
            return "automatique".into();
        }
        format!(
            "{} à {} i/s, format {}",
            self.size
                .map_or("taille libre".into(), |(w, h)| format!("{w}x{h}")),
            self.fps.map_or("libre".into(), |f| format!("{f}")),
            self.format.as_deref().unwrap_or("libre")
        )
    }
}

/// Mode retenu pour `req`, ou à défaut pour le premier des `fallbacks` qui en trouve un, dans
/// l'ordre (écran Recevoir de l'application de bureau, par exemple 1920 × 1080 à 30 i/s, sinon
/// 1280 × 720 à 30 i/s, sinon le choix par défaut) ; rend aussi le rang de la demande servie
/// (0 : `req`, 1 : premier repli…). Si aucune ne trouve de mode, le refus motivé de la dernière
/// demande essayée ; sans repli (ligne de commande), exactement [`choose`].
pub fn choose_with_fallbacks<'a>(
    modes: &'a [NativeMode],
    req: &ModeRequest,
    fallbacks: &[ModeRequest],
) -> Result<(&'a NativeMode, usize), String> {
    choose_ranked(modes, req, fallbacks, NativeMode::subtype_rank)
}

/// [`choose_with_fallbacks`] avec les sous-types admis et préférés par `rank` (`None` : non admis),
/// pour une capture qui ne lit pas les mêmes que Media Foundation (V4L2 : GREY, et pas le MJPG).
pub fn choose_ranked<'a>(
    modes: &'a [NativeMode],
    req: &ModeRequest,
    fallbacks: &[ModeRequest],
    rank: impl Fn(&NativeMode) -> Option<u8>,
) -> Result<(&'a NativeMode, usize), String> {
    let mut last = Err(String::new());
    for (served, r) in std::iter::once(req).chain(fallbacks).enumerate() {
        match choose_by(modes, r, &rank) {
            Ok(m) => return Ok((m, served)),
            Err(e) => last = Err(e),
        }
    }
    last
}

/// Analyse `LxH`.
pub fn parse_size(s: &str) -> Result<(u32, u32), String> {
    let (w, h) = s
        .split_once(['x', 'X', '×'])
        .ok_or_else(|| format!("--size {s} : LxH attendu (par exemple 1280x720)"))?;
    let p = |v: &str| {
        v.trim()
            .parse::<u32>()
            .ok()
            .filter(|n| (2..=16_384).contains(n))
    };
    match (p(w), p(h)) {
        (Some(w), Some(h)) => Ok((w, h)),
        _ => Err(format!("--size {s} : dimensions de 2 à 16384 attendues")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn m(index: u32, st: &str, w: u32, h: u32, fps: u32) -> NativeMode {
        NativeMode {
            index,
            subtype: st.into(),
            width: w,
            height: h,
            fps_num: fps,
            fps_den: 1,
        }
    }

    fn modes() -> Vec<NativeMode> {
        vec![
            m(0, "MJPG", 1280, 720, 30),
            m(1, "YUY2", 1280, 720, 10),
            m(2, "YUY2", 640, 480, 30),
            m(3, "MJPG", 1920, 1080, 30),
            m(4, "MJPG", 1920, 1080, 15),
            m(5, "NV12", 640, 480, 30),
            m(6, "H264", 3840, 2160, 30),
            m(7, "MJPG", 640, 480, 30),
        ]
    }

    #[test]
    fn by_default_the_largest_fast_mode_is_taken_and_unknown_subtypes_are_ignored() {
        let v = modes();
        let c = choose(&v, &ModeRequest::default()).unwrap();
        assert_eq!(c.index, 3, "{}", c.label());
    }

    #[test]
    fn at_a_given_size_uncompressed_is_preferred_then_the_cadence() {
        let v = modes();
        let req = ModeRequest {
            size: Some((640, 480)),
            ..ModeRequest::default()
        };
        assert_eq!(choose(&v, &req).unwrap().index, 5);
        let req = ModeRequest {
            size: Some((1280, 720)),
            ..ModeRequest::default()
        };
        // YUY2 à 10 i/s passe avant MJPG à 30 i/s à taille égale : le sous-type est préféré ;
        // l'opérateur demande --format mjpg ou --fps 30 pour la cadence.
        assert_eq!(choose(&v, &req).unwrap().index, 1);
        let req = ModeRequest {
            size: Some((1280, 720)),
            fps: Some(30.0),
            ..ModeRequest::default()
        };
        assert_eq!(choose(&v, &req).unwrap().index, 0);
    }

    /// Repli à un niveau (outils experts, format par défaut) : 1280 × 720 à 30 i/s s'il est
    /// annoncé, sinon le choix par défaut ; sans repli, le refus de la ligne de commande.
    #[test]
    fn the_fallback_is_taken_only_when_the_request_is_not_announced() {
        let v = modes();
        let req = ModeRequest {
            size: Some((1280, 720)),
            fps: Some(30.0),
            ..ModeRequest::default()
        };
        let auto = [ModeRequest::default()];
        let pick = |v: &[NativeMode], fb: &[ModeRequest]| {
            choose_with_fallbacks(v, &req, fb).map(|(m, r)| (m.index, r))
        };
        assert_eq!(pick(&v, &auto).unwrap(), (0, 0));
        let without_720p: Vec<NativeMode> = v.iter().filter(|m| m.height != 720).cloned().collect();
        assert_eq!(pick(&without_720p, &auto).unwrap(), (3, 1));
        assert_eq!(
            pick(&without_720p, &[]).unwrap_err(),
            choose(&without_720p, &req).unwrap_err()
        );
    }

    /// Suite de replis du parcours simple : 1920 × 1080 à 30 i/s, sinon 1280 × 720 à 30 i/s,
    /// sinon le choix automatique ; chaque niveau n'est pris que si les précédents ne sont pas
    /// annoncés, et le rang de la demande servie est rendu.
    #[test]
    fn a_chain_of_fallbacks_is_tried_in_order() {
        let at = |w, h| ModeRequest {
            size: Some((w, h)),
            fps: Some(30.0),
            format: None,
        };
        let (req, fb) = (at(1920, 1080), [at(1280, 720), ModeRequest::default()]);
        let pick =
            |v: &[NativeMode]| choose_with_fallbacks(v, &req, &fb).map(|(m, r)| (m.index, r));
        let v = modes();
        assert_eq!(pick(&v).unwrap(), (3, 0), "1080p à 30 i/s annoncé");
        // 1080p seulement à 15 i/s : pas à 30 i/s, donc 720p.
        let no_1080p30: Vec<NativeMode> = v.iter().filter(|m| m.index != 3).cloned().collect();
        assert_eq!(pick(&no_1080p30).unwrap(), (0, 1));
        // Ni 1080p ni 720p à 30 i/s : choix automatique (plus grand mode d'au moins 24,5 i/s).
        let neither: Vec<NativeMode> = no_1080p30
            .iter()
            .filter(|m| m.index != 0)
            .cloned()
            .collect();
        assert_eq!(pick(&neither).unwrap(), (5, 2), "NV12 640x480 à 30 i/s");
        // Rien d'admis : refus motivé de la dernière demande (automatique).
        let h264 = [m(0, "H264", 1920, 1080, 30)];
        assert_eq!(
            pick(&h264).unwrap_err(),
            choose(&h264, &ModeRequest::default()).unwrap_err()
        );
        assert_eq!(req.label(), "1920x1080 à 30 i/s, format libre");
        assert_eq!(ModeRequest::default().label(), "automatique");
    }

    #[test]
    fn format_and_refusals_are_explicit() {
        let v = modes();
        let req = ModeRequest {
            format: Some("mjpg".into()),
            size: Some((640, 480)),
            ..ModeRequest::default()
        };
        assert_eq!(choose(&v, &req).unwrap().index, 7);
        let req = ModeRequest {
            size: Some((800, 600)),
            ..ModeRequest::default()
        };
        let e = choose(&v, &req).unwrap_err();
        assert!(e.contains("MJPG 1280x720 @ 30.00 i/s"), "{e}");
        assert!(choose(&[], &ModeRequest::default()).is_err());
    }

    #[test]
    fn sizes_parse() {
        assert_eq!(parse_size("1280x720").unwrap(), (1280, 720));
        assert_eq!(parse_size("640×360").unwrap(), (640, 360));
        assert!(parse_size("1280").is_err());
        assert!(parse_size("0x5").is_err());
    }
}
