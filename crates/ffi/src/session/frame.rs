//! Entrée d'une image (plan Y) et codes de retour de `nativeProcessFrame`.

use vq_phy::demod::PacketObservation;
use vq_phy::frame::{CodecKind, FrameMeta, FrameTimestamp, SourceKind, TimestampOrigin};

/// Côté maximal accepté d'une image (au-delà : refus avant toute arithmétique de taille).
pub const MAX_DIMENSION: u32 = 16_384;

/// Paquets au plus par image P0 (18 tuiles × 4 voies).
pub const MAX_PACKETS_PER_FRAME: usize = 72;

/// Codes de retour négatifs de `nativeProcessFrame` (≥ 0 : nombre de paquets valides remis au
/// récepteur pour cette image).
pub mod codes {
    /// Handle inconnu ou détruit.
    pub const E_INVALID_HANDLE: i32 = -1;
    /// Dimensions, strides, rotation ou tampon (non direct, nul) invalides.
    pub const E_INVALID_ARGUMENT: i32 = -2;
    /// Tampon plus court que `(height−1)·rowStride + (width−1)·pixelStride + 1`.
    pub const E_BUFFER_TOO_SMALL: i32 = -3;
    /// Une autre image est en cours de démodulation : celle-ci est abandonnée (comptée).
    pub const E_BUSY: i32 = -4;
    /// Réception en pause : image ignorée sans démodulation (comptée).
    pub const E_PAUSED: i32 = -5;
    /// Session fermée.
    pub const E_CLOSED: i32 = -6;
    /// File d'ingestion pleine : image démodulée mais ses paquets abandonnés (comptés).
    pub const E_BACKLOG_FULL: i32 = -7;
    /// Erreur interne (panique rattrapée) : l'état du démodulateur a été réinitialisé.
    pub const E_INTERNAL: i32 = -8;
}

/// Métadonnées d'une image fournie par l'appelant. Une valeur inconnue est `None`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FrameInput {
    pub width: u32,
    pub height: u32,
    pub row_stride: u32,
    pub pixel_stride: u32,
    /// Rotation d'affichage (0, 90, 180, 270), `Image`/capteur → écran du téléphone.
    pub rotation_deg: u16,
    /// Horodatage capteur (`Image.getTimestamp()`), horloge monotone de la caméra.
    pub timestamp_ns: Option<u64>,
    pub exposure_ns: Option<u64>,
    pub iso: Option<u32>,
    pub frame_duration_ns: Option<u64>,
    pub readout_skew_ns: Option<u64>,
}

/// Refus d'une image.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FrameRejection {
    InvalidArgument(String),
    BufferTooSmall { required: usize, actual: usize },
}

impl FrameRejection {
    pub fn code(&self) -> i32 {
        match self {
            FrameRejection::InvalidArgument(_) => codes::E_INVALID_ARGUMENT,
            FrameRejection::BufferTooSmall { .. } => codes::E_BUFFER_TOO_SMALL,
        }
    }

    pub fn message(&self) -> String {
        match self {
            FrameRejection::InvalidArgument(m) => m.clone(),
            FrameRejection::BufferTooSmall { required, actual } => {
                format!("plan Y de {actual} octets, {required} requis")
            }
        }
    }
}

impl FrameInput {
    /// Valide la géométrie contre la longueur du tampon (arithmétique vérifiée) et construit les
    /// métadonnées du démodulateur. Aucune allocation sur le chemin nominal.
    pub fn to_meta(&self, seq: u64, buffer_len: usize) -> Result<FrameMeta, FrameRejection> {
        if self.width == 0 || self.height == 0 {
            return Err(FrameRejection::InvalidArgument("dimension nulle".into()));
        }
        if self.width > MAX_DIMENSION || self.height > MAX_DIMENSION {
            return Err(FrameRejection::InvalidArgument(format!(
                "image {}x{} au-delà de {MAX_DIMENSION} pixels de côté",
                self.width, self.height
            )));
        }
        if self.pixel_stride == 0 || self.row_stride == 0 {
            return Err(FrameRejection::InvalidArgument("stride nul".into()));
        }
        if !matches!(self.rotation_deg, 0 | 90 | 180 | 270) {
            return Err(FrameRejection::InvalidArgument(format!(
                "rotation de {} degrés invalide",
                self.rotation_deg
            )));
        }
        let meta = FrameMeta {
            seq,
            timestamp: self.timestamp_ns.map(|ns| FrameTimestamp {
                ns,
                origin: TimestampOrigin::SourceMonotonic,
            }),
            clock_id: None,
            width: self.width,
            height: self.height,
            row_stride: self.row_stride,
            pixel_stride: self.pixel_stride,
            rotation_deg: self.rotation_deg,
            mirror: false,
            crop: None,
            exposure_ns: self.exposure_ns,
            readout_skew_ns: self.readout_skew_ns,
            frame_duration_ns: self.frame_duration_ns,
            iso: self.iso,
            lens_position: None,
            source_kind: SourceKind::PhoneCamera,
            range: vq_phy::frame::SampleRange::Unknown,
            bit_depth: 8,
            codec_hint: Some(CodecKind::Raw),
        };
        let required = meta
            .required_len()
            .map_err(|e| FrameRejection::InvalidArgument(e.to_string()))?;
        if buffer_len < required {
            return Err(FrameRejection::BufferTooSmall {
                required,
                actual: buffer_len,
            });
        }
        Ok(meta)
    }
}

/// Paquets valides d'une image, transmis par valeur au thread de réception (taille fixe :
/// la file bornée préalloue ses cases, aucune allocation par image).
#[derive(Clone, Copy)]
pub(crate) struct Batch {
    pub len: u8,
    pub items: [Option<PacketObservation>; MAX_PACKETS_PER_FRAME],
}

impl Batch {
    pub fn empty() -> Batch {
        Batch {
            len: 0,
            items: [None; MAX_PACKETS_PER_FRAME],
        }
    }

    /// Copie au plus [`MAX_PACKETS_PER_FRAME`] observations ; retourne le nombre copié.
    pub fn fill(&mut self, obs: &[PacketObservation]) -> usize {
        let n = obs.len().min(MAX_PACKETS_PER_FRAME);
        for (slot, o) in self.items.iter_mut().zip(obs.iter().take(n)) {
            *slot = Some(*o);
        }
        for slot in self.items.iter_mut().skip(n) {
            *slot = None;
        }
        self.len = n as u8;
        n
    }

    pub fn iter(&self) -> impl Iterator<Item = &PacketObservation> {
        self.items.iter().take(usize::from(self.len)).flatten()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input(w: u32, h: u32, rs: u32, ps: u32) -> FrameInput {
        FrameInput {
            width: w,
            height: h,
            row_stride: rs,
            pixel_stride: ps,
            rotation_deg: 0,
            timestamp_ns: None,
            exposure_ns: None,
            iso: None,
            frame_duration_ns: None,
            readout_skew_ns: None,
        }
    }

    #[test]
    fn geometry_is_checked_against_buffer() {
        // Dernière ligne non complétée jusqu'au stride (cas réel du plan Y Camera2).
        let need = 9 * 128 + 100;
        assert!(input(100, 10, 128, 1).to_meta(0, need).is_ok());
        assert_eq!(
            input(100, 10, 128, 1).to_meta(0, need - 1).unwrap_err(),
            FrameRejection::BufferTooSmall {
                required: need,
                actual: need - 1
            }
        );
        assert!(matches!(
            input(100, 10, 99, 1).to_meta(0, 1 << 20),
            Err(FrameRejection::InvalidArgument(_))
        ));
        assert!(matches!(
            input(0, 10, 128, 1).to_meta(0, 1 << 20),
            Err(FrameRejection::InvalidArgument(_))
        ));
        assert!(matches!(
            input(16_385, 10, 20_000, 1).to_meta(0, usize::MAX),
            Err(FrameRejection::InvalidArgument(_))
        ));
        let mut r = input(100, 10, 128, 1);
        r.rotation_deg = 45;
        assert!(matches!(
            r.to_meta(0, 1 << 20),
            Err(FrameRejection::InvalidArgument(_))
        ));
        // pixel_stride 2 (plan entrelacé) : (w−1)·2 + 1 par ligne.
        assert!(input(100, 10, 200, 2).to_meta(0, 9 * 200 + 199).is_ok());
        // Strides maximaux : pas de débordement (u32 × u32 tient en u64).
        assert!(matches!(
            input(16_384, 16_384, u32::MAX, u32::MAX).to_meta(0, usize::MAX),
            Ok(_) | Err(_)
        ));
    }
}
