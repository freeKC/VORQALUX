//! T05 (DOSSIER §12) en boucle optique SYNTHÉTIQUE complète : TxSession → Broadcaster →
//! Modulator → vq-sim (horloges indépendantes, rolling shutter, flou, bruit) → Demodulator →
//! Receiver → fichier final + SHA-256.
//!
//! Résultats de simulation uniquement. Pour tenir en profil de test, les tests non ignorés
//! utilisent un écran et un capteur réduits (960 × 540 : macro-cellule ≈ 3,4 pixels capteur ;
//! 1280 × 720 : ≈ 5 pixels, détails lisibles) avec le préréglage « typical ». La variante
//! 1920 × 1080 avec un fichier de 4 chunks est ignorée par défaut (plusieurs minutes) :
//! `cargo test -p vorqalux-lab --release --test t05_optical -- --ignored --nocapture`

mod common;

use common::{random_file, temp_dir};
use vorqalux_cli::common::parse_lanes;
use vorqalux_cli::sim::{run, Preset, SimOptions, SimReport};

/// Un seul chunk plein (C = 1, K = 1024), parce que la borne mesure le débit de la voie B, pas la
/// voie courte de l'ADR 0022 : un fichier plus court (48 Kio auparavant) finit sans les K symboles.
const SMALL: u64 = 256 * 1024;

fn sim(label: &str, len: u64, lanes: &str, blur: Option<f64>, res: (u32, u32)) -> SimReport {
    let dir = temp_dir(label);
    let file = dir.join("t05.bin");
    let sha = random_file(&file, len, 0x7005 + len);
    let mut o = SimOptions::new(file, dir.join("store"));
    o.preset = Preset::Typical;
    o.lanes = parse_lanes(lanes).unwrap();
    o.blur = blur;
    o.seed = Some(5);
    o.screen = res;
    o.resolution = Some(res);
    o.max_seconds = 400.0;
    let mut sink = Vec::new();
    let r = run(&o, &mut sink).expect("simulation");
    println!(
        "[simulation] {label} : {}x{}, voies {}, flou {:?}, {} octets, temps simulé {:.2} s, {} captures, CRC B/H/V/D = {}/{}/{}/{}, fragments nouveaux par voie {:?}, statut {}",
        res.0,
        res.1,
        r.lanes,
        blur,
        r.file_size,
        r.simulated_seconds,
        r.captures_delivered,
        r.optical.lanes[0].crc_ok,
        r.optical.lanes[1].crc_ok,
        r.optical.lanes[2].crc_ok,
        r.optical.lanes[3].crc_ok,
        r.lanes_stats
            .iter()
            .map(|l| (l.lane.clone(), l.fragments_new))
            .collect::<Vec<_>>(),
        r.status
    );
    assert_eq!(r.source_sha256, sha, "SHA-256 de préparation");
    if r.complete {
        let f = r.final_file.as_ref().unwrap();
        assert_eq!(f.sha256, sha, "fichier final différent de la source");
        assert_eq!(std::fs::read(&f.path).unwrap().len() as u64, len);
    }
    let _ = std::fs::remove_dir_all(&dir);
    r
}

/// Borne inférieure du temps de la voie B seule : il lui faut au moins K symboles de chaque
/// bloc, soit C·K·8 paquets de données (+1 slot manifeste sur 16) à 180 paquets/s (60 Hz,
/// tenue 6, 18 tuiles), quelles que soient les conditions.
fn b_alone_lower_bound_s(r: &SimReport) -> f64 {
    let data = u64::from(r.chunk_count) * u64::from(r.k) * 8;
    (data * 16).div_ceil(15) as f64 / 180.0
}

fn check_b_only(r: &SimReport) {
    assert_eq!(r.status, "PASS");
    assert_eq!(r.sha_match, Some(true));
    // Aucune voie de détail n'est émise : aucun paquet de détail ne peut être validé.
    for l in &r.optical.lanes[1..] {
        assert_eq!(l.crc_ok, 0, "voie {} sans émission", l.lane);
    }
    assert!(r.optical.lanes[0].crc_ok > 0);
    assert!(r.simulated_seconds >= b_alone_lower_bound_s(r) - 0.5);
}

fn check_all_lanes(all: &SimReport, b: Option<&SimReport>) {
    assert_eq!(all.status, "PASS");
    // Les voies de détail apportent des fragments que le récepteur n'avait pas.
    let detail_new: u64 = all.lanes_stats[1..].iter().map(|l| l.fragments_new).sum();
    assert!(detail_new > 0, "{:?}", all.lanes_stats);
    let bound = b.map_or_else(|| b_alone_lower_bound_s(all), |b| b.simulated_seconds);
    assert!(
        all.simulated_seconds < bound,
        "B+H+V+D {} s, référence B seule {bound} s",
        all.simulated_seconds
    );
}

/// Détails actifs à l'émission mais dégradés par le flou. `max_detail_pct` : part maximale
/// (en % des paquets valides de B) des paquets de détail encore valides, et part minimale
/// `100 − max_detail_pct` des fragments nouveaux apportés par B : le fichier est reconstruit
/// par B. Seuils choisis pour qualifier « illisible » (1 % à 960 × 540, σ = 1,5) ou « très
/// dégradé » (10 % à 1920 × 1080, σ = 2,5) ; les valeurs observées sont imprimées.
fn check_blurred(r: &SimReport, max_detail_pct: u64) {
    assert_eq!(
        r.status, "PASS",
        "B doit terminer malgré des détails illisibles"
    );
    let detail_ok: u64 = r.optical.lanes[1..].iter().map(|l| l.crc_ok).sum();
    assert!(
        detail_ok * 100 < r.optical.lanes[0].crc_ok * max_detail_pct,
        "détails encore lisibles : {detail_ok} paquets"
    );
    assert!(
        r.tx.packets_per_lane[1..].iter().all(|&n| n > 0),
        "détails émis"
    );
    let b_new = r.lanes_stats[0].fragments_new;
    let total_new: u64 = r.lanes_stats.iter().map(|l| l.fragments_new).sum();
    assert!(
        b_new * 100 >= total_new * (100 - max_detail_pct),
        "{:?}",
        r.lanes_stats
    );
}

#[test]
fn t05_lane_b_alone_reconstructs_file() {
    check_b_only(&sim("b", SMALL, "b", None, (960, 540)));
}

#[test]
fn t05_all_lanes_bring_distinct_packets_and_finish_sooner() {
    // 1280 × 720 : détails lisibles avec le préréglage « typical ». La comparaison se fait
    // contre la borne inférieure de B seule (aucun run B seul ne peut être plus rapide).
    check_all_lanes(&sim("bhvd", SMALL, "bhvd", None, (1280, 720)), None);
}

#[test]
fn t05_unreadable_details_b_still_finishes() {
    // σ = 1,5 pixel capteur à 960 × 540 : sous-cellule ≈ 1,7 pixel, les détails disparaissent.
    check_blurred(&sim("blur", SMALL, "bhvd", Some(1.5), (960, 540)), 1);
}

/// Variante 1920 × 1080, fichier de 4 chunks (offsets de voies distincts : floor(lane·C/4)),
/// préréglage « typical » complet ; référence B seule mesurée dans les mêmes conditions ; flou
/// σ = 2,5 px pour le cas « détails très dégradés », avec contrôle de non-régression de B.
#[test]
#[ignore = "lourd : cargo test -p vorqalux-lab --release --test t05_optical -- --ignored --nocapture"]
fn t05_full_hd_four_chunks() {
    let len = 3 * 262_144 + 40_000;
    let hd = (1920, 1080);
    let b = sim("hd-b", len, "b", None, hd);
    check_b_only(&b);
    let all = sim("hd-bhvd", len, "bhvd", None, hd);
    check_all_lanes(&all, Some(&b));
    let blurred = sim("hd-blur", len, "bhvd", Some(2.5), hd);
    check_blurred(&blurred, 10);
    // RECHERCHE_V2 §8 : B avec détails actifs sans régression de plus de 10 % face à B seule.
    assert!(
        blurred.simulated_seconds <= b.simulated_seconds * 1.10,
        "régression de B : {} s contre {} s",
        blurred.simulated_seconds,
        b.simulated_seconds
    );
}
