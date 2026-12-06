//! Lot L3, critère (f) (TEST) : entrées hostiles — bandeau corrompu, compteur qui recule
//! (nouvelle époque), géométrie annoncée incohérente, image tronquée ou absurde, charges de
//! longueur fausse, écran figé : erreurs propres, aucune panique, aucune croissance sans borne.

//!
//! Relectures adverses du lot L3 (corrigées, un test chacune) : changement de `M` ou d'écran en
//! cours de route (réamorçage), horodatages et `dropped_before` extrêmes (aucun débordement),
//! image à cheval sur deux sessions (aucun état fantôme), redémarrage de l'émetteur filmé en cours
//! d'image (une seule époque), session portée par chaque état décodé.
//!
//! Lot A5 (révision FF1-H « sessions à types mêlés », § 6) : bandeau au type inconnu, drapeaux
//! incohérents, type contraire à la table `T`, état observé avec deux types, alternance forgée
//! de deux sessions mêlées (mémoire des caches bornée), image à cheval sur deux sessions mêlées
//! (aucun état fantôme).

#[path = "common/ff1sim.rs"]
mod ff1sim;

use std::collections::HashMap;
use std::sync::Arc;

use ff1sim::{capture, input, payloads, Camera, MixedTx};
use vq_fast::ff1::decode::l1_pilot_config;
use vq_fast::ff1::front::REBOOTSTRAP_AFTER;
use vq_fast::ff1::geometry::FormatError;
use vq_fast::ff1::{
    BannerError, Ff1CodeSet, Ff1Format, Ff1Front, Ff1Geometry, Ff1Header, Ff1Receiver,
    Ff1ReceiverConfig, Ff1Renderer, Ff1StateDecoder, RenderError, StateDecoded, TypeEntry,
};
use vq_fast::front::{FrameInput, FrontOptions};
use vq_fast::layout::HEADER_COLS;
use vq_fast::{combine, Combine};

const TAG: [u8; 8] = *b"HOSTILE!";

fn format() -> Ff1Format {
    Ff1Format {
        width: 1280,
        height: 800,
        module: 8,
        cell_px: 2,
        code: 0,
    }
}

fn setup() -> (Arc<Ff1Geometry>, Ff1Renderer) {
    let geo = Arc::new(Ff1Geometry::new(format()).unwrap());
    let r = Ff1Renderer::new(Arc::clone(&geo), 0, TAG).unwrap();
    (geo, r)
}

fn frame(r: &mut Ff1Renderer, geo: &Ff1Geometry, counter: u32) -> Vec<u8> {
    let pl = payloads(geo, counter, 11);
    let refs: Vec<&[u8]> = pl.iter().map(Vec::as_slice).collect();
    r.render_state(counter, &refs).unwrap().to_vec()
}

/// Repeint les deux bandeaux de `img` avec les bits `bits`.
fn paint_banner(img: &mut [u8], geo: &Ff1Geometry, bits: &[bool; 256]) {
    let l = &geo.layout;
    let (w, m) = (l.width as usize, l.module as usize);
    for r in l.header {
        for (i, &b) in bits.iter().enumerate() {
            let (col, row) = (i % HEADER_COLS as usize, i / HEADER_COLS as usize);
            for y in r.y0 as usize + row * m..r.y0 as usize + (row + 1) * m {
                let x = r.x0 as usize + col * m;
                img[y * w + x..y * w + x + m].fill(if b { 255 } else { 0 });
            }
        }
    }
}

fn push(rx: &mut Ff1Receiver, img: &[u8], i: u64) -> vq_fast::ff1::Ff1Step {
    rx.push_frame(&input(img, 1280, 800, i, Some(i as i64 * 66_666_667)))
}

#[test]
fn absurd_images_are_refused_without_panic() {
    let mut rx = Ff1Receiver::new(Ff1ReceiverConfig::default());
    let (geo, mut r) = setup();
    let img = frame(&mut r, &geo, 1);
    // Tronquée, nulle, 1 × 1, dimensions qui débordent.
    for (len, w, h) in [
        (img.len() - 1, 1280, 800),
        (0, 0, 0),
        (1, 1, 1),
        (16, usize::MAX, 2),
    ] {
        let s = rx.push_frame(&input(&img[..len.min(img.len())], w, h, 0, None));
        assert!(s.frame.invalid_image && !s.frame.locked && s.states.is_empty());
    }
    // Noire, blanche, bruit : rien n'est verrouillé.
    let mut noise = vec![0u8; 1280 * 800];
    let mut x = 1u64;
    for v in noise.iter_mut() {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        *v = x as u8;
    }
    for im in [vec![0u8; 1280 * 800], vec![255u8; 1280 * 800], noise] {
        let s = push(&mut rx, &im, 1);
        assert!(!s.frame.locked && s.session.is_none());
    }
    assert!(rx.geometry().is_none());
}

#[test]
fn wrong_payloads_and_sessions_are_render_errors() {
    let (geo, mut r) = setup();
    let p = geo.payload_len();
    let b = geo.capacity.blocks;
    let good = vec![0u8; p];
    let short = vec![0u8; p - 1];
    let mut refs: Vec<&[u8]> = vec![&good; b];
    assert!(matches!(
        r.render_state(0, &refs[..b - 1]),
        Err(RenderError::BlockCount { .. })
    ));
    refs[3] = &short;
    assert!(matches!(
        r.render_state(0, &refs),
        Err(RenderError::Payload { block: 3, .. })
    ));
    // Drapeaux incohérents (révision FF1-H § 6) : `v = 3`, bits 2-3 sans bit 1, mire et types
    // mêlés ensemble, bit réservé. (0x02, session mêlée de période 16, est admis depuis le lot
    // A5 : il est remplacé ici par ces combinaisons incohérentes.)
    for bad in [0x0Eu8, 0x04, 0x03, 0x10] {
        assert!(
            Ff1Renderer::new(Arc::clone(&geo), bad, TAG).is_err(),
            "{bad:#04x}"
        );
    }
    assert!(Ff1Renderer::new(Arc::clone(&geo), 0x01, TAG).is_err());
    assert!(r.render_mire(0).is_err());
    let mut mire = Ff1Renderer::new(Arc::clone(&geo), 0x01, [0; 8]).unwrap();
    assert!(mire.render_mire(5).is_ok());
    // Formats absurdes : refusés avant toute allocation.
    let bad = Ff1Header {
        format: Ff1Format {
            width: 8192,
            height: 8192,
            module: 20,
            cell_px: 2,
            code: 0,
        },
        flags: 0,
        counter: 0,
        tag: TAG,
    };
    assert!(matches!(
        vq_fast::ff1::render_state(&bad, &[]),
        Err(RenderError::Format(FormatError::TooManyCells(_)))
    ));
}

#[test]
fn corrupted_banners_backward_counter_and_inconsistent_geometry() {
    let (geo, mut r) = setup();
    let mut rx = Ff1Receiver::new(Ff1ReceiverConfig::default());
    // Bandeaux entièrement corrompus : pas d'amorçage possible.
    let mut img = frame(&mut r, &geo, 100);
    paint_banner(&mut img, &geo, &[false; 256]);
    let s = push(&mut rx, &img, 0);
    assert!(s.session.is_none());
    assert_eq!(
        s.frame.banner_errors,
        [None, None],
        "sans géométrie, rien n'est lu"
    );
    // Bandeau valide annonçant un autre écran (1920 × 1080 au même module) : incohérent avec
    // les marqueurs, refusé.
    let liar = Ff1Header {
        format: Ff1Format {
            width: 1920,
            height: 1080,
            ..format()
        },
        flags: 0,
        counter: 100,
        tag: TAG,
    };
    let mut img = frame(&mut r, &geo, 100);
    paint_banner(&mut img, &geo, &liar.bits());
    let s = push(&mut rx, &img, 1);
    assert!(s.session.is_none() && s.frame.rejected_geometry >= 1);
    // États 100 à 103, normaux ; puis l'état 102 avec ses bandeaux corrompus (identifié par
    // l'image précédente et ses règles) ; puis un menteur dans une session établie.
    let mut decoded = 0;
    for (i, c) in [100u32, 101, 102, 103].iter().enumerate() {
        let mut img = frame(&mut r, &geo, *c);
        if *c == 102 {
            paint_banner(&mut img, &geo, &[true; 256]);
        }
        let s = push(&mut rx, &img, 2 + i as u64);
        assert!(s.frame.locked);
        if *c == 102 {
            assert_eq!(
                s.frame.banner_errors,
                [Some(BannerError::Unreadable), Some(BannerError::Unreadable)]
            );
            assert!(s.frame.identified_by_previous);
        }
        decoded += s.states.iter().map(|x| x.report.decoded).sum::<usize>();
    }
    assert_eq!(rx.epoch(), 1);
    let mut img = frame(&mut r, &geo, 104);
    paint_banner(&mut img, &geo, &liar.bits());
    let s = push(&mut rx, &img, 6);
    assert!(s.frame.rejected_geometry >= 1);
    assert_eq!(s.session.unwrap().format, format(), "session inchangée");
    // Les deux moitiés portent un bandeau d'une autre session : aucune rangée n'est attribuée
    // à la session courante (ni par l'autre bandeau, ni par la prédiction).
    assert!(s.frame.foreign_rows > 0 && s.observed.is_empty());
    decoded += s.states.iter().map(|x| x.report.decoded).sum::<usize>();
    // Compteur qui recule de 60 : nouvelle époque, états ouverts abandonnés.
    let s = push(&mut rx, &frame(&mut r, &geo, 44), 7);
    assert!(s.report.new_epoch);
    assert_eq!(rx.epoch(), 2);
    decoded += s.states.iter().map(|x| x.report.decoded).sum::<usize>();
    for (i, c) in [45u32, 46, 47].iter().enumerate() {
        let s = push(&mut rx, &frame(&mut r, &geo, *c), 8 + i as u64);
        assert!(!s.report.new_epoch);
        decoded += s.states.iter().map(|x| x.report.decoded).sum::<usize>();
    }
    decoded += rx.flush().iter().map(|x| x.report.decoded).sum::<usize>();
    // 100, 101, 44 à 47 au moins ; 102 (bandeaux corrompus, identifié par l'image précédente)
    // et 103, encore ouverts quand le compteur recule, ont pu être abandonnés.
    assert!(decoded >= 6 * geo.capacity.blocks, "{decoded}");
    assert!(rx.abandoned_total <= 2);
}

#[test]
fn frozen_screen_is_bounded() {
    let (geo, mut r) = setup();
    let mut rx = Ff1Receiver::new(Ff1ReceiverConfig::default());
    let img = frame(&mut r, &geo, 9);
    let (mut capped, mut late, mut states) = (0, 0, 0);
    // Le même état pendant 30 images à 1 ms d'écart : au plus 8 observations retenues, puis
    // clôture (150 ms après la dernière retenue) ; les images suivantes sont « tardives ».
    for i in 0..30u64 {
        let s = rx.push_frame(&input(&img, 1280, 800, i, Some(i as i64 * 10_000_000)));
        capped += s.report.capped_observations;
        late += s.report.late_observations;
        states += s.states.len();
        for st in &s.states {
            assert!(st.report.frames <= 8);
            assert_eq!(st.report.decoded, geo.capacity.blocks);
        }
    }
    states += rx.flush().len();
    assert_eq!(states, 1, "un seul décodage de l'état figé");
    assert!(capped + late >= 21, "{capped} + {late}");
}

/// Charges émises, par (étiquette, compteur, bloc).
type Sent = HashMap<([u8; 8], u32, usize), Vec<u8>>;

/// Émetteur de test d'une session : rend les états et garde les charges émises.
struct Tx {
    geo: Arc<Ff1Geometry>,
    r: Ff1Renderer,
    tag: [u8; 8],
    seed: u64,
}

impl Tx {
    fn new(f: Ff1Format, tag: [u8; 8], seed: u64) -> Tx {
        let geo = Arc::new(Ff1Geometry::new(f).unwrap());
        let r = Ff1Renderer::new(Arc::clone(&geo), 0, tag).unwrap();
        Tx { geo, r, tag, seed }
    }

    fn render(&mut self, counter: u32, sent: &mut Sent) -> Vec<u8> {
        let pl = payloads(&self.geo, counter, self.seed);
        let refs: Vec<&[u8]> = pl.iter().map(Vec::as_slice).collect();
        let img = self.r.render_state(counter, &refs).unwrap().to_vec();
        for (j, p) in pl.into_iter().enumerate() {
            sent.insert((self.tag, counter, j), p);
        }
        img
    }

    fn size(&self) -> (usize, usize) {
        let f = self.geo.format;
        (usize::from(f.width), usize::from(f.height))
    }
}

fn ts(i: u64) -> Option<i64> {
    Some(i as i64 * 66_666_667)
}

/// Chaque charge rendue doit être celle émise sous la session QUE L'ÉTAT PORTE
/// (`StateDecoded::session`) ; rend le nombre de blocs justes.
fn check(sent: &Sent, states: &[StateDecoded]) -> usize {
    let mut ok = 0;
    for s in states {
        assert_eq!(s.session.counter, s.report.counter);
        for b in &s.blocks {
            assert_eq!(
                sent.get(&(s.session.tag, s.report.counter, b.index)),
                Some(&b.payload),
                "charge fausse ou mal attribuée (état {}, bloc {})",
                s.report.counter,
                b.index
            );
            ok += 1;
        }
    }
    ok
}

/// Relecture adverse : un émetteur qui redémarre avec un autre `M`, ou sur un autre écran, rend
/// les bandeaux illisibles à l'ancienne géométrie ; le récepteur doit se réamorcer seul.
#[test]
fn geometry_change_mid_stream_is_rebootstrapped() {
    let m12 = Ff1Format {
        module: 12,
        ..format()
    };
    let wide = Ff1Format {
        width: 1920,
        height: 1080,
        ..format()
    };
    for (fa, fb) in [(format(), m12), (m12, format()), (format(), wide)] {
        let mut sent = Sent::new();
        let mut rx = Ff1Receiver::new(Ff1ReceiverConfig::default());
        let mut a = Tx::new(fa, *b"SESSIONA", 1);
        let mut b = Tx::new(fb, *b"SESSIONB", 2);
        let mut i = 0u64;
        let mut states = Vec::new();
        for c in 1000u32..1004 {
            let img = a.render(c, &mut sent);
            let (w, h) = a.size();
            states.extend(rx.push_frame(&input(&img, w, h, i, ts(i))).states);
            i += 1;
        }
        let shown = REBOOTSTRAP_AFTER + 6;
        let mut switched_at = None;
        for k in 0..shown {
            let img = b.render(7000 + k, &mut sent);
            let (w, h) = b.size();
            let s = rx.push_frame(&input(&img, w, h, i, ts(i)));
            if s.frame.session_change.is_some() && switched_at.is_none() {
                assert!(s.frame.rebootstrap_attempt);
                switched_at = Some(k);
            }
            states.extend(s.states);
            i += 1;
        }
        states.extend(rx.flush());
        check(&sent, &states);
        let good = |tag: [u8; 8]| -> usize {
            states
                .iter()
                .filter(|s| s.session.tag == tag)
                .map(|s| s.blocks.len())
                .sum()
        };
        let (good_a, good_b) = (good(a.tag), good(b.tag));
        let k = switched_at.expect("réamorçage");
        assert_eq!(k, REBOOTSTRAP_AFTER, "{fa:?} -> {fb:?}");
        assert_eq!(rx.session().unwrap().format, fb);
        assert_eq!(good_a, 4 * a.geo.capacity.blocks);
        // Tous les états montrés à partir du réamorçage sont décodés.
        assert_eq!(
            good_b,
            (shown - k) as usize * b.geo.capacity.blocks,
            "{fa:?} -> {fb:?}"
        );
    }
}

/// Relecture adverse : horodatages extrêmes ou qui reculent, `dropped_before` énorme, rang
/// d'image maximal : aucun débordement (le profil de test les contrôle), tout est décodé.
#[test]
fn extreme_timestamps_and_drop_counts_do_not_overflow() {
    let (geo, mut r) = setup();
    let imgs: Vec<Vec<u8>> = (0..4u32).map(|c| frame(&mut r, &geo, 50 + c)).collect();
    let normal = [
        Some(0),
        Some(66_000_000),
        Some(133_000_000),
        Some(200_000_000),
    ];
    // (horodatages, dropped_before, rangs d'image) des quatre images.
    type Case = ([Option<i64>; 4], [u64; 4], [u64; 4]);
    let cases: [Case; 5] = [
        (normal, [0; 4], [0, 1, 2, 3]),
        (
            [
                Some(i64::MIN),
                Some(i64::MAX),
                Some(i64::MIN),
                Some(i64::MAX),
            ],
            [0; 4],
            [0, 1, 2, 3],
        ),
        (
            [Some(3_600_000_000_000), normal[1], normal[2], normal[3]],
            [0; 4],
            [0, 1, 2, 3],
        ),
        (normal, [0, u64::MAX, u64::MAX, 0], [0, 1, 2, 3]),
        (
            [Some(i64::MAX), None, Some(i64::MIN), Some(0)],
            [u64::MAX; 4],
            [u64::MAX, 0, u64::MAX, 1],
        ),
    ];
    for (t, dropped, index) in cases {
        let mut rx = Ff1Receiver::new(Ff1ReceiverConfig::default());
        let mut decoded = 0;
        for (k, img) in imgs.iter().enumerate() {
            let s = rx.push_frame(&FrameInput {
                index: index[k],
                ts: t[k],
                dropped_before: dropped[k],
                luma: img,
                width: 1280,
                height: 800,
            });
            decoded += s.states.iter().map(|x| x.report.decoded).sum::<usize>();
        }
        decoded += rx.flush().iter().map(|x| x.report.decoded).sum::<usize>();
        assert_eq!(decoded, 4 * geo.capacity.blocks, "{t:?} {dropped:?}");
    }
}

/// Relecture adverse : image à cheval (haut : session A, état 105 ; bas : session B, état
/// `cb`) dont les règles mod 64 sont voisines : la moitié A ne doit pas être résolue contre le
/// bandeau de B (état fantôme `cb − 1` de B, jamais émis). Caméra dégradée des tests.
#[test]
fn straddling_frame_between_sessions_creates_no_phantom_state() {
    let f = Ff1Format {
        code: 1,
        ..format()
    };
    let mut sent = Sent::new();
    let mut a = Tx::new(f, *b"SESSIONA", 3);
    let mut b = Tx::new(f, *b"SESSIONB", 3);
    let layout = a.geo.layout.clone();
    let cam = Camera::degraded(1280, 800, 0.92, 5);
    let mut rx = Ff1Receiver::new(Ff1ReceiverConfig::default());
    // 105 mod 64 = 41 et cb − 1 ≡ 41 (mod 64).
    let cb = 106 + 64 * 5;
    let mut states = Vec::new();
    let mut i = 0u64;
    let mut push = |rx: &mut Ff1Receiver, img: &[u8], states: &mut Vec<StateDecoded>| {
        let shot = capture(&cam, &layout, img, None);
        let s = rx.push_frame(&input(&shot, cam.sw, cam.sh, i, ts(i)));
        i += 1;
        states.extend(s.states.iter().cloned());
        s
    };
    for c in 102u32..105 {
        let img = a.render(c, &mut sent);
        push(&mut rx, &img, &mut states);
    }
    let mut mix = a.render(105, &mut sent);
    let bottom = b.render(cb, &mut sent);
    mix[1280 * 400..].copy_from_slice(&bottom[1280 * 400..]);
    let s = push(&mut rx, &mix, &mut states);
    assert!(s.frame.session_change.is_some());
    assert!(s.frame.foreign_rows > 0);
    assert!(
        s.observed.iter().all(|(p, _)| *p == u64::from(cb)),
        "observations {:?}",
        s.observed
    );
    for c in cb + 1..cb + 5 {
        let img = b.render(c, &mut sent);
        push(&mut rx, &img, &mut states);
    }
    states.extend(rx.flush());
    check(&sent, &states);
    assert!(
        !states
            .iter()
            .any(|s| s.session.tag == b.tag && s.report.counter == cb - 1),
        "état fantôme"
    );
    // Les états de B montrés en entier sont décodés en entier.
    for c in cb + 1..cb + 5 {
        let st = states
            .iter()
            .find(|s| s.session.tag == b.tag && s.report.counter == c)
            .expect("état de B");
        assert_eq!(st.report.decoded, st.report.blocks, "état {c}");
    }
}

/// Un état observé sous une mauvaise identité (niveaux de pilotes et de bourrage attendus
/// faux : étiquette ou compteur d'une autre session) ne rend aucune charge et n'entre pas dans
/// la fenêtre d'étalonnage des états suivants ; un état juste y entre.
#[test]
fn misidentified_state_is_kept_out_of_the_calibration_window() {
    let (geo, mut r) = setup();
    let img = frame(&mut r, &geo, 300);
    let mut fe = Ff1Front::new(FrontOptions::default());
    let out = fe.process(&input(&img, 1280, 800, 0, Some(0)));
    let obs = out.observations.iter().find(|o| o.pos == 300).unwrap();
    let st = combine(&[obs], Combine::Mean).unwrap();
    let mut dec = Ff1StateDecoder::new(Arc::clone(&geo), 0, TAG, l1_pilot_config()).unwrap();
    let d = dec.decode(&st, 1);
    assert_eq!(d.report.decoded, geo.capacity.blocks);
    assert!(!d.report.calibration_excluded);
    assert_eq!(
        d.report.reference_agreeing, d.report.reference_cells,
        "image idéale"
    );
    assert_eq!(dec.calibration_window(), 1);
    let wrong_tag = *b"OTHERTAG";
    for (tag, counter) in [(wrong_tag, 300u32), (TAG, 301)] {
        let mut bad = st.clone();
        bad.state = counter;
        bad.pos = u64::from(counter);
        bad.pilot_level = vq_fast::ff1::pilot_levels(&tag, counter, bad.pilot_level.len());
        let mut d2 = Ff1StateDecoder::new(Arc::clone(&geo), 0, tag, l1_pilot_config()).unwrap();
        let x = d2.decode(&bad, 1);
        let agree = x.report.reference_agreeing as f64 / x.report.reference_cells as f64;
        assert_eq!(x.report.decoded, 0);
        assert!((0.4..0.6).contains(&agree), "{agree}");
        assert!(x.report.calibration_excluded);
        assert_eq!(d2.calibration_window(), 0);
        if tag == TAG {
            // Dans le décodeur de la session : la fenêtre garde le seul état juste.
            let y = dec.decode(&bad, 1);
            assert!(y.report.calibration_excluded && y.report.decoded == 0);
            assert_eq!(dec.calibration_window(), 1);
        }
    }
}

/// Relecture adverse : l'émetteur redémarre (même étiquette, même format, compteur tiré plus
/// bas) et une image est à cheval (haut : ancien passage, bas : nouveau). Une seule époque
/// s'ouvre, l'état du nouveau passage vu dans cette image n'est pas abandonné, la suite est
/// décodée.
#[test]
fn emitter_restart_filmed_mid_frame_opens_one_epoch() {
    for (old, new) in [(1000u32, 5u32), (1000, 1000 + (1 << 20))] {
        let mut sent = Sent::new();
        let mut first = Tx::new(format(), TAG, 1);
        let mut second = Tx::new(format(), TAG, 2);
        let blocks = first.geo.capacity.blocks;
        let mut rx = Ff1Receiver::new(Ff1ReceiverConfig::default());
        let mut states = Vec::new();
        let mut i = 0u64;
        for c in old..old + 5 {
            let img = first.render(c, &mut sent);
            states.extend(rx.push_frame(&input(&img, 1280, 800, i, ts(i))).states);
            i += 1;
        }
        let epoch = rx.epoch();
        let mut mix = first.render(old + 5, &mut sent);
        let bottom = second.render(new, &mut sent);
        mix[1280 * 400..].copy_from_slice(&bottom[1280 * 400..]);
        let s = rx.push_frame(&input(&mix, 1280, 800, i, ts(i)));
        i += 1;
        assert!(s.report.new_epoch);
        states.extend(s.states);
        for c in new + 1..new + 7 {
            let img = second.render(c, &mut sent);
            let s = rx.push_frame(&input(&img, 1280, 800, i, ts(i)));
            i += 1;
            assert!(!s.report.new_epoch, "seconde époque à l'état {c}");
            states.extend(s.states);
        }
        states.extend(rx.flush());
        check(&sent, &states);
        assert_eq!(rx.epoch(), epoch + 1, "{old} -> {new}");
        assert!(
            states.iter().any(|s| s.report.counter == new),
            "état {new} abandonné"
        );
        for c in new + 1..new + 7 {
            let st = states.iter().find(|s| s.report.counter == c).unwrap();
            assert_eq!(st.report.decoded, blocks, "état {c}");
        }
    }
}

/// Lot « hauts rendements », puis lot L4 (identifiant 3 décidé le 2026-12-03, ADR 0012,
/// « Décisions après le lot des hauts rendements ») : les identifiants DÉCIDÉS 0 à 3 sont admis
/// par le récepteur du produit (configuration par défaut : session ouverte, états décodés sans
/// perte) ; un bandeau par ailleurs valide (RS, CRC) qui annonce un identifiant non décidé (4 à
/// 15, les codes EXPÉRIMENTAUX 4 à 6 compris) est refusé proprement : aucune session, aucun
/// état, aucune panique, même répété ; le format refuse l'identifiant par
/// `FormatError::Code`. Les identifiants 4 à 6 ne sont admis que sur demande explicite
/// (`Ff1CodeSet::WithExperimental`) ; 7 à 15 ne le sont jamais.
#[test]
fn unknown_code_id_in_a_valid_banner_is_refused() {
    // Codes décidés 0 à 3 : admis par défaut, de bout en bout (rendu → récepteur par défaut).
    for code in 0u8..=3 {
        let f = Ff1Format { code, ..format() };
        let h = Ff1Header {
            format: f,
            flags: 0,
            counter: 40,
            tag: TAG,
        };
        assert_eq!(Ff1Header::from_message(&h.to_message()), Ok(h));
        let g = Arc::new(Ff1Geometry::new(f).unwrap());
        let mut rr = Ff1Renderer::new(Arc::clone(&g), 0, TAG).unwrap();
        let mut rx = Ff1Receiver::new(Ff1ReceiverConfig::default());
        let mut states = Vec::new();
        for i in 0..8u64 {
            let img = frame(&mut rr, &g, 40 + i as u32);
            let s = push(&mut rx, &img, i);
            assert_eq!(
                s.session.map(|h| h.format.code),
                Some(code),
                "code {code} : session"
            );
            states.extend(s.states);
        }
        states.extend(rx.flush());
        assert!(states.len() >= 6, "code {code} : {} états", states.len());
        for st in &states {
            assert_eq!(st.session.format.code, code);
            assert_eq!(
                st.report.lost(),
                0,
                "code {code}, état {}",
                st.report.counter
            );
        }
    }
    let (geo, mut r) = setup();
    for code in [4u8, 5, 6, 7, 9, 15] {
        let bad = Ff1Header {
            format: Ff1Format { code, ..format() },
            flags: 0,
            counter: 100,
            tag: TAG,
        };
        assert_eq!(
            Ff1Header::from_message(&bad.to_message()),
            Err(BannerError::Format(FormatError::Code(code)))
        );
        assert_eq!(
            Ff1Geometry::new(bad.format).err(),
            Some(FormatError::Code(code))
        );
        let mut rx = Ff1Receiver::new(Ff1ReceiverConfig::default());
        for i in 0..2 * REBOOTSTRAP_AFTER as u64 {
            let mut img = frame(&mut r, &geo, 100 + i as u32);
            paint_banner(&mut img, &geo, &bad.bits());
            let s = push(&mut rx, &img, i);
            assert!(s.session.is_none(), "code {code} : session ouverte");
            assert!(s.states.is_empty());
        }
        assert!(rx.flush().is_empty());
        assert_eq!(rx.epoch(), 0);
    }
    let x = Ff1CodeSet::WithExperimental;
    for code in 0u8..=15 {
        let f = Ff1Format { code, ..format() };
        let h = Ff1Header {
            format: f,
            flags: 0,
            counter: 5,
            tag: TAG,
        };
        if code <= 6 {
            assert_eq!(Ff1Header::from_message_in(&h.to_message(), x), Ok(h));
            assert!(Ff1Geometry::new_in(f, x).is_ok(), "code {code}");
        } else {
            assert_eq!(
                Ff1Header::from_message_in(&h.to_message(), x),
                Err(BannerError::Format(FormatError::Code(code)))
            );
            assert_eq!(
                Ff1Geometry::new_in(f, x).err(),
                Some(FormatError::Code(code))
            );
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Lot A5 (ADR 0012, révision FF1-H § 6 et § 7, « Hostiles ») : sessions à types mêlés.
// ---------------------------------------------------------------------------------------------

/// Programme mêlé des tests hostiles (G-A sur le petit écran) : c2:0 aux résidus 0, 2, 5, 8, 10,
/// 13 ; c2:3 aux autres.
const GA: &str = "c2:3x10,c2:0x6";

fn mixed(text: &str, tag: [u8; 8], seed: u64) -> MixedTx {
    MixedTx::new(text, (1280, 800, 8), tag, seed)
}

/// Repeint le seul bandeau `band` (0 : haut, 1 : bas) de `img` avec les bits `bits`.
fn paint_band(img: &mut [u8], geo: &Ff1Geometry, band: usize, bits: &[bool; 256]) {
    let l = &geo.layout;
    let (w, m) = (l.width as usize, l.module as usize);
    let r = l.header[band];
    for (i, &b) in bits.iter().enumerate() {
        let (col, row) = (i % HEADER_COLS as usize, i / HEADER_COLS as usize);
        for y in r.y0 as usize + row * m..r.y0 as usize + (row + 1) * m {
            let x = r.x0 as usize + col * m;
            img[y * w + x..y * w + x + m].fill(if b { 255 } else { 0 });
        }
    }
}

/// Révision FF1-H § 6 : en session mêlée établie, un bandeau au type inconnu (code réservé,
/// cellule refusée) ou aux drapeaux incohérents est refusé ; l'état, sans entrée dans `T`, reste
/// sans type : ses rangées sont écartées avant démodulation et comptées ; rien n'est décodé à
/// tort, aucune époque ne s'ouvre, la suite est décodée.
#[test]
fn mixed_session_unknown_type_and_incoherent_flags_leave_the_state_untyped() {
    let mut tx = mixed(GA, *b"MIXTE-HO", 21);
    let geo = Arc::clone(&tx.geos[0]);
    let mut rx = Ff1Receiver::new(Ff1ReceiverConfig::default());
    let mut sent = Sent::new();
    let mut states = Vec::new();
    let mixed_flags = tx.program.flags();
    // Compteur 100 : résidu 4 ; les compteurs 105 à 107 (résidus 9 à 11) sont vus pour la
    // première fois avec un bandeau refusé.
    let forged = |counter: u32, cell_px: u8, code: u8, flags: u8| Ff1Header {
        format: Ff1Format {
            cell_px,
            code,
            ..format()
        },
        flags,
        counter,
        tag: tx.tag,
    };
    let cases = [
        (105u32, forged(105, 2, 7, mixed_flags), "code réservé"),
        (106, forged(106, 5, 0, mixed_flags), "cellule refusée"),
        (107, forged(107, 2, 3, 0x0E), "drapeaux incohérents (v = 3)"),
        (108, forged(108, 2, 3, 0x07), "mire et types mêlés"),
    ];
    let mut i = 0u64;
    for c in 100u32..105 {
        let img = tx.render(c, &mut sent);
        let s = push(&mut rx, &img, i);
        i += 1;
        assert!(s.frame.locked && s.session.is_some_and(|h| h.mixed()));
        states.extend(s.states);
    }
    for (c, bad, what) in cases {
        let mut img = tx.render(c, &mut sent);
        paint_banner(&mut img, &geo, &bad.bits());
        let s = push(&mut rx, &img, i);
        i += 1;
        assert!(s.frame.locked, "{what}");
        assert!(
            s.frame.banner_errors.iter().all(|e| matches!(
                e,
                Some(BannerError::Format(_)) | Some(BannerError::ReservedFlags(_))
            )),
            "{what} : {:?}",
            s.frame.banner_errors
        );
        assert!(s.frame.untyped_rows > 0, "{what} : rangées sans type");
        assert!(
            s.observed.iter().all(|(p, _)| *p != u64::from(c)),
            "{what} : état sans type démodulé"
        );
        assert!(!s.report.new_epoch, "{what}");
        assert_eq!(rx.front().type_table().lookup(c), TypeEntry::Empty);
        states.extend(s.states);
    }
    for c in 109u32..113 {
        let img = tx.render(c, &mut sent);
        let s = push(&mut rx, &img, i);
        i += 1;
        states.extend(s.states);
    }
    states.extend(rx.flush());
    check(&sent, &states);
    assert_eq!(rx.epoch(), 1);
    for c in (100u32..105).chain(109..113) {
        let st = states.iter().find(|s| s.report.counter == c).expect("état");
        assert_eq!(st.report.decoded, st.report.blocks, "état {c}");
    }
    assert!(states
        .iter()
        .all(|s| !(105..109).contains(&s.report.counter)));
}

/// Révision FF1-H § 6 : un bandeau valide dont le type contredit la table `T` (forgé, ou d'une
/// autre émission) rend l'entrée contestée : l'état est écarté et compté, jamais décodé avec
/// une géométrie fausse ; deux lectures concordantes consécutives fixent l'entrée. Un état
/// montré sous un autre type que celui de `T`, sans bandeau lisible, ne rend aucune charge (le
/// CRC32C refuse les blocs lus avec le mauvais code).
#[test]
fn mixed_session_type_contrary_to_the_table_is_contested_never_decoded_wrong() {
    let mut tx = mixed(GA, *b"MIXTE-CT", 22);
    let geo = Arc::clone(&tx.geos[0]);
    let mut rx = Ff1Receiver::new(Ff1ReceiverConfig::default());
    let mut sent = Sent::new();
    let mut states = Vec::new();
    let mut i = 0u64;
    let mut show = |rx: &mut Ff1Receiver, img: &[u8], states: &mut Vec<StateDecoded>| {
        let s = push(rx, img, i);
        i += 1;
        states.extend(s.states.iter().cloned());
        s
    };
    for c in 200u32..216 {
        let img = tx.render(c, &mut sent);
        show(&mut rx, &img, &mut states);
    }
    assert!(rx.front().type_table().is_complete());
    // État 216 (résidu 8 : c2:0) : bandeau haut forgé annonçant c2:3, bandeau bas juste.
    let c = 216u32;
    let other = |k: usize| 1 - k;
    let t = tx.kind_of(c);
    let mut img = tx.render(c, &mut sent);
    let liar = tx.r.header_of(other(t), c);
    paint_band(&mut img, &geo, 0, &liar.bits());
    let s = show(&mut rx, &img, &mut states);
    assert!(s.frame.type_conflicts >= 1);
    assert!(s.frame.contested_rows > 0);
    assert!(s.observed.iter().all(|(p, _)| *p != u64::from(c)));
    assert_eq!(rx.front().type_table().lookup(c), TypeEntry::Contested);
    for c in 217u32..232 {
        let img = tx.render(c, &mut sent);
        show(&mut rx, &img, &mut states);
    }
    // Période suivante : deux lectures concordantes (les deux bandeaux) fixent l'entrée.
    let img = tx.render(232, &mut sent);
    let s = show(&mut rx, &img, &mut states);
    assert_eq!(s.frame.contested_rows, 0);
    assert!(s.observed.iter().any(|(p, _)| *p == 232));
    assert_eq!(
        rx.front().type_table().lookup(232),
        TypeEntry::Known(tx.program.type_at(232))
    );
    // État 233 montré sous l'autre type, bandeaux illisibles : identifié par l'image
    // précédente, lu au type de `T`, aucune charge rendue.
    let c = 233u32;
    let wrong = other(tx.kind_of(c));
    let wgeo = Arc::clone(&tx.geos[wrong]);
    let pl = payloads(&wgeo, c, 99);
    let refs: Vec<&[u8]> = pl.iter().map(Vec::as_slice).collect();
    let mut img = tx.r.render_typed(wrong, c, &refs).unwrap().to_vec();
    paint_banner(&mut img, &geo, &[true; 256]);
    let s = show(&mut rx, &img, &mut states);
    assert!(s.frame.identified_by_previous);
    for c in 234u32..238 {
        let img = tx.render(c, &mut sent);
        show(&mut rx, &img, &mut states);
    }
    states.extend(rx.flush());
    check(&sent, &states);
    let st = states.iter().find(|s| s.report.counter == 233);
    assert!(
        st.is_none_or(|s| s.blocks.is_empty()),
        "charge lue au mauvais type"
    );
    assert!(states.iter().all(|s| s.report.counter != 216));
    assert_eq!(rx.epoch(), 1);
}

/// Révision FF1-H § 4.3 et § 6 : un état observé avec deux types (la table `T` change entre deux
/// images du même état, par deux bandeaux forgés concordants) ne mêle jamais les deux : la
/// seconde observation est refusée et comptée, l'état est décodé sous le type de la première.
#[test]
fn state_observed_with_two_types_is_never_mixed() {
    let mut tx = mixed(GA, *b"DEUXTYPE", 23);
    let mut rx = Ff1Receiver::new(Ff1ReceiverConfig::default());
    let mut sent = Sent::new();
    let mut states = Vec::new();
    let mut refused = 0usize;
    let x = 305u32;
    let mut i = 0u64;
    for c in 300u32..=x {
        let img = tx.render(c, &mut sent);
        let s = push(&mut rx, &img, i);
        i += 1;
        states.extend(s.states);
    }
    // Le même état x, rendu sous l'autre type avec ses deux bandeaux (non gardé dans `sent`).
    let wrong = 1 - tx.kind_of(x);
    let wgeo = Arc::clone(&tx.geos[wrong]);
    let pl = payloads(&wgeo, x, 98);
    let refs: Vec<&[u8]> = pl.iter().map(Vec::as_slice).collect();
    let img = tx.r.render_typed(wrong, x, &refs).unwrap().to_vec();
    let s = push(&mut rx, &img, i);
    i += 1;
    refused += s.report.mixed_type_observations;
    states.extend(s.states);
    for c in x + 1..x + 6 {
        let img = tx.render(c, &mut sent);
        let s = push(&mut rx, &img, i);
        i += 1;
        refused += s.report.mixed_type_observations;
        states.extend(s.states);
    }
    states.extend(rx.flush());
    assert_eq!(refused, 1, "observation d'un autre type refusée");
    check(&sent, &states);
    let st = states
        .iter()
        .find(|s| s.report.counter == x)
        .expect("état x");
    assert_eq!(st.session.format, tx.geo_at(x).format);
    assert_eq!(st.report.frames, 1);
    assert_eq!(st.report.decoded, st.report.blocks);
}

/// Révision FF1-H § 6 : alternance forgée de deux sessions mêlées (étiquettes, programmes et
/// cellules différents) une image sur deux : un changement de session par image, aucune charge
/// mal attribuée, mémoire des caches de géométries sous la borne écrite.
#[test]
fn forged_alternation_of_two_mixed_sessions_is_bounded() {
    use vq_fast::ff1::geometry::{GEOMETRY_PERM_BYTES_BOUND, SESSION_PERM_BYTES_BOUND};
    let mut a = mixed(GA, *b"SESSIONA", 31);
    let mut b = mixed("c3:3x8,c4:0x4,c6:0x4", *b"SESSIONB", 32);
    let mut rx = Ff1Receiver::new(Ff1ReceiverConfig::default());
    let mut sent = Sent::new();
    let mut states = Vec::new();
    let mut changes = 0;
    for k in 0..24u32 {
        let img = if k % 2 == 0 {
            a.render(500 + k, &mut sent)
        } else {
            b.render(9000 + k, &mut sent)
        };
        let s = push(&mut rx, &img, u64::from(k));
        changes += usize::from(s.frame.session_change.is_some());
        assert!(s.frame.type_geometries.len() <= vq_fast::ff1::MAX_TYPES);
        assert!(
            rx.front().geometry_cache_bytes()
                <= SESSION_PERM_BYTES_BOUND + GEOMETRY_PERM_BYTES_BOUND
        );
        states.extend(s.states);
    }
    states.extend(rx.flush());
    check(&sent, &states);
    assert_eq!(changes, 24, "un changement de session par image");
    // Au plus deux π par cellule distincte des deux sessions (2, 3, 4, 6 px) au petit format.
    let distinct: usize = [2u8, 3, 4, 6]
        .iter()
        .map(|&c| {
            Ff1Format {
                cell_px: c,
                ..format()
            }
            .validate()
            .unwrap()
                * 8
        })
        .sum();
    assert!(rx.front().geometry_cache_bytes() <= distinct);
}

/// Révision FF1-H § 4.1 et § 6 : image à cheval sur deux sessions MÊLÉES (haut : session A,
/// état 105 ; bas : session B, état `cb`, règles mod 64 voisines) : la moitié A n'est pas
/// résolue contre le bandeau de B (aucun état fantôme `cb − 1`), comme en session à un type.
#[test]
fn straddling_frame_between_mixed_sessions_creates_no_phantom_state() {
    let mut sent = Sent::new();
    // Codes 1 et 0 (rendements 1/2 et 1/3), robustes sous la caméra dégradée de ce test.
    let mut a = mixed("c2:1x10,c2:0x6", *b"SESSIONA", 3);
    let mut b = mixed("c2:1x10,c2:0x6", *b"SESSIONB", 3);
    let layout = a.geos[0].layout.clone();
    let cam = Camera::degraded(1280, 800, 0.92, 5);
    let mut rx = Ff1Receiver::new(Ff1ReceiverConfig::default());
    let cb = 106 + 64 * 5;
    let mut states = Vec::new();
    let mut i = 0u64;
    let mut push = |rx: &mut Ff1Receiver, img: &[u8], states: &mut Vec<StateDecoded>| {
        let shot = capture(&cam, &layout, img, None);
        let s = rx.push_frame(&input(&shot, cam.sw, cam.sh, i, ts(i)));
        i += 1;
        states.extend(s.states.iter().cloned());
        s
    };
    for c in 102u32..105 {
        let img = a.render(c, &mut sent);
        push(&mut rx, &img, &mut states);
    }
    let mut mix = a.render(105, &mut sent);
    let bottom = b.render(cb, &mut sent);
    mix[1280 * 400..].copy_from_slice(&bottom[1280 * 400..]);
    let s = push(&mut rx, &mix, &mut states);
    assert!(s.frame.session_change.is_some());
    assert!(s.frame.foreign_rows > 0);
    assert!(
        s.observed.iter().all(|(p, _)| *p == u64::from(cb)),
        "observations {:?}",
        s.observed
    );
    for c in cb + 1..cb + 5 {
        let img = b.render(c, &mut sent);
        push(&mut rx, &img, &mut states);
    }
    states.extend(rx.flush());
    check(&sent, &states);
    assert!(
        !states
            .iter()
            .any(|s| s.session.tag == b.tag && s.report.counter == cb - 1),
        "état fantôme"
    );
    for c in cb + 1..cb + 5 {
        let st = states
            .iter()
            .find(|s| s.session.tag == b.tag && s.report.counter == c)
            .expect("état de B");
        assert_eq!(st.report.decoded, st.report.blocks, "état {c}");
        assert_eq!(st.session.format, b.geo_at(c).format);
    }
}

/// Révision FF1-H § 6 (lot A5, compléments) : une même étiquette dont les bandeaux forgés font
/// tourner DIX types (huit valides, un sans bloc sur cet écran, un code réservé) et changer la
/// période annoncée (16, 32, 64) toutes les vingt images, sur les états d'une vraie session mêlée. Aucune
/// panique ; table `T` bornée (période annoncée, six types connus au plus, septième type refusé
/// et compté) ; aucun bloc rendu qui ne soit pas celui émis ; mémoire des caches de géométries
/// sous la borne écrite ; au plus une époque par changement de période.
#[test]
fn forged_type_flood_and_period_flapping_in_one_tag_are_bounded() {
    use vq_fast::ff1::geometry::{GEOMETRY_PERM_BYTES_BOUND, SESSION_PERM_BYTES_BOUND};
    use vq_fast::ff1::mixed_flags;
    let mut tx = mixed(GA, *b"INONDATE", 41);
    let geo = Arc::clone(&tx.geos[0]);
    let mut rx = Ff1Receiver::new(Ff1ReceiverConfig::default());
    let mut sent = Sent::new();
    let mut states = Vec::new();
    let kinds: [(u8, u8); 10] = [
        (2, 3),
        (2, 0),
        (3, 3),
        (4, 0),
        (6, 1),
        (3, 2),
        (2, 1),
        (4, 3),
        (8, 0), // aucun bloc sur 1280 × 800 : bandeau refusé (format)
        (2, 7), // code réservé : bandeau refusé
    ];
    let (mut refused, mut changes, mut epochs) = (0u64, 0usize, 0usize);
    for k in 0..60u32 {
        let c = 4000 + k;
        let period = [16u32, 32, 64][(k / 20) as usize % 3];
        let (cell_px, code) = kinds[(k % 10) as usize];
        let forged = Ff1Header {
            format: Ff1Format {
                cell_px,
                code,
                ..format()
            },
            flags: mixed_flags(period).unwrap(),
            counter: c,
            tag: tx.tag,
        };
        let mut img = tx.render(c, &mut sent);
        paint_banner(&mut img, &geo, &forged.bits());
        let s = push(&mut rx, &img, u64::from(k));
        refused += u64::from(s.frame.types_refused);
        changes += usize::from(s.frame.session_change.is_some());
        epochs += usize::from(s.report.new_epoch);
        let tb = rx.front().type_table();
        assert!([0usize, 16, 32, 64].contains(&tb.period()), "image {k}");
        assert!(
            tb.known_kinds().len() <= vq_fast::ff1::MAX_TYPES,
            "image {k}"
        );
        assert!(tb.entries().len() <= 64);
        assert!(
            rx.front().geometry_cache_bytes()
                <= SESSION_PERM_BYTES_BOUND + GEOMETRY_PERM_BYTES_BOUND
        );
        assert!(s.frame.type_geometries.len() <= vq_fast::ff1::MAX_TYPES);
        states.extend(s.states);
    }
    states.extend(rx.flush());
    check(&sent, &states);
    // Six types admis au plus par session : les septième et huitième types valides n'entrent
    // jamais dans la table (les deux autres sont refusés au format ou au code).
    assert!(refused > 0, "septième type refusé et compté");
    // Une nouvelle session (clé : drapeaux compris) par changement de période annoncée.
    assert!(
        changes <= 3 && epochs <= 3,
        "{changes} sessions, {epochs} époques"
    );
    assert!(rx.epoch() as usize <= 3);
}

/// Relecture A5 (constats « π dupliquées » et « état clos sans géométrie ») : dans UNE session
/// mêlée (G-A), trois images d'un même état portent deux bandeaux forgés de types différents
/// (c3:0/c3:1, c3:2/c3:3, c4:0/c4:1) qui contestent le même résidu sans jamais rien y établir.
/// Avant correction, la table ne voyait jamais plus de deux types présents (aucun refus), le
/// cache du front évinçait puis reconstruisait une SECONDE π de c2 alors que la géométrie
/// adoptée et le décodeur de la cellule 2 gardaient la première, et l'état 1011, émis et observé,
/// était clos sans géométrie et abandonné sans compte. Désormais : septième type lu dans
/// l'époque refusé et compté, une seule π par cellule où qu'elle soit tenue (front, étage),
/// mesure du front complète, aucun état clos sans géométrie, tous les états légitimes décodés.
#[test]
fn forged_type_rotation_in_one_residue_keeps_one_pi_per_cell() {
    use vq_fast::ff1::receiver::SESSION_POSITIONS_BYTES_BOUND;
    use vq_fast::ff1::{DecodeJob, Ff1Assembly, Ff1DecodeStage};
    let mut tx = mixed(GA, *b"ROTATION", 9);
    let geo0 = Arc::clone(&tx.geos[0]);
    let (flags, tag) = (tx.program.flags(), tx.tag);
    let cfg = Ff1ReceiverConfig::default();
    let mut fe = Ff1Front::from_config(&cfg);
    let mut asm = Ff1Assembly::new(cfg);
    let mut stage = Ff1DecodeStage::from_config(&cfg);
    let mut sent = Sent::new();
    let mut states: Vec<StateDecoded> = Vec::new();
    let (mut without_geo, mut refused, mut k) = (0usize, 0u64, 0u64);
    let run_jobs =
        |jobs: Vec<DecodeJob>, stage: &mut Ff1DecodeStage, states: &mut Vec<StateDecoded>| {
            for j in jobs {
                if let Some(p) = stage.prepare(&j) {
                    states.push(p.finish());
                }
            }
        };
    let mut show = |img: &[u8],
                    fe: &mut Ff1Front,
                    asm: &mut Ff1Assembly,
                    stage: &mut Ff1DecodeStage,
                    states: &mut Vec<StateDecoded>| {
        let mut f = fe.process(&input(img, 1280, 800, k, ts(k)));
        refused += u64::from(f.types_refused);
        let step = asm.push_frame(&mut f, ts(k));
        k += 1;
        without_geo += step.report.states_without_geometry;
        run_jobs(step.jobs, stage, states);
    };
    for c in 1000u32..1012 {
        let img = tx.render(c, &mut sent);
        show(&img, &mut fe, &mut asm, &mut stage, &mut states);
    }
    let c = 1012u32;
    let hdr = |cell_px: u8, code: u8| Ff1Header {
        format: Ff1Format {
            cell_px,
            code,
            ..geo0.format
        },
        flags,
        counter: c,
        tag,
    };
    for pair in [[(3u8, 0u8), (3, 1)], [(3, 2), (3, 3)], [(4, 0), (4, 1)]] {
        let mut img = tx.render(c, &mut sent);
        for (band, &(cell, code)) in pair.iter().enumerate() {
            paint_band(&mut img, &geo0, band, &hdr(cell, code).bits());
        }
        show(&img, &mut fe, &mut asm, &mut stage, &mut states);
    }
    for c in 1013u32..1030 {
        let img = tx.render(c, &mut sent);
        show(&img, &mut fe, &mut asm, &mut stage, &mut states);
    }
    let jobs = asm.flush();
    run_jobs(jobs, &mut stage, &mut states);
    check(&sent, &states);
    assert_eq!(asm.epoch(), 1, "une seule époque");
    // Six types lus dans l'époque (c2:3, c2:0, c3:0 à c3:3) : c4:0 et c4:1 refusés.
    assert_eq!(refused, 2);
    assert_eq!(fe.type_table().seen_kinds().len(), vq_fast::ff1::MAX_TYPES);
    assert_eq!(without_geo, 0, "état clos sans géométrie");
    for c in (1000u32..1012).chain(1013..1030) {
        let st = states
            .iter()
            .find(|s| s.report.counter == c)
            .unwrap_or_else(|| panic!("état légitime {c} non décodé"));
        assert_eq!(st.report.decoded, st.report.blocks, "état {c}");
    }
    // Une seule π de 2 px : géométrie adoptée, cache et décodeur de la cellule 2 la partagent.
    let adopted = Arc::clone(fe.geometry().expect("géométrie adoptée").permutation());
    let dec = stage.cell_decoder(2).expect("décodeur de la cellule 2");
    assert!(Arc::ptr_eq(dec.geometry().permutation(), &adopted));
    let d = |cell_px: u8| {
        Ff1Format {
            cell_px,
            ..format()
        }
        .validate()
        .unwrap()
    };
    // π vivantes issues du front, où qu'elles soient tenues : 2 px, et 3 px (types lus) ; aucune
    // de 4 px (refusés), aucune en double.
    assert_eq!(fe.live_permutation_bytes(), 8 * (d(2) + d(3)));
    assert!(fe.geometry_cache_bytes() <= fe.live_permutation_bytes());
    // Positions des décodeurs de l'étage : une cellule (2 px) décodée, sous la borne écrite.
    assert_eq!(stage.positions_bytes(), 8 * d(2));
    assert!(stage.positions_bytes() <= SESSION_POSITIONS_BYTES_BOUND);
}
