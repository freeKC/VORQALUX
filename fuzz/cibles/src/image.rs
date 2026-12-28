//! De l'image de caméra au fichier : contrats d'image, détection, démodulation P0 et FF1, décodage
//! MJPEG d'une webcam.
//!
//! Une image entière fait des centaines de kilooctets : [`cible_image_ff1`] et [`cible_image_p0`]
//! lisent donc une suite courte de retouches, appliquées à des images rendues par l'émetteur réel.
//! [`cible_image_brute`] prend au contraire ses pixels dans l'entrée.

use std::cell::RefCell;

use vq_fast::ff1::{Ff1Receiver, Ff1ReceiverConfig, TrackingOptions};
use vq_fast::front::FrameInput;
use vq_ff1::header::message_bits;
use vq_ff1::layout::{FrameLayout, HEADER_COLS};
use vq_ff1::{Ff1CodeSet, Ff1Header, Ff1Renderer};
use vq_frame::{CropRect, FrameLease, FrameMeta, SourceKind};
use vq_phy::demod::{CaptureStatus, DemodConfig, Demodulator};
use vq_phy::profile::{Lane, TILE_COUNT};
use vq_rx::ff1::Ff1Ingest;

use crate::emetteur::{etat_p0, film, image_p0, Film, CONTENUS, ECRAN_P0, ETATS, FILMS};
use crate::lecture::{Alea, Lecture};
use crate::transport::{accorde, publie, recepteur};

/// Image en cours de retouche.
struct Toile {
    px: Vec<u8>,
    l: usize,
    h: usize,
}

impl Toile {
    fn rectangle(&mut self, x: usize, y: usize, l: usize, h: usize, mut f: impl FnMut(u8) -> u8) {
        for r in y.min(self.h)..(y + h).min(self.h) {
            for p in &mut self.px[r * self.l + x.min(self.l)..r * self.l + (x + l).min(self.l)] {
                *p = f(*p);
            }
        }
    }

    /// Retouche commune à FF1 et à P0.
    fn retouche(&mut self, l: &mut Lecture<'_>) {
        let (w, h) = (self.l, self.h);
        let mut part = |n: usize| usize::from(l.u8()) * n / 255;
        match part(7) {
            // Aplat, inversion ou bruit dans un rectangle.
            0..=2 => {
                let (x, y, dl, dh) = (part(w), part(h), part(w), part(h));
                let (genre, v) = (l.u8() % 3, l.u8());
                let mut alea = Alea::new(l.u64());
                self.rectangle(x, y, dl, dh, |p| match genre {
                    0 => v,
                    1 => !p,
                    _ => p.saturating_add((alea.u64() % (u64::from(v) + 1)) as u8),
                });
            }
            // Contraste et niveau.
            3 => {
                let (gain, base) = (u32::from(l.u8()), u32::from(l.u8()));
                for p in &mut self.px {
                    *p = (u32::from(*p) * gain / 128 + base / 4).min(255) as u8;
                }
            }
            // Translation, bord gris.
            4 | 5 => {
                let (dx, dy) = (isize::from(l.u8() as i8), isize::from(l.u8() as i8));
                let avant = self.px.clone();
                for (i, p) in self.px.iter_mut().enumerate() {
                    let (x, y) = ((i % w) as isize - dx, (i / w) as isize - dy);
                    let dedans = x >= 0 && y >= 0 && x < w as isize && y < h as isize;
                    *p = if dedans {
                        avant[y as usize * w + x as usize]
                    } else {
                        128
                    };
                }
            }
            // Demi-tour ou miroir.
            _ => {
                if l.oui() {
                    self.px.reverse();
                } else {
                    self.px.chunks_exact_mut(w).for_each(<[u8]>::reverse);
                }
            }
        }
    }

    /// Repeint un bandeau FF1 (0 : haut, 1 : bas).
    fn bandeau(&mut self, trame: &FrameLayout, lequel: usize, message: &[u8; 20]) {
        let (r, m) = (trame.header[lequel], trame.module as usize);
        for (i, blanc) in message_bits(message).into_iter().enumerate() {
            let (c, g) = (i % HEADER_COLS as usize, i / HEADER_COLS as usize);
            let v = if blanc { 255 } else { 0 };
            self.rectangle(r.x0 as usize + c * m, r.y0 as usize + g * m, m, m, |_| v);
        }
    }
}

/// Message de bandeau : celui de l'état, un ou plusieurs octets changés, ou vingt octets bruts.
/// Son CRC et son code de Reed-Solomon sont toujours justes.
fn message(l: &mut Lecture<'_>, entete: &Ff1Header) -> [u8; 20] {
    let mut m = entete.to_message();
    match l.u8() % 4 {
        0 => m = l.tableau(),
        // Compteur seul : états fantômes, reculs, sauts.
        1 => m[8..12].copy_from_slice(&l.tableau::<4>()),
        _ => {
            l.altere(&mut m, 3);
        }
    }
    m
}

/// État entièrement forgé : bandeau d'une session réelle, charges quelconques mais bien codées.
fn etat_forge(l: &mut Lecture<'_>, f: &Film) -> (u32, Vec<u8>) {
    let compteur = l.u32();
    let t = l.parmi(f.geos.len());
    let mut rendu =
        Ff1Renderer::new_typed(f.geos.clone(), f.entete.flags, f.entete.tag).expect("rendu");
    let geo = &f.geos[t];
    let charges: Vec<Vec<u8>> = (0..geo.capacity.blocks)
        .map(|_| {
            let n = l.parmi(300);
            let mut p = l.octets(n).to_vec();
            p.resize(geo.payload_len(), 0);
            p
        })
        .collect();
    let refs: Vec<&[u8]> = charges.iter().map(Vec::as_slice).collect();
    let img = rendu.render_typed(t, compteur, &refs).expect("image");
    (compteur, img.to_vec())
}

/// Images d'une session FF1 réelle, retouchées, jusqu'au fichier publié : front, assemblage,
/// étalonnage, LDPC, ingestion, récepteur persistant.
///
/// Propriétés : [`publie`] ; nombre d'états ouverts et mémoire des permutations bornés.
pub fn cible_image_ff1(data: &[u8]) {
    let mut l = Lecture::new(data);
    let mut config = Ff1ReceiverConfig::default();
    let choix = l.u8();
    if choix & 1 == 1 {
        // Réglages du pipeline temps réel des applications.
        config.front.tracking = TrackingOptions::enabled();
        config.front.register_every = 2;
        config.skip_policy = true;
    }
    let mut optique = Ff1Receiver::new(config);
    let (rx, _st) = recepteur(&mut l);
    let mut ing = Ff1Ingest::new(rx, Ff1CodeSet::Decided);
    let mut f = film(l.parmi(FILMS));
    let mut instant = 0i64;
    for index in 0..1 + l.parmi(5) as u64 {
        if l.parmi(8) == 7 {
            f = film(l.parmi(FILMS));
        }
        let trame = f.geos[0].layout.clone();
        let (mut entete, mut toile) = {
            let (c, px) = if l.parmi(8) == 7 {
                etat_forge(&mut l, &f)
            } else {
                f.etats[l.parmi(ETATS)].clone()
            };
            let (w, h) = f.taille;
            (
                Ff1Header {
                    counter: c,
                    ..f.entete
                },
                Toile { px, l: w, h },
            )
        };
        // Type de l'état : celui que porte la géométrie, sans conséquence en session à un type.
        entete.format = f.geos[l.parmi(f.geos.len())].format;
        for _ in 0..l.parmi(4) {
            match l.u8() % 4 {
                0 => {
                    let m = message(&mut l, &entete);
                    match l.u8() % 3 {
                        2 => {
                            toile.bandeau(&trame, 0, &m);
                            toile.bandeau(&trame, 1, &m);
                        }
                        b => toile.bandeau(&trame, usize::from(b), &m),
                    }
                }
                // Image à cheval sur deux états, de deux sessions à l'occasion.
                1 => {
                    let g = film(l.parmi(FILMS));
                    if g.taille == f.taille {
                        let rang = l.parmi(256) * toile.h / 256 * toile.l;
                        let autre = &g.etats[l.parmi(ETATS)].1;
                        toile.px[rang..].copy_from_slice(&autre[rang..]);
                    }
                }
                _ => toile.retouche(&mut l),
            }
        }
        // Dimensions déclarées fausses, tampon tronqué.
        let (mut w, mut h) = (toile.l, toile.h);
        match l.u8() {
            250 => w = usize::from(l.u16()),
            251 => h = usize::from(l.u16()),
            252 => (w, h) = (usize::MAX, l.parmi(4)),
            253 => toile.px.truncate(l.u32() as usize % toile.px.len()),
            254 => (w, h) = (h, w),
            _ => {}
        }
        instant = match l.u8() {
            0 => i64::MIN,
            1 => i64::MAX,
            2 => l.u64() as i64,
            _ => instant.saturating_add(66_666_667),
        };
        let pas = optique.push_frame(&FrameInput {
            index: if l.parmi(32) == 31 { l.u64() } else { index },
            ts: (l.u8() != 0).then_some(instant),
            dropped_before: if l.parmi(32) == 31 { l.u64() } else { 0 },
            luma: &toile.px,
            width: w,
            height: h,
        });
        // Une image refusée n'apporte rien ; son horodatage peut clore des états déjà observés.
        assert!(!pas.frame.invalid_image || pas.observed.is_empty());
        for etat in &pas.states {
            assert!(etat.report.decoded <= etat.report.blocks);
            ing.ingest_state(etat);
        }
        accorde(ing.receiver_mut());
    }
    for etat in &optique.flush() {
        ing.ingest_state(etat);
    }
    // Une session, une géométrie étrangère et celles qu'un état ouvert tient encore.
    let pi = optique.front().live_permutation_bytes();
    assert!(pi <= 3 * vq_ff1::geometry::SESSION_PERM_BYTES_BOUND, "{pi}");
    accorde(ing.receiver_mut());
    publie(ing.receiver_mut());
}

/// Image dont les pixels sont pris dans l'entrée, agrandis : détecteur de marqueurs, amorçage FF1
/// et démodulateur P0. Une image sans émission réelle ne rend aucun paquet P0.
pub fn cible_image_brute(data: &[u8]) {
    let mut l = Lecture::new(data);
    let colonnes = 1 + l.parmi(64);
    let pas = 1 + l.parmi(16);
    let brut = l.reste();
    let (w, h) = (colonnes * pas, brut.len().div_ceil(colonnes).min(64) * pas);
    let px: Vec<u8> = (0..w * h)
        .map(|i| {
            let (x, y) = (i % w / pas, i / w / pas);
            brut.get(y * colonnes + x).copied().unwrap_or(0)
        })
        .collect();
    let mut optique = Ff1Receiver::new(Ff1ReceiverConfig::default());
    for index in 0..2 {
        let s = optique.push_frame(&FrameInput {
            index,
            ts: Some(index as i64 * 66_666_667),
            dropped_before: 0,
            luma: &px,
            width: w,
            height: h,
        });
        assert!(s.frame.markers <= 0b1111);
    }
    optique.flush();
    let meta = FrameMeta::packed8(0, w as u32, h as u32, SourceKind::Synthetic);
    demodule(&px, &meta);
}

/// Démodulation P0 par un démodulateur gardé d'un appel à l'autre (ses tampons sont coûteux), sans
/// son suivi ; rend les paquets validés.
fn demodule(px: &[u8], meta: &FrameMeta) -> Vec<vq_wire::PacketV1> {
    thread_local! {
        static D: RefCell<Demodulator> = RefCell::new(Demodulator::new(DemodConfig::default()));
    }
    D.with(|d| {
        let mut d = d.borrow_mut();
        d.reset_tracking();
        let r = d.decode_capture(px, meta);
        assert!(r.observations.len() <= 4 * TILE_COUNT);
        assert!(r.observations.is_empty() || r.status == CaptureStatus::Locked);
        for o in &r.observations {
            o.packet.validate().expect("paquet validé");
            assert!(usize::from(o.tile) < TILE_COUNT && o.confidence <= 1000);
        }
        r.observations.into_iter().map(|o| o.packet).collect()
    })
}

/// Image d'un état P0 réel, dont des mots sont forgés, retouchée ; métadonnées quelconques ; les
/// paquets lus vont au récepteur persistant.
///
/// Propriété : [`publie`].
pub fn cible_image_p0(data: &[u8]) {
    let mut l = Lecture::new(data);
    let mut etat = etat_p0(l.parmi(CONTENUS));
    for _ in 0..l.parmi(6) {
        let (tuile, voie) = (l.parmi(TILE_COUNT), Lane::ALL[l.parmi(4)]);
        let mut mot = etat.word(tuile, voie).copied().unwrap_or([0; 96]);
        l.altere(&mut mot, 40);
        etat.set(tuile, voie, l.oui().then_some(mot));
    }
    let (w, h) = ECRAN_P0;
    let mut toile = Toile {
        px: image_p0(&etat),
        l: w as usize,
        h: h as usize,
    };
    for _ in 0..l.parmi(4) {
        toile.retouche(&mut l);
    }
    let mut meta = FrameMeta::packed8(0, w, h, SourceKind::Synthetic);
    if l.oui() {
        metadonnees(&mut l, &mut meta);
    }
    let (mut rx, _st) = recepteur(&mut l);
    let paquets = demodule(&toile.px, &meta);
    for p in &paquets {
        rx.ingest_v1(p);
    }
    accorde(&mut rx);
    for p in &paquets {
        rx.ingest_v1(p);
    }
    publie(&mut rx);
}

/// Change quelques champs de `meta`.
fn metadonnees(l: &mut Lecture<'_>, meta: &mut FrameMeta) {
    for _ in 0..1 + l.parmi(4) {
        match l.u8() % 8 {
            0 => meta.width = if l.oui() { l.u32() } else { u32::from(l.u8()) },
            1 => meta.height = if l.oui() { l.u32() } else { u32::from(l.u8()) },
            2 => meta.row_stride = l.u32() >> (l.u8() % 32),
            3 => meta.pixel_stride = l.u32() >> (l.u8() % 32),
            4 => meta.bit_depth = l.u8(),
            5 => meta.rotation_deg = [0, 90, 180, 270, l.u16()][l.parmi(5)],
            6 => meta.mirror = l.oui(),
            _ => {
                let mut v = || l.u32() >> (l.u8() % 32);
                meta.crop = Some(CropRect {
                    x: v(),
                    y: v(),
                    w: v(),
                    h: v(),
                });
            }
        }
    }
}

/// Description d'une image donnée par l'hôte : dimensions, pas de ligne et de pixel, profondeur,
/// rotation, recadrage ; le tampon est ce qui reste de l'entrée.
///
/// Propriétés : une description acceptée tient dans le tampon ; la copie de l'image et la lecture
/// de ses quatre coins restent alors dans les bornes.
pub fn cible_geometrie_image(data: &[u8]) {
    let mut l = Lecture::new(data);
    let (w, h) = (u32::from(l.u8()), u32::from(l.u8()));
    let mut meta = FrameMeta::packed8(l.u64(), w, h, SourceKind::PhoneCamera);
    metadonnees(&mut l, &mut meta);
    // Même description par l'entrée du runtime Android.
    let entree = vorqalux_rx::runtime::FrameInput {
        width: meta.width,
        height: meta.height,
        row_stride: meta.row_stride,
        pixel_stride: meta.pixel_stride,
        rotation_deg: meta.rotation_deg,
        timestamp_ns: Some(l.u64()),
        exposure_ns: None,
        iso: None,
        frame_duration_ns: None,
        readout_skew_ns: None,
    };
    let plan = l.reste();
    if entree.to_meta(0, plan.len()).is_ok() {
        assert!(u64::from(meta.width) * u64::from(meta.height) <= plan.len() as u64);
    }
    let besoin = meta.required_len();
    match FrameLease::new(meta.clone(), plan) {
        Ok(bail) => {
            assert!(besoin.expect("géométrie") <= plan.len());
            let (dx, dy) = (meta.width - 1, meta.height - 1);
            for (x, y) in [(0, 0), (dx, 0), (0, dy), (dx, dy)] {
                assert!(bail.sample(x, y).is_some());
            }
            assert_eq!(bail.sample(meta.width, 0), None);
            let mut copie = Vec::new();
            bail.copy_luma8(&mut copie).expect("copie");
            assert_eq!(copie.len(), meta.width as usize * meta.height as usize);
        }
        Err(_) => assert!(besoin.is_err() || besoin.is_ok_and(|n| n > plan.len())),
    }
}

/// Image MJPEG d'une webcam (Linux) : contrôle de l'en-tête, puis décodage par `zune-jpeg`.
///
/// Propriétés : une image acceptée a exactement la taille du mode négocié ; la bibliothèque ne
/// panique pas (le produit rattraperait la panique : ici, elle est rendue visible).
pub fn cible_mjpeg(data: &[u8]) {
    let mut l = Lecture::new(data);
    let (w, h) = (8 * (1 + l.parmi(16)) as u32, 8 * (1 + l.parmi(16)) as u32);
    let mut plan = Vec::new();
    let verdict = crate::mjpeg_linux::decode(l.reste(), w, h, &mut plan);
    match verdict {
        Ok(()) => assert_eq!(plan.len(), (w * h) as usize),
        Err(e) => assert!(
            !e.contains("le décodeur MJPEG a échoué"),
            "panique de zune-jpeg rattrapée"
        ),
    }
    assert!(plan.len() <= (w * h) as usize);
}
