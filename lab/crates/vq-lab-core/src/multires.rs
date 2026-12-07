//! Rejeu multirésolution (MODULATIONS.md §5) : un même jeu de captures est rééchantillonné à une
//! résolution réduite (÷1,5, ÷2, ÷3, ÷4…) comme l'aurait vu un capteur moins défini, puis rejoué
//! avec les mêmes décodeurs. On obtient, par modulation et par étage, ce qui reste décodable quand
//! la même émission est reçue par plusieurs récepteurs de résolutions différentes, sans canal de
//! retour ni changement de l'émission.
//!
//! Modèle du capteur réduit (paramètres écrits dans les sorties) :
//! 0. linéarisation des codes caméra par la courbe de ton `tone` (défaut `srgb` ; `ramp` :
//!    courbe estimée sur les rampes photométriques de la capture elle-même ; `codes` : aucune,
//!    comportement historique) : un capteur intègre des photons, donc en lumière LINÉAIRE ;
//!    intégrer des codes gamma ne conserve pas la luminance moyenne, propriété même que Haar
//!    exploite en multirésolution, et biaise différemment chaque modulation ;
//! 1. intégration surfacique : chaque pixel de sortie est la moyenne exacte, pondérée par la
//!    surface couverte, des pixels source sous son empreinte (`facteur × facteur` pixels source,
//!    facteur non entier admis) : c'est la photosite plus grande d'un capteur moins défini ;
//! 2. flou optique gaussien d'écart-type `sigma_px` pixels de SORTIE (optique et dématriçage du
//!    capteur réduit ; le flou déjà présent dans la capture d'origine est conservé), en lumière
//!    linéaire lui aussi ;
//! 3. réencodage par la même courbe de ton ;
//! 4. bruit gaussien facultatif d'écart-type `noise_std` codes (graine fixée, reproductible) ;
//! 5. quantification 8 bits (arrondi).
//!
//! La chroma 4:2:0 éventuelle subit le même traitement à sa propre résolution, dans le domaine
//! des codes (U et V ne sont pas des luminances). Ce n'est PAS une capture d'un autre téléphone :
//! c'est un rejeu dégradé d'une capture réelle (ou simulée), à étiqueter comme tel, et chaque
//! facteur n'est utilisable qu'après validation contre une simulation directe à la même taille
//! (MODULATIONS.md §5).

use std::io::Write;
use std::path::Path;

use rayon::prelude::*;
use serde::Serialize;

use crate::analyze::{AnalysisReport, AnalyzeOptions, Analyzer};
use crate::campaign::Campaign;
use crate::capture::{CaptureMeta, CaptureSet, CaptureWriter};
use crate::error::{LabError, LabResult};
use crate::levels::code_to_linear;
use crate::modulation::ModulationRegistry;
use crate::prng::{mix64, GAMMA};

/// Courbe de ton reliant les codes caméra 8 bits à la lumière (relative) reçue.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Tone {
    /// Aucune linéarisation : intégration dans le domaine des codes (historique, biaisé).
    Codes,
    /// Courbe sRGB supposée.
    Srgb,
    /// Courbe tabulée (code → lumière relative, croissante), par exemple estimée sur les
    /// rampes photométriques ([`tone_from_report`]).
    Table {
        /// Lumière relative de chaque code 0..=255.
        linear: Vec<f32>,
    },
}

impl Tone {
    /// Analyse d'un nom (`codes`, `srgb` ; `ramp` se construit par [`tone_from_report`]).
    pub fn parse(s: &str) -> Option<Tone> {
        match s {
            "codes" => Some(Tone::Codes),
            "srgb" => Some(Tone::Srgb),
            _ => None,
        }
    }

    /// Table code → lumière (`None` : domaine des codes).
    fn lut(&self) -> Option<Vec<f32>> {
        match self {
            Tone::Codes => None,
            Tone::Srgb => Some((0..=255u8).map(code_to_linear).collect()),
            Tone::Table { linear } => Some(linear.clone()),
        }
    }

    /// Lumière → code continu (inverse de la table, interpolation linéaire).
    fn encode(lut: &[f32], v: f32) -> f32 {
        if v <= lut[0] {
            return 0.0;
        }
        if v >= lut[255] {
            return 255.0;
        }
        let k = lut.partition_point(|&x| x <= v).clamp(1, 255);
        let (a, b) = (lut[k - 1], lut[k]);
        let t = if b > a { (v - a) / (b - a) } else { 0.0 };
        (k - 1) as f32 + t
    }
}

/// Courbe de ton estimée sur les rampes photométriques d'une analyse (`CondReport::ramp`) :
/// chaque plage grise de code émis `e` vue au code caméra moyen `c` donne le point
/// `(c, code_to_linear(e))` ; points regroupés, rendus croissants, interpolés sur 0..=255.
/// Hypothèse : l'écran suit la courbe sRGB (la lumière est relative, l'échelle est sans effet).
/// `None` si moins de 5 points distincts ou une plage de codes caméra inférieure à 64.
pub fn tone_from_report(r: &AnalysisReport) -> Option<Tone> {
    let mut pts: Vec<(f64, f64)> = r
        .conditions
        .iter()
        .flat_map(|c| c.ramp.iter())
        .filter(|e| e.0 == e.1 && e.1 == e.2 && e.3.is_finite())
        .map(|e| (e.3, f64::from(code_to_linear(e.0))))
        .collect();
    pts.sort_by(|a, b| a.0.total_cmp(&b.0));
    pts.dedup_by(|a, b| (a.0 - b.0).abs() < 0.25);
    if pts.len() < 5 || pts[pts.len() - 1].0 - pts[0].0 < 64.0 {
        return None;
    }
    // Croissance (régression isotone grossière : maximum cumulé).
    let mut m = 0f64;
    for p in pts.iter_mut() {
        m = m.max(p.1);
        p.1 = m;
    }
    let (c0, l0) = pts[0];
    let (c1, l1) = pts[pts.len() - 1];
    let mut linear: Vec<f32> = (0..=255)
        .map(|c| {
            let c = f64::from(c);
            let v = if c <= c0 {
                l0 * (c / c0.max(1.0))
            } else if c >= c1 {
                l1 + (c - c1) * (l1 - pts[pts.len() - 2].1).max(0.0)
                    / (c1 - pts[pts.len() - 2].0).max(1.0)
            } else {
                let k = pts.partition_point(|p| p.0 <= c).clamp(1, pts.len() - 1);
                let (a, b) = (pts[k - 1], pts[k]);
                a.1 + (b.1 - a.1) * (c - a.0) / (b.0 - a.0)
            };
            v as f32
        })
        .collect();
    // Strictement croissante (inversion).
    for k in 1..256 {
        if linear[k] <= linear[k - 1] {
            linear[k] = linear[k - 1] + 1e-6;
        }
    }
    Some(Tone::Table { linear })
}

/// Paramètres du capteur réduit.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Downscale {
    /// Facteur de réduction linéaire (≥ 1).
    pub factor: f64,
    /// Flou gaussien ajouté, en pixels de sortie (0 = aucun).
    pub sigma_px: f64,
    /// Bruit gaussien ajouté (codes), 0 = aucun.
    pub noise_std: f64,
    /// Graine du bruit.
    pub seed: u64,
    /// Courbe de ton (domaine d'intégration et de flou).
    pub tone: Tone,
}

impl Downscale {
    /// Réduction d'un facteur, flou `sigma_px`, sans bruit, en lumière linéaire (sRGB supposé).
    pub fn new(factor: f64, sigma_px: f64) -> Downscale {
        Downscale {
            factor,
            sigma_px,
            noise_std: 0.0,
            seed: 1,
            tone: Tone::Srgb,
        }
    }

    /// Vrai si l'image est rendue telle quelle.
    pub fn is_identity(&self) -> bool {
        self.factor == 1.0 && self.sigma_px == 0.0 && self.noise_std == 0.0
    }

    /// Vérifie les paramètres.
    pub fn validate(&self) -> LabResult<()> {
        if !(self.factor.is_finite() && (1.0..=64.0).contains(&self.factor)) {
            return Err(LabError::Capture(format!(
                "facteur de réduction {} hors de [1, 64]",
                self.factor
            )));
        }
        if !(self.sigma_px.is_finite() && (0.0..=20.0).contains(&self.sigma_px)) {
            return Err(LabError::Capture(format!(
                "sigma {} hors de [0, 20]",
                self.sigma_px
            )));
        }
        if !(self.noise_std.is_finite() && (0.0..=64.0).contains(&self.noise_std)) {
            return Err(LabError::Capture(format!(
                "bruit {} hors de [0, 64]",
                self.noise_std
            )));
        }
        Ok(())
    }

    /// Taille de sortie (paire, ≥ 2) d'une image `w × h`.
    pub fn target_size(&self, w: usize, h: usize) -> (usize, usize) {
        let f = |n: usize| (((n as f64 / self.factor).round() as usize) & !1).max(2);
        (f(w), f(h))
    }
}

/// Poids d'intégration surfacique 1D : pour chaque pixel de sortie, (premier pixel source,
/// poids normalisés).
fn area_weights(n: usize, m: usize) -> Vec<(usize, Vec<f32>)> {
    let scale = n as f64 / m as f64;
    (0..m)
        .map(|k| {
            let a = k as f64 * scale;
            let b = ((k + 1) as f64 * scale).min(n as f64);
            let i0 = a.floor() as usize;
            let i1 = (b.ceil() as usize).min(n).max(i0 + 1);
            let w: Vec<f32> = (i0..i1)
                .map(|i| {
                    let lo = a.max(i as f64);
                    let hi = b.min(i as f64 + 1.0);
                    ((hi - lo).max(0.0) / (b - a)) as f32
                })
                .collect();
            (i0, w)
        })
        .collect()
}

fn gaussian_kernel(sigma: f64) -> Vec<f32> {
    if sigma <= 0.0 {
        return vec![1.0];
    }
    let r = (3.0 * sigma).ceil() as i64;
    let mut k: Vec<f32> = (-r..=r)
        .map(|x| (-(x as f64).powi(2) / (2.0 * sigma * sigma)).exp() as f32)
        .collect();
    let s: f32 = k.iter().sum();
    k.iter_mut().for_each(|v| *v /= s);
    k
}

/// Convolution séparable (bords répliqués) d'un plan `w × h`.
fn blur(plane: &mut [f32], w: usize, h: usize, k: &[f32]) {
    if k.len() <= 1 {
        return;
    }
    let r = (k.len() / 2) as isize;
    let mut tmp = vec![0f32; w * h];
    tmp.par_chunks_mut(w).enumerate().for_each(|(y, row)| {
        let src = &plane[y * w..(y + 1) * w];
        for (x, o) in row.iter_mut().enumerate() {
            let mut s = 0f32;
            for (t, &kv) in k.iter().enumerate() {
                let xx = (x as isize + t as isize - r).clamp(0, w as isize - 1) as usize;
                s += kv * src[xx];
            }
            *o = s;
        }
    });
    plane.par_chunks_mut(w).enumerate().for_each(|(y, row)| {
        for (x, o) in row.iter_mut().enumerate() {
            let mut s = 0f32;
            for (t, &kv) in k.iter().enumerate() {
                let yy = (y as isize + t as isize - r).clamp(0, h as isize - 1) as usize;
                s += kv * tmp[yy * w + x];
            }
            *o = s;
        }
    });
}

/// Rééchantillonne un plan 8 bits (`step` octets entre pixels, décalage `off` : plan entrelacé)
/// de `w × h` vers `dw × dh` (intégration surfacique puis flou de `sigma` pixels de sortie), dans
/// le domaine des codes. Voir [`resample_plane_tone`] pour l'intégration en lumière linéaire.
#[allow(clippy::too_many_arguments)]
pub fn resample_plane(
    src: &[u8],
    w: usize,
    h: usize,
    step: usize,
    off: usize,
    dw: usize,
    dh: usize,
    sigma: f64,
) -> Vec<f32> {
    resample_plane_tone(src, w, h, step, off, dw, dh, sigma, &Tone::Codes)
}

/// Comme [`resample_plane`], l'intégration et le flou se faisant en lumière linéaire selon
/// `tone`, puis réencodés en codes continus.
#[allow(clippy::too_many_arguments)]
pub fn resample_plane_tone(
    src: &[u8],
    w: usize,
    h: usize,
    step: usize,
    off: usize,
    dw: usize,
    dh: usize,
    sigma: f64,
    tone: &Tone,
) -> Vec<f32> {
    let lut: Vec<f32> = tone
        .lut()
        .unwrap_or_else(|| (0..=255).map(|c| c as f32).collect());
    let wx = area_weights(w, dw);
    let wy = area_weights(h, dh);
    // Horizontal : h × dw.
    let mut tmp = vec![0f32; h * dw];
    tmp.par_chunks_mut(dw).enumerate().for_each(|(y, row)| {
        for (o, (i0, ws)) in row.iter_mut().zip(&wx) {
            let mut s = 0f32;
            for (t, &wt) in ws.iter().enumerate() {
                s += wt * lut[usize::from(src[(y * w + i0 + t) * step + off])];
            }
            *o = s;
        }
    });
    // Vertical : dh × dw.
    let mut out = vec![0f32; dh * dw];
    out.par_chunks_mut(dw).enumerate().for_each(|(y, row)| {
        let (j0, ws) = &wy[y];
        for (x, o) in row.iter_mut().enumerate() {
            let mut s = 0f32;
            for (t, &wt) in ws.iter().enumerate() {
                s += wt * tmp[(j0 + t) * dw + x];
            }
            *o = s;
        }
    });
    blur(&mut out, dw, dh, &gaussian_kernel(sigma));
    if !matches!(tone, Tone::Codes) {
        out.par_iter_mut().for_each(|v| *v = Tone::encode(&lut, *v));
    }
    out
}

/// Quantifie un plan en 8 bits, avec bruit gaussien reproductible (graine, image, plan).
fn quantize(plane: &[f32], noise_std: f64, key: u64) -> Vec<u8> {
    if noise_std <= 0.0 {
        return plane
            .iter()
            .map(|&v| (v + 0.5).clamp(0.0, 255.0) as u8)
            .collect();
    }
    plane
        .par_iter()
        .enumerate()
        .map(|(i, &v)| {
            // Box-Muller sur deux sorties SplitMix64 à accès direct.
            let a = mix64(key.wrapping_add((2 * i as u64 + 1).wrapping_mul(GAMMA)));
            let b = mix64(key.wrapping_add((2 * i as u64 + 2).wrapping_mul(GAMMA)));
            let u1 = ((a >> 11) as f64 + 1.0) / (1u64 << 53) as f64;
            let u2 = (b >> 11) as f64 / (1u64 << 53) as f64;
            let n = (-2.0 * u1.ln()).sqrt() * (std::f64::consts::TAU * u2).cos();
            (f64::from(v) + noise_std * n + 0.5).clamp(0.0, 255.0) as u8
        })
        .collect()
}

/// Image réduite : (luma, chroma éventuelle, largeur, hauteur).
pub type DownscaledFrame = (Vec<u8>, Option<Vec<u8>>, usize, usize);

/// Réduit une image (luma et chroma 4:2:0 entrelacée facultative).
pub fn downscale_frame(
    luma: &[u8],
    chroma: Option<&[u8]>,
    w: usize,
    h: usize,
    spec: &Downscale,
    frame_index: u64,
) -> DownscaledFrame {
    if spec.is_identity() {
        return (luma.to_vec(), chroma.map(<[u8]>::to_vec), w, h);
    }
    let (dw, dh) = spec.target_size(w, h);
    let key = |plane: u64| {
        mix64(
            spec.seed
                .wrapping_add(GAMMA)
                .wrapping_add(mix64(frame_index.wrapping_mul(4).wrapping_add(plane))),
        )
    };
    let y = resample_plane_tone(luma, w, h, 1, 0, dw, dh, spec.sigma_px, &spec.tone);
    let y = quantize(&y, spec.noise_std, key(0));
    let uv = chroma.map(|c| {
        let (cw, ch) = (w / 2, h / 2);
        let (dcw, dch) = (dw / 2, dh / 2);
        let u = resample_plane(c, cw, ch, 2, 0, dcw, dch, spec.sigma_px / 2.0);
        let v = resample_plane(c, cw, ch, 2, 1, dcw, dch, spec.sigma_px / 2.0);
        let (u, v) = (quantize(&u, 0.0, 0), quantize(&v, 0.0, 0));
        let mut out = vec![0u8; dcw * dch * 2];
        for (k, px) in out.chunks_exact_mut(2).enumerate() {
            px[0] = u[k];
            px[1] = v[k];
        }
        out
    });
    (y, uv, dw, dh)
}

/// Écrit dans `out` un nouveau jeu de captures `vqlab-capture-1` réduit (métadonnées d'origine,
/// largeur et hauteur réduites, provenance dans `notes`).
pub fn write_downscaled(
    set: &mut CaptureSet,
    out: &Path,
    spec: &Downscale,
    mut progress: impl FnMut(usize, usize),
) -> LabResult<CaptureMeta> {
    spec.validate()?;
    let (w, h) = (set.meta.width as usize, set.meta.height as usize);
    let (dw, dh) = spec.target_size(w, h);
    let mut meta = set.meta.clone();
    meta.width = dw as u32;
    meta.height = dh as u32;
    meta.frame_count = 0;
    let provenance = serde_json::json!({
        "rejeu_reduit": spec, "origine": format!("{}×{}", w, h),
        "nature": "rejeu dégradé d'un jeu existant, pas une capture",
        "notes_origine": set.meta.notes,
    });
    meta.notes = Some(provenance.to_string());
    let mut writer = CaptureWriter::create(out, meta)?;
    let (mut luma, mut chroma) = (Vec::new(), Vec::new());
    let n = set.frames.len();
    for i in 0..n {
        set.read_luma(i, &mut luma)?;
        let has = set.read_chroma(i, &mut chroma)?;
        let (y, uv, _, _) = downscale_frame(
            &luma,
            has.then_some(chroma.as_slice()),
            w,
            h,
            spec,
            i as u64,
        );
        let mut rec = set.frames[i].clone();
        rec.luma_offset = None;
        rec.chroma_offset = None;
        writer.push(rec, &y, uv.as_deref())?;
        progress(i + 1, n);
    }
    writer.finish()
}

/// Résultat d'un point de la balayage multirésolution.
#[derive(Clone, Debug, Serialize)]
pub struct MultiresPoint {
    /// Capteur réduit.
    pub spec: Downscale,
    /// Taille de l'image analysée.
    pub sensor: (u32, u32),
    /// Rapport d'analyse complet.
    pub report: AnalysisReport,
}

/// Rejoue `set` à chacune des réductions `specs` (chaque image n'est lue qu'une fois).
pub fn sweep(
    set: &mut CaptureSet,
    campaign: &Campaign,
    registry: &ModulationRegistry,
    opts: &AnalyzeOptions,
    specs: &[Downscale],
    mut progress: impl FnMut(usize, usize),
) -> LabResult<Vec<MultiresPoint>> {
    for s in specs {
        s.validate()?;
    }
    let (w, h) = (set.meta.width as usize, set.meta.height as usize);
    let mut analyzers = specs
        .iter()
        .map(|_| Analyzer::new(campaign, registry, opts.clone()))
        .collect::<LabResult<Vec<_>>>()?;
    let first = opts.first_frame;
    let last = opts
        .max_frames
        .map_or(set.frames.len(), |m| (first + m).min(set.frames.len()));
    let (mut luma, mut chroma) = (Vec::new(), Vec::new());
    for i in first..last {
        set.read_luma(i, &mut luma)?;
        let has = set.read_chroma(i, &mut chroma)?;
        let rec = set.frames[i].clone();
        for (a, spec) in analyzers.iter_mut().zip(specs) {
            let (y, uv, dw, dh) = downscale_frame(
                &luma,
                has.then_some(chroma.as_slice()),
                w,
                h,
                spec,
                i as u64,
            );
            a.process(&rec, &y, dw, dh, uv.as_deref())?;
        }
        progress(i + 1 - first, last - first);
    }
    Ok(analyzers
        .into_iter()
        .zip(specs)
        .map(|(a, spec)| {
            let (dw, dh) = if spec.is_identity() {
                (w, h)
            } else {
                spec.target_size(w, h)
            };
            MultiresPoint {
                spec: spec.clone(),
                sensor: (dw as u32, dh as u32),
                report: a.finish(),
            }
        })
        .collect())
}

fn num(x: f64) -> String {
    if x.is_finite() {
        format!("{x:.6}")
    } else {
        String::new()
    }
}

/// Médiane des pixels capteur par pixel écran sur les images verrouillées.
pub fn median_scale(r: &AnalysisReport) -> f64 {
    let mut v: Vec<f64> = r
        .frames
        .iter()
        .filter(|f| f.locked)
        .map(|f| f.scale)
        .collect();
    crate::metrics::median(&mut v)
}

/// Écrit `multires.csv` (une ligne par réduction × condition, plus une par étage) et, pour
/// chaque réduction, le rapport complet dans `dir/x<facteur>/`.
pub fn write_multires(points: &[MultiresPoint], dir: &Path) -> LabResult<()> {
    std::fs::create_dir_all(dir)?;
    let mut f = std::io::BufWriter::new(std::fs::File::create(dir.join("multires.csv"))?);
    writeln!(
        f,
        "{},factor,tone,sigma_px,noise_std,sensor_w,sensor_h,frames_analyzed,frames_identified,\
         sensor_px_per_screen_px,cond,label,modulation,decoder,cell_px,stage,feature_px,\
         sensor_px_per_feature,symbols_per_state,symbols_observed,ser,ber,mi_bits,gain,snr_db,\
         brut_affiche_bit_s,brut_recu_correct_bit_s,information_bit_s,utile_final_octet_s,\
         blocks_displayed,blocks_unique_verified,state_clusters,verified_fraction_cluster_ci95_lo,\
         verified_fraction_cluster_ci95_hi,m_eff,verified_fraction_states_ci95_lo,\
         verified_fraction_states_ci95_hi",
        crate::output::CONTEXT_COLUMNS.join(",")
    )?;
    for p in points {
        let r = &p.report;
        let scale = median_scale(r);
        let tone = match &p.spec.tone {
            Tone::Codes => "codes",
            Tone::Srgb => "srgb",
            Tone::Table { .. } => "ramp",
        };
        let head = format!(
            "{},{},{tone},{},{},{},{},{},{},{}",
            crate::output::context_values(r).join(","),
            num(p.spec.factor),
            num(p.spec.sigma_px),
            num(p.spec.noise_std),
            p.sensor.0,
            p.sensor.1,
            r.frames_analyzed,
            r.frames_identified,
            num(scale)
        );
        for c in r.conditions.iter().filter(|c| c.calibration.is_none()) {
            let t = &c.throughput;
            writeln!(
                f,
                "{head},{},{},{},{},{},*,{},{},{},{},{},{},{},,,{},{},{},{},{},{},{},{},{},{},{},{}",
                c.index,
                c.label.replace(',', ";"),
                c.modulation,
                c.decoder,
                c.cell_px,
                c.cell_px,
                num(f64::from(c.cell_px) * scale),
                c.bits_per_state,
                c.symbols_observed,
                num(c.ser),
                num(c.ber),
                num(c.mi_bits),
                num(t.brut_affiche_bit_s),
                num(t.brut_recu_correct_bit_s),
                num(t.information_bit_s),
                t.utile_final_octet_s.map_or(String::new(), num),
                c.coded
                    .as_ref()
                    .map_or(String::new(), |d| d.blocks_displayed.to_string()),
                c.coded
                    .as_ref()
                    .map_or(String::new(), |d| d.unique_verified.to_string()),
                c.coded
                    .as_ref()
                    .map_or(String::new(), |d| d.state_clusters.to_string()),
                c.coded
                    .as_ref()
                    .map_or(String::new(), |d| num(d.verified_fraction_cluster_ci95.0)),
                c.coded
                    .as_ref()
                    .map_or(String::new(), |d| num(d.verified_fraction_cluster_ci95.1)),
                c.coded.as_ref().map_or(String::new(), |d| num(d.m_eff)),
                c.coded
                    .as_ref()
                    .map_or(String::new(), |d| num(d.verified_fraction_states_ci95.0)),
                c.coded
                    .as_ref()
                    .map_or(String::new(), |d| num(d.verified_fraction_states_ci95.1)),
            )?;
            for s in &c.stages {
                writeln!(
                    f,
                    "{head},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},,,,,,,,,",
                    c.index,
                    c.label.replace(',', ";"),
                    c.modulation,
                    c.decoder,
                    c.cell_px,
                    s.name,
                    s.feature_px,
                    num(f64::from(s.feature_px) * scale),
                    s.symbols_per_state,
                    s.symbols_observed,
                    num(s.ser),
                    num(s.ber),
                    num(s.mi_bits),
                    num(s.gain),
                    num(s.snr_db),
                    num(s.brut_affiche_bit_s),
                    num(s.brut_recu_correct_bit_s),
                    num(s.information_bit_s),
                )?;
            }
        }
        crate::output::write_report(r, &dir.join(format!("x{}", p.spec.factor)))?;
    }
    f.flush()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn area_resampling_preserves_mean_and_handles_fractional_factors() {
        let (w, h) = (30usize, 18usize);
        let src: Vec<u8> = (0..w * h).map(|i| ((i * 37) % 251) as u8).collect();
        let mean = src.iter().map(|&v| f64::from(v)).sum::<f64>() / (w * h) as f64;
        for f in [1.0, 1.5, 2.0, 3.0] {
            let d = Downscale::new(f, 0.0);
            let (dw, dh) = d.target_size(w, h);
            // Facteur effectif exact pour la conservation de la moyenne : tailles divisibles.
            let out = resample_plane(&src, w, h, 1, 0, dw, dh, 0.0);
            let m = out.iter().map(|&v| f64::from(v)).sum::<f64>() / out.len() as f64;
            assert!((m - mean).abs() < 1.0, "f={f} : {m} vs {mean}");
        }
        // Facteur 2 exact : moyenne de blocs 2 × 2.
        let out = resample_plane(&src, w, h, 1, 0, w / 2, h / 2, 0.0);
        let want =
            (f32::from(src[0]) + f32::from(src[1]) + f32::from(src[w]) + f32::from(src[w + 1]))
                / 4.0;
        assert!((out[0] - want).abs() < 1e-4);
        // Flou : constante préservée.
        let flat = vec![77u8; w * h];
        let out = resample_plane(&flat, w, h, 1, 0, 10, 6, 1.0);
        assert!(out.iter().all(|&v| (v - 77.0).abs() < 1e-3));
    }

    #[test]
    fn linear_light_integration_preserves_mean_luminance() {
        // Défaut de relecture : l'intégration surfacique se faisait sur les codes gamma. Un
        // damier noir/blanc 1 px réduit d'un facteur 2 doit donner la luminance moyenne 0,5,
        // soit le code sRGB 188, et non le code moyen 127,5.
        let (w, h) = (16usize, 8usize);
        let src: Vec<u8> = (0..w * h)
            .map(|i| if (i % w + i / w) % 2 == 0 { 0 } else { 255 })
            .collect();
        let lin = resample_plane_tone(&src, w, h, 1, 0, w / 2, h / 2, 0.0, &Tone::Srgb);
        assert!(lin.iter().all(|&v| (v - 187.5).abs() < 0.6), "{lin:?}");
        let codes = resample_plane(&src, w, h, 1, 0, w / 2, h / 2, 0.0);
        assert!(codes.iter().all(|&v| (v - 127.5).abs() < 1e-3));
        // Plage uniforme : inchangée quelle que soit la courbe.
        let flat = vec![77u8; w * h];
        let out = resample_plane_tone(&flat, w, h, 1, 0, 4, 2, 1.0, &Tone::Srgb);
        assert!(out.iter().all(|&v| (v - 77.0).abs() < 1e-2), "{out:?}");
    }

    #[test]
    fn chroma_follows_luma_and_noise_is_reproducible() {
        let (w, h) = (40usize, 20usize);
        let luma = vec![100u8; w * h];
        let chroma: Vec<u8> = (0..(w / 2) * (h / 2)).flat_map(|_| [90u8, 160u8]).collect();
        let spec = Downscale {
            factor: 2.0,
            sigma_px: 0.5,
            noise_std: 2.0,
            seed: 5,
            tone: Tone::Srgb,
        };
        let (y, uv, dw, dh) = downscale_frame(&luma, Some(&chroma), w, h, &spec, 3);
        assert_eq!((dw, dh), (20, 10));
        assert_eq!(y.len(), dw * dh);
        let uv = uv.unwrap();
        assert_eq!(uv.len(), (dw / 2) * (dh / 2) * 2);
        assert!(uv.chunks_exact(2).all(|p| p[0] == 90 && p[1] == 160));
        let (y2, _, _, _) = downscale_frame(&luma, Some(&chroma), w, h, &spec, 3);
        assert_eq!(y, y2);
        let (y3, _, _, _) = downscale_frame(&luma, Some(&chroma), w, h, &spec, 4);
        assert_ne!(y, y3);
        let m = y.iter().map(|&v| f64::from(v)).sum::<f64>() / y.len() as f64;
        assert!((m - 100.0).abs() < 1.0);
    }
}
