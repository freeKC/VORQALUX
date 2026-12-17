//! Tests natifs du moteur de réception Web (`crates/web-rx`).
//!
//! L'émission est celle du parcours simple « Envoyer » (application Android et émetteur Web) :
//! règle de trame partagée `fit_surface`, réglages par défaut (programme
//! `c2:3x4,c2:2x3,c4:3x4,c6:0x5`, module demandé 20, ε = 0,10, tenue 3 à 60 Hz), producteur et
//! rendu de la façade `vorqalux-tx`, mêmes appels que `crates/web-tx/src/moteur.rs` (branche de
//! l'émetteur Web). SIMULATION « image écran directe » : caméra fixe, une image par état, chaque
//! pixel de la trame copié tel quel dans l'image caméra (rien d'optique) ; le contrôle sous Node
//! (`tools/web_rx.mjs`) refait l'aller-retour avec le module `.wasm` de l'émetteur Web lui-même.

use std::sync::atomic::AtomicBool;
use std::sync::Arc;

use vorqalux_tx::content::MemorySource;
use vorqalux_tx::ff1::{Ff1CodeSet, Ff1Program, Ff1Renderer, Ff1StateProducer};
use vorqalux_tx::runtime::fast_prod::producer_and_renderer;
use vorqalux_tx::runtime::fast_settings::{
    fast_config, framing_for, FastSettings, DEFAULT_EPSILON,
};
use vorqalux_tx::runtime::surface::fit_surface;
use vorqalux_tx::{PolicyChoice, TxConfig, TxSession};
use vq_fast::ff1::Ff1Receiver;
use vq_fast::front::FrameInput;
use vq_web_rx::moteur::{
    native_clock, receiver_config, state_digest, Degrade, Engine, Phase, PixelFormat, Plane,
    DIGEST_SEED, MAX_FILE_BYTES,
};

const PROGRAM: &str = "c2:3x4,c2:2x3,c4:3x4,c6:0x5";

/// Fichier d'essai : xorshift32, octet de poids faible (même générateur que tools/web_tx.mjs).
fn fichier(taille: usize, graine: u32) -> Vec<u8> {
    let mut x = graine;
    (0..taille)
        .map(|_| {
            x ^= x << 13;
            x ^= x >> 17;
            x ^= x << 5;
            (x & 0xff) as u8
        })
        .collect()
}

/// Émission du parcours simple dans une zone (pixels physiques) à 60 Hz.
struct Emission {
    producer: Ff1StateProducer,
    renderer: Ff1Renderer,
    frame: (usize, usize),
    origin: (usize, usize),
    next_counter: u32,
}

fn settings(counter: u32) -> FastSettings {
    let program = Ff1Program::parse(PROGRAM, Ff1CodeSet::Decided).expect("programme");
    let first = program.entries()[0].kind;
    FastSettings {
        code: first.code,
        codes: Ff1CodeSet::Decided,
        hold: 3,
        epsilon: DEFAULT_EPSILON,
        rho: 0.0,
        window: None,
        module: 20,
        cell: first.cell_px,
        program: Some(program),
        single_type_program: None,
        max_states: None,
        max_seconds: None,
        looped: true,
        initial_counter: Some(counter),
        render_threads: 1,
        offscreen: None,
    }
}

impl Emission {
    fn new(name: &str, data: &Arc<[u8]>, zone: (u32, u32), counter: u32) -> Emission {
        let session = TxSession::from_source(
            name,
            Box::new(MemorySource::new(Arc::clone(data))),
            &TxConfig {
                policy: PolicyChoice::P0Carousel,
                ..TxConfig::default()
            },
            &mut |_, _| {},
            &AtomicBool::new(false),
        )
        .expect("session d'émission");
        let fit = fit_surface(zone.0, zone.1, 60.0, &settings(counter)).expect("trame");
        let s = fit.settings.clone();
        let (fw, fh) = (u32::from(fit.frame.0), u32::from(fit.frame.1));
        let framing = framing_for(fw, fh, &s).expect("trame contrôlée");
        let config = fast_config(&s, session.manifest().chunk_count);
        let (producer, mut renderer) =
            producer_and_renderer(session, &framing, s.codes, config, counter).expect("producteur");
        renderer.set_parallel(false);
        Emission {
            producer,
            renderer,
            frame: (fw as usize, fh as usize),
            origin: (fit.origin.0 as usize, fit.origin.1 as usize),
            next_counter: counter,
        }
    }

    /// État suivant placé dans une image caméra `cam` (zone centrée, trame à son origine dans la
    /// zone, fond noir), comme `etats` de tools/web_tx.mjs.
    fn next_camera(&mut self, cam: (usize, usize), zone: (u32, u32)) -> Vec<u8> {
        let st = self.producer.next_state().expect("état");
        let refs = st.payload_refs();
        let img = self
            .renderer
            .render_typed(st.kind, st.counter, &refs)
            .expect("rendu");
        self.next_counter = st.counter.wrapping_add(1);
        let (fw, fh) = self.frame;
        let zx = (cam.0 - zone.0 as usize) / 2 + self.origin.0;
        let zy = (cam.1 - zone.1 as usize) / 2 + self.origin.1;
        let mut out = vec![0u8; cam.0 * cam.1];
        for r in 0..fh {
            out[(zy + r) * cam.0 + zx..(zy + r) * cam.0 + zx + fw]
                .copy_from_slice(&img[r * fw..(r + 1) * fw]);
        }
        out
    }
}

fn luma_plane(data: &[u8], cam: (usize, usize)) -> Plane<'_> {
    Plane {
        data,
        format: PixelFormat::Luma8,
        width: cam.0 as u32,
        height: cam.1 as u32,
        offset: 0,
        stride: cam.0,
    }
}

fn status(e: &Engine) -> serde_json::Value {
    e.status()
}

/// Soumet des images jusqu'à la question, l'accepte, puis jusqu'à la complétion ; rend le
/// nombre d'images soumises.
fn recevoir(
    e: &mut Engine,
    mut image: impl FnMut() -> Vec<u8>,
    cam: (usize, usize),
    max: usize,
) -> usize {
    for n in 0..max {
        let img = image();
        e.submit(&luma_plane(&img, cam), 50.0 * n as f64 + 1.0, 0)
            .expect("image");
        let s = status(e);
        if s["phase"] == "question" {
            let seq = s["question"]["seq"].as_u64().unwrap() as u32;
            e.answer(seq, true).expect("accord");
        }
        if e.phase() == Phase::Complete {
            return n + 1;
        }
    }
    panic!("fichier non reçu en {max} images : {}", status(e));
}

fn exporter(e: &mut Engine) -> (Vec<u8>, serde_json::Value) {
    e.export_open().expect("remise");
    let mut out = Vec::new();
    let mut buf = vec![0u8; 65_536];
    loop {
        let n = e.export_read(&mut buf).expect("lecture");
        if n == 0 {
            break;
        }
        out.extend_from_slice(&buf[..n]);
    }
    (out, e.export_finish().expect("fin"))
}

/// Réglages du récepteur optique égaux à ceux de la session rapide de l'application Android
/// (`FastConfig::default().realtime().receiver`, runtime de `vorqalux-rx`), champ par champ.
#[test]
fn configuration_egale_a_celle_d_android() {
    let android = vorqalux_rx::runtime::fast::FastConfig::default()
        .realtime()
        .receiver;
    assert_eq!(format!("{:?}", receiver_config()), format!("{android:?}"));
}

/// Le moteur (étages chronométrés un à un) décode exactement ce que décode le récepteur hors
/// ligne `Ff1Receiver::push_frame` aux mêmes réglages, image par image : sans dégradation
/// ([`Degrade::NONE`]), et avec celle du module (aucun état ne dépasse 20 itérations ni n'échoue
/// en image directe).
#[test]
fn moteur_egal_au_recepteur_hors_ligne() {
    for degrade in [Degrade::NONE, Degrade::default()] {
        egal_au_recepteur_hors_ligne(degrade);
    }
}

fn egal_au_recepteur_hors_ligne(degrade: Degrade) {
    let data: Arc<[u8]> = fichier(120_000, 0x5EB0_C0DE).into();
    let cam = (1280, 720);
    let zone = (1264, 704);
    let mut tx = Emission::new("egal.bin", &data, zone, 0x0102_0304);
    let mut e = Engine::with_degrade(MAX_FILE_BYTES, native_clock, degrade).unwrap();
    e.enable_digest();
    let mut rx = Ff1Receiver::new(receiver_config());
    let mut h = DIGEST_SEED;
    let mut states = 0;
    for n in 0..40u64 {
        let img = tx.next_camera(cam, zone);
        e.submit(&luma_plane(&img, cam), 50.0 * n as f64 + 1.0, 0)
            .unwrap();
        let step = rx.push_frame(&FrameInput {
            index: n,
            ts: Some((50 * n as i64 + 1) * 1_000_000),
            dropped_before: 0,
            luma: &img,
            width: cam.0,
            height: cam.1,
        });
        for st in &step.states {
            state_digest(&mut h, st);
            states += 1;
        }
    }
    assert!(states > 30, "{states} états");
    assert_eq!(e.counters().states, states);
    assert_eq!(e.digest(), Some(h));
}

/// Fichier de 300 000 octets émis dans une zone 1264 × 704, caméra 1280 × 720 : question avant
/// toute écriture, accord, fichier reconstruit, remis par morceaux, SHA-256 égal à la source.
#[test]
fn reception_du_parcours_simple() {
    let data: Arc<[u8]> = fichier(300_000, 0x5EB0_C0DE).into();
    let cam = (1280, 720);
    let zone = (1264, 704);
    let mut tx = Emission::new("essai-web.bin", &data, zone, 0x0B0B_0B0B);
    let mut e = Engine::new(MAX_FILE_BYTES, native_clock).unwrap();
    // Jusqu'à la question : rien n'est écrit.
    let mut n = 0;
    loop {
        let img = tx.next_camera(cam, zone);
        e.submit(&luma_plane(&img, cam), 50.0 * n as f64 + 1.0, 0)
            .unwrap();
        n += 1;
        if e.phase() == Phase::Question {
            break;
        }
        assert!(n < 60, "aucune question : {}", status(&e));
    }
    let s = status(&e);
    assert_eq!(s["question"]["name"], "essai-web.bin");
    assert_eq!(s["question"]["size"], 300_000);
    assert_eq!(e.storage_bytes(), 0, "rien d'écrit avant l'accord");
    assert!(e.answer(999, true).is_err(), "réponse à une autre question");
    let seq = s["question"]["seq"].as_u64().unwrap() as u32;
    e.answer(seq, true).unwrap();
    let k = recevoir(&mut e, || tx.next_camera(cam, zone), cam, 400);
    let (out, fin) = exporter(&mut e);
    assert_eq!(out.len(), data.len());
    assert!(out == *data, "octets remis égaux à la source");
    assert_eq!(fin["verified"], true, "{fin}");
    let s = status(&e);
    assert_eq!(s["phase"], "complete");
    eprintln!("reçu en {} images ; {}", n + k, s);
}

/// Changement de taille de l'émetteur en cours de réception (nouvelle session sur les mêmes
/// octets, compteur continué, comme `Engine::restart` de l'émetteur Web) : le même fichier est
/// poursuivi et reçu.
#[test]
fn changement_de_taille() {
    let data: Arc<[u8]> = fichier(300_000, 0x5EB0_C0DE).into();
    let cam = (2000, 1160);
    let (za, zb) = ((1904, 1064), (1264, 704));
    let mut a = Emission::new("essai-web.bin", &data, za, 0xFFFF_FFF0);
    let mut e = Engine::new(MAX_FILE_BYTES, native_clock).unwrap();
    let mut t = 0.0;
    let accepte = |e: &mut Engine| {
        let s = status(e);
        if s["phase"] == "question" {
            e.answer(s["question"]["seq"].as_u64().unwrap() as u32, true)
                .unwrap();
        }
    };
    for _ in 0..24 {
        let img = a.next_camera(cam, za);
        t += 50.0;
        e.submit(&luma_plane(&img, cam), t, 0).unwrap();
        accepte(&mut e);
    }
    assert_eq!(e.phase(), Phase::Receiving, "{}", status(&e));
    let avant = status(&e)["file"]["symbols_useful"].as_u64().unwrap();
    assert!(avant > 0);
    let mut b = Emission::new("essai-web.bin", &data, zb, a.next_counter);
    let mut n = 0;
    while e.phase() != Phase::Complete {
        let img = b.next_camera(cam, zb);
        t += 50.0;
        e.submit(&luma_plane(&img, cam), t, 0).unwrap();
        accepte(&mut e);
        n += 1;
        assert!(n < 400, "non reçu : {}", status(&e));
    }
    let (out, fin) = exporter(&mut e);
    assert!(out == *data);
    assert_eq!(fin["verified"], true);
    eprintln!("changement de taille : {n} images après le changement");
}

/// « Refuser » : le fichier n'est plus proposé, rien n'est écrit ; un fichier plus gros que la
/// taille maximale de la session n'est pas proposé (phase `too_big`), rien n'est écrit.
#[test]
fn refus_et_fichier_trop_gros() {
    let data: Arc<[u8]> = fichier(100_000, 7).into();
    let cam = (1280, 720);
    let zone = (1264, 704);
    let mut tx = Emission::new("refuse.bin", &data, zone, 77);
    let mut e = Engine::new(MAX_FILE_BYTES, native_clock).unwrap();
    let mut refused = false;
    for n in 0..120 {
        let img = tx.next_camera(cam, zone);
        e.submit(&luma_plane(&img, cam), 50.0 * f64::from(n) + 1.0, 0)
            .unwrap();
        let s = status(&e);
        if s["phase"] == "question" {
            assert!(!refused, "fichier refusé proposé de nouveau");
            e.answer(s["question"]["seq"].as_u64().unwrap() as u32, false)
                .unwrap();
            refused = true;
        }
    }
    assert!(refused);
    assert_eq!(e.phase(), Phase::Searching);
    assert_eq!(e.storage_bytes(), 0);
    assert_eq!(status(&e)["refused"], 1);

    let mut tx = Emission::new("gros.bin", &data, zone, 99);
    let mut e = Engine::new(65_536, native_clock).unwrap();
    for n in 0..30 {
        let img = tx.next_camera(cam, zone);
        e.submit(&luma_plane(&img, cam), 50.0 * f64::from(n) + 1.0, 0)
            .unwrap();
    }
    let s = status(&e);
    assert_eq!(s["phase"], "too_big", "{s}");
    assert_eq!(s["too_big"]["size"], 100_000);
    assert_eq!(s["too_big"]["name"], "gros.bin");
    assert_eq!(s["too_big"]["max"], 65_536);
    assert!(s["question"].is_null());
    assert_eq!(e.storage_bytes(), 0);
}

/// Image RGBA (et BGRA, avec un pas de rangée plus large) d'une luminance `l` = `(l, l, l, 255)` :
/// même décodage que le plan de luminance.
#[test]
fn rgba_et_bgra_egaux_a_la_luminance() {
    let data: Arc<[u8]> = fichier(50_000, 3).into();
    let cam = (1280, 720);
    let zone = (1264, 704);
    let mut tx = Emission::new("rgba.bin", &data, zone, 5);
    let imgs: Vec<Vec<u8>> = (0..12).map(|_| tx.next_camera(cam, zone)).collect();
    let mut digests = Vec::new();
    for fmt in [
        PixelFormat::Luma8,
        PixelFormat::Rgba8888,
        PixelFormat::Bgra8888,
    ] {
        let mut e = Engine::new(MAX_FILE_BYTES, native_clock).unwrap();
        e.enable_digest();
        let pad = if fmt == PixelFormat::Bgra8888 { 64 } else { 0 };
        for (n, l) in imgs.iter().enumerate() {
            let bpp = fmt.bytes_per_pixel();
            let stride = cam.0 * bpp + pad;
            let mut buf = vec![0u8; 16 + stride * cam.1];
            for r in 0..cam.1 {
                for c in 0..cam.0 {
                    let v = l[r * cam.0 + c];
                    let o = 16 + r * stride + c * bpp;
                    if bpp == 1 {
                        buf[o] = v;
                    } else {
                        buf[o..o + 4].copy_from_slice(&[v, v, v, 255]);
                    }
                }
            }
            let p = Plane {
                data: &buf,
                format: fmt,
                width: cam.0 as u32,
                height: cam.1 as u32,
                offset: 16,
                stride,
            };
            e.submit(&p, 50.0 * n as f64 + 1.0, 0).unwrap();
        }
        assert!(e.counters().states > 5);
        digests.push(e.digest());
    }
    assert_eq!(digests[0], digests[1]);
    assert_eq!(digests[0], digests[2]);
}

/// Images hors bornes refusées sans panique ni lecture hors du tampon.
#[test]
fn images_refusees() {
    let mut e = Engine::new(MAX_FILE_BYTES, native_clock).unwrap();
    let buf = vec![0u8; 1280 * 720];
    let base = Plane {
        data: &buf,
        format: PixelFormat::Luma8,
        width: 1280,
        height: 720,
        offset: 0,
        stride: 1280,
    };
    assert!(e.submit(&base, 1.0, 0).is_ok());
    for p in [
        Plane {
            width: 5000,
            ..base
        },
        Plane { height: 10, ..base },
        Plane { offset: 1, ..base },
        Plane {
            stride: 1000,
            ..base
        },
        Plane {
            stride: 1281,
            ..base
        },
        Plane {
            format: PixelFormat::Rgba8888,
            ..base
        },
        Plane {
            offset: usize::MAX,
            ..base
        },
        Plane {
            stride: usize::MAX / 2,
            ..base
        },
    ] {
        assert!(e.submit(&p, 2.0, 0).is_err(), "{p:?}");
    }
    // Images noires et horodatages absurdes : aucune trame, aucune erreur.
    for ts in [f64::NAN, -5.0, 1e300, 0.0] {
        e.submit(&base, ts, 3).unwrap();
    }
    let s = status(&e);
    assert_eq!(s["phase"], "searching");
    assert_eq!(s["frames"]["submitted"], 5);
    assert_eq!(s["frames"]["dropped_declared"], 12);
}

/// Nom hostile (`rapport` + U+202E + `gpj.exe`, qui s'afficherait « rapportexe.jpg ») : la
/// question, le fichier reçu et le refus de taille montrent le nom ASSAINI, comme l'application
/// Android ; le nom brut reste à part (`raw_name`).
#[test]
fn nom_hostile_assaini() {
    let data: Arc<[u8]> = fichier(40_000, 9).into();
    let cam = (1280, 720);
    let zone = (1264, 704);
    let hostile = "rapport\u{202E}gpj.exe";
    let mut tx = Emission::new(hostile, &data, zone, 31);
    let mut e = Engine::new(MAX_FILE_BYTES, native_clock).unwrap();
    let k = recevoir(&mut e, || tx.next_camera(cam, zone), cam, 300);
    let s = status(&e);
    assert!(k > 0);
    assert_eq!(s["final"]["name"], "rapportgpj.exe", "{s}");
    assert_eq!(s["final"]["raw_name"], hostile);
    let info = e.export_open().unwrap();
    assert_eq!(info["name"], "rapportgpj.exe");

    let mut tx = Emission::new(hostile, &data, zone, 32);
    let mut e = Engine::new(1000, native_clock).unwrap();
    for n in 0..30 {
        let img = tx.next_camera(cam, zone);
        e.submit(&luma_plane(&img, cam), 50.0 * f64::from(n) + 1.0, 0)
            .unwrap();
    }
    let s = status(&e);
    assert_eq!(s["too_big"]["name"], "rapportgpj.exe", "{s}");
    assert_eq!(s["too_big"]["raw_name"], hostile);
}

/// Refus d'une session précédente de la même page (`refuse_id`) : le fichier n'est jamais
/// proposé dans la nouvelle session, rien n'est écrit.
#[test]
fn refus_garde_d_une_session_a_l_autre() {
    let data: Arc<[u8]> = fichier(60_000, 12).into();
    let cam = (1280, 720);
    let zone = (1264, 704);
    let mut tx = Emission::new("refuse.bin", &data, zone, 300);
    let mut e = Engine::new(MAX_FILE_BYTES, native_clock).unwrap();
    let mut id = None;
    for n in 0..60 {
        let img = tx.next_camera(cam, zone);
        e.submit(&luma_plane(&img, cam), 50.0 * f64::from(n) + 1.0, 0)
            .unwrap();
        let s = status(&e);
        if s["phase"] == "question" {
            id = Some(s["question"]["manifest_id"].as_str().unwrap().to_string());
            break;
        }
    }
    let id = id.expect("question");
    let mut bytes = [0u8; 32];
    for (i, b) in bytes.iter_mut().enumerate() {
        *b = u8::from_str_radix(&id[2 * i..2 * i + 2], 16).unwrap();
    }
    let mut e = Engine::new(MAX_FILE_BYTES, native_clock).unwrap();
    e.refuse_id(bytes);
    for n in 0..120 {
        let img = tx.next_camera(cam, zone);
        e.submit(&luma_plane(&img, cam), 50.0 * f64::from(n) + 1.0, 0)
            .unwrap();
        assert_ne!(status(&e)["phase"], "question");
    }
    assert_eq!(e.storage_bytes(), 0);
}
