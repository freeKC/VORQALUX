//! Contrats d'acquisition indépendants des SDK (RECHERCHE_V3 §10.2).
//!
//! Ce module ne contient aucune API fabricant : `Camera2Source`, une future `WearableSource`
//! ou `WebcamSource` implémenteront [`FrameSource`] ailleurs (JNI, applications). Ici :
//! les métadonnées [`FrameMeta`], le bail de tampon [`FrameLease`], la source de test
//! [`FakeSource`] et la source de rejeu `ReplaySource` (PNG en niveaux de gris, feature `png`
//! active par défaut ; sans elle, aucune lecture de fichier : MIG-9a).
//!
//! # Métadonnées absentes
//!
//! Toute métadonnée qu'une source peut ne pas fournir est une `Option` : une valeur inconnue
//! est `None`, jamais 0. En particulier l'horodatage est `Option<FrameTimestamp>` (écart assumé
//! au `timestamp_ns: u64` du croquis de §10.2, qui ne permettait pas de distinguer « inconnu » de
//! « mesuré à 0 ») et porte son origine : mesure de la source ou dérivation d'une cadence
//! déclarée. Les horloges de sources différentes ne sont jamais comparées sans mapping.
//!
//! # Propriété des tampons
//!
//! `FrameSource::next_frame(&mut self) -> FrameLease<'_>` : le bail **emprunte** la source.
//! Tant qu'il vit, le vérificateur d'emprunts interdit de demander une autre image, et aucun
//! pointeur vers le plan ne peut lui survivre (les accesseurs renvoient des tranches liées à
//! `&self`). À sa destruction, l'éventuel rappel de libération est exécuté (équivalent de
//! `Image.close()` côté Camera2). Pour conserver une image au-delà, la copier
//! ([`FrameLease::to_owned_frame`]).

#![forbid(unsafe_code)]

mod fake;
#[cfg(feature = "png")]
mod replay;

pub use fake::FakeSource;
#[cfg(feature = "png")]
pub use replay::{ReplayConfig, ReplaySource};

use thiserror::Error;

/// Nature de la source.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SourceKind {
    /// Caméra de téléphone accessible directement (Camera2).
    PhoneCamera,
    /// Webcam.
    Webcam,
    /// Caméra portée (lunettes), expérimentale.
    Wearable,
    /// Rejeu de fichiers locaux.
    Replay,
    /// Source synthétique (tests, simulateur).
    Synthetic,
}

/// Plage des échantillons de luminance.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SampleRange {
    /// Plage complète (0..2^n−1).
    Full,
    /// Plage limitée « vidéo » (16..235 en 8 bits).
    Limited,
    /// Inconnue : le récepteur doit l'estimer (étalons), pas la supposer.
    Unknown,
}

/// Codec ou format par lequel l'image est passée avant d'arriver au récepteur.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CodecKind {
    /// Aucun : plan brut du capteur / de l'ISP.
    Raw,
    /// PNG (sans perte).
    Png,
    /// JPEG / MJPEG.
    Jpeg,
    /// H.264 / AVC.
    H264,
    /// H.265 / HEVC.
    Hevc,
    /// AV1.
    Av1,
    /// AV2.
    Av2,
    /// Autre codec connu de la source mais non énuméré.
    Other,
}

/// Origine d'un horodatage.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TimestampOrigin {
    /// Mesuré par la source, horloge monotone propre à cette source (voir `clock_id`).
    SourceMonotonic,
    /// Calculé à partir d'une cadence déclarée (`seq × période`) : ce n'est pas une mesure.
    DeclaredCadence,
}

/// Horodatage d'une image et son origine.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct FrameTimestamp {
    /// Nanosecondes dans l'horloge de la source.
    pub ns: u64,
    /// Provenance de la valeur.
    pub origin: TimestampOrigin,
}

/// Rectangle de recadrage, en pixels du plan fourni.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct CropRect {
    /// Abscisse.
    pub x: u32,
    /// Ordonnée.
    pub y: u32,
    /// Largeur (> 0).
    pub w: u32,
    /// Hauteur (> 0).
    pub h: u32,
}

/// Métadonnées d'une image de luminance.
#[derive(Clone, Debug, PartialEq)]
pub struct FrameMeta {
    /// Numéro d'ordre dans la source (croissant, peut sauter en cas de perte).
    pub seq: u64,
    /// Horodatage, `None` si la source n'en fournit pas.
    pub timestamp: Option<FrameTimestamp>,
    /// Identifiant de l'horloge de la source, `None` si inconnu.
    pub clock_id: Option<u64>,
    /// Largeur en pixels.
    pub width: u32,
    /// Hauteur en pixels.
    pub height: u32,
    /// Octets entre le début de deux lignes successives.
    pub row_stride: u32,
    /// Octets entre deux pixels successifs d'une ligne.
    pub pixel_stride: u32,
    /// Rotation à appliquer pour l'affichage (0, 90, 180 ou 270 degrés).
    pub rotation_deg: u16,
    /// Image miroir.
    pub mirror: bool,
    /// Recadrage actif dans le plan fourni.
    pub crop: Option<CropRect>,
    /// Durée d'exposition effective.
    pub exposure_ns: Option<u64>,
    /// Décalage de lecture première → dernière ligne (rolling shutter).
    pub readout_skew_ns: Option<u64>,
    /// Durée de frame effective.
    pub frame_duration_ns: Option<u64>,
    /// Sensibilité ISO effective.
    pub iso: Option<u32>,
    /// Position de mise au point (dioptries Camera2), si fournie.
    pub lens_position: Option<f32>,
    /// Nature de la source.
    pub source_kind: SourceKind,
    /// Plage des échantillons.
    pub range: SampleRange,
    /// Bits significatifs par échantillon (1..=16) ; > 8 → 2 octets petit-boutistes.
    pub bit_depth: u8,
    /// Codec traversé, si connu.
    pub codec_hint: Option<CodecKind>,
}

impl FrameMeta {
    /// Métadonnées minimales d'un plan 8 bits compact ; tout le reste est inconnu (`None`).
    pub fn packed8(seq: u64, width: u32, height: u32, source_kind: SourceKind) -> FrameMeta {
        FrameMeta {
            seq,
            timestamp: None,
            clock_id: None,
            width,
            height,
            row_stride: width,
            pixel_stride: 1,
            rotation_deg: 0,
            mirror: false,
            crop: None,
            exposure_ns: None,
            readout_skew_ns: None,
            frame_duration_ns: None,
            iso: None,
            lens_position: None,
            source_kind,
            range: SampleRange::Unknown,
            bit_depth: 8,
            codec_hint: None,
        }
    }

    /// Octets par échantillon : 1 jusqu'à 8 bits, 2 de 9 à 16 bits.
    pub fn bytes_per_sample(&self) -> Option<u32> {
        match self.bit_depth {
            1..=8 => Some(1),
            9..=16 => Some(2),
            _ => None,
        }
    }

    /// Vérifie la cohérence interne et renvoie la longueur minimale du plan, en octets :
    /// `(height−1)·row_stride + (width−1)·pixel_stride + octets_par_échantillon`.
    pub fn required_len(&self) -> Result<usize, FrameError> {
        if self.width == 0 || self.height == 0 {
            return Err(FrameError::Geometry(GeometryError::ZeroDimension));
        }
        let bps = self
            .bytes_per_sample()
            .ok_or(FrameError::Geometry(GeometryError::BitDepth(
                self.bit_depth,
            )))?;
        if self.pixel_stride < bps {
            return Err(FrameError::Geometry(GeometryError::PixelStride {
                pixel_stride: self.pixel_stride,
                bytes_per_sample: bps,
            }));
        }
        if !matches!(self.rotation_deg, 0 | 90 | 180 | 270) {
            return Err(FrameError::Geometry(GeometryError::Rotation(
                self.rotation_deg,
            )));
        }
        let w = u64::from(self.width);
        let h = u64::from(self.height);
        let line = (w - 1)
            .checked_mul(u64::from(self.pixel_stride))
            .and_then(|v| v.checked_add(u64::from(bps)))
            .ok_or(FrameError::Overflow)?;
        if u64::from(self.row_stride) < line && self.height > 1 {
            return Err(FrameError::Geometry(GeometryError::RowStride {
                row_stride: self.row_stride,
                min: line,
            }));
        }
        if let Some(c) = self.crop {
            let fits = c.w > 0
                && c.h > 0
                && u64::from(c.x) + u64::from(c.w) <= w
                && u64::from(c.y) + u64::from(c.h) <= h;
            if !fits {
                return Err(FrameError::Geometry(GeometryError::Crop));
            }
        }
        let total = (h - 1)
            .checked_mul(u64::from(self.row_stride))
            .and_then(|v| v.checked_add(line))
            .ok_or(FrameError::Overflow)?;
        usize::try_from(total).map_err(|_| FrameError::Overflow)
    }

    /// Horodatage en nanosecondes, `None` si inconnu.
    pub fn timestamp_ns(&self) -> Option<u64> {
        self.timestamp.map(|t| t.ns)
    }
}

/// Incohérence de géométrie d'un plan.
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum GeometryError {
    /// Largeur ou hauteur nulle.
    #[error("dimension nulle")]
    ZeroDimension,
    /// Profondeur hors 1..=16.
    #[error("profondeur de {0} bits non prise en charge")]
    BitDepth(u8),
    /// `pixel_stride` plus petit qu'un échantillon.
    #[error("pixel_stride {pixel_stride} < {bytes_per_sample} octet(s) par échantillon")]
    PixelStride {
        /// Valeur fournie.
        pixel_stride: u32,
        /// Taille d'un échantillon.
        bytes_per_sample: u32,
    },
    /// `row_stride` plus petit qu'une ligne utile.
    #[error("row_stride {row_stride} < ligne utile de {min} octets")]
    RowStride {
        /// Valeur fournie.
        row_stride: u32,
        /// Minimum requis.
        min: u64,
    },
    /// Rotation autre que 0/90/180/270.
    #[error("rotation de {0} degrés invalide")]
    Rotation(u16),
    /// Recadrage vide ou hors de l'image.
    #[error("recadrage hors de l'image")]
    Crop,
}

/// Erreurs d'acquisition.
#[derive(Debug, Error)]
pub enum FrameError {
    /// Géométrie incohérente.
    #[error("géométrie invalide : {0}")]
    Geometry(#[from] GeometryError),
    /// Plan plus court que ce qu'exigent dimensions et strides.
    #[error("plan de {actual} octets, {required} requis")]
    BufferTooSmall {
        /// Longueur minimale.
        required: usize,
        /// Longueur fournie.
        actual: usize,
    },
    /// Débordement arithmétique sur une taille.
    #[error("taille hors limites")]
    Overflow,
    /// `next_frame` avant `start`.
    #[error("source non démarrée")]
    NotStarted,
    /// Plus d'image disponible.
    #[error("fin de la séquence")]
    EndOfStream,
    /// Contrôle ou réglage non pris en charge par la source.
    #[error("non pris en charge : {0}")]
    Unsupported(String),
    /// Aucune image dans la source.
    #[error("aucune image trouvée")]
    NoFrames,
    /// Image de dimensions différentes des précédentes.
    #[error("image {width}x{height} incohérente avec la séquence {expected_w}x{expected_h}")]
    InconsistentSize {
        /// Largeur reçue.
        width: u32,
        /// Hauteur reçue.
        height: u32,
        /// Largeur attendue.
        expected_w: u32,
        /// Hauteur attendue.
        expected_h: u32,
    },
    /// Fichier illisible ou format refusé.
    #[error("décodage de {path} : {message}")]
    Decode {
        /// Fichier concerné.
        path: String,
        /// Cause.
        message: String,
    },
    /// Erreur d'entrée/sortie.
    #[error("E/S : {0}")]
    Io(#[from] std::io::Error),
}

/// Cadence rationnelle (images par seconde = `num / den`), exacte pour 30000/1001 etc.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct FrameRate {
    num: u32,
    den: u32,
}

impl FrameRate {
    /// `num / den` images par seconde ; `None` si l'un est nul.
    pub const fn new(num: u32, den: u32) -> Option<FrameRate> {
        if num == 0 || den == 0 {
            None
        } else {
            Some(FrameRate { num, den })
        }
    }

    /// Numérateur.
    pub const fn num(self) -> u32 {
        self.num
    }

    /// Dénominateur.
    pub const fn den(self) -> u32 {
        self.den
    }

    /// Instant de l'image `seq` (arrondi à la nanoseconde inférieure), `None` si débordement.
    pub fn timestamp_ns(self, seq: u64) -> Option<u64> {
        let t = u128::from(seq).checked_mul(1_000_000_000u128 * u128::from(self.den))?
            / u128::from(self.num);
        u64::try_from(t).ok()
    }
}

/// Taille d'image.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Size {
    /// Largeur.
    pub width: u32,
    /// Hauteur.
    pub height: u32,
}

/// Ce qu'une source sait réellement faire ; un contrôle absent est désactivé dans l'UI.
#[derive(Clone, Debug, PartialEq)]
pub struct Capabilities {
    /// Nature de la source.
    pub source_kind: SourceKind,
    /// Tailles proposées (vide = imposée par la source, connue au démarrage).
    pub sizes: Vec<Size>,
    /// Cadences proposées (vide = non réglable).
    pub frame_rates: Vec<FrameRate>,
    /// Plage d'exposition manuelle, `None` = pas de contrôle manuel.
    pub exposure_range_ns: Option<(u64, u64)>,
    /// Plage ISO manuelle, `None` = pas de contrôle manuel.
    pub iso_range: Option<(u32, u32)>,
    /// Mise au point manuelle possible.
    pub manual_focus: bool,
    /// La source fournit des horodatages mesurés.
    pub measured_timestamps: bool,
    /// La source rapporte l'exposition effective.
    pub reports_exposure: bool,
    /// La source rapporte le décalage de rolling shutter.
    pub reports_readout_skew: bool,
    /// Profondeur maximale de file (backpressure).
    pub max_queue_depth: u32,
}

/// Réglages demandés ; `None` = laisser la source décider.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct CaptureConfig {
    /// Taille demandée.
    pub size: Option<Size>,
    /// Cadence demandée.
    pub frame_rate: Option<FrameRate>,
    /// Exposition manuelle demandée.
    pub exposure_ns: Option<u64>,
    /// ISO manuel demandé.
    pub iso: Option<u32>,
    /// Mise au point manuelle demandée.
    pub focus: Option<f32>,
    /// Profondeur de file souhaitée (0 = défaut de la source).
    pub queue_depth: u32,
}

/// Réglages effectivement appliqués (relus, pas simplement recopiés de la demande).
#[derive(Clone, Debug, PartialEq)]
pub struct ActualConfig {
    /// Taille effective.
    pub size: Size,
    /// Cadence nominale, `None` si inconnue.
    pub frame_rate: Option<FrameRate>,
    /// Exposition effective, `None` si inconnue ou automatique non rapportée.
    pub exposure_ns: Option<u64>,
    /// ISO effectif.
    pub iso: Option<u32>,
    /// Profondeur de file effective.
    pub queue_depth: u32,
}

/// Source d'images de luminance.
pub trait FrameSource {
    /// Capacités réelles.
    fn capabilities(&self) -> Capabilities;
    /// Démarre (ou redémarre) l'acquisition ; refuse un réglage non pris en charge.
    fn start(&mut self, config: CaptureConfig) -> Result<ActualConfig, FrameError>;
    /// Image suivante ; le bail emprunte la source jusqu'à sa destruction.
    fn next_frame(&mut self) -> Result<FrameLease<'_>, FrameError>;
    /// Arrête l'acquisition et libère les ressources de capture.
    fn stop(&mut self);
}

/// Bail sur le plan de luminance d'une image : validé à la construction, libéré à la
/// destruction.
pub struct FrameLease<'a> {
    meta: FrameMeta,
    plane: &'a [u8],
    release: Option<Box<dyn FnOnce() + 'a>>,
}

impl std::fmt::Debug for FrameLease<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FrameLease")
            .field("meta", &self.meta)
            .field("plane_len", &self.plane.len())
            .finish()
    }
}

impl<'a> FrameLease<'a> {
    /// Bail sans rappel de libération ; échoue si métadonnées et plan sont incohérents.
    pub fn new(meta: FrameMeta, plane: &'a [u8]) -> Result<FrameLease<'a>, FrameError> {
        let required = meta.required_len()?;
        if plane.len() < required {
            return Err(FrameError::BufferTooSmall {
                required,
                actual: plane.len(),
            });
        }
        Ok(FrameLease {
            meta,
            plane,
            release: None,
        })
    }

    /// Bail avec rappel de libération (ex. `Image.close()`), exécuté exactement une fois :
    /// à la destruction du bail, ou immédiatement si la validation échoue.
    pub fn with_release(
        meta: FrameMeta,
        plane: &'a [u8],
        release: impl FnOnce() + 'a,
    ) -> Result<FrameLease<'a>, FrameError> {
        match Self::new(meta, plane) {
            Ok(mut lease) => {
                lease.release = Some(Box::new(release));
                Ok(lease)
            }
            Err(e) => {
                release();
                Err(e)
            }
        }
    }

    /// Métadonnées.
    pub fn meta(&self) -> &FrameMeta {
        &self.meta
    }

    /// Plan brut (avec strides) ; la tranche ne peut pas survivre au bail.
    pub fn plane(&self) -> &[u8] {
        self.plane
    }

    /// Échantillon en `(x, y)` (valeur sur `bit_depth` bits), `None` hors image.
    pub fn sample(&self, x: u32, y: u32) -> Option<u16> {
        if x >= self.meta.width || y >= self.meta.height {
            return None;
        }
        // Indices bornés par `required_len` validé à la construction.
        let off = u64::from(y)
            .checked_mul(u64::from(self.meta.row_stride))?
            .checked_add(u64::from(x).checked_mul(u64::from(self.meta.pixel_stride))?)?;
        let i = usize::try_from(off).ok()?;
        match self.meta.bytes_per_sample()? {
            1 => self.plane.get(i).map(|&v| u16::from(v)),
            _ => Some(u16::from_le_bytes([
                *self.plane.get(i)?,
                *self.plane.get(i + 1)?,
            ])),
        }
    }

    /// Copie en plan 8 bits compact `width × height` (les profondeurs > 8 bits sont ramenées
    /// à 8 bits par décalage ; < 8 bits sont étendues à 0..255).
    pub fn copy_luma8(&self, out: &mut Vec<u8>) -> Result<(), FrameError> {
        let n = usize::try_from(u64::from(self.meta.width) * u64::from(self.meta.height))
            .map_err(|_| FrameError::Overflow)?;
        out.clear();
        out.reserve(n);
        let depth = u32::from(self.meta.bit_depth);
        let max = (1u32 << depth) - 1;
        for y in 0..self.meta.height {
            for x in 0..self.meta.width {
                let v = u32::from(self.sample(x, y).ok_or(FrameError::Overflow)?);
                let v8 = if depth > 8 {
                    v >> (depth - 8)
                } else {
                    (v.min(max) * 255 + max / 2) / max
                };
                out.push(v8.min(255) as u8);
            }
        }
        Ok(())
    }

    /// Copie détenue de l'image (métadonnées + plan), indépendante de la source.
    pub fn to_owned_frame(&self) -> OwnedFrame {
        OwnedFrame {
            meta: self.meta.clone(),
            data: self.plane.to_vec(),
        }
    }
}

impl Drop for FrameLease<'_> {
    fn drop(&mut self) {
        if let Some(release) = self.release.take() {
            release();
        }
    }
}

/// Image détenue (copie), validée.
#[derive(Clone, Debug, PartialEq)]
pub struct OwnedFrame {
    meta: FrameMeta,
    data: Vec<u8>,
}

impl OwnedFrame {
    /// Image détenue ; échoue si `data` est incohérent avec `meta`.
    pub fn new(meta: FrameMeta, data: Vec<u8>) -> Result<OwnedFrame, FrameError> {
        FrameLease::new(meta.clone(), &data)?;
        Ok(OwnedFrame { meta, data })
    }

    /// Métadonnées.
    pub fn meta(&self) -> &FrameMeta {
        &self.meta
    }

    /// Plan.
    pub fn data(&self) -> &[u8] {
        &self.data
    }

    /// Bail sur cette image (sans rappel de libération).
    pub fn lease(&self) -> Result<FrameLease<'_>, FrameError> {
        FrameLease::new(self.meta.clone(), &self.data)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    #[test]
    fn strides_and_samples() {
        // 3 x 2, pixel_stride 2 (plan entrelacé), row_stride 8 (bourrage).
        let mut meta = FrameMeta::packed8(0, 3, 2, SourceKind::Synthetic);
        meta.pixel_stride = 2;
        meta.row_stride = 8;
        assert_eq!(meta.required_len().unwrap(), 8 + 5);
        let plane: Vec<u8> = (0..13).collect();
        let lease = FrameLease::new(meta.clone(), &plane).unwrap();
        assert_eq!(lease.sample(0, 0), Some(0));
        assert_eq!(lease.sample(2, 0), Some(4));
        assert_eq!(lease.sample(1, 1), Some(10));
        assert_eq!(lease.sample(3, 0), None);
        let mut out = Vec::new();
        lease.copy_luma8(&mut out).unwrap();
        assert_eq!(out, vec![0, 2, 4, 8, 10, 12]);
        // Plan trop court d'un octet.
        assert!(matches!(
            FrameLease::new(meta, &plane[..12]),
            Err(FrameError::BufferTooSmall {
                required: 13,
                actual: 12
            })
        ));
    }

    #[test]
    fn inconsistent_geometry_rejected() {
        let base = FrameMeta::packed8(0, 4, 4, SourceKind::Synthetic);
        let plane = vec![0u8; 64];
        let mut m = base.clone();
        m.width = 0;
        assert!(matches!(
            FrameLease::new(m, &plane),
            Err(FrameError::Geometry(GeometryError::ZeroDimension))
        ));
        let mut m = base.clone();
        m.row_stride = 3;
        assert!(matches!(
            FrameLease::new(m, &plane),
            Err(FrameError::Geometry(GeometryError::RowStride { .. }))
        ));
        let mut m = base.clone();
        m.pixel_stride = 0;
        assert!(matches!(
            FrameLease::new(m, &plane),
            Err(FrameError::Geometry(GeometryError::PixelStride { .. }))
        ));
        let mut m = base.clone();
        m.bit_depth = 10;
        m.pixel_stride = 1;
        assert!(matches!(
            FrameLease::new(m, &plane),
            Err(FrameError::Geometry(GeometryError::PixelStride { .. }))
        ));
        let mut m = base.clone();
        m.bit_depth = 0;
        assert!(matches!(
            FrameLease::new(m, &plane),
            Err(FrameError::Geometry(GeometryError::BitDepth(0)))
        ));
        let mut m = base.clone();
        m.rotation_deg = 45;
        assert!(matches!(
            FrameLease::new(m, &plane),
            Err(FrameError::Geometry(GeometryError::Rotation(45)))
        ));
        let mut m = base.clone();
        m.crop = Some(CropRect {
            x: 2,
            y: 0,
            w: 3,
            h: 1,
        });
        assert!(matches!(
            FrameLease::new(m, &plane),
            Err(FrameError::Geometry(GeometryError::Crop))
        ));
        // Débordement : dimensions et strides maximaux.
        let mut m = base.clone();
        m.width = u32::MAX;
        m.height = u32::MAX;
        m.pixel_stride = u32::MAX;
        m.row_stride = u32::MAX;
        assert!(FrameLease::new(m, &plane).is_err());
        let mut m = base;
        m.height = u32::MAX;
        assert!(matches!(
            FrameLease::new(m, &plane),
            Err(FrameError::BufferTooSmall { .. }) | Err(FrameError::Overflow)
        ));
    }

    #[test]
    fn sixteen_bit_little_endian() {
        let mut meta = FrameMeta::packed8(0, 2, 1, SourceKind::Synthetic);
        meta.bit_depth = 10;
        meta.pixel_stride = 2;
        meta.row_stride = 4;
        let plane = [0xff, 0x03, 0x00, 0x02];
        let lease = FrameLease::new(meta, &plane).unwrap();
        assert_eq!(lease.sample(0, 0), Some(1023));
        assert_eq!(lease.sample(1, 0), Some(512));
        let mut out = Vec::new();
        lease.copy_luma8(&mut out).unwrap();
        assert_eq!(out, vec![255, 128]);
    }

    #[test]
    fn release_runs_exactly_once() {
        let released = Cell::new(0);
        let plane = [1u8; 4];
        let meta = FrameMeta::packed8(0, 2, 2, SourceKind::Synthetic);
        {
            let lease =
                FrameLease::with_release(meta.clone(), &plane, || released.set(released.get() + 1))
                    .unwrap();
            assert_eq!(lease.sample(1, 1), Some(1));
            assert_eq!(released.get(), 0);
        }
        assert_eq!(released.get(), 1);
        // Échec de validation : le tampon est rendu immédiatement.
        let r = FrameLease::with_release(meta, &plane[..3], || released.set(released.get() + 1));
        assert!(r.is_err());
        assert_eq!(released.get(), 2);
    }

    #[test]
    fn missing_metadata_is_none() {
        let meta = FrameMeta::packed8(5, 2, 2, SourceKind::Synthetic);
        assert_eq!(meta.timestamp, None);
        assert_eq!(meta.timestamp_ns(), None);
        assert_eq!(meta.exposure_ns, None);
        assert_eq!(meta.readout_skew_ns, None);
        assert_eq!(meta.iso, None);
        assert_eq!(meta.lens_position, None);
        assert_eq!(meta.codec_hint, None);
        assert_eq!(meta.range, SampleRange::Unknown);
    }

    #[test]
    fn frame_rate_timestamps() {
        let r = FrameRate::new(30000, 1001).unwrap();
        assert_eq!(r.timestamp_ns(0), Some(0));
        assert_eq!(r.timestamp_ns(30000), Some(1_001_000_000_000));
        assert_eq!(
            FrameRate::new(60, 1).unwrap().timestamp_ns(3),
            Some(50_000_000)
        );
        assert_eq!(FrameRate::new(0, 1), None);
        assert_eq!(
            FrameRate::new(1, u32::MAX).unwrap().timestamp_ns(u64::MAX),
            None
        );
    }
}
