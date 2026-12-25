//! Capture par V4L2 (Linux), partie PORTABLE et sans code non sûr : structures du noyau, énumération
//! des caméras et des modes, négociation, file de tampons, images, pose, gain et mise au point avec
//! remise en état. Les appels du système passent par [`System`], [`Node`] et [`Buffers`] : le module
//! `linux` les fait vraiment, les essais les remplacent par un faux pilote. Compilé et essayé sur
//! tout système ; employé sous Linux seulement.
//!
//! JAMAIS ESSAYÉ SUR UNE VRAIE WEBCAM. Ce qui suit vient de l'en-tête `linux/videodev2.h`, de la
//! documentation du noyau et, pour les refus et le débranchement, de la lecture des sources du
//! pilote UVC ; une séance physique doit le confirmer (IND-I2-42).
//!
//! Choix :
//! * **Caméras.** `/dev/videoN` dans l'ordre des numéros, gardées si elles annoncent la capture vidéo
//!   simple plan et les tampons partagés. Une webcam UVC expose un second périphérique pour ses
//!   métadonnées : il est écarté. Les caméras commandées par un contrôleur de médias (capteurs MIPI
//!   de portables récents) ne sont pas gérées : elles demandent un traitement d'image à part.
//! * **Formats.** NV12, YUYV (publié `YUY2`, même disposition) et GREY, lus sans conversion ; MJPEG,
//!   décodé en luminance seule ([`crate::mjpeg`], IND-I2-43). Rang : la règle commune de
//!   [`crate::mode`], MJPEG en dernier. À taille et cadence égales, un format natif évite donc la perte
//!   de la compression et le temps de décodage.
//! * **Images illisibles.** Écartées et comptées ; [`MAX_BAD_IMAGES`] de suite arrêtent la capture.
//! * **Images.** Horodatage du pilote si son horloge est `CLOCK_MONOTONIC` ; pertes comptées par le
//!   numéro de séquence, sinon déduites des horodatages (image perdue avant que le pilote la
//!   numérote). Attente bornée à [`WAIT_MS`] : l'arrêt est vu même sans image.
//! * **Commandes** ([`Controls`]). Unités du pilote : pose en pas de 100 µs. L'état d'avant est gardé
//!   en entier (mode de pose exact et priorité à l'exposition compris) et remis tel quel. Le format
//!   et la cadence choisis ne sont pas remis : chaque application choisit les siens à l'ouverture.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use crate::args::{CameraSel, CaptureRequest, Ctl, TsChoice};
use crate::console::say;
use crate::controls::{read_all, CameraControls, ControlGuard, CtlRange, CtlState, CtlValue, Prop};
use crate::luma::{extract_plane, PixelFormat};
use crate::mjpeg::ToLuma;
use crate::mode::{choose_ranked, ModeRequest, NativeMode};
use crate::source::{FrameMeta, FrameSource, SourceDesc};

// ---------------------------------------------------------------------------------------------
// Erreurs du système

/// Numéro d'erreur du noyau.
pub type Errno = i32;

pub const EPERM: Errno = 1;
pub const ENOENT: Errno = 2;
pub const EINTR: Errno = 4;
pub const EIO: Errno = 5;
pub const ENXIO: Errno = 6;
pub const EAGAIN: Errno = 11;
pub const EACCES: Errno = 13;
pub const EBUSY: Errno = 16;
pub const ENODEV: Errno = 19;
pub const EINVAL: Errno = 22;
pub const ENOTTY: Errno = 25;
pub const ENOSPC: Errno = 28;
pub const ERANGE: Errno = 34;

/// Motif lisible d'une erreur.
fn why(e: Errno) -> String {
    let text = match e {
        EPERM | EACCES => "accès refusé",
        ENOENT => "périphérique absent",
        EIO => "erreur d'entrée-sortie",
        ENXIO | ENODEV => "caméra débranchée",
        EBUSY => "caméra occupée par une autre application",
        EINVAL => "refusé par le pilote",
        ENOTTY => "non pris en charge par le pilote",
        ENOSPC => "bande USB insuffisante",
        ERANGE => "valeur hors bornes",
        _ => return format!("erreur {e}"),
    };
    format!("{text} (erreur {e})")
}

fn gone(e: Errno) -> bool {
    matches!(e, ENODEV | ENXIO)
}

const UNPLUGGED: &str = "caméra débranchée pendant la réception";

// ---------------------------------------------------------------------------------------------
// Structures et numéros du noyau (`linux/videodev2.h`, système 64 bits)

/// `V4L2_BUF_TYPE_VIDEO_CAPTURE`.
pub const VIDEO_CAPTURE: u32 = 1;
/// `V4L2_MEMORY_MMAP`.
pub const MEMORY_MMAP: u32 = 1;

const CAP_VIDEO_CAPTURE: u32 = 0x0000_0001;
const CAP_STREAMING: u32 = 0x0400_0000;
const CAP_IO_MC: u32 = 0x2000_0000;
const CAP_DEVICE_CAPS: u32 = 0x8000_0000;
const CAP_TIMEPERFRAME: u32 = 0x1000;

const FIELD_ANY: u32 = 0;
const FIELD_NONE: u32 = 1;

const FRM_DISCRETE: u32 = 1;

const BUF_FLAG_ERROR: u32 = 0x0040;
const BUF_FLAG_TIMESTAMP_MASK: u32 = 0xe000;
const BUF_FLAG_TIMESTAMP_MONOTONIC: u32 = 0x2000;

const CTRL_TYPE_INTEGER: u32 = 1;
const CTRL_TYPE_BOOLEAN: u32 = 2;
const CTRL_TYPE_MENU: u32 = 3;
const CTRL_FLAG_DISABLED: u32 = 0x0001;
const CTRL_FLAG_READ_ONLY: u32 = 0x0004;

const CID_AUTOGAIN: u32 = 0x0098_0912;
const CID_GAIN: u32 = 0x0098_0913;
const CID_EXPOSURE_AUTO: u32 = 0x009a_0901;
const CID_EXPOSURE_ABSOLUTE: u32 = 0x009a_0902;
const CID_EXPOSURE_AUTO_PRIORITY: u32 = 0x009a_0903;
const CID_FOCUS_ABSOLUTE: u32 = 0x009a_090a;
const CID_FOCUS_AUTO: u32 = 0x009a_090c;

/// Modes de `V4L2_CID_EXPOSURE_AUTO`.
const EXPOSURE_AUTO: i32 = 0;
const EXPOSURE_MANUAL: i32 = 1;
const EXPOSURE_SHUTTER_PRIORITY: i32 = 2;
const EXPOSURE_APERTURE_PRIORITY: i32 = 3;

const fn fourcc(c: &[u8; 4]) -> u32 {
    u32::from_le_bytes(*c)
}

const YUYV: u32 = fourcc(b"YUYV");
const NV12: u32 = fourcc(b"NV12");
const GREY: u32 = fourcc(b"GREY");
const MJPEG: u32 = fourcc(b"MJPG");

/// `struct v4l2_capability`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct Capability {
    pub driver: [u8; 16],
    pub card: [u8; 32],
    pub bus_info: [u8; 32],
    pub version: u32,
    pub capabilities: u32,
    pub device_caps: u32,
    pub reserved: [u32; 3],
}

/// `struct v4l2_fmtdesc`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct FmtDesc {
    pub index: u32,
    pub kind: u32,
    pub flags: u32,
    pub description: [u8; 32],
    pub pixelformat: u32,
    pub mbus_code: u32,
    pub reserved: [u32; 3],
}

/// `struct v4l2_frmsizeenum` ; `size` : largeur et hauteur (taille fixe), sinon min, max, pas des
/// largeurs puis des hauteurs.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct FrameSizes {
    pub index: u32,
    pub pixel_format: u32,
    pub kind: u32,
    pub size: [u32; 6],
    pub reserved: [u32; 2],
}

/// `struct v4l2_frmivalenum` ; `interval` : une durée en secondes (numérateur, dénominateur), sinon
/// la plus courte, la plus longue et le pas.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct FrameIntervals {
    pub index: u32,
    pub pixel_format: u32,
    pub width: u32,
    pub height: u32,
    pub kind: u32,
    pub interval: [u32; 6],
    pub reserved: [u32; 2],
}

/// `struct v4l2_pix_format`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct PixFormat {
    pub width: u32,
    pub height: u32,
    pub pixelformat: u32,
    pub field: u32,
    pub bytesperline: u32,
    pub sizeimage: u32,
    pub colorspace: u32,
    pub private: u32,
    pub flags: u32,
    pub ycbcr_enc: u32,
    pub quantization: u32,
    pub xfer_func: u32,
}

/// `struct v4l2_format`, membre `pix` de l'union (200 octets, alignée sur 8).
#[repr(C, align(8))]
#[derive(Clone, Copy, Debug)]
pub struct Format {
    pub kind: u32,
    pad: u32,
    pub pix: PixFormat,
    rest: [u32; 38],
}

impl Default for Format {
    fn default() -> Format {
        Format {
            kind: VIDEO_CAPTURE,
            pad: 0,
            pix: PixFormat::default(),
            rest: [0; 38],
        }
    }
}

/// `struct v4l2_streamparm`, membre `capture` de l'union (200 octets).
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct StreamParm {
    pub kind: u32,
    pub capability: u32,
    pub capture_mode: u32,
    /// Durée d'une image (s) : numérateur.
    pub numerator: u32,
    /// Dénominateur.
    pub denominator: u32,
    rest: [u32; 46],
}

impl Default for StreamParm {
    fn default() -> StreamParm {
        StreamParm {
            kind: VIDEO_CAPTURE,
            capability: 0,
            capture_mode: 0,
            numerator: 0,
            denominator: 0,
            rest: [0; 46],
        }
    }
}

/// `struct v4l2_requestbuffers`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct RequestBuffers {
    pub count: u32,
    pub kind: u32,
    pub memory: u32,
    pub capabilities: u32,
    pub flags: u8,
    pub reserved: [u8; 3],
}

/// `struct v4l2_buffer`, membre `offset` de l'union.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct Buffer {
    pub index: u32,
    pub kind: u32,
    pub bytesused: u32,
    pub flags: u32,
    pub field: u32,
    pad: u32,
    pub seconds: i64,
    pub microseconds: i64,
    pub timecode: [u32; 4],
    pub sequence: u32,
    pub memory: u32,
    /// Position du tampon à donner à la projection en mémoire.
    pub offset: u32,
    offset_pad: u32,
    pub length: u32,
    pub reserved: [u32; 2],
    end_pad: u32,
}

impl Buffer {
    fn at(index: u32) -> Buffer {
        Buffer {
            index,
            kind: VIDEO_CAPTURE,
            memory: MEMORY_MMAP,
            ..Buffer::default()
        }
    }
}

/// `struct v4l2_control`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct Control {
    pub id: u32,
    pub value: i32,
}

/// `struct v4l2_queryctrl`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct QueryCtrl {
    pub id: u32,
    pub kind: u32,
    pub name: [u8; 32],
    pub minimum: i32,
    pub maximum: i32,
    pub step: i32,
    pub default_value: i32,
    pub flags: u32,
    pub reserved: [u32; 2],
}

/// `struct v4l2_querymenu`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct QueryMenu {
    pub id: u32,
    pub index: u32,
    pub name: [u8; 32],
    pub reserved: u32,
}

/// Numéro d'appel, sens et taille compris (codage commun à x86, ARM et RISC-V ; le module `linux`
/// refuse de se construire si celui de sa cible diffère).
const fn number<T>(direction: u32, rank: u32) -> u32 {
    (direction << 30) | ((std::mem::size_of::<T>() as u32) << 16) | ((b'V' as u32) << 8) | rank
}
const WRITE: u32 = 1;
const READ: u32 = 2;
const BOTH: u32 = 3;

pub const QUERYCAP: u32 = number::<Capability>(READ, 0);
pub const ENUM_FMT: u32 = number::<FmtDesc>(BOTH, 2);
pub const G_FMT: u32 = number::<Format>(BOTH, 4);
pub const S_FMT: u32 = number::<Format>(BOTH, 5);
pub const REQBUFS: u32 = number::<RequestBuffers>(BOTH, 8);
pub const QUERYBUF: u32 = number::<Buffer>(BOTH, 9);
pub const QBUF: u32 = number::<Buffer>(BOTH, 15);
pub const DQBUF: u32 = number::<Buffer>(BOTH, 17);
pub const STREAMON: u32 = number::<i32>(WRITE, 18);
pub const STREAMOFF: u32 = number::<i32>(WRITE, 19);
pub const G_PARM: u32 = number::<StreamParm>(BOTH, 21);
pub const S_PARM: u32 = number::<StreamParm>(BOTH, 22);
pub const G_CTRL: u32 = number::<Control>(BOTH, 27);
pub const S_CTRL: u32 = number::<Control>(BOTH, 28);
pub const QUERYCTRL: u32 = number::<QueryCtrl>(BOTH, 36);
pub const QUERYMENU: u32 = number::<QueryMenu>(BOTH, 37);
pub const ENUM_FRAMESIZES: u32 = number::<FrameSizes>(BOTH, 74);
pub const ENUM_FRAMEINTERVALS: u32 = number::<FrameIntervals>(BOTH, 75);

/// Appel sur un périphérique ouvert : chaque numéro va avec sa structure, sans mélange possible. La
/// mise en file et le retrait d'un tampon n'y sont pas ([`Buffers`]).
#[derive(Debug)]
pub enum Call<'a> {
    QueryCap(&'a mut Capability),
    EnumFormat(&'a mut FmtDesc),
    GetFormat(&'a mut Format),
    SetFormat(&'a mut Format),
    EnumSizes(&'a mut FrameSizes),
    EnumIntervals(&'a mut FrameIntervals),
    GetParm(&'a mut StreamParm),
    SetParm(&'a mut StreamParm),
    RequestBuffers(&'a mut RequestBuffers),
    QueryBuffer(&'a mut Buffer),
    StreamOn,
    StreamOff,
    QueryCtrl(&'a mut QueryCtrl),
    QueryMenu(&'a mut QueryMenu),
    GetCtrl(&'a mut Control),
    SetCtrl(&'a mut Control),
}

impl Call<'_> {
    /// Numéro de l'appel pour le noyau.
    pub fn number(&self) -> u32 {
        match self {
            Call::QueryCap(_) => QUERYCAP,
            Call::EnumFormat(_) => ENUM_FMT,
            Call::GetFormat(_) => G_FMT,
            Call::SetFormat(_) => S_FMT,
            Call::EnumSizes(_) => ENUM_FRAMESIZES,
            Call::EnumIntervals(_) => ENUM_FRAMEINTERVALS,
            Call::GetParm(_) => G_PARM,
            Call::SetParm(_) => S_PARM,
            Call::RequestBuffers(_) => REQBUFS,
            Call::QueryBuffer(_) => QUERYBUF,
            Call::StreamOn => STREAMON,
            Call::StreamOff => STREAMOFF,
            Call::QueryCtrl(_) => QUERYCTRL,
            Call::QueryMenu(_) => QUERYMENU,
            Call::GetCtrl(_) => G_CTRL,
            Call::SetCtrl(_) => S_CTRL,
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Appels du système, injectés

/// Accès aux périphériques vidéo du système.
pub trait System {
    type Node: Node;
    /// Numéros des `/dev/videoN` présents, dans un ordre quelconque.
    fn numbers(&self) -> Result<Vec<u32>, Errno>;
    /// Ouvre `/dev/video{number}`, sans attente dans les appels suivants.
    fn open(&self, number: u32) -> Result<Self::Node, Errno>;
    /// Décodage de la luminance d'une image MJPEG.
    fn jpeg(&self) -> ToLuma;
}

/// Ce que rend l'attente d'une image.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Ready {
    /// Un tampon rempli attend.
    pub image: bool,
    /// Le pilote signale une erreur.
    pub error: bool,
    /// Le périphérique n'existe plus.
    pub gone: bool,
}

/// Périphérique ouvert, fermé à sa destruction.
pub trait Node: Sized {
    type Buffers: Buffers;
    fn call(&self, call: Call<'_>) -> Result<(), Errno>;
    /// Attend un tampon rempli, au plus `ms` millisecondes.
    fn wait(&self, ms: i32) -> Result<Ready, Errno>;
    /// Instant courant de `CLOCK_MONOTONIC` (ns), l'horloge des horodatages du pilote.
    fn now_ns(&self) -> Option<i64>;
    /// File de tampons vide.
    fn buffers(self: &Rc<Self>) -> Self::Buffers;
}

/// Tampons partagés avec le pilote. Un tampon mis en file appartient au pilote : son contenu n'est
/// pas lisible avant son retrait.
pub trait Buffers {
    /// Projette le tampon suivant en mémoire.
    fn map(&mut self, length: u32, offset: u32) -> Result<(), Errno>;
    fn queue(&mut self, b: &mut Buffer) -> Result<(), Errno>;
    fn dequeue(&mut self, b: &mut Buffer) -> Result<(), Errno>;
    /// Contenu d'un tampon retiré ; `None` s'il est en file ou inconnu.
    fn bytes(&self, index: u32) -> Option<&[u8]>;
}

// ---------------------------------------------------------------------------------------------
// Caméras

struct Camera<N> {
    name: String,
    node: N,
}

struct Scan<N> {
    cameras: Vec<Camera<N>>,
    /// Périphériques que ce compte n'a pas le droit d'ouvrir.
    refused: usize,
    /// Périphériques d'un contrôleur de médias, non gérés.
    media: usize,
}

impl<N> Scan<N> {
    fn names(&self) -> Vec<String> {
        self.cameras.iter().map(|c| c.name.clone()).collect()
    }

    /// Pourquoi une caméra présente peut manquer à la liste.
    fn missing(&self) -> Option<String> {
        let mut v = Vec::new();
        if self.refused > 0 {
            v.push(format!(
                "accès refusé à {} périphérique(s) vidéo (sur la plupart des systèmes, l'accès est \
                 donné à la session ouverte à l'écran ou au groupe « video »)",
                self.refused
            ));
        }
        if self.media > 0 {
            v.push(format!(
                "{} périphérique(s) vidéo d'un contrôleur de médias, non gérés (caméra intégrée de \
                 type MIPI) ; essayer une webcam USB",
                self.media
            ));
        }
        (!v.is_empty()).then(|| v.join(" ; "))
    }

    fn none(&self) -> String {
        match self.missing() {
            Some(m) => format!("aucune caméra vue ; {m}"),
            None => "aucune caméra vue".into(),
        }
    }

    fn pick(mut self, sel: &CameraSel) -> Result<(usize, Camera<N>), String> {
        if self.cameras.is_empty() {
            return Err(self.none());
        }
        let rank = sel.pick(&self.names())?;
        Ok((rank, self.cameras.swap_remove(rank)))
    }
}

/// Texte d'un champ du noyau (jusqu'au premier octet nul), sans caractère de commande.
fn text(raw: &[u8]) -> String {
    let end = raw.iter().position(|b| *b == 0).unwrap_or(raw.len());
    let s: String = String::from_utf8_lossy(&raw[..end])
        .chars()
        .filter(|c| !c.is_control())
        .collect();
    s.trim().to_string()
}

/// Ouvre chaque périphérique le temps de lire son nom et ce qu'il sait faire. Ouvrir n'est pas
/// filmer : aucun flux n'est démarré.
fn scan<S: System>(system: &S) -> Result<Scan<S::Node>, String> {
    let mut numbers = system
        .numbers()
        .map_err(|e| format!("liste des périphériques vidéo : {}", why(e)))?;
    numbers.sort_unstable();
    numbers.dedup();
    let mut out = Scan {
        cameras: Vec::new(),
        refused: 0,
        media: 0,
    };
    for n in numbers {
        let node = match system.open(n) {
            Ok(node) => node,
            Err(EACCES | EPERM) => {
                out.refused += 1;
                continue;
            }
            // Retiré entre-temps, ou périphérique hors service : pas une caméra utilisable.
            Err(_) => continue,
        };
        let mut c = Capability::default();
        if node.call(Call::QueryCap(&mut c)).is_err() {
            continue;
        }
        let caps = if c.capabilities & CAP_DEVICE_CAPS != 0 {
            c.device_caps
        } else {
            c.capabilities
        };
        if caps & CAP_VIDEO_CAPTURE == 0 || caps & CAP_STREAMING == 0 {
            continue;
        }
        if caps & CAP_IO_MC != 0 {
            out.media += 1;
            continue;
        }
        // Le chemin sur le bus (`bus_info`) n'est jamais publié.
        let name = Some(text(&c.card)).filter(|s| !s.is_empty());
        out.cameras.push(Camera {
            name: name.unwrap_or_else(|| "(sans nom)".into()),
            node,
        });
    }
    Ok(out)
}

/// Noms des caméras, dans l'ordre du choix par rang. Liste vide sans erreur s'il n'y en a pas ;
/// erreur si des périphériques sont là mais tous interdits ou non gérés.
pub fn names<S: System>(system: &S) -> Result<Vec<String>, String> {
    let s = scan(system)?;
    match s.missing() {
        Some(_) if s.cameras.is_empty() => Err(s.none()),
        _ => Ok(s.names()),
    }
}

/// Modes annoncés par la caméra `sel`, MJPEG et formats inconnus compris.
pub fn modes<S: System>(system: &S, sel: &CameraSel) -> Result<Vec<NativeMode>, String> {
    let (_, c) = scan(system)?.pick(sel)?;
    announced(&c.node)
}

/// Relevé des caméras, de leurs modes et de leurs commandes (texte imprimé au fil, puis JSON).
pub fn list<S: System>(system: &S, only: Option<&CameraSel>) -> Result<serde_json::Value, String> {
    let s = scan(system)?;
    if s.cameras.is_empty() {
        say!("{}", s.none());
    } else if let Some(m) = s.missing() {
        say!("{m}");
    }
    let keep = only.map(|o| o.pick(&s.names())).transpose()?;
    let mut all = Vec::new();
    for (i, c) in s.cameras.into_iter().enumerate() {
        say!("[{i}] {}", c.name);
        let mut j = serde_json::json!({"rang": i, "nom": c.name});
        if keep.is_some_and(|k| k != i) {
            say!("    non lue (--camera)");
            all.push(j);
            continue;
        }
        match announced(&c.node) {
            Ok(modes) => {
                for m in &modes {
                    let note = if readable(m) { "" } else { "  (non admis)" };
                    say!("    type {:>3} : {}{note}", m.index, m.label());
                }
                j["types"] = modes
                    .iter()
                    .map(|m| serde_json::json!({"rang": m.index, "type": m.label()}))
                    .collect();
            }
            Err(e) => {
                say!("    {e}");
                j["erreur"] = e.into();
            }
        }
        let read = read_all(&Controls::new(Rc::new(c.node)));
        say!("    commandes : {read}");
        j["commandes"] = read;
        all.push(j);
    }
    Ok(serde_json::Value::Array(all))
}

// ---------------------------------------------------------------------------------------------
// Modes

/// Nom publié d'un format : le vocabulaire commun aux systèmes (`YUY2` pour YUYV), sinon ses quatre
/// caractères.
fn format_name(pixelformat: u32) -> String {
    if pixelformat == YUYV {
        return "YUY2".into();
    }
    let s: String = pixelformat
        .to_le_bytes()
        .iter()
        .map(|b| match b {
            0x20..=0x7e => char::from(*b),
            _ => '?',
        })
        .collect();
    s.trim().to_string()
}

/// Ce que contient un tampon.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Layout {
    /// Luminance lue directement.
    Plain(PixelFormat),
    /// Une image JPEG, à décoder.
    Mjpeg,
}

/// Format du noyau et contenu des tampons d'un mode lisible.
fn layout(subtype: &str) -> Option<(u32, Layout)> {
    match subtype {
        "NV12" => Some((NV12, Layout::Plain(PixelFormat::Nv12))),
        "YUY2" => Some((YUYV, Layout::Plain(PixelFormat::Yuy2))),
        "GREY" => Some((GREY, Layout::Plain(PixelFormat::Grey))),
        "MJPG" => Some((MJPEG, Layout::Mjpeg)),
        _ => None,
    }
}

/// Rang de préférence d'un mode : ceux dont la luminance se lit directement, puis le MJPEG.
fn rank(m: &NativeMode) -> Option<u8> {
    match m.subtype.as_str() {
        "NV12" => Some(0),
        "YUY2" => Some(1),
        "GREY" => Some(2),
        "MJPG" => Some(3),
        _ => None,
    }
}

/// Vrai si la capture sait lire ce mode.
pub fn readable(m: &NativeMode) -> bool {
    rank(m).is_some()
}

/// Bornes des énumérations : un pilote qui ne dirait jamais « fini » n'arrête pas l'application.
const MAX_FORMATS: u32 = 64;
const MAX_SIZES: u32 = 256;
const MAX_INTERVALS: u32 = 64;

/// Tailles proposées quand le pilote annonce une plage.
const USUAL_SIZES: [(u32, u32); 4] = [(1920, 1080), (1280, 720), (640, 480), (640, 360)];

/// `Ok(false)` : fin de l'énumération.
fn next(r: Result<(), Errno>, what: &str) -> Result<bool, String> {
    match r {
        Ok(()) => Ok(true),
        Err(EINVAL | ENOTTY) => Ok(false),
        Err(e) => Err(format!("{what} : {}", why(e))),
    }
}

/// Modes annoncés, dans l'ordre du pilote.
fn announced<N: Node>(node: &N) -> Result<Vec<NativeMode>, String> {
    let mut out: Vec<NativeMode> = Vec::new();
    for index in 0..MAX_FORMATS {
        let mut f = FmtDesc {
            index,
            kind: VIDEO_CAPTURE,
            ..FmtDesc::default()
        };
        if !next(node.call(Call::EnumFormat(&mut f)), "formats annoncés")? {
            break;
        }
        for (width, height) in sizes(node, f.pixelformat)? {
            for (fps_num, fps_den) in rates(node, f.pixelformat, width, height)? {
                out.push(NativeMode {
                    index: out.len() as u32,
                    subtype: format_name(f.pixelformat),
                    width,
                    height,
                    fps_num,
                    fps_den,
                });
            }
        }
    }
    Ok(out)
}

fn sizes<N: Node>(node: &N, pixel_format: u32) -> Result<Vec<(u32, u32)>, String> {
    let mut out = Vec::new();
    for index in 0..MAX_SIZES {
        let mut s = FrameSizes {
            index,
            pixel_format,
            ..FrameSizes::default()
        };
        if !next(node.call(Call::EnumSizes(&mut s)), "tailles annoncées")? {
            break;
        }
        if s.kind == FRM_DISCRETE {
            out.push((s.size[0], s.size[1]));
            continue;
        }
        let [min_w, max_w, step_w, min_h, max_h, step_h] = s.size;
        let fits = |v: u32, min: u32, max: u32, step: u32| {
            (min..=max).contains(&v) && (v - min) % step.max(1) == 0
        };
        out.extend(
            USUAL_SIZES
                .into_iter()
                .chain([(max_w, max_h)])
                .filter(|&(w, h)| fits(w, min_w, max_w, step_w) && fits(h, min_h, max_h, step_h)),
        );
        break;
    }
    if out.is_empty() {
        // Pilote qui n'énumère pas ses tailles : celle en place, si elle est de ce format.
        let mut f = Format::default();
        if node.call(Call::GetFormat(&mut f)).is_ok() && f.pix.pixelformat == pixel_format {
            out.push((f.pix.width, f.pix.height));
        }
    }
    out.retain(|&(w, h)| (2..=16_384).contains(&w) && (2..=16_384).contains(&h));
    let mut unique = Vec::new();
    for s in out {
        if !unique.contains(&s) {
            unique.push(s);
        }
    }
    Ok(unique)
}

/// Cadences (images par seconde : numérateur, dénominateur) d'une taille ; `(0, 1)` : inconnue.
fn rates<N: Node>(
    node: &N,
    pixel_format: u32,
    width: u32,
    height: u32,
) -> Result<Vec<(u32, u32)>, String> {
    let mut out = Vec::new();
    for index in 0..MAX_INTERVALS {
        let mut i = FrameIntervals {
            index,
            pixel_format,
            width,
            height,
            ..FrameIntervals::default()
        };
        if !next(node.call(Call::EnumIntervals(&mut i)), "cadences annoncées")? {
            break;
        }
        // Une durée d'image (secondes) est l'inverse d'une cadence.
        let fastest = (i.interval[1], i.interval[0]);
        if i.kind == FRM_DISCRETE {
            out.push(fastest);
            continue;
        }
        let seconds = |k: usize| f64::from(i.interval[k]) / f64::from(i.interval[k + 1].max(1));
        let (shortest, longest) = (seconds(0), seconds(2));
        if (shortest..=longest).contains(&(1.0 / 30.0)) {
            out.push((30, 1));
        }
        if !out.contains(&fastest) {
            out.push(fastest);
        }
        break;
    }
    out.retain(|&(n, d)| n > 0 && d > 0);
    if out.is_empty() {
        out.push((0, 1));
    }
    Ok(out)
}

/// Image telle que le pilote la livrera.
#[derive(Debug, Clone, Copy)]
struct Negotiated {
    layout: Layout,
    width: u32,
    height: u32,
    /// Pas de ligne ; sans objet (0) en MJPEG.
    stride: u32,
}

/// Pose le format choisi ; refuse ce que le pilote aurait mis à la place.
fn set_format<N: Node>(node: &N, mode: &NativeMode) -> Result<Negotiated, String> {
    let (pixelformat, layout) =
        layout(&mode.subtype).ok_or_else(|| format!("{} : format non lisible", mode.label()))?;
    let mut f = Format::default();
    f.pix.width = mode.width;
    f.pix.height = mode.height;
    f.pix.pixelformat = pixelformat;
    f.pix.field = FIELD_NONE;
    node.call(Call::SetFormat(&mut f))
        .map_err(|e| format!("format {} : {}", mode.label(), why(e)))?;
    let p = f.pix;
    if (p.width, p.height, p.pixelformat) != (mode.width, mode.height, pixelformat) {
        return Err(format!(
            "format {} annoncé, mais le pilote donne {} {}x{}",
            mode.label(),
            format_name(p.pixelformat),
            p.width,
            p.height
        ));
    }
    if !matches!(p.field, FIELD_NONE | FIELD_ANY) {
        return Err(format!(
            "format {} : images entrelacées, non gérées",
            mode.label()
        ));
    }
    let stride = match layout {
        // Le pilote peut y mettre n'importe quoi : une image compressée n'a pas de rangées.
        Layout::Mjpeg => 0,
        Layout::Plain(format) => {
            let row = format.row_bytes(p.width as usize) as u32;
            let stride = if p.bytesperline == 0 {
                row
            } else {
                p.bytesperline
            };
            if stride < row {
                return Err(format!(
                    "format {} : pas de ligne {stride} sous les {row} octets d'une rangée",
                    mode.label()
                ));
            }
            stride
        }
    };
    Ok(Negotiated {
        layout,
        width: p.width,
        height: p.height,
        stride,
    })
}

/// Demande la cadence du mode ; rend celle que le pilote dit appliquer et un compte rendu. Un refus
/// n'arrête rien : la cadence réelle est mesurée sur les images.
fn set_rate<N: Node>(node: &N, mode: &NativeMode) -> (Option<f64>, String) {
    let announced = Some(mode.fps()).filter(|f| *f > 0.0);
    let mut p = StreamParm::default();
    if let Err(e) = node.call(Call::GetParm(&mut p)) {
        return (announced, format!("non réglable : {}", why(e)));
    }
    if p.capability & CAP_TIMEPERFRAME == 0 || announced.is_none() {
        return (announced, "laissée telle que le pilote la donne".into());
    }
    (p.numerator, p.denominator) = (mode.fps_den, mode.fps_num);
    if let Err(e) = node.call(Call::SetParm(&mut p)) {
        return (announced, format!("refusée : {}", why(e)));
    }
    if p.numerator == 0 || p.denominator == 0 {
        return (announced, "acceptée, non relue".into());
    }
    let got = f64::from(p.denominator) / f64::from(p.numerator);
    (Some(got), format!("acceptée, {got:.2} i/s relus"))
}

// ---------------------------------------------------------------------------------------------
// Commandes

/// Identifiants d'une commande : valeur, mode automatique ou manuel, priorité à l'exposition.
struct Ids {
    value: u32,
    mode: u32,
    priority: Option<u32>,
}

fn ids(p: Prop) -> Ids {
    let (value, mode, priority) = match p {
        Prop::Exposure => (
            CID_EXPOSURE_ABSOLUTE,
            CID_EXPOSURE_AUTO,
            Some(CID_EXPOSURE_AUTO_PRIORITY),
        ),
        Prop::Focus => (CID_FOCUS_ABSOLUTE, CID_FOCUS_AUTO, None),
        Prop::Gain => (CID_GAIN, CID_AUTOGAIN, None),
    };
    Ids {
        value,
        mode,
        priority,
    }
}

/// Ce qu'une commande de mode admet.
#[derive(Debug, Clone, Copy)]
struct Modes {
    manual: Option<i32>,
    auto: Option<i32>,
}

/// État complet d'une commande avant sa première modification, dans les valeurs du pilote.
#[derive(Debug, Clone, Copy)]
struct Before {
    value: Option<i32>,
    mode: Option<i32>,
    priority: Option<i32>,
    /// La valeur a été écrite.
    value_written: bool,
}

/// Commandes de la caméra. L'état d'avant est gardé ici en entier : [`CtlValue`] ne dit que
/// « automatique » ou « manuel », alors que la pose a quatre modes et une priorité.
pub struct Controls<N: Node> {
    node: Rc<N>,
    before: RefCell<HashMap<Prop, Before>>,
}

impl<N: Node> Controls<N> {
    pub fn new(node: Rc<N>) -> Controls<N> {
        Controls {
            node,
            before: RefCell::new(HashMap::new()),
        }
    }

    /// Description d'une commande ; `None` : absente ou hors service.
    fn query(&self, id: u32) -> Result<Option<QueryCtrl>, Errno> {
        let mut q = QueryCtrl {
            id,
            ..QueryCtrl::default()
        };
        match self.node.call(Call::QueryCtrl(&mut q)) {
            Ok(()) => Ok((q.flags & CTRL_FLAG_DISABLED == 0).then_some(q)),
            Err(EINVAL | ENOTTY) => Ok(None),
            Err(e) => Err(e),
        }
    }

    fn get(&self, id: u32) -> Option<i32> {
        let mut c = Control { id, value: 0 };
        self.node.call(Call::GetCtrl(&mut c)).ok()?;
        Some(c.value)
    }

    fn put(&self, id: u32, value: i32, what: &str) -> Result<(), String> {
        let mut c = Control { id, value };
        self.node
            .call(Call::SetCtrl(&mut c))
            .map_err(|e| format!("{what} {value} : {}", why(e)))
    }

    /// Modes admis par la commande de mode `q`.
    fn admitted(&self, p: Prop, q: &QueryCtrl) -> Modes {
        if q.flags & CTRL_FLAG_READ_ONLY != 0 {
            return Modes {
                manual: None,
                auto: None,
            };
        }
        let admits = |v: i32| {
            (q.minimum..=q.maximum).contains(&v)
                && match q.kind {
                    CTRL_TYPE_BOOLEAN => true,
                    CTRL_TYPE_MENU => {
                        let mut m = QueryMenu {
                            id: q.id,
                            index: v as u32,
                            ..QueryMenu::default()
                        };
                        self.node.call(Call::QueryMenu(&mut m)).is_ok()
                    }
                    _ => false,
                }
        };
        let first = |v: &[i32]| v.iter().copied().find(|v| admits(*v));
        if p == Prop::Exposure {
            // Le mode d'usine d'abord, s'il est automatique.
            let usual = q.default_value;
            let auto = if is_auto(p, usual) {
                first(&[usual, EXPOSURE_APERTURE_PRIORITY, EXPOSURE_AUTO])
            } else {
                first(&[EXPOSURE_APERTURE_PRIORITY, EXPOSURE_AUTO])
            };
            Modes {
                manual: first(&[EXPOSURE_MANUAL, EXPOSURE_SHUTTER_PRIORITY]),
                auto,
            }
        } else {
            Modes {
                manual: first(&[0]),
                auto: first(&[1]),
            }
        }
    }

    /// Note l'état d'avant de `p`, une seule fois.
    fn remember(&self, p: Prop) {
        let i = ids(p);
        self.before.borrow_mut().entry(p).or_insert_with(|| Before {
            value: self.get(i.value),
            mode: self.get(i.mode),
            priority: i.priority.and_then(|id| self.get(id)),
            value_written: false,
        });
    }

    fn write(&self, p: Prop, v: CtlValue) -> Result<(), String> {
        let i = ids(p);
        let mode = self.query(i.mode).map_err(why)?;
        if let Some(q) = &mode {
            let current = self.get(i.mode);
            let m = self.admitted(p, q);
            let wanted = if v.auto { m.auto } else { m.manual };
            // Une valeur manuelle n'est acceptée par une webcam UVC que dans le mode manuel exact.
            let in_place = current.is_some_and(|c| {
                if v.auto {
                    is_auto(p, c)
                } else {
                    Some(c) == wanted
                }
            });
            if !in_place {
                let w = wanted.ok_or("mode demandé non admis par le pilote")?;
                self.put(i.mode, w, "mode")?;
            }
        } else if v.auto {
            return Err("aucun mode automatique".into());
        }
        if v.auto {
            return Ok(());
        }
        if let Some(id) = i.priority {
            // Sans quoi une caméra peut allonger la durée d'une image au profit de la pose. Un refus
            // ne remet pas la pose en cause : le relevé dit la priorité en place.
            if self.get(id).is_some_and(|c| c != 0) {
                let _ = self.put(id, 0, "priorité à l'exposition");
            }
        }
        self.put(i.value, v.value, "valeur")?;
        if let Some(b) = self.before.borrow_mut().get_mut(&p) {
            b.value_written = true;
        }
        Ok(())
    }

    /// Remet l'état d'avant de `p`. Tout est tenté, même après un refus ; l'état n'est oublié que
    /// si tout a réussi.
    fn put_back(&self, p: Prop) -> Result<(), String> {
        let Some(b) = self.before.borrow().get(&p).copied() else {
            return Ok(());
        };
        let i = ids(p);
        let mut failed = Vec::new();
        let mut attempt = |r: Result<(), String>| {
            if let Err(e) = r {
                failed.push(e);
            }
        };
        // La valeur compte si elle a été écrite, ou si l'état d'avant était manuel (un passage en
        // automatique a pu la déplacer).
        let was_manual = b.mode.is_none_or(|m| !is_auto(p, m));
        if let Some(v) = b.value.filter(|_| b.value_written || was_manual) {
            if self.get(i.value) != Some(v) {
                let manual = self
                    .query(i.mode)
                    .ok()
                    .flatten()
                    .and_then(|q| self.admitted(p, &q).manual);
                if let Some(m) = manual.filter(|m| self.get(i.mode) != Some(*m)) {
                    attempt(self.put(i.mode, m, "mode"));
                }
                attempt(self.put(i.value, v, "valeur"));
            }
        }
        if let (Some(id), Some(v)) = (i.priority, b.priority) {
            if self.get(id) != Some(v) {
                attempt(self.put(id, v, "priorité à l'exposition"));
            }
        }
        if let Some(m) = b.mode {
            if self.get(i.mode) != Some(m) {
                attempt(self.put(i.mode, m, "mode"));
            }
        }
        if failed.is_empty() {
            self.before.borrow_mut().remove(&p);
            Ok(())
        } else {
            Err(failed.join(", "))
        }
    }
}

/// Le mode `m` de la commande `p` règle la valeur tout seul.
fn is_auto(p: Prop, m: i32) -> bool {
    match p {
        Prop::Exposure => matches!(m, EXPOSURE_AUTO | EXPOSURE_APERTURE_PRIORITY),
        Prop::Focus | Prop::Gain => m != 0,
    }
}

/// Pose en log2 secondes vers le pas de 100 µs de V4L2 : -7 donne 78, soit 7,8 ms.
fn exposure_units(log2_s: i32) -> i32 {
    (10_000.0 * f64::from(log2_s).exp2())
        .round()
        .clamp(1.0, f64::from(i32::MAX)) as i32
}

impl<N: Node> CameraControls for Controls<N> {
    fn state(&self, p: Prop) -> Result<CtlState, String> {
        let i = ids(p);
        let q = self
            .query(i.value)
            .map_err(why)?
            .ok_or("propriété non exposée par le pilote")?;
        if q.kind != CTRL_TYPE_INTEGER {
            return Err("propriété d'un type non géré".into());
        }
        let mode = self.query(i.mode).map_err(why)?;
        let admitted = mode.as_ref().map(|m| self.admitted(p, m));
        let auto = match &mode {
            None => Some(false),
            Some(_) => self.get(i.mode).map(|m| is_auto(p, m)),
        };
        Ok(CtlState {
            range: CtlRange {
                min: q.minimum,
                max: q.maximum,
                step: q.step,
                default: q.default_value,
                auto_possible: admitted.is_some_and(|m| m.auto.is_some()),
                manual_possible: q.flags & CTRL_FLAG_READ_ONLY == 0
                    && admitted.is_none_or(|m| m.manual.is_some()),
            },
            current: match (self.get(i.value), auto) {
                (Some(value), Some(auto)) => Some(CtlValue { value, auto }),
                _ => None,
            },
        })
    }

    /// Un réglage refusé en route est défait : la commande ne reste pas entre deux états.
    fn set(&self, p: Prop, v: CtlValue) -> Result<(), String> {
        self.remember(p);
        self.write(p, v).map_err(|e| match self.put_back(p) {
            Ok(()) => e,
            Err(back) => format!("{e} ; retour à l'état d'avant incomplet : {back}"),
        })
    }

    fn restore(&self, p: Prop, _before: CtlValue) -> Result<(), String> {
        self.put_back(p)
    }

    fn key(&self, p: Prop) -> &'static str {
        match p {
            Prop::Exposure => "pose_100us",
            p => p.key(),
        }
    }

    fn request(&self, p: Prop, ctl: Ctl) -> Ctl {
        match (p, ctl) {
            (Prop::Exposure, Ctl::Manual(v)) => Ctl::Manual(exposure_units(v)),
            (Prop::Exposure, Ctl::ManualNear { target, at_most }) => Ctl::ManualNear {
                target: exposure_units(target),
                at_most: exposure_units(at_most),
            },
            (_, ctl) => ctl,
        }
    }

    /// Mode exact et priorité, que [`CtlValue`] ne dit pas.
    fn details(&self, p: Prop) -> Option<serde_json::Value> {
        (p == Prop::Exposure).then(|| {
            serde_json::json!({
                "mode_exact": self.get(CID_EXPOSURE_AUTO),
                "priorite_a_l_exposition": self.get(CID_EXPOSURE_AUTO_PRIORITY),
            })
        })
    }
}

impl<N: Node> Drop for Controls<N> {
    fn drop(&mut self) {
        // Filet : ce qu'une remise en état incomplète a laissé.
        for p in Prop::ALL {
            let _ = self.put_back(p);
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Flux

/// Tampons demandés par défaut.
const DEFAULT_BUFFERS: u32 = 4;

/// Flux démarré, arrêté à sa destruction.
struct Stream<N: Node> {
    node: Rc<N>,
    buffers: N::Buffers,
    count: u32,
}

impl<N: Node> Stream<N> {
    fn start(node: &Rc<N>, wanted: u32) -> Result<Stream<N>, String> {
        let mut r = RequestBuffers {
            count: wanted,
            kind: VIDEO_CAPTURE,
            memory: MEMORY_MMAP,
            ..RequestBuffers::default()
        };
        let failed = |what: &str, e: Errno| format!("{what} : {}", why(e));
        node.call(Call::RequestBuffers(&mut r))
            .map_err(|e| failed("tampons de capture", e))?;
        if r.count == 0 {
            return Err("tampons de capture : le pilote n'en donne aucun".into());
        }
        let mut s = Stream {
            node: node.clone(),
            buffers: node.buffers(),
            count: r.count,
        };
        for index in 0..r.count {
            let mut b = Buffer::at(index);
            node.call(Call::QueryBuffer(&mut b))
                .map_err(|e| failed("description d'un tampon", e))?;
            s.buffers
                .map(b.length, b.offset)
                .map_err(|e| failed("projection d'un tampon", e))?;
            s.buffers
                .queue(&mut Buffer::at(index))
                .map_err(|e| failed("mise en file d'un tampon", e))?;
        }
        node.call(Call::StreamOn)
            .map_err(|e| failed("démarrage du flux", e))?;
        Ok(s)
    }
}

impl<N: Node> Drop for Stream<N> {
    fn drop(&mut self) {
        // Sans effet si la caméra est débranchée ; les tampons sont rendus juste après.
        let _ = self.node.call(Call::StreamOff);
    }
}

// ---------------------------------------------------------------------------------------------
// Source

/// Plus longue attente avant de regarder de nouveau la demande d'arrêt.
pub const WAIT_MS: i32 = 100;
/// Erreurs de suite du pilote avant d'abandonner, une toutes les [`PAUSE`].
const MAX_TROUBLES: u32 = 50;
const PAUSE: Duration = Duration::from_millis(20);
/// Images illisibles de suite avant d'abandonner : cinq secondes à 30 i/s. Quelques-unes sont attendues
/// au démarrage ou sur une liaison USB chargée (attendu, non observé : aucune vraie webcam essayée).
pub const MAX_BAD_IMAGES: u32 = 150;

/// Webcam lue par V4L2.
pub struct Webcam<N: Node> {
    desc: SourceDesc,
    // Ordre de destruction : commandes remises en état, puis flux arrêté, puis périphérique fermé.
    controls: ControlGuard<Controls<N>>,
    stream: Stream<N>,
    node: Rc<N>,
    image: Negotiated,
    jpeg: ToLuma,
    /// Mode à essayer si les images MJPEG de cette caméra ne se lisent pas : le meilleur des formats lus
    /// sans décodage. Sans objet si le mode choisi en est un.
    plain: Option<NativeMode>,
    choice: TsChoice,
    start: Instant,
    /// Horodatages du pilote retenus (sinon le temps du tampon) ; décidé à la première image.
    driver_clock: Option<bool>,
    first_ts_ns: Option<i64>,
    /// Numéro de séquence de la dernière image livrée.
    last: Option<u32>,
    troubles: u32,
    samples: u64,
    monotonic: u64,
    lost: u64,
    holes: u64,
    sequence_unusable: u64,
    bad_images: u64,
    /// Images illisibles depuis la dernière lue.
    bad_run: u32,
    /// Images MJPEG décodées, temps total et temps le plus long.
    decoded: (u64, Duration, Duration),
    empty_waits: u64,
    driver_errors: u64,
    last_error: Option<String>,
}

/// Ouvre la caméra demandée, négocie le mode, démarre le flux, puis règle les commandes.
pub fn open<S: System>(system: &S, req: &CaptureRequest) -> Result<Webcam<S::Node>, String> {
    let (camera_rank, camera) = scan(system)?.pick(&req.camera)?;
    let node = Rc::new(camera.node);
    let modes = announced(node.as_ref())?;
    let (mode, served) = choose_ranked(&modes, &req.mode, &req.mode_fallbacks, rank)?;
    let image = set_format(node.as_ref(), mode)?;
    let plain = (image.layout == Layout::Mjpeg)
        .then(|| {
            let rank = |m: &NativeMode| rank(m).filter(|_| m.subtype != mode.subtype);
            choose_ranked(&modes, &ModeRequest::default(), &[], rank).ok()
        })
        .flatten()
        .map(|(m, _)| m.clone());
    let (fps, rate) = set_rate(node.as_ref(), mode);
    let stream = Stream::start(&node, req.max_buffers.unwrap_or(DEFAULT_BUFFERS))?;
    // Après le démarrage : une caméra peut reprendre ses réglages d'usine en démarrant.
    let mut controls = ControlGuard::new(Controls::new(node.clone()));
    let before = controls.read();
    let applied = controls.apply(&[
        (Prop::Exposure, req.exposure),
        (Prop::Focus, req.focus),
        (Prop::Gain, req.gain),
    ]);
    let after = controls.read();
    let (output, conversion) = match image.layout {
        Layout::Plain(f) => (f.name(), format!("aucune ({} natif lu tel quel)", f.name())),
        Layout::Mjpeg => (
            "Y8",
            "MJPG décodé par l'application, luminance seule".to_string(),
        ),
    };
    let desc = SourceDesc {
        kind: "webcam",
        capture_api: "V4L2",
        device: camera.name,
        camera_id: format!("webcam:{camera_rank}"),
        width: image.width,
        height: image.height,
        fps_nominal: fps,
        native_subtype: mode.subtype.clone(),
        output_subtype: output.into(),
        conversion,
        timestamp_origin: "décidée à la première image".into(),
        extra: serde_json::json!({
            "api": "V4L2, tampons partagés",
            "types_natifs": modes.iter().map(NativeMode::label).collect::<Vec<_>>(),
            "demandes_de_type": std::iter::once(&req.mode)
                .chain(&req.mode_fallbacks)
                .map(ModeRequest::label)
                .collect::<Vec<_>>(),
            "demande_servie": served,
            "type_natif_choisi": mode.label(),
            "cadence_demandee": rate,
            "pas_de_ligne": (image.layout != Layout::Mjpeg).then_some(image.stride),
            "tampons": stream.count,
            "commandes_avant": before,
            "commandes_demandees": applied,
            "commandes_relues_apres_reglage": after,
        }),
    };
    Ok(Webcam {
        desc,
        controls,
        stream,
        node,
        image,
        jpeg: system.jpeg(),
        plain,
        choice: req.timestamps,
        start: Instant::now(),
        driver_clock: None,
        first_ts_ns: None,
        last: None,
        troubles: 0,
        samples: 0,
        monotonic: 0,
        lost: 0,
        holes: 0,
        sequence_unusable: 0,
        bad_images: 0,
        bad_run: 0,
        decoded: Default::default(),
        empty_waits: 0,
        driver_errors: 0,
        last_error: None,
    })
}

impl<N: Node> Webcam<N> {
    /// Erreur du pilote peut-être passagère : courte pause, puis abandon si elle dure.
    fn trouble(&mut self, e: Errno) -> Result<(), String> {
        self.driver_errors += 1;
        self.troubles += 1;
        if self.troubles >= MAX_TROUBLES {
            return Err(format!(
                "la caméra ne répond plus (débranchée ?) : {}",
                why(e)
            ));
        }
        std::thread::sleep(PAUSE);
        Ok(())
    }

    /// Luminance du tampon retiré.
    fn copy(&mut self, b: &Buffer, out: &mut Vec<u8>) -> Result<(), String> {
        if b.flags & BUF_FLAG_ERROR != 0 {
            return Err("image signalée abîmée par le pilote".into());
        }
        let all = self
            .stream
            .buffers
            .bytes(b.index)
            .ok_or_else(|| format!("tampon {} inconnu", b.index))?;
        let data = &all[..all.len().min(b.bytesused as usize)];
        let i = &self.image;
        let format = match i.layout {
            Layout::Plain(format) => format,
            Layout::Mjpeg => {
                let start = Instant::now();
                (self.jpeg)(data, i.width, i.height, out)?;
                let spent = start.elapsed();
                let (images, total, worst) = &mut self.decoded;
                *images += 1;
                *total += spent;
                *worst = spent.max(*worst);
                return Ok(());
            }
        };
        extract_plane(
            format,
            data,
            i.width as usize,
            i.height as usize,
            i.stride as usize,
            out,
        )
    }

    /// Pertes que le numéro de séquence prouve depuis l'image précédente ; `None` : aucune prouvée
    /// (numéros qui se suivent, répétés ou en recul). Les horodatages peuvent encore en montrer, d'une
    /// image que le pilote n'a jamais numérotée.
    fn count(&mut self, sequence: u32) -> Option<u64> {
        let step = self.last.map(|last| sequence.wrapping_sub(last));
        self.last = Some(sequence);
        let lost = match step {
            None | Some(1) => None,
            Some(0 | 0x8000_0000..) => {
                self.sequence_unusable += 1;
                None
            }
            Some(n) => Some(u64::from(n) - 1),
        };
        self.lost += lost.unwrap_or(0);
        self.holes += u64::from(lost.is_some());
        lost
    }
}

impl<N: Node> FrameSource for Webcam<N> {
    fn desc(&self) -> &SourceDesc {
        &self.desc
    }

    fn next_frame(
        &mut self,
        luma: &mut Vec<u8>,
        stop: &AtomicBool,
    ) -> Result<Option<FrameMeta>, String> {
        loop {
            if stop.load(Ordering::Acquire) {
                return Ok(None);
            }
            let ready = match self.node.wait(WAIT_MS) {
                Ok(r) => r,
                Err(EINTR) => continue,
                Err(e) if gone(e) => return Err(UNPLUGGED.into()),
                Err(e) => return Err(format!("attente d'une image : {}", why(e))),
            };
            if ready.gone {
                return Err(UNPLUGGED.into());
            }
            if !ready.image && !ready.error {
                self.empty_waits += 1;
                continue;
            }
            // Sur une erreur aussi : c'est le retrait qui en donne la cause.
            let mut b = Buffer::at(0);
            match self.stream.buffers.dequeue(&mut b) {
                Ok(()) => {}
                Err(e) if gone(e) => return Err(UNPLUGGED.into()),
                Err(EINTR) => continue,
                Err(e @ (EAGAIN | EIO)) => {
                    self.trouble(e)?;
                    continue;
                }
                Err(e) => return Err(format!("lecture d'une image : {}", why(e))),
            }
            let arrival = self.start.elapsed().as_nanos() as i64;
            let now = self.node.now_ns();
            self.troubles = 0;
            self.samples += 1;
            let copied = self.copy(&b, luma);
            // Le tampon est rendu au pilote dans tous les cas.
            match self.stream.buffers.queue(&mut Buffer::at(b.index)) {
                Ok(()) => {}
                Err(e) if gone(e) => return Err(UNPLUGGED.into()),
                Err(e) => return Err(format!("tampon rendu au pilote : {}", why(e))),
            }
            if let Err(e) = copied {
                // Perdue : le numéro de séquence de la suivante la comptera.
                self.bad_images += 1;
                self.bad_run += 1;
                let given_up = (self.bad_run >= MAX_BAD_IMAGES).then(|| {
                    let advice = self.plain.as_ref().map_or(String::new(), |m| {
                        format!(
                            " ; essayer un format sans compression de cette caméra : {} (en ligne \
                             de commande : --format {}, sans --size ni --fps)",
                            m.label(),
                            m.subtype.to_lowercase()
                        )
                    });
                    format!(
                        "la caméra ne livre pas d'image lisible ({MAX_BAD_IMAGES} de suite) ; la \
                         dernière : {e}{advice}"
                    )
                });
                self.last_error = Some(e);
                match given_up {
                    Some(e) => return Err(e),
                    None => continue,
                }
            }
            self.bad_run = 0;
            let ts = b
                .seconds
                .saturating_mul(1_000_000_000)
                .saturating_add(b.microseconds.saturating_mul(1_000));
            let monotonic =
                b.flags & BUF_FLAG_TIMESTAMP_MASK == BUF_FLAG_TIMESTAMP_MONOTONIC && ts > 0;
            self.monotonic += u64::from(monotonic);
            let driver = monotonic.then_some(ts);
            let sample = ts.saturating_sub(*self.first_ts_ns.get_or_insert(ts));
            let driver_clock = *self.driver_clock.get_or_insert(match self.choice {
                TsChoice::Device => true,
                TsChoice::Sample => false,
                TsChoice::Auto => monotonic,
            });
            let lost = self.count(b.sequence);
            return Ok(Some(FrameMeta {
                source_ts_ns: if driver_clock { driver } else { Some(sample) },
                sample_time_ns: Some(sample),
                arrival_ns: arrival,
                host_latency_ns: driver.zip(now).map(|(d, n)| n - d),
                signalled_gaps: u64::from(lost.is_some()),
                // Comme sous Windows : la session numérote d'après les pertes, d'où qu'elles viennent.
                frame_number: None,
                declared_dropped: lost,
            }));
        }
    }

    fn finish(&mut self) -> serde_json::Value {
        let at_end = self.controls.read();
        let restored = self.controls.restore();
        let after_restore = self.controls.read();
        let origin = match self.driver_clock {
            Some(true) => "horodatage du pilote (CLOCK_MONOTONIC)",
            Some(false) => "temps du tampon, relatif à la première image (repli)",
            None => "aucune image",
        };
        self.desc.timestamp_origin = origin.into();
        let ms = |d: Duration| (d.as_secs_f64() * 1e5).round() / 100.0;
        let (images, total, worst) = self.decoded;
        let decoding = (self.image.layout == Layout::Mjpeg).then(|| {
            serde_json::json!({
                "images": images,
                "moyenne_ms": ms(total / (images.max(1) as u32)),
                "maximum_ms": ms(worst),
            })
        });
        serde_json::json!({
            "origine_horodatage": origin,
            "echantillons": self.samples,
            "echantillons_avec_horodatage_pilote": self.monotonic,
            "images_perdues_par_sequence": self.lost,
            "trous_de_sequence": self.holes,
            "sequences_inutilisables": self.sequence_unusable,
            "attentes_sans_image": self.empty_waits,
            "erreurs_du_pilote": self.driver_errors,
            "images_illisibles": self.bad_images,
            "derniere_erreur_image": self.last_error,
            "decodage_mjpeg": decoding,
            "commandes_relues_a_la_fin": at_end,
            "commandes_retablies": restored,
            "commandes_relues_apres_retablissement": after_restore,
        })
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::mjpeg::tests::{scene, Jpeg};
    use std::collections::{BTreeMap, VecDeque};
    use std::mem::{offset_of, size_of};
    use std::sync::Arc;

    const H264: u32 = fourcc(b"H264");
    const MONO: u32 = BUF_FLAG_TIMESTAMP_MONOTONIC;

    // --- Faux pilote ---

    #[derive(Clone)]
    struct Ctrl {
        kind: u32,
        min: i32,
        max: i32,
        step: i32,
        default: i32,
        flags: u32,
        value: i32,
        menu: Vec<i32>,
    }

    fn int(min: i32, max: i32, default: i32, value: i32) -> Ctrl {
        Ctrl {
            kind: CTRL_TYPE_INTEGER,
            min,
            max,
            step: 1,
            default,
            flags: 0,
            value,
            menu: Vec::new(),
        }
    }

    fn boolean(value: i32) -> Ctrl {
        Ctrl {
            kind: CTRL_TYPE_BOOLEAN,
            ..int(0, 1, 1, value)
        }
    }

    fn menu(items: &[i32], default: i32, value: i32) -> Ctrl {
        Ctrl {
            kind: CTRL_TYPE_MENU,
            menu: items.to_vec(),
            ..int(0, 3, default, value)
        }
    }

    enum Sizes {
        /// Tailles fixes et leurs cadences (images par seconde).
        Fixed(Vec<(u32, u32, Vec<u32>)>),
        /// Plage de tailles, plage de durées d'image.
        Range([u32; 6], [u32; 6]),
        /// Rien n'est énuméré au-delà du format.
        Silent,
        /// La même taille, sans fin.
        Endless,
    }

    enum Event {
        /// Image : numéro de séquence, horodatage (µs), drapeaux, octets.
        Image(u32, i64, u32, Vec<u8>),
        /// Image dans un tampon que personne n'a demandé.
        Stray,
        /// Attente écoulée sans image.
        Nothing,
        /// Attente interrompue par un signal.
        Interrupted,
        /// Erreur signalée par l'attente, dite par le retrait.
        Fault(Errno),
        /// Débranchement vu par l'attente.
        Unplug,
        /// Image livrée, puis débranchement avant que le tampon soit rendu.
        LastImage(Vec<u8>),
    }

    struct Cam {
        open_error: Option<Errno>,
        card: Vec<u8>,
        capabilities: u32,
        device_caps: u32,
        formats: Vec<(u32, Sizes)>,
        ctrls: BTreeMap<u32, Ctrl>,
        /// Commandes dont l'écriture d'une valeur est refusée.
        refuse: Vec<(u32, i32, Errno)>,
        /// Appels refusés, par nom.
        fail: Vec<(&'static str, Errno)>,
        /// Ce que le pilote change au format demandé.
        adjust: fn(&mut PixFormat),
        current: PixFormat,
        parm: Option<(u32, u32)>,
        events: VecDeque<Event>,
        /// Arrêt demandé une fois les événements épuisés.
        stop: Arc<AtomicBool>,
        gone: bool,
        streaming: bool,
        given: u32,
        /// Tampons donnés à la place du nombre demandé.
        give: Option<u32>,
        queued: VecDeque<u32>,
        /// Écritures de commandes et changements du flux, dans l'ordre.
        log: Vec<String>,
        /// Jeu rejoué après les événements, dans le format choisi, et numéro de la prochaine image.
        set: Option<crate::sim::SimSource>,
        /// Compression des images rejouées en MJPEG ([`Jpeg::quant`]).
        quant: usize,
        next: u32,
    }

    type Shared = Rc<RefCell<Cam>>;

    /// Webcam USB courante : le 1080p et le 720p à 30 i/s en MJPEG seulement ; pose automatique,
    /// priorité à l'exposition active, valeur de pose qui ne tombe sur aucune puissance de deux.
    fn uvc() -> Cam {
        let fixed = |v: &[(u32, u32, u32)]| {
            Sizes::Fixed(v.iter().map(|&(w, h, f)| (w, h, vec![f])).collect())
        };
        Cam {
            open_error: None,
            card: b"USB2.0 FHD UVC WebCam".to_vec(),
            capabilities: CAP_DEVICE_CAPS | CAP_VIDEO_CAPTURE | CAP_STREAMING | 0x0080_0000,
            device_caps: CAP_VIDEO_CAPTURE | CAP_STREAMING,
            formats: vec![
                (MJPEG, fixed(&[(1920, 1080, 30), (1280, 720, 30)])),
                (
                    YUYV,
                    fixed(&[(1920, 1080, 5), (1280, 720, 10), (640, 480, 30)]),
                ),
            ],
            ctrls: BTreeMap::from([
                (CID_EXPOSURE_AUTO, menu(&[1, 3], 3, 3)),
                (CID_EXPOSURE_ABSOLUTE, int(3, 2047, 250, 333)),
                (CID_EXPOSURE_AUTO_PRIORITY, boolean(1)),
                (CID_GAIN, int(0, 128, 64, 64)),
            ]),
            refuse: Vec::new(),
            fail: Vec::new(),
            adjust: |_| {},
            current: PixFormat::default(),
            parm: Some((1, 30)),
            events: VecDeque::new(),
            stop: Arc::new(AtomicBool::new(false)),
            gone: false,
            streaming: false,
            given: 0,
            give: None,
            queued: VecDeque::new(),
            log: Vec::new(),
            set: None,
            quant: 50,
            next: 0,
        }
    }

    /// Petite caméra d'un seul format, pour des images écrites à la main.
    fn small(pixelformat: u32, w: u32, h: u32, events: Vec<Event>) -> Cam {
        Cam {
            formats: vec![(pixelformat, Sizes::Fixed(vec![(w, h, vec![30])]))],
            events: events.into(),
            ..uvc()
        }
    }

    impl Cam {
        fn value(&self, id: u32) -> i32 {
            self.ctrls[&id].value
        }

        fn exposure(&self) -> (i32, i32, i32) {
            (
                self.value(CID_EXPOSURE_AUTO),
                self.value(CID_EXPOSURE_ABSOLUTE),
                self.value(CID_EXPOSURE_AUTO_PRIORITY),
            )
        }
    }

    struct Fake(Vec<(u32, Shared)>);

    impl Fake {
        fn one(cam: Cam) -> (Fake, Shared) {
            let c = Rc::new(RefCell::new(cam));
            (Fake(vec![(0, c.clone())]), c)
        }
    }

    impl System for Fake {
        type Node = FakeNode;
        fn numbers(&self) -> Result<Vec<u32>, Errno> {
            Ok(self.0.iter().map(|(n, _)| *n).collect())
        }
        fn open(&self, number: u32) -> Result<FakeNode, Errno> {
            let (_, c) = self.0.iter().find(|(n, _)| *n == number).ok_or(ENOENT)?;
            match c.borrow().open_error {
                Some(e) => Err(e),
                None => Ok(FakeNode(c.clone())),
            }
        }
        /// Le vrai décodeur là où il existe ; ailleurs, un remplaçant qui contrôle l'en-tête comme lui
        /// et rend un gris uni : le chemin est éprouvé partout, le contenu sous Linux.
        fn jpeg(&self) -> ToLuma {
            #[cfg(all(target_os = "linux", target_pointer_width = "64"))]
            {
                crate::mjpeg_linux::decode
            }
            #[cfg(not(all(target_os = "linux", target_pointer_width = "64")))]
            {
                |data, w, h, out| {
                    let uniform: crate::mjpeg::Library = |_, w, h, out| {
                        out.clear();
                        out.resize(w * h, 128);
                        Ok(())
                    };
                    crate::mjpeg::decode_with(uniform, data, w, h, out)
                }
            }
        }
    }

    const DECODES: bool = cfg!(all(target_os = "linux", target_pointer_width = "64"));

    struct FakeNode(Shared);

    impl Node for FakeNode {
        type Buffers = FakeBuffers;

        fn call(&self, call: Call<'_>) -> Result<(), Errno> {
            let mut c = self.0.borrow_mut();
            let c = &mut *c;
            if c.gone {
                return Err(ENODEV);
            }
            let name = format!("{call:?}");
            let name = name.split(['(', ' ']).next().unwrap();
            if let Some((_, e)) = c.fail.iter().find(|(n, _)| *n == name) {
                return Err(*e);
            }
            let sizes = |f: u32| c.formats.iter().find(|(p, _)| *p == f).map(|(_, s)| s);
            match call {
                Call::QueryCap(a) => {
                    a.card[..c.card.len()].copy_from_slice(&c.card);
                    a.bus_info[..13].copy_from_slice(b"usb-SECRET-14");
                    (a.capabilities, a.device_caps) = (c.capabilities, c.device_caps);
                }
                Call::EnumFormat(a) => {
                    a.pixelformat = c.formats.get(a.index as usize).ok_or(EINVAL)?.0;
                }
                Call::EnumSizes(a) => match sizes(a.pixel_format).ok_or(EINVAL)? {
                    Sizes::Fixed(v) => {
                        let (w, h, _) = v.get(a.index as usize).ok_or(EINVAL)?;
                        (a.kind, a.size[0], a.size[1]) = (FRM_DISCRETE, *w, *h);
                    }
                    Sizes::Range(s, _) if a.index == 0 => (a.kind, a.size) = (3, *s),
                    Sizes::Endless => (a.kind, a.size[0], a.size[1]) = (FRM_DISCRETE, 640, 480),
                    Sizes::Range(..) => return Err(EINVAL),
                    Sizes::Silent => return Err(ENOTTY),
                },
                Call::EnumIntervals(a) => match sizes(a.pixel_format).ok_or(EINVAL)? {
                    Sizes::Fixed(v) => {
                        let (_, _, f) = v
                            .iter()
                            .find(|(w, h, _)| (*w, *h) == (a.width, a.height))
                            .ok_or(EINVAL)?;
                        a.kind = FRM_DISCRETE;
                        a.interval[0] = 1;
                        a.interval[1] = *f.get(a.index as usize).ok_or(EINVAL)?;
                    }
                    Sizes::Range(_, i) if a.index == 0 => (a.kind, a.interval) = (3, *i),
                    Sizes::Endless => {
                        (a.kind, a.interval[0], a.interval[1]) = (FRM_DISCRETE, 1, 30);
                    }
                    Sizes::Range(..) => return Err(EINVAL),
                    Sizes::Silent => return Err(ENOTTY),
                },
                Call::GetFormat(a) => a.pix = c.current,
                Call::SetFormat(a) => {
                    let width = match a.pix.pixelformat {
                        YUYV => a.pix.width * 2,
                        _ => a.pix.width,
                    };
                    a.pix.bytesperline = width;
                    (c.adjust)(&mut a.pix);
                    a.pix.sizeimage = a.pix.bytesperline * a.pix.height * 2;
                    if a.pix.pixelformat == MJPEG {
                        a.pix.bytesperline = 7;
                        a.pix.sizeimage = 4 * a.pix.width * a.pix.height + 4096;
                    }
                    c.current = a.pix;
                }
                Call::GetParm(a) => {
                    if let Some((n, d)) = c.parm {
                        a.capability = CAP_TIMEPERFRAME;
                        (a.numerator, a.denominator) = (n, d);
                    }
                }
                Call::SetParm(a) => c.parm = Some((a.numerator, a.denominator)),
                Call::RequestBuffers(a) => {
                    assert_eq!((a.kind, a.memory), (VIDEO_CAPTURE, MEMORY_MMAP));
                    a.count = c.give.unwrap_or(a.count);
                    c.given = a.count;
                }
                Call::QueryBuffer(a) => {
                    assert!(a.index < c.given);
                    (a.length, a.offset) = (c.current.sizeimage, a.index * 0x10_0000);
                }
                Call::StreamOn => {
                    assert_eq!(c.queued.len(), c.given as usize, "tous les tampons en file");
                    c.streaming = true;
                    c.log.push("flux démarré".into());
                }
                Call::StreamOff => {
                    c.streaming = false;
                    c.log.push("flux arrêté".into());
                }
                Call::QueryCtrl(a) => {
                    let k = c.ctrls.get(&a.id).ok_or(EINVAL)?;
                    (a.kind, a.flags) = (k.kind, k.flags);
                    (a.minimum, a.maximum) = (k.min, k.max);
                    (a.step, a.default_value) = (k.step, k.default);
                }
                Call::QueryMenu(a) => {
                    let k = c.ctrls.get(&a.id).ok_or(EINVAL)?;
                    if !k.menu.contains(&(a.index as i32)) {
                        return Err(EINVAL);
                    }
                }
                Call::GetCtrl(a) => a.value = c.ctrls.get(&a.id).ok_or(EINVAL)?.value,
                Call::SetCtrl(a) => {
                    if let Some((_, _, e)) = c.refuse.iter().find(|r| (r.0, r.1) == (a.id, a.value))
                    {
                        return Err(*e);
                    }
                    // Règle du pilote UVC : la pose ne s'écrit que dans le mode manuel exact.
                    let mode = c.ctrls.get(&CID_EXPOSURE_AUTO).map(|m| m.value);
                    if a.id == CID_EXPOSURE_ABSOLUTE && mode.is_some_and(|m| m != EXPOSURE_MANUAL) {
                        return Err(EACCES);
                    }
                    let k = c.ctrls.get_mut(&a.id).ok_or(EINVAL)?;
                    if k.flags & CTRL_FLAG_READ_ONLY != 0 {
                        return Err(EACCES);
                    }
                    if k.kind == CTRL_TYPE_MENU && !k.menu.contains(&a.value) {
                        return Err(EINVAL);
                    }
                    k.value = a.value.clamp(k.min, k.max);
                    c.log.push(format!("{:08x}={}", a.id, a.value));
                }
            }
            Ok(())
        }

        fn wait(&self, ms: i32) -> Result<Ready, Errno> {
            assert!((1..=WAIT_MS).contains(&ms), "attente bornée");
            let mut c = self.0.borrow_mut();
            let image = Ready {
                image: true,
                ..Ready::default()
            };
            if c.gone {
                return Ok(Ready {
                    error: true,
                    gone: true,
                    image: false,
                });
            }
            assert!(c.streaming);
            match c.events.front() {
                Some(Event::Nothing) => {
                    c.events.pop_front();
                    Ok(Ready::default())
                }
                Some(Event::Interrupted) => {
                    c.events.pop_front();
                    Err(EINTR)
                }
                Some(Event::Unplug) => {
                    c.gone = true;
                    Ok(Ready {
                        error: true,
                        gone: true,
                        image: false,
                    })
                }
                Some(Event::Fault(_)) => Ok(Ready {
                    error: true,
                    ..Ready::default()
                }),
                Some(_) => Ok(image),
                None if c.set.is_some() => Ok(image),
                None => {
                    c.stop.store(true, Ordering::Release);
                    Ok(Ready::default())
                }
            }
        }

        fn now_ns(&self) -> Option<i64> {
            Some(5_000_000_000)
        }

        fn buffers(self: &Rc<Self>) -> FakeBuffers {
            FakeBuffers {
                node: self.clone(),
                memory: Vec::new(),
            }
        }
    }

    /// Mémoire des tampons et propriétaire (vrai : au pilote).
    struct FakeBuffers {
        node: Rc<FakeNode>,
        memory: Vec<(Vec<u8>, bool)>,
    }

    impl Buffers for FakeBuffers {
        fn map(&mut self, length: u32, offset: u32) -> Result<(), Errno> {
            assert_eq!(offset as usize, self.memory.len() * 0x10_0000);
            self.memory.push((vec![0; length as usize], false));
            Ok(())
        }

        fn queue(&mut self, b: &mut Buffer) -> Result<(), Errno> {
            let mut c = self.node.0.borrow_mut();
            if c.gone {
                return Err(ENODEV);
            }
            let m = self.memory.get_mut(b.index as usize).ok_or(EINVAL)?;
            assert!(!m.1, "tampon {} mis deux fois en file", b.index);
            m.1 = true;
            c.queued.push_back(b.index);
            Ok(())
        }

        fn dequeue(&mut self, b: &mut Buffer) -> Result<(), Errno> {
            let mut c = self.node.0.borrow_mut();
            let (sequence, us, flags, bytes, last) = match c.events.pop_front() {
                Some(Event::Fault(e)) => return Err(e),
                Some(Event::Image(s, us, f, v)) => (s, us, f, v, false),
                Some(Event::LastImage(v)) => (0, 1_000_000, MONO, v, true),
                Some(Event::Stray) => {
                    b.index = 99;
                    return Ok(());
                }
                Some(_) => unreachable!("vu par l'attente"),
                None => {
                    let set = c.set.as_mut().expect("jeu rejoué");
                    let mut luma = Vec::new();
                    let m = set.next_frame(&mut luma, &AtomicBool::new(false)).unwrap();
                    let Some(m) = m else {
                        c.set = None;
                        c.stop.store(true, Ordering::Release);
                        return Err(EAGAIN);
                    };
                    let us = m.source_ts_ns.unwrap() / 1000;
                    let bytes = if c.current.pixelformat == MJPEG {
                        Jpeg {
                            quant: c.quant,
                            tables: false,
                            ..Jpeg::new(c.current.width as usize, c.current.height as usize, &luma)
                        }
                        .encode()
                    } else {
                        luma.iter().flat_map(|y| [*y, 128]).collect()
                    };
                    // Une image perdue du jeu a eu son numéro, comme chez un vrai pilote.
                    let number = c.next + m.declared_dropped.unwrap() as u32;
                    c.next = number + 1;
                    (number, us, MONO, bytes, false)
                }
            };
            let index = c.queued.pop_front().expect("un tampon en file");
            let m = &mut self.memory[index as usize];
            m.1 = false;
            m.0[..bytes.len()].copy_from_slice(&bytes);
            b.index = index;
            b.bytesused = bytes.len() as u32;
            (b.flags, b.sequence) = (flags, sequence);
            (b.seconds, b.microseconds) = (us / 1_000_000, us % 1_000_000);
            c.gone = last;
            Ok(())
        }

        fn bytes(&self, index: u32) -> Option<&[u8]> {
            let (m, queued) = self.memory.get(index as usize)?;
            (!queued).then_some(m)
        }
    }

    // --- Aides ---

    fn recommended() -> CaptureRequest {
        let mut r = CaptureRequest::default();
        crate::recommended::apply(&mut r);
        r
    }

    fn formats(modes: &[NativeMode]) -> Vec<String> {
        modes.iter().map(NativeMode::label).collect()
    }

    /// Toutes les images jusqu'à la fin, ou l'erreur.
    fn read_all_images(
        w: &mut Webcam<FakeNode>,
        cam: &Shared,
    ) -> (Vec<(FrameMeta, Vec<u8>)>, Option<String>) {
        let stop = cam.borrow().stop.clone();
        let (mut out, mut luma) = (Vec::new(), Vec::new());
        loop {
            match w.next_frame(&mut luma, &stop) {
                Ok(Some(m)) => out.push((m, luma.clone())),
                Ok(None) => return (out, None),
                Err(e) => return (out, Some(e)),
            }
        }
    }

    fn refusal(cam: Cam, req: &CaptureRequest) -> (String, Shared) {
        let (s, c) = Fake::one(cam);
        (open(&s, req).err().expect("refus attendu"), c)
    }

    // --- Structures ---

    /// Chaque appel et son numéro relevé dans l'en-tête du noyau.
    pub(crate) fn with_every_call(mut see: impl FnMut(Call<'_>, u32)) {
        see(Call::QueryCap(&mut Capability::default()), 0x8068_5600);
        see(Call::EnumFormat(&mut FmtDesc::default()), 0xc040_5602);
        see(Call::GetFormat(&mut Format::default()), 0xc0d0_5604);
        see(Call::SetFormat(&mut Format::default()), 0xc0d0_5605);
        see(Call::EnumSizes(&mut FrameSizes::default()), 0xc02c_564a);
        see(
            Call::EnumIntervals(&mut FrameIntervals::default()),
            0xc034_564b,
        );
        see(Call::GetParm(&mut StreamParm::default()), 0xc0cc_5615);
        see(Call::SetParm(&mut StreamParm::default()), 0xc0cc_5616);
        see(
            Call::RequestBuffers(&mut RequestBuffers::default()),
            0xc014_5608,
        );
        see(Call::QueryBuffer(&mut Buffer::default()), 0xc058_5609);
        see(Call::StreamOn, 0x4004_5612);
        see(Call::StreamOff, 0x4004_5613);
        see(Call::QueryCtrl(&mut QueryCtrl::default()), 0xc044_5624);
        see(Call::QueryMenu(&mut QueryMenu::default()), 0xc02c_5625);
        see(Call::GetCtrl(&mut Control::default()), 0xc008_561b);
        see(Call::SetCtrl(&mut Control::default()), 0xc008_561c);
    }

    /// Tailles, décalages et numéros relevés avec le compilateur C sur `linux/videodev2.h` (x86-64,
    /// noyau 7.0).
    #[test]
    fn structures_and_call_numbers_are_those_of_the_kernel_header() {
        assert_eq!(size_of::<Capability>(), 104);
        assert_eq!(offset_of!(Capability, card), 16);
        assert_eq!(offset_of!(Capability, capabilities), 84);
        assert_eq!(offset_of!(Capability, device_caps), 88);
        assert_eq!(size_of::<FmtDesc>(), 64);
        assert_eq!(offset_of!(FmtDesc, pixelformat), 44);
        assert_eq!(size_of::<FrameSizes>(), 44);
        assert_eq!(offset_of!(FrameSizes, size), 12);
        assert_eq!(offset_of!(FrameSizes, reserved), 36);
        assert_eq!(size_of::<FrameIntervals>(), 52);
        assert_eq!(offset_of!(FrameIntervals, interval), 20);
        assert_eq!(offset_of!(FrameIntervals, reserved), 44);
        assert_eq!(size_of::<PixFormat>(), 48);
        assert_eq!(size_of::<Format>(), 208);
        assert_eq!(std::mem::align_of::<Format>(), 8);
        assert_eq!(offset_of!(Format, pix), 8);
        assert_eq!(offset_of!(Format, pix.bytesperline), 24);
        assert_eq!(offset_of!(Format, pix.sizeimage), 28);
        assert_eq!(size_of::<StreamParm>(), 204);
        assert_eq!(offset_of!(StreamParm, capability), 4);
        assert_eq!(offset_of!(StreamParm, numerator), 12);
        assert_eq!(size_of::<RequestBuffers>(), 20);
        assert_eq!(offset_of!(RequestBuffers, memory), 8);
        assert_eq!(size_of::<Buffer>(), 88);
        assert_eq!(std::mem::align_of::<Buffer>(), 8);
        assert_eq!(offset_of!(Buffer, bytesused), 8);
        assert_eq!(offset_of!(Buffer, flags), 12);
        assert_eq!(offset_of!(Buffer, seconds), 24);
        assert_eq!(offset_of!(Buffer, timecode), 40);
        assert_eq!(offset_of!(Buffer, sequence), 56);
        assert_eq!(offset_of!(Buffer, memory), 60);
        assert_eq!(offset_of!(Buffer, offset), 64);
        assert_eq!(offset_of!(Buffer, length), 72);
        assert_eq!(size_of::<QueryCtrl>(), 68);
        assert_eq!(offset_of!(QueryCtrl, minimum), 40);
        assert_eq!(offset_of!(QueryCtrl, step), 48);
        assert_eq!(offset_of!(QueryCtrl, flags), 56);
        assert_eq!(size_of::<QueryMenu>(), 44);
        assert_eq!(size_of::<Control>(), 8);
        assert_eq!(offset_of!(Control, value), 4);
        with_every_call(|call, header| assert_eq!(call.number(), header, "{call:?}"));
        for (ours, header) in [
            (QBUF, 0xc058_560f),
            (DQBUF, 0xc058_5611),
            (YUYV, 0x5659_5559),
            (NV12, 0x3231_564e),
            (GREY, 0x5945_5247),
            (MJPEG, 0x4750_4a4d),
        ] {
            assert_eq!(ours, header, "{ours:#x}");
        }
    }

    // --- Caméras et modes ---

    #[test]
    fn cameras_are_listed_in_order_and_other_devices_are_left_out() {
        let cam = |f: fn(&mut Cam)| {
            let mut c = uvc();
            f(&mut c);
            Rc::new(RefCell::new(c))
        };
        let s = Fake(vec![
            (10, cam(|c| c.card = b"B\x07 cam\0reste".to_vec())),
            // Métadonnées de la même webcam : l'appareil sait filmer, pas ce périphérique.
            (1, cam(|c| c.device_caps = 0x0080_0000 | CAP_STREAMING)),
            (2, cam(|_| {})),
            (3, cam(|c| c.open_error = Some(EACCES))),
            (4, cam(|c| c.device_caps |= CAP_IO_MC)),
            (5, cam(|c| c.open_error = Some(ENODEV))),
            (6, cam(|c| c.fail = vec![("QueryCap", ENOTTY)])),
            (7, cam(|c| c.device_caps = CAP_VIDEO_CAPTURE)),
            // Ancien pilote, sans capacités par périphérique.
            (
                8,
                cam(|c| {
                    (c.capabilities, c.device_caps) = (CAP_VIDEO_CAPTURE | CAP_STREAMING, 0);
                    c.card = Vec::new();
                }),
            ),
        ]);
        let want = ["USB2.0 FHD UVC WebCam", "(sans nom)", "B cam"];
        assert_eq!(names(&s).unwrap(), want);
        let j = list(&s, None).unwrap();
        assert_eq!(j.as_array().unwrap().len(), 3);
        assert_eq!(j[0]["types"][0]["type"], "MJPG 1920x1080 @ 30.00 i/s");
        assert_eq!(j[0]["commandes"]["pose_100us"]["valeur"], 333);
        assert!(!j.to_string().contains("SECRET"), "chemin publié : {j}");
        let j = list(&s, Some(&CameraSel::Index(1))).unwrap();
        assert!(j[0].get("types").is_none() && j[1].get("types").is_some());
        assert_eq!(modes(&s, &CameraSel::Name("fhd".into())).unwrap().len(), 5);
        let w = open(
            &s,
            &CaptureRequest {
                camera: CameraSel::Index(2),
                ..CaptureRequest::default()
            },
        )
        .unwrap();
        assert_eq!(
            (w.desc().device.as_str(), w.desc().camera_id.as_str()),
            ("B cam", "webcam:2")
        );
    }

    #[test]
    fn an_empty_list_is_not_an_error_but_a_forbidden_camera_is() {
        let none = Fake(Vec::new());
        assert_eq!(names(&none).unwrap(), Vec::<String>::new());
        assert_eq!(list(&none, None).unwrap(), serde_json::json!([]));
        let e = open(&none, &recommended()).err().unwrap();
        assert_eq!(e, "aucune caméra vue");
        let (s, c) = Fake::one(uvc());
        c.borrow_mut().open_error = Some(EACCES);
        let e = names(&s).unwrap_err();
        assert!(e.contains("accès refusé à 1") && !e.contains("/dev"), "{e}");
        assert_eq!(modes(&s, &CameraSel::default()).unwrap_err(), e);
    }

    #[test]
    fn sizes_and_rates_are_read_in_every_form() {
        let (s, c) = Fake::one(uvc());
        let read = || formats(&modes(&s, &CameraSel::default()).unwrap());
        assert_eq!(
            read(),
            [
                "MJPG 1920x1080 @ 30.00 i/s",
                "MJPG 1280x720 @ 30.00 i/s",
                "YUY2 1920x1080 @ 5.00 i/s",
                "YUY2 1280x720 @ 10.00 i/s",
                "YUY2 640x480 @ 30.00 i/s",
            ]
        );
        // Plage : tailles usuelles qui y tombent, puis la plus grande ; 30 i/s, puis la plus haute.
        c.borrow_mut().formats = vec![(
            NV12,
            Sizes::Range([32, 2592, 16, 32, 1944, 8], [1, 60, 1, 5, 0, 0]),
        )];
        assert_eq!(
            read(),
            [
                "NV12 1920x1080 @ 30.00 i/s",
                "NV12 1920x1080 @ 60.00 i/s",
                "NV12 1280x720 @ 30.00 i/s",
                "NV12 1280x720 @ 60.00 i/s",
                "NV12 640x480 @ 30.00 i/s",
                "NV12 640x480 @ 60.00 i/s",
                "NV12 640x360 @ 30.00 i/s",
                "NV12 640x360 @ 60.00 i/s",
                "NV12 2592x1944 @ 30.00 i/s",
                "NV12 2592x1944 @ 60.00 i/s",
            ]
        );
        // Rien d'énuméré : le format en place, cadence inconnue.
        {
            let mut c = c.borrow_mut();
            c.formats = vec![(H264, Sizes::Silent), (GREY, Sizes::Silent)];
            (c.current.width, c.current.height) = (640, 360);
            c.current.pixelformat = GREY;
        }
        assert_eq!(read(), ["GREY 640x360 @ 0.00 i/s"]);
        // Pilote qui ne finit jamais son énumération.
        c.borrow_mut().formats = vec![(YUYV, Sizes::Endless)];
        assert_eq!(read().len(), MAX_INTERVALS as usize);
        c.borrow_mut().formats = Vec::new();
        assert!(read().is_empty());
        c.borrow_mut().fail = vec![("EnumFormat", ENODEV)];
        let e = modes(&s, &CameraSel::default()).unwrap_err();
        assert!(e.contains("débranchée"), "{e}");
    }

    /// Réglages recommandés sur une webcam dont le 1080p à 30 i/s est en MJPEG : ce mode est pris.
    /// Un format lu directement passe devant à taille et cadence égales, jamais au prix de la taille.
    #[test]
    fn mjpeg_is_taken_when_no_plain_format_does_as_well() {
        let taken = |cam: Cam, req: &CaptureRequest| {
            let (s, _) = Fake::one(cam);
            let w = open(&s, req).unwrap();
            let x = &w.desc().extra;
            assert!(x.get("mjpeg_ecarte").is_none(), "clé retirée");
            (
                x["type_natif_choisi"].as_str().unwrap().to_string(),
                x["demande_servie"].as_u64().unwrap(),
            )
        };
        let is = |got: (String, u64), mode: &str, served: u64| {
            assert_eq!(got, (mode.to_string(), served));
        };
        is(
            taken(uvc(), &recommended()),
            "MJPG 1920x1080 @ 30.00 i/s",
            0,
        );
        // Sans rien demander : le plus grand mode rapide, comme sous Windows.
        let free = CaptureRequest::default();
        is(taken(uvc(), &free), "MJPG 1920x1080 @ 30.00 i/s", 0);
        // Chaque format natif passe devant, même annoncé après.
        for (format, name) in [(NV12, "NV12"), (YUYV, "YUY2"), (GREY, "GREY")] {
            let mut both = uvc();
            both.formats.truncate(1);
            both.formats
                .push((format, Sizes::Fixed(vec![(1920, 1080, vec![30])])));
            let mode = format!("{name} 1920x1080 @ 30.00 i/s");
            is(taken(both, &recommended()), &mode, 0);
        }
        // Taille exigée sans cadence : le format natif passe devant même plus lent (règle commune de
        // `mode`, la même sous Windows) ; la cadence ou le format exigé donne le MJPEG.
        let mut sized = CaptureRequest::default();
        sized.mode.size = Some((1280, 720));
        is(taken(uvc(), &sized), "YUY2 1280x720 @ 10.00 i/s", 0);
        sized.mode.fps = Some(30.0);
        is(taken(uvc(), &sized), "MJPG 1280x720 @ 30.00 i/s", 0);
        let mut asked = CaptureRequest::default();
        asked.mode.format = Some("mjpg".into());
        asked.mode.size = Some((1280, 720));
        is(taken(uvc(), &asked), "MJPG 1280x720 @ 30.00 i/s", 0);
        let read: Vec<bool> = announced(&FakeNode(Rc::new(RefCell::new(uvc()))))
            .unwrap()
            .iter()
            .map(readable)
            .collect();
        assert_eq!(read, [true; 5]);
        // Rien de lisible : le refus ordinaire.
        let (e, _) = refusal(small(H264, 640, 480, Vec::new()), &recommended());
        assert!(e.contains("aucun type de média"), "{e}");
    }

    #[test]
    fn what_the_driver_changes_or_refuses_is_said_and_leaves_the_controls_alone() {
        let with = |f: fn(&mut Cam)| {
            let mut c = small(YUYV, 640, 480, Vec::new());
            f(&mut c);
            let (e, c) = refusal(c, &recommended());
            let c = c.borrow();
            assert_eq!(c.exposure(), (3, 333, 1), "{e}");
            assert!(!c.streaming, "{e}");
            e
        };
        let has = |e: String, t: &str| assert!(e.contains(t), "{e}");
        has(with(|c| c.adjust = |p| p.width = 320), "donne YUY2 320x480");
        has(with(|c| c.adjust = |p| p.pixelformat = MJPEG), "donne MJPG");
        has(with(|c| c.adjust = |p| p.field = 4), "entrelacées");
        has(
            with(|c| c.adjust = |p| p.bytesperline = 640),
            "pas de ligne",
        );
        has(with(|c| c.fail = vec![("SetFormat", EBUSY)]), "occupée");
        has(
            with(|c| c.fail = vec![("RequestBuffers", EBUSY)]),
            "occupée",
        );
        has(with(|c| c.fail = vec![("QueryBuffer", EINVAL)]), "tampon");
        has(with(|c| c.give = Some(0)), "n'en donne aucun");
        has(with(|c| c.fail = vec![("StreamOn", ENOSPC)]), "bande USB");
    }

    #[test]
    fn a_rate_that_cannot_be_set_does_not_stop_the_capture() {
        let rate = |f: fn(&mut Cam)| {
            let mut c = small(YUYV, 640, 480, Vec::new());
            f(&mut c);
            let (s, _) = Fake::one(c);
            let w = open(&s, &recommended()).unwrap();
            let text = w.desc().extra["cadence_demandee"].as_str().unwrap().into();
            (w.desc().fps_nominal, text)
        };
        let (fps, t): (_, String) = rate(|_| {});
        assert_eq!((fps, t.as_str()), (Some(30.0), "acceptée, 30.00 i/s relus"));
        let (fps, t): (_, String) = rate(|c| c.fail = vec![("SetParm", EINVAL)]);
        assert!(fps == Some(30.0) && t.starts_with("refusée"), "{t}");
        let (_, t): (_, String) = rate(|c| c.parm = None);
        assert!(t.starts_with("laissée"), "{t}");
        let (_, t): (_, String) = rate(|c| c.fail = vec![("GetParm", ENOTTY)]);
        assert!(t.starts_with("non réglable"), "{t}");
    }

    // --- Images ---

    /// Images de référence dans les trois formats, avec et sans remplissage de fin de rangée : la
    /// luminance sort à l'octet près, la chrominance et le remplissage jamais.
    #[test]
    fn luminance_is_exact_in_the_three_formats() {
        let (w, h) = (6usize, 4usize);
        let want: Vec<u8> = (0..w * h).map(|k| (k * 9 + 1) as u8).collect();
        for (format, row, pad) in [
            (YUYV, 12, 0),
            (YUYV, 12, 4),
            (NV12, 6, 0),
            (NV12, 6, 2),
            (GREY, 6, 0),
            (GREY, 6, 2),
        ] {
            let mut image = Vec::new();
            for y in want.chunks_exact(w) {
                match format {
                    YUYV => image.extend(y.iter().flat_map(|v| [*v, 0xEE])),
                    _ => image.extend(y),
                }
                image.extend(vec![0xEE; pad]);
            }
            if format == NV12 {
                image.extend(vec![0xEE; (row + pad) * h / 2]);
            }
            let mut c = small(
                format,
                w as u32,
                h as u32,
                vec![Event::Image(7, 1_000_000, MONO, image)],
            );
            if pad == 4 {
                c.adjust = |p| p.bytesperline += 4;
            } else if pad == 2 {
                c.adjust = |p| p.bytesperline += 2;
            }
            let (s, c) = Fake::one(c);
            let mut cam = open(&s, &CaptureRequest::default()).unwrap();
            let (got, e) = read_all_images(&mut cam, &c);
            assert_eq!(e, None);
            assert_eq!(got.len(), 1);
            assert_eq!(got[0].1, want, "{} pas +{pad}", format_name(format));
            assert_eq!(cam.desc().output_subtype, format_name(format));
        }
    }

    fn grey(seq: u32, us: i64) -> Event {
        Event::Image(seq, us, MONO, vec![seq as u8; 4])
    }

    #[test]
    fn timestamps_and_lost_images_come_from_the_driver() {
        let events = vec![
            Event::Nothing,
            grey(u32::MAX - 1, 4_000_000),
            Event::Interrupted,
            grey(u32::MAX, 4_033_333),
            // Trois images manquent, à cheval sur le retour à zéro du compteur.
            grey(3, 4_166_666),
            // Numéro répété puis en recul : pertes laissées aux horodatages.
            grey(3, 4_200_000),
            grey(1, 4_233_333),
            grey(2, 4_266_666),
        ];
        let (s, c) = Fake::one(small(GREY, 2, 2, events));
        let mut w = open(&s, &CaptureRequest::default()).unwrap();
        let (got, e) = read_all_images(&mut w, &c);
        assert_eq!(e, None);
        let seen: Vec<_> = got
            .iter()
            .map(|(m, _)| (m.declared_dropped, m.signalled_gaps))
            .collect();
        assert_eq!(
            seen,
            [
                (None, 0),
                (None, 0),
                (Some(3), 1),
                (None, 0),
                (None, 0),
                (None, 0),
            ]
        );
        assert_eq!(got[1].0.source_ts_ns, Some(4_033_333_000));
        assert_eq!(got[1].0.sample_time_ns, Some(33_333_000));
        assert_eq!(got[1].0.host_latency_ns, Some(966_667_000));
        let f = w.finish();
        assert_eq!(f["echantillons"], 6);
        assert_eq!(f["images_perdues_par_sequence"], 3);
        assert_eq!(f["trous_de_sequence"], 1);
        assert_eq!(f["sequences_inutilisables"], 2);
        assert!(w.desc().timestamp_origin.contains("CLOCK_MONOTONIC"));
    }

    /// Horloge du pilote inconnue : temps relatif, sans latence ; exigée, elle manque.
    #[test]
    fn an_unknown_driver_clock_is_never_passed_as_the_driver_timestamp() {
        let run = |choice| {
            let events = vec![
                Event::Image(0, 9_000_000, 0, vec![0; 4]),
                Event::Image(1, 9_040_000, 0, vec![0; 4]),
            ];
            let (s, c) = Fake::one(small(GREY, 2, 2, events));
            let req = CaptureRequest {
                timestamps: choice,
                ..CaptureRequest::default()
            };
            let mut w = open(&s, &req).unwrap();
            let (got, _) = read_all_images(&mut w, &c);
            assert!(got.iter().all(|(m, _)| m.host_latency_ns.is_none()));
            let ts: Vec<_> = got.iter().map(|(m, _)| m.source_ts_ns).collect();
            (ts, w.finish()["origine_horodatage"].clone())
        };
        let (ts, origin) = run(TsChoice::Auto);
        assert_eq!(ts, [Some(0), Some(40_000_000)]);
        assert!(origin.as_str().unwrap().contains("repli"), "{origin}");
        assert_eq!(run(TsChoice::Device).0, [None, None]);
        assert_eq!(run(TsChoice::Sample).0, [Some(0), Some(40_000_000)]);
    }

    /// Image abîmée, trop courte, vide ou dans un tampon inconnu : écartée sans panique. Son tampon
    /// est rendu et la suivante la compte comme perdue.
    #[test]
    fn unreadable_images_are_skipped_and_counted() {
        let events = vec![
            grey(0, 1_000_000),
            Event::Image(1, 1_033_000, MONO | BUF_FLAG_ERROR, vec![1; 4]),
            Event::Image(2, 1_066_000, MONO, vec![2; 3]),
            Event::Image(3, 1_100_000, MONO, Vec::new()),
            grey(4, 1_133_000),
            grey(5, 1_166_000),
            grey(6, 1_200_000),
        ];
        let (s, c) = Fake::one(small(GREY, 2, 2, events));
        let mut w = open(&s, &CaptureRequest::default()).unwrap();
        let (got, e) = read_all_images(&mut w, &c);
        assert_eq!(e, None);
        let lost: Vec<_> = got.iter().map(|(m, _)| m.declared_dropped).collect();
        assert_eq!(lost, [None, Some(3), None, None]);
        assert_eq!(c.borrow().queued.len(), DEFAULT_BUFFERS as usize);
        let f = w.finish();
        assert_eq!(f["images_illisibles"], 3);
        assert!(f["derniere_erreur_image"].is_string(), "{f}");

        let (s, c) = Fake::one(small(GREY, 2, 2, vec![Event::Stray]));
        let mut w = open(&s, &CaptureRequest::default()).unwrap();
        let (_, e) = read_all_images(&mut w, &c);
        assert!(e.unwrap().contains("tampon rendu"));
    }

    fn mjpeg(seq: u32, data: Vec<u8>) -> Event {
        Event::Image(seq, 1_000_000 + 33_333 * i64::from(seq), MONO, data)
    }

    /// Images MJPEG d'une caméra : luminance rendue, sous-types et temps de décodage publiés. Un pas de
    /// ligne sans rapport, que certains pilotes donnent en MJPEG, ne gêne pas.
    #[test]
    fn mjpeg_images_are_decoded_to_luminance() {
        let (w, h) = (50, 38);
        let luma = [scene(w, h, 5), scene(w, h, 20)];
        let events = luma
            .iter()
            .zip(0..)
            .map(|(l, k)| {
                let d = Jpeg {
                    tables: k == 0,
                    ..Jpeg::new(w, h, l)
                }
                .encode();
                mjpeg(k, d)
            })
            .collect();
        let (s, c) = Fake::one(small(MJPEG, w as u32, h as u32, events));
        let mut cam = open(&s, &CaptureRequest::default()).unwrap();
        let (got, e) = read_all_images(&mut cam, &c);
        assert_eq!((got.len(), e), (2, None));
        for ((_, got), want) in got.iter().zip(&luma) {
            assert_eq!(got.len(), w * h);
            if DECODES {
                assert!(got.iter().zip(want).all(|(a, b)| a.abs_diff(*b) <= 2));
            }
        }
        let d = cam.desc();
        assert_eq!(
            (d.native_subtype.as_str(), d.output_subtype.as_str()),
            ("MJPG", "Y8")
        );
        assert!(d.conversion.contains("luminance seule"));
        assert!(d.extra["pas_de_ligne"].is_null());
        let f = cam.finish();
        assert_eq!(f["decodage_mjpeg"]["images"], 2);
        assert!(f["decodage_mjpeg"]["maximum_ms"].as_f64().unwrap() >= 0.0);
        assert_eq!(f["images_illisibles"], 0);
    }

    /// Image MJPEG vide, coupée, quelconque, d'une autre taille, géante ou signalée abîmée : comptée et
    /// sautée, la suivante la compte comme perdue et la réception continue.
    #[test]
    fn unreadable_mjpeg_images_are_skipped_and_counted() {
        let (w, h) = (48, 32);
        let luma = scene(w, h, 20);
        let good = Jpeg::new(w, h, &luma).encode();
        let other = Jpeg::new(h, w, &luma).encode();
        let sof = good.windows(2).position(|w| w == [0xff, 0xc0]).unwrap();
        let mut giant = good.clone();
        giant[sof + 5..sof + 9].fill(0xff);
        let bad = [
            Vec::new(),
            good[..sof + 6].to_vec(),
            vec![0; 500],
            vec![0xff; 500],
            other,
            giant,
        ];
        let n = bad.len() as u32;
        let mut events = vec![mjpeg(0, good.clone())];
        events.extend((1..).zip(bad).map(|(k, d)| mjpeg(k, d)));
        events.push(Event::Image(
            n + 1,
            2_000_000,
            MONO | BUF_FLAG_ERROR,
            good.clone(),
        ));
        events.push(mjpeg(n + 2, good));
        let (s, c) = Fake::one(small(MJPEG, w as u32, h as u32, events));
        let mut cam = open(&s, &CaptureRequest::default()).unwrap();
        let (got, e) = read_all_images(&mut cam, &c);
        assert_eq!(e, None);
        let lost: Vec<_> = got.iter().map(|(m, _)| m.declared_dropped).collect();
        assert_eq!(lost, [None, Some(u64::from(n) + 1)]);
        assert_eq!(c.borrow().queued.len(), DEFAULT_BUFFERS as usize);
        let f = cam.finish();
        assert_eq!(f["images_illisibles"], n + 1);
        assert_eq!(f["decodage_mjpeg"]["images"], 2);
    }

    /// Trop d'images illisibles de suite, en MJPEG comme en format natif : erreur claire et commandes
    /// remises. Une seule image lisible remet le compte à zéro.
    #[test]
    fn too_many_unreadable_images_in_a_row_end_the_capture() {
        let good = Jpeg::new(48, 32, &scene(48, 32, 20)).encode();
        for (format, good) in [(MJPEG, good), (GREY, vec![9; 48 * 32])] {
            let almost = MAX_BAD_IMAGES - 1;
            let mut events: Vec<Event> = (0..almost).map(|k| mjpeg(k, vec![7; 20])).collect();
            events.push(mjpeg(almost, good));
            events.extend((1..=MAX_BAD_IMAGES).map(|k| mjpeg(almost + k, vec![7; 20])));
            let (s, c) = Fake::one(small(format, 48, 32, events));
            let mut w = open(&s, &recommended()).unwrap();
            let (got, e) = read_all_images(&mut w, &c);
            assert_eq!(got.len(), 1);
            let e = e.unwrap();
            assert!(
                e.contains("ne livre pas d'image lisible (150 de suite)")
                    && !e.contains("--format"),
                "{e}"
            );
            let f = w.finish();
            assert_eq!(f["images_illisibles"], almost + MAX_BAD_IMAGES);
            assert!(f["derniere_erreur_image"].is_string());
            assert_eq!(c.borrow().exposure(), (3, 333, 1), "commandes remises");
        }
    }

    /// MJPEG choisi mais illisible : l'erreur nomme un mode sans compression de la caméra et l'option qui
    /// le demande, et cette option donne bien ce mode.
    #[test]
    fn an_unreadable_mjpeg_camera_is_told_which_plain_format_to_try() {
        let mut cam = uvc();
        cam.events = (0..MAX_BAD_IMAGES).map(|k| mjpeg(k, vec![7; 20])).collect();
        let (s, c) = Fake::one(cam);
        let mut w = open(&s, &recommended()).unwrap();
        assert_eq!(w.desc().native_subtype, "MJPG");
        let e = read_all_images(&mut w, &c).1.unwrap();
        assert!(e.contains("pas une image JPEG"), "la cause : {e}");
        let mode = "YUY2 640x480 @ 30.00 i/s";
        assert!(e.contains(mode) && e.contains("--format yuy2,"), "{e}");
        drop(w);
        let args = ["--format", "yuy2"].map(String::from);
        let args = crate::args::parse(args).unwrap();
        let (s, _) = Fake::one(uvc());
        let w = open(&s, &args.capture).unwrap();
        assert_eq!(w.desc().extra["type_natif_choisi"], mode);
    }

    /// Le pilote choisit le nombre de tampons, plus petit ou plus grand que la demande : tous servent
    /// et sont rendus.
    #[test]
    fn the_driver_decides_how_many_buffers_there_are() {
        for given in [1, 2, 7] {
            let events = (0..20).map(|k| grey(k, 1_000_000 + 33_333 * i64::from(k)));
            let mut cam = small(GREY, 2, 2, events.collect());
            cam.give = Some(given);
            let (s, c) = Fake::one(cam);
            let mut w = open(&s, &CaptureRequest::default()).unwrap();
            assert_eq!(w.desc().extra["tampons"], given);
            let (got, e) = read_all_images(&mut w, &c);
            assert_eq!((got.len(), e), (20, None));
            assert_eq!(got[19].1, [19; 4]);
            assert_eq!(c.borrow().queued.len(), given as usize);
        }
    }

    #[test]
    fn a_stop_is_seen_even_when_no_image_comes() {
        let (s, c) = Fake::one(small(
            GREY,
            2,
            2,
            vec![Event::Nothing, Event::Nothing, Event::Interrupted],
        ));
        let mut w = open(&s, &CaptureRequest::default()).unwrap();
        let (got, e) = read_all_images(&mut w, &c);
        assert!(got.is_empty() && e.is_none());
        assert_eq!(w.finish()["attentes_sans_image"], 3);
        // Arrêt déjà demandé : aucune image n'est lue.
        c.borrow_mut().events.push_back(grey(0, 1));
        let r = w.next_frame(&mut Vec::new(), &AtomicBool::new(true));
        assert!(r.unwrap().is_none());
        assert_eq!(c.borrow().events.len(), 1);
    }

    #[test]
    fn a_passing_error_is_survived_and_a_lasting_one_ends_the_capture() {
        let mut events = vec![Event::Fault(EIO), Event::Fault(EAGAIN), grey(0, 1_000_000)];
        events.extend((0..MAX_TROUBLES).map(|_| Event::Fault(EIO)));
        let (s, c) = Fake::one(small(GREY, 2, 2, events));
        let mut w = open(&s, &recommended()).unwrap();
        let (got, e) = read_all_images(&mut w, &c);
        assert_eq!(got.len(), 1);
        assert!(e.unwrap().contains("ne répond plus"));
        assert_eq!(w.finish()["erreurs_du_pilote"], MAX_TROUBLES + 2);
        assert_eq!(c.borrow().exposure(), (3, 333, 1), "commandes remises");
    }

    /// Débranchement vu par l'attente, par le retrait ou au rendu du tampon : erreur lisible, bilan
    /// qui dit que rien n'a pu être rétabli, destruction sans panique.
    #[test]
    fn unplugging_ends_the_capture_without_a_panic() {
        for last in [
            Event::Unplug,
            Event::Fault(ENODEV),
            Event::LastImage(vec![0; 4]),
        ] {
            let on_dequeue = matches!(last, Event::Fault(_));
            let (s, c) = Fake::one(small(GREY, 2, 2, vec![grey(0, 1_000_000), last]));
            let mut w = open(&s, &recommended()).unwrap();
            let (got, e) = read_all_images(&mut w, &c);
            assert_eq!(got.len(), 1);
            assert_eq!(e.as_deref(), Some(UNPLUGGED));
            c.borrow_mut().gone = true;
            let f = w.finish();
            for key in ["pose_100us", "gain"] {
                let r = &f["commandes_retablies"][key];
                assert_eq!(r["retablie"], false, "{f}");
                assert!(r["motif"].as_str().unwrap().contains("débranchée"), "{f}");
            }
            assert!(
                w.next_frame(&mut Vec::new(), &AtomicBool::new(false))
                    .is_err()
                    || on_dequeue
            );
            drop(w);
        }
    }

    // --- Commandes ---

    /// Réglages recommandés, puis remise en état exacte : mode de pose, valeur et priorité. La
    /// caméra factice refuse, comme le pilote UVC, d'écrire la pose hors du mode manuel : l'ordre
    /// des écritures est donc éprouvé.
    #[test]
    fn exposure_and_gain_are_set_then_put_back_exactly() {
        let (s, c) = Fake::one(small(GREY, 2, 2, vec![grey(0, 1_000_000)]));
        let mut w = open(&s, &recommended()).unwrap();
        assert_eq!(c.borrow().exposure(), (1, 78, 0), "7,8 ms");
        assert_eq!(c.borrow().value(CID_GAIN), 128);
        let x = &w.desc().extra;
        let asked = &x["commandes_demandees"]["pose_100us"];
        assert_eq!(asked["appel"], "acceptée", "{x}");
        assert!(asked["demandee"].as_str().unwrap().contains("-7"));
        assert!(asked["demandee_au_pilote"].as_str().unwrap().contains("78"));
        let before = &x["commandes_avant"]["pose_100us"];
        assert_eq!(before["mode"], "auto");
        assert_eq!(before["pilote"]["mode_exact"], 3);
        assert_eq!(before["pilote"]["priorite_a_l_exposition"], 1);
        assert_eq!(
            x["commandes_avant"]["mise_au_point"],
            "propriété non exposée par le pilote"
        );
        read_all_images(&mut w, &c);
        let f = w.finish();
        assert_eq!(f["commandes_retablies"]["pose_100us"]["retablie"], true);
        assert_eq!(
            f["commandes_retablies"]["pose_100us"]["relue"]["valeur"],
            333
        );
        assert_eq!(c.borrow().exposure(), (3, 333, 1));
        assert_eq!(c.borrow().value(CID_GAIN), 64);
        let calls = c.borrow().log.len();
        drop(w);
        let c = c.borrow();
        assert_eq!(c.log[calls..], ["flux arrêté"], "rien refait");
        assert_eq!(c.log[0], "flux démarré");
    }

    /// Source abandonnée sans bilan, ou panique : commandes remises, avant l'arrêt du flux.
    #[test]
    fn dropping_the_source_puts_the_controls_back_even_during_a_panic() {
        for panics in [false, true] {
            let (s, c) = Fake::one(small(GREY, 2, 2, Vec::new()));
            let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                let _w = open(&s, &recommended()).unwrap();
                assert_eq!(c.borrow().exposure(), (1, 78, 0));
                if panics {
                    panic!("panique simulée pendant la réception");
                }
            }));
            assert_eq!(r.is_err(), panics);
            let c = c.borrow();
            assert_eq!(c.exposure(), (3, 333, 1));
            assert_eq!(c.value(CID_GAIN), 64);
            assert_eq!(c.log.last().unwrap(), "flux arrêté");
        }
    }

    fn controls(cam: Cam) -> (ControlGuard<Controls<FakeNode>>, Shared) {
        let c = Rc::new(RefCell::new(cam));
        let node = Rc::new(FakeNode(c.clone()));
        (ControlGuard::new(Controls::new(node)), c)
    }

    /// Valeur refusée après le passage en manuel : le mode et la priorité reviennent, la commande est
    /// publiée comme refusée et rien n'est à rétablir.
    #[test]
    fn a_half_applied_control_is_undone() {
        let mut cam = uvc();
        cam.refuse = vec![(CID_EXPOSURE_ABSOLUTE, 78, EIO)];
        let (mut g, c) = controls(cam);
        let a = g.apply(&[(Prop::Exposure, crate::recommended::EXPOSURE)]);
        let call = a["pose_100us"]["appel"].as_str().unwrap();
        assert!(call.starts_with("refusée : valeur 78"), "{call}");
        assert_eq!(c.borrow().exposure(), (3, 333, 1));
        assert!(g.restore().is_string());

        // Le retour échoue aussi : dit, puis tenté de nouveau à la destruction.
        c.borrow_mut().refuse.push((CID_EXPOSURE_AUTO, 3, EBUSY));
        let a = g.apply(&[(Prop::Exposure, crate::recommended::EXPOSURE)]);
        let call = a["pose_100us"]["appel"].as_str().unwrap();
        assert!(call.contains("retour à l'état d'avant incomplet"), "{call}");
        assert_eq!(c.borrow().exposure().0, 1);
        c.borrow_mut().refuse.clear();
        drop(g);
        assert_eq!(c.borrow().exposure(), (3, 333, 1));
    }

    /// Priorité refusée : la pose est réglée quand même, et tout revient.
    #[test]
    fn a_refused_priority_does_not_cost_the_exposure() {
        let mut cam = uvc();
        cam.refuse = vec![(CID_EXPOSURE_AUTO_PRIORITY, 0, EACCES)];
        let (mut g, c) = controls(cam);
        let a = g.apply(&[(Prop::Exposure, crate::recommended::EXPOSURE)]);
        assert_eq!(a["pose_100us"]["appel"], "acceptée");
        assert_eq!(c.borrow().exposure(), (1, 78, 1));
        g.restore();
        assert_eq!(c.borrow().exposure(), (3, 333, 1));
    }

    /// Un rétablissement refusé est publié ; ce qui peut l'être est tout de même remis.
    #[test]
    fn a_refused_restore_is_reported_and_the_rest_is_put_back() {
        let (mut g, c) = controls(uvc());
        g.apply(&[(Prop::Exposure, crate::recommended::EXPOSURE)]);
        c.borrow_mut()
            .refuse
            .push((CID_EXPOSURE_ABSOLUTE, 333, EIO));
        let r = g.restore();
        assert_eq!(r["pose_100us"]["retablie"], false, "{r}");
        assert_eq!(c.borrow().exposure(), (3, 78, 1));
    }

    /// Chaque état d'avant possible de la pose est retrouvé à l'identique, après une pose manuelle
    /// comme après un passage en automatique qui déplace la valeur.
    #[test]
    fn every_previous_exposure_state_is_put_back() {
        for mode in 0..=3 {
            for ctl in [Ctl::Manual(-7), Ctl::Auto] {
                let mut cam = uvc();
                cam.ctrls
                    .insert(CID_EXPOSURE_AUTO, menu(&[0, 1, 2, 3], 3, mode));
                let (mut g, c) = controls(cam);
                g.apply(&[(Prop::Exposure, ctl)]);
                let auto = matches!(c.borrow().value(CID_EXPOSURE_AUTO), 0 | 3);
                assert_eq!(auto, ctl == Ctl::Auto, "depuis {mode}");
                if auto && matches!(mode, 1 | 2) {
                    let mut c = c.borrow_mut();
                    c.ctrls.get_mut(&CID_EXPOSURE_ABSOLUTE).unwrap().value = 900;
                }
                g.restore();
                assert_eq!(c.borrow().exposure(), (mode, 333, 1), "{ctl:?}");
            }
        }
    }

    #[test]
    fn cameras_with_fewer_controls_are_handled() {
        let apply = |cam: Cam, p: Prop, ctl: Ctl| {
            let (mut g, c) = controls(cam);
            let a = g.apply(&[(p, ctl)]);
            let (_, a) = a.as_object().unwrap().iter().next().unwrap();
            (a["appel"].as_str().unwrap().to_string(), g, c)
        };
        let near = crate::recommended::EXPOSURE;
        // Pose sans commande de mode : toujours manuelle.
        let mut cam = uvc();
        cam.ctrls.remove(&CID_EXPOSURE_AUTO);
        cam.ctrls.remove(&CID_EXPOSURE_AUTO_PRIORITY);
        let (a, mut g, c) = apply(cam, Prop::Exposure, near);
        assert_eq!(a, "acceptée");
        assert_eq!(c.borrow().value(CID_EXPOSURE_ABSOLUTE), 78);
        g.restore();
        assert_eq!(c.borrow().value(CID_EXPOSURE_ABSOLUTE), 333);
        // Aucun mode manuel, ou valeur en lecture seule : laissée telle quelle.
        let mut cam = uvc();
        cam.ctrls.insert(CID_EXPOSURE_AUTO, menu(&[3], 3, 3));
        let (a, _, c) = apply(cam, Prop::Exposure, near);
        assert!(a.contains("réglage manuel non annoncé"), "{a}");
        assert!(c.borrow().log.is_empty());
        let mut cam = uvc();
        cam.ctrls.get_mut(&CID_GAIN).unwrap().flags = CTRL_FLAG_READ_ONLY;
        let (a, _, _) = apply(cam, Prop::Gain, Ctl::ManualMax);
        assert!(a.contains("réglage manuel non annoncé"), "{a}");
        // Commande hors service : comme absente.
        let mut cam = uvc();
        cam.ctrls.get_mut(&CID_GAIN).unwrap().flags = CTRL_FLAG_DISABLED;
        let (a, _, _) = apply(cam, Prop::Gain, Ctl::ManualMax);
        assert!(a.contains("non exposée"), "{a}");
        // Pose la plus courte de la caméra au-dessus de 15,6 ms : laissée telle quelle.
        let mut cam = uvc();
        cam.ctrls
            .insert(CID_EXPOSURE_ABSOLUTE, int(200, 2047, 250, 333));
        let (a, _, c) = apply(cam, Prop::Exposure, near);
        assert!(a.contains("au plus égale à 156"), "{a}");
        assert_eq!(c.borrow().exposure(), (3, 333, 1));
        // Mise au point automatique, puis fixe, puis rendue.
        let mut cam = uvc();
        cam.ctrls.insert(CID_FOCUS_ABSOLUTE, int(0, 250, 0, 30));
        cam.ctrls.insert(CID_FOCUS_AUTO, boolean(1));
        let (a, mut g, c) = apply(cam, Prop::Focus, Ctl::Manual(120));
        assert_eq!(a, "acceptée");
        let focus = |c: &Shared| {
            let c = c.borrow();
            (c.value(CID_FOCUS_AUTO), c.value(CID_FOCUS_ABSOLUTE))
        };
        assert_eq!(focus(&c), (0, 120));
        g.restore();
        assert_eq!(focus(&c), (1, 30));
        // Automatique demandé là où il n'existe pas : refus, rien ne change.
        let (a, _, c) = apply(uvc(), Prop::Gain, Ctl::Auto);
        assert!(a.starts_with("refusée : aucun mode automatique"), "{a}");
        assert_eq!(c.borrow().value(CID_GAIN), 64);
    }

    #[test]
    fn exposure_requests_become_driver_units() {
        for (log2, units) in [
            (-7, 78),
            (-6, 156),
            (-5, 313),
            (-13, 1),
            (-20, 1),
            (0, 10_000),
            (i32::MIN, 1),
            (i32::MAX, i32::MAX),
        ] {
            assert_eq!(exposure_units(log2), units, "{log2}");
        }
    }

    // --- Réception complète ---

    fn receive(cam: &Shared, s: &Fake, dir: &std::path::Path) -> crate::rx::RunOutcome {
        let args = crate::args::Args {
            store: dir.join("magasin"),
            out: dir.join("recus"),
            quiet: true,
            ..crate::args::Args::default()
        };
        let mut w = open(s, &recommended()).unwrap();
        let stop = cam.borrow().stop.clone();
        crate::rx::run_with(&args, &mut w, &stop, &crate::rx::Console, Vec::new()).unwrap()
    }

    /// Débranchement pendant une réception entière : issue en erreur, bilan écrit.
    #[test]
    fn an_unplugged_camera_ends_a_reception_with_a_report() {
        let d = crate::sim::tests::tmp("v4l2-debranchee");
        let mut events: Vec<Event> = (0..5)
            .map(|k| {
                let us = 1_000_000 + 33_333 * i64::from(k);
                Event::Image(k + u32::from(k > 2), us, MONO, vec![90; 640 * 360])
            })
            .collect();
        events.push(Event::Unplug);
        let (s, c) = Fake::one(small(GREY, 640, 360, events));
        let r = receive(&c, &s, &d);
        assert_eq!(r.code, crate::rx::exit::ERROR);
        assert_eq!(r.capture_error.as_deref(), Some(UNPLUGGED));
        assert_eq!((r.images, r.lost), (5, 1));
        let j: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&r.bilan).unwrap()).unwrap();
        assert_eq!(j["source"]["fin"]["images_perdues_par_sequence"], 1);
        assert_eq!(j["capture"]["erreur"], UNPLUGGED);
        std::fs::remove_dir_all(&d).unwrap();
    }

    /// Fichier reconstruit à travers le faux pilote : un jeu de la caméra synthétique est rejoué en
    /// YUYV, ou en MJPEG 4:2:2 sans tables de Huffman si `VQ_ESSAI_JPEG` donne la compression
    /// ([`Jpeg::quant`]) (SIMULATION). Le jeu est à fabriquer (`vorqalux-lab fast-synth`), d'où l'essai
    /// à part : `VQ_ESSAI_JEU=DOSSIER cargo test -p vq-webcam-rx --release -- --ignored fake_driver`.
    #[test]
    #[ignore = "demande un jeu vqlab-capture-1 donné par VQ_ESSAI_JEU"]
    fn a_file_is_received_through_the_fake_driver() {
        let set = std::env::var("VQ_ESSAI_JEU").expect("VQ_ESSAI_JEU : dossier du jeu");
        let sim = crate::sim::SimSource::open(std::path::Path::new(&set), Some(1.0)).unwrap();
        let (w, h) = (sim.desc().width, sim.desc().height);
        let d = crate::sim::tests::tmp("v4l2-jeu");
        let quant = std::env::var("VQ_ESSAI_JPEG").ok();
        let format = if quant.is_some() { MJPEG } else { YUYV };
        let mut cam = small(format, w, h, Vec::new());
        cam.quant = quant.map_or(0, |q| q.parse().expect("VQ_ESSAI_JPEG : nombre"));
        cam.set = Some(sim);
        let (s, c) = Fake::one(cam);
        let r = receive(&c, &s, &d);
        println!("{} ; {} images, {} perdues", r.verdict, r.images, r.lost);
        let bilan = std::fs::read_to_string(&r.bilan).unwrap();
        let j: serde_json::Value = serde_json::from_str(&bilan).unwrap();
        println!("décodage MJPEG : {}", j["source"]["fin"]["decodage_mjpeg"]);
        assert_eq!(r.code, crate::rx::exit::OK, "{}", r.verdict);
        assert_eq!(c.borrow().exposure(), (3, 333, 1));
        std::fs::remove_dir_all(&d).unwrap();
    }
}
