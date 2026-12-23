//! Les trames du module, aux deux vitesses, sont lues par la session de réception TEMPS RÉEL de
//! l'application Android (`vorqalux_rx::runtime::fast::FastSession`, celle de « Recevoir ») sans
//! aucun réglage de format : le récepteur lit le module, la cellule et le code dans le bandeau de
//! chaque état. Seuls changent, pour le banc : l'accord automatique (`accept: first` ; l'application
//! demande l'accord du visiteur), une file d'entrée large et la dégradation coupée (chaque image
//! est attendue jusqu'à son traitement, comme `apps/desktop/tests/surface_continuite.rs`).
//!
//! SIMULATION « image écran directe » : la caméra est une image fixe de la taille du canvas, la
//! trame y est copiée pixel pour pixel à son origine (marge noire de 8 px), une image par état ;
//! rien d'optique (flou, perspective, cadence de la caméra 4K) n'est simulé.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use sha2::{Digest, Sha256};
use vorqalux_rx::runtime::fast::{FastFrame, FastSession, FastSnapshot, FastSubmit};
use vq_web_tx::moteur::{Engine, PixelFormat};
use vq_web_tx::reglages::{Speed, DEFAULT_PROGRAM, FAST_PROGRAM};

const CONFIG: &str = r#"{"accept":"first","input_queue":4096,"degrade":false}"#;
const MARGE: usize = 8;
const PERIODE_NS: i64 = 50_000_000;

fn fichier(taille: usize) -> Vec<u8> {
    let mut x: u32 = 0x00C0_FFEE;
    (0..taille)
        .map(|_| {
            x ^= x << 13;
            x ^= x >> 17;
            x ^= x << 5;
            x as u8
        })
        .collect()
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn attendre(s: &FastSession, n: u64) -> FastSnapshot {
    let t = Instant::now();
    loop {
        let v = s.snapshot().expect("instantané");
        if v.frames.processed >= n || t.elapsed() > Duration::from_secs(120) {
            return v;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
}

/// Émet `data` à la vitesse `speed` dans un canvas `canvas` (zone = canvas moins la marge) et le
/// fait lire par FastSession ; rend (images soumises jusqu'au fichier, programme émis, états d'un
/// tour CALCULÉS par le module).
fn emission_lue(speed: Speed, canvas: (usize, usize), data: &[u8], max: u64) -> (u64, String, f64) {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!(
        "vq-web-reception-{}-{}x{}-{}-{}",
        speed.name(),
        canvas.0,
        canvas.1,
        data.len(),
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("dossier");
    let arc: Arc<[u8]> = data.to_vec().into();
    let mut e = Engine::prepare("lu.bin", arc, &mut |_, _| {}).expect("préparation");
    e.set_speed(speed);
    let zone = ((canvas.0 - 2 * MARGE) as u32, (canvas.1 - 2 * MARGE) as u32);
    let v = e
        .start(zone.0, zone.1, 60.0, 0x1357_9BDF)
        .expect("démarrage");
    let (fw, fh) = (
        v["frame_width"].as_u64().unwrap() as usize,
        v["frame_height"].as_u64().unwrap() as usize,
    );
    let (ox, oy) = (
        MARGE + v["origin_x"].as_u64().unwrap() as usize,
        MARGE + v["origin_y"].as_u64().unwrap() as usize,
    );
    let programme = v["program"].as_str().unwrap().to_string();
    let tour = v["lap_states"].as_f64().expect("lap_states");
    let s = FastSession::create(&dir, CONFIG).expect("session de réception");
    let mut image = vec![0u8; canvas.0 * canvas.1];
    let mut luma = Vec::new();
    let mut fin = None;
    for i in 0..max {
        e.next_into(&mut luma, PixelFormat::Luma8).unwrap().unwrap();
        for y in 0..fh {
            let d = (oy + y) * canvas.0 + ox;
            image[d..d + fw].copy_from_slice(&luma[y * fw..(y + 1) * fw]);
        }
        let r = s.submit(&FastFrame {
            luma: &image,
            width: canvas.0 as u32,
            height: canvas.1 as u32,
            row_stride: canvas.0 as u32,
            pixel_stride: 1,
            timestamp_ns: Some(i as i64 * PERIODE_NS),
            frame_number: Some(i),
            dropped_before: Some(0),
        });
        assert_eq!(r, FastSubmit::Accepted);
        let snap = attendre(&s, i + 1);
        let complet = snap
            .progress
            .as_ref()
            .is_some_and(|p| p.verified == p.chunk_count)
            || snap.final_file.is_some();
        if complet {
            fin = Some(i + 1);
            break;
        }
    }
    let f = s.finalize().expect("finalisation");
    let ff = f.final_file.expect("fichier reconstruit");
    let relu = std::fs::read(&ff.path).expect("lecture");
    assert_eq!(
        hex(&Sha256::digest(&relu)),
        hex(&Sha256::digest(data)),
        "SHA-256"
    );
    let _ = std::fs::remove_dir_all(&dir);
    (
        fin.expect("fichier complet avant la borne"),
        programme,
        tour,
    )
}

#[test]
fn les_deux_vitesses_sont_lues_par_la_session_android_par_defaut() {
    let data = fichier(600_000);
    for (speed, canvas, attendu) in [
        (Speed::Standard, (1280, 720), "c2:3x4,c2:2x3,c4:3x9"),
        (Speed::Fast, (1280, 720), FAST_PROGRAM),
        (Speed::Standard, (1920, 1080), DEFAULT_PROGRAM),
        (Speed::Fast, (1920, 1080), FAST_PROGRAM),
    ] {
        let (n, programme, _) = emission_lue(speed, canvas, &data, 400);
        println!(
            "{} {}x{} : programme {programme}, fichier de {} octets complet à l'image {n}",
            speed.name(),
            canvas.0,
            canvas.1,
            data.len()
        );
        assert_eq!(programme, attendu);
    }
}

/// Vitesse « webcam » (émetteur Web 0.4, programme à un type `c6:0x16`) : mêmes conditions, canvas
/// 1920 × 1080 (zone 1904 × 1064, c6:0 au module 20). SIMULATION seulement : aucune webcam n'a filmé
/// ce programme émis par un navigateur. Fichier d'un chunk PLEIN (262 144 octets), parce que la
/// borne mesure le débit, pas la voie courte de l'ADR 0022 : le récepteur a besoin des K = 1 024
/// symboles et finit dans le premier tour, à moins de 10 % de sa fin (le quota d'un tour est
/// (K + 2) × 1,1).
#[test]
fn la_vitesse_webcam_est_lue_par_la_session_android_par_defaut() {
    let data = fichier(262_144);
    let (n, programme, tour) = emission_lue(Speed::Webcam, (1920, 1080), &data, 3000);
    println!(
        "webcam 1920x1080 : programme {programme}, fichier de {} octets complet à l'image {n} ; tour CALCULÉ {tour:.1} états",
        data.len()
    );
    assert_eq!(programme, "c6:0");
    let r = n as f64 / tour;
    assert!(
        (0.85..=1.0).contains(&r),
        "fichier complet à l'image {n} pour un tour de {tour:.1} états"
    );
}

/// Même vitesse, petit fichier (20 000 octets, 79 symboles) : le récepteur connaît le bourrage qui
/// suit (ADR 0022) et finit bien avant la fin du tour, dont la durée, elle, ne change pas.
#[test]
fn un_petit_fichier_finit_bien_avant_un_tour() {
    let data = fichier(20_000);
    let (n, programme, tour) = emission_lue(Speed::Webcam, (1920, 1080), &data, 3000);
    println!(
        "webcam 1920x1080 : programme {programme}, fichier de {} octets complet à l'image {n} ; tour CALCULÉ {tour:.1} états",
        data.len()
    );
    assert_eq!(programme, "c6:0");
    assert!(
        (n as f64) < tour / 5.0,
        "fichier complet à l'image {n} pour un tour de {tour:.1} états"
    );
}
