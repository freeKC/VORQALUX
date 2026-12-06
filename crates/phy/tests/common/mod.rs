//! Outils communs des tests du démodulateur : états P0 porteurs de vrais paquets V1, écran
//! simulé, capture par `vq-sim`, comptage des paquets et des faux positifs.
#![allow(dead_code)]

use std::collections::HashSet;

use vq_phy::demod::CaptureReport;
use vq_phy::frame::{FrameMeta, SourceKind};
use vq_phy::profile::{Lane, TILE_COUNT};
use vq_phy::{FrameState, Modulator};
use vq_sim::{Channel, ChannelParams, LinearImage, LumaFrame, ScreenSource, StaticScreen};
use vq_wire::PacketV1;

/// Générateur déterministe (SplitMix64).
pub struct Rng(pub u64);

impl Rng {
    pub fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
}

/// Paquet émis : (tuile, voie, paquet).
pub type Emitted = (usize, Lane, PacketV1);

/// État où chaque tuile et chaque voie porte un vrai paquet V1 (données aléatoires, CRC et RS
/// valides). `inactive` : liste de (tuile, voie) laissées inactives.
pub fn packet_state(seed: u64, inactive: &[(usize, Lane)]) -> (FrameState, Vec<Emitted>) {
    let mut rng = Rng(seed);
    let mut tag = [0u8; 8];
    for b in tag.iter_mut() {
        *b = rng.next() as u8;
    }
    let mut state = FrameState::default();
    let mut emitted = Vec::new();
    for tile in 0..TILE_COUNT {
        for lane in Lane::ALL {
            if inactive.contains(&(tile, lane)) {
                continue;
            }
            let mut payload = [0u8; 32];
            for b in payload.iter_mut() {
                *b = rng.next() as u8;
            }
            let block = (rng.next() % 1000) as u32;
            let esi = (rng.next() % 0xff_ffff) as u32;
            let frag = (rng.next() % 8) as u8;
            let p = PacketV1::data(tag, block, esi, frag, payload).expect("paquet valide");
            state.set(tile, lane, Some(p.to_wire()));
            emitted.push((tile, lane, p));
        }
    }
    (state, emitted)
}

/// Image d'écran `w × h` en lumière linéaire : canvas P0 à l'échelle entière maximale, centré,
/// fond 0,5 (même placement que `ScreenLayout::fit`).
pub fn screen_image(state: &FrameState, w: u32, h: u32) -> LinearImage {
    let mut m = Modulator::new();
    let canvas = m.render(state).clone();
    let layout = Modulator::layout(w, h).expect("écran assez grand");
    let s = layout.scale;
    let (ox, oy) = (layout.offset_x, layout.offset_y);
    let (cw, ch) = (canvas.width(), canvas.height());
    LinearImage::from_fn(w, h, |x, y| {
        if x < ox || y < oy {
            return 0.5;
        }
        let (cx, cy) = ((x - ox) / s, (y - oy) / s);
        if cx >= cw || cy >= ch {
            return 0.5;
        }
        canvas.get(cx, cy).unwrap_or(0.5)
    })
    .expect("dimensions valides")
}

/// Une capture du canal pour un écran statique.
pub fn capture(params: &ChannelParams, screen: &LinearImage, index: u64) -> LumaFrame {
    let ch = Channel::new(params.clone(), screen.width, screen.height).expect("canal valide");
    ch.capture_once(&StaticScreen(screen.clone()), 0.25, index)
        .expect("capture")
}

/// Capture d'une source quelconque à l'instant `t0`.
pub fn capture_source(
    params: &ChannelParams,
    source: &dyn ScreenSource,
    t0: f64,
    index: u64,
) -> LumaFrame {
    let (w, h) = source.dimensions();
    let ch = Channel::new(params.clone(), w, h).expect("canal valide");
    ch.capture_once(source, t0, index).expect("capture")
}

/// Métadonnées d'une capture simulée (plan compact).
pub fn meta_of(f: &LumaFrame) -> FrameMeta {
    let mut m = FrameMeta::packed8(f.seq, f.width, f.height, SourceKind::Synthetic);
    m.row_stride = f.stride;
    m
}

/// Bilan d'un rapport contre les paquets émis.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Tally {
    /// Paquets valides par voie.
    pub per_lane: [usize; 4],
    /// Paquets rendus ne correspondant à aucun paquet émis (à la même tuile et voie).
    pub false_packets: usize,
}

impl Tally {
    pub fn total(&self) -> usize {
        self.per_lane.iter().sum()
    }
}

/// Compte les paquets du rapport ; un paquet est juste s'il est identique à celui émis dans la
/// même tuile et la même voie par l'un des états `emitted`.
pub fn tally(report: &CaptureReport, emitted: &[&[Emitted]]) -> Tally {
    let mut set = HashSet::new();
    for list in emitted {
        for &(tile, lane, p) in list.iter() {
            set.insert((tile, lane.index(), p));
        }
    }
    let mut t = Tally::default();
    for o in &report.observations {
        if set.contains(&(usize::from(o.tile), o.lane.index(), o.packet)) {
            t.per_lane[o.lane.index()] += 1;
        } else {
            t.false_packets += 1;
        }
    }
    t
}
