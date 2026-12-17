//! Tests natifs de l'émetteur Web (TEST logiciel, aucun écran, aucune caméra).
//!
//! 1. `reglages_egaux_a_ceux_d_android` : les réglages demandés par le module sont ceux que le cœur
//!    Android (`vq_ffi_tx::settings::resolve` sur `EmitSettings::default()`) rend, champ par
//!    champ, sur une grille de fréquences ; même tenue (`hold_for`) sur une grille de durées.
//! 2. `trames_identiques_a_l_emission_android` : pour un même fichier, une même zone et un même
//!    compteur initial, l'ÉMISSION NATIVE DU TÉLÉPHONE (`vq_ffi_tx::TxEngine` : préparation depuis
//!    la mémoire, démarrage dans la zone, états écrits en RGBA comme pour le `Bitmap` Android,
//!    présentation simulée à 60 Hz) rend des images dont les SHA-256 sont exactement les lignes
//!    d'`attendu.txt` ; le moteur du module, compilé en natif, rend les mêmes. Le script Node
//!    `tools/web_tx.mjs` compare le module `.wasm` au même fichier : les trames du module sont
//!    donc identiques octet pour octet à celles de l'émission native. Six zones (dont le
//!    programme réduit, le type unique de repli, le portrait et une zone 4K) et un changement de
//!    taille en cours d'émission (référence native : nouvelle émission du même fichier dont le
//!    compteur initial suit le dernier état, comme la fenêtre redimensionnable de l'émetteur
//!    Windows), compteur qui passe par 2³² − 1.
//! 3. Contrôles du moteur : refus (fichier vide, trop gros, reprise sans démarrage), même
//!    manifeste et compteur continué après un changement de taille, exports C.

use std::sync::Arc;
use std::time::Duration;

use sha2::{Digest, Sha256};
use vorqalux_tx::runtime::TxPlatform;
use vq_ffi_tx::settings::{resolve, EmitSettings};
use vq_ffi_tx::{PixelFormat as NativeFormat, Stage, TxEngine, Vsync};
use vq_web_tx::moteur::{fit_zone, Engine, PixelFormat, MAX_FILE_BYTES};
use vq_web_tx::reglages::Speed;
use vq_web_tx::{exports, reglages};

const ATTENDU: &str = include_str!("../attendu.txt");

/// Nom annoncé du fichier d'essai.
const NOM: &str = "essai-web.bin";
/// Taille du fichier d'essai (deux chunks).
const TAILLE: usize = 300_000;
/// États par zone : une période du programme par défaut (4 + 3 + 4 + 5).
const ETATS: usize = 16;
/// Compteur initial des zones.
const COMPTEUR: u32 = 0x2468_ACE0;
/// Changement de taille : zones, états dans chacune, compteur initial (passe par 2³² − 1).
const CHANGEMENT: [(u32, u32); 2] = [(1904, 1064), (1264, 704)];
const ETATS_CHANGEMENT: usize = 10;
const COMPTEUR_CHANGEMENT: u32 = 0xFFFF_FFF6;
/// Zones du mode « Rapide » : canvas 1280 × 720, 1920 × 1080, plein écran d'une dalle 3200 × 2000
/// sous la barre du composant à 200 % (3200 × (2000 − 88) moins la marge), plus petite surface.
const ZONES_RAPIDE: [(u32, u32); 4] = [(1264, 704), (1904, 1064), (3184, 1896), (518, 291)];
/// Fréquence de la présentation simulée (Hz).
const HZ: f64 = 60.0;

/// Zones d'émission (pixels physiques, marge déjà retirée) : canvas 1280 × 720, 1920 × 1080,
/// 2560 × 1440 et 3840 × 2160 moins 8 px de chaque côté ; portrait 720 × 1280 ; plus petite
/// surface acceptée par la règle (type unique de repli).
const ZONES: [(u32, u32); 6] = [
    (1264, 704),
    (1904, 1064),
    (2544, 1424),
    (3824, 2144),
    (704, 1264),
    (518, 291),
];

/// Fichier d'essai : xorshift32 de graine 0x5EB0_C0DE, octet de poids faible (même générateur
/// dans `tools/web_tx.mjs`).
fn fichier() -> Vec<u8> {
    let mut x: u32 = 0x5EB0_C0DE;
    (0..TAILLE)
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

/// Lignes utiles (ni commentaire ni ligne vide), fins de ligne `\r` retirées.
fn lignes(texte: &str) -> Vec<String> {
    texte
        .lines()
        .map(|l| l.trim_end_matches('\r'))
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(str::to_owned)
        .collect()
}

/// Émission NATIVE du téléphone (`vq_ffi_tx::TxEngine`, chemin de l'application Android) : `n`
/// états dans la zone `zone`, compteur initial `compteur`, images RGBA ; rend la ligne de la trame
/// et une ligne par état.
fn emission_android(data: &[u8], zone: (u32, u32), compteur: u32, n: usize, out: &mut Vec<String>) {
    emission_android_programme(data, zone, compteur, n, out, None);
}

/// Même émission native avec le programme `programme` à la place du défaut (mode « Rapide » :
/// `{"program": "c2:3x10,c2:0x6"}`, le reste aux défauts du téléphone).
fn emission_android_programme(
    data: &[u8],
    zone: (u32, u32),
    compteur: u32,
    n: usize,
    out: &mut Vec<String>,
    programme: Option<&str>,
) {
    let e = TxEngine::new(TxPlatform::PORTABLE);
    e.prepare_bytes(NOM, data.to_vec())
        .expect("préparation native");
    // Réglages du parcours simple : défauts, compteur imposé pour la comparaison.
    let reglages = match programme {
        None => format!(r#"{{"initial_counter":{compteur}}}"#),
        Some(p) => format!(r#"{{"initial_counter":{compteur},"program":"{p}"}}"#),
    };
    let ecran = format!(
        r#"{{"width":{},"height":{},"refresh_hz":{HZ}}}"#,
        zone.0, zone.1
    );
    let info = e.start(&reglages, &ecran, None).expect("démarrage natif");
    out.push(format!(
        "trame {}x{} : {}x{} origine {},{} M {} programme {}",
        zone.0,
        zone.1,
        info.frame_width,
        info.frame_height,
        info.origin_x,
        info.origin_y,
        info.module,
        info.fit.program
    ));
    let mut buf = vec![0u8; (info.frame_width * info.frame_height * 4) as usize];
    let periode = (1e9 / HZ) as u64;
    let mut t = 0u64;
    for i in 0..n {
        let st = match e
            .stage(
                &mut buf,
                NativeFormat::Rgba8888,
                Some(Duration::from_secs(30)),
            )
            .expect("état natif")
        {
            Stage::Staged(s) => s,
            autre => panic!("état natif {i} : {autre:?}"),
        };
        assert!(e.commit().expect("commit"));
        // Présentation simulée : rafraîchissements jusqu'à ce que l'état soit montré.
        loop {
            t += periode;
            if e.on_vsync(t).expect("vsync") == Vsync::Show {
                break;
            }
        }
        out.push(format!(
            "etat {}x{} {i} compteur {:08x} type {} sha256 {}",
            zone.0,
            zone.1,
            st.counter,
            st.type_index.map_or("-".into(), |t| t.to_string()),
            hex(&Sha256::digest(&buf))
        ));
    }
    let r = e.finish("fin de l'essai").expect("bilan");
    assert_eq!(r.states_staged, n as u64);
}

/// Mêmes lignes par le moteur du module compilé en natif.
fn emission_web(
    engine: &mut Engine,
    zone: (u32, u32),
    n: usize,
    out: &mut Vec<String>,
    v: serde_json::Value,
) {
    let g = |k: &str| v[k].as_u64().unwrap_or_else(|| panic!("champ {k}"));
    out.push(format!(
        "trame {}x{} : {}x{} origine {},{} M {} programme {}",
        zone.0,
        zone.1,
        g("frame_width"),
        g("frame_height"),
        g("origin_x"),
        g("origin_y"),
        g("module"),
        v["program"].as_str().expect("programme")
    ));
    let mut buf = Vec::new();
    for i in 0..n {
        let m = engine
            .next_into(&mut buf, PixelFormat::Rgba8888)
            .expect("état web")
            .expect("carrousel continu");
        out.push(format!(
            "etat {}x{} {i} compteur {:08x} type {} sha256 {}",
            zone.0,
            zone.1,
            m.counter,
            m.type_index.map_or("-".into(), |t| t.to_string()),
            hex(&Sha256::digest(&buf))
        ));
    }
}

#[test]
fn reglages_egaux_a_ceux_d_android() {
    assert_eq!(
        reglages::DEFAULT_PROGRAM,
        vq_ffi_tx::settings::DEFAULT_PROGRAM
    );
    assert_eq!(reglages::STATE_MS, vq_ffi_tx::settings::REFERENCE_STATE_MS);
    assert_eq!(
        reglages::REQUESTED_MODULE,
        vq_ffi_tx::settings::DEFAULT_PHONE_MODULE
    );
    assert_eq!(reglages::MAX_HOLD, vq_ffi_tx::settings::MAX_HOLD);
    for hz in [
        24.0, 30.0, 48.0, 50.0, 59.94, 60.0, 72.0, 75.0, 90.0, 100.0, 119.88, 120.0, 144.0, 165.0,
        240.0, 360.0,
    ] {
        let android = resolve(
            &EmitSettings {
                initial_counter: Some(42),
                render_threads: 1,
                ..EmitSettings::default()
            },
            hz,
        )
        .expect("réglages Android");
        assert_eq!(
            reglages::requested(hz, Some(42)).unwrap(),
            android,
            "{hz} Hz"
        );
        // Mode « Rapide » : mêmes réglages qu'Android avec le programme G-A à la place du défaut.
        let android_rapide = resolve(
            &EmitSettings {
                initial_counter: Some(42),
                render_threads: 1,
                program: Some(reglages::FAST_PROGRAM.into()),
                ..EmitSettings::default()
            },
            hz,
        )
        .expect("réglages Android, programme G-A");
        assert_eq!(
            reglages::requested_for(Speed::Fast, hz, Some(42)).unwrap(),
            android_rapide,
            "rapide, {hz} Hz"
        );
    }
    for ms in [1.0, 16.7, 33.3, 40.0, 50.0, 66.7, 100.0, 250.0] {
        for hz in [30.0, 59.94, 60.0, 75.0, 90.0, 119.88, 120.0, 144.0, 240.0] {
            assert_eq!(
                reglages::hold_for(ms, hz).ok(),
                vq_ffi_tx::settings::hold_for(ms, hz).ok(),
                "{ms} ms à {hz} Hz"
            );
        }
    }
}

#[test]
fn trames_identiques_a_l_emission_android() {
    let data = fichier();
    let mut android = Vec::new();
    let mut web = Vec::new();
    android.push(format!(
        "fichier {NOM} {TAILLE} octets sha256 {}",
        hex(&Sha256::digest(&data))
    ));
    web.push(android[0].clone());
    let arc: Arc<[u8]> = data.clone().into();
    let mut engine =
        Engine::prepare(NOM, Arc::clone(&arc), &mut |_, _| {}).expect("préparation web");
    let manifeste = format!(
        "manifeste {} etiquette {}",
        engine.info().manifest_id,
        engine.info().tag
    );
    android.push(manifeste.clone());
    web.push(manifeste);
    for &zone in &ZONES {
        emission_android(&data, zone, COMPTEUR, ETATS, &mut android);
        let v = engine
            .start(zone.0, zone.1, HZ, COMPTEUR)
            .expect("démarrage web");
        emission_web(&mut engine, zone, ETATS, &mut web, v);
    }
    // Changement de taille : la référence native est une nouvelle émission du même fichier dont
    // le compteur initial suit le dernier état de la première.
    android.push("changement de taille".into());
    web.push("changement de taille".into());
    emission_android(
        &data,
        CHANGEMENT[0],
        COMPTEUR_CHANGEMENT,
        ETATS_CHANGEMENT,
        &mut android,
    );
    let suite = COMPTEUR_CHANGEMENT.wrapping_add(ETATS_CHANGEMENT as u32);
    emission_android(&data, CHANGEMENT[1], suite, ETATS_CHANGEMENT, &mut android);
    let v = engine
        .start(CHANGEMENT[0].0, CHANGEMENT[0].1, HZ, COMPTEUR_CHANGEMENT)
        .expect("démarrage web");
    emission_web(&mut engine, CHANGEMENT[0], ETATS_CHANGEMENT, &mut web, v);
    let v = engine
        .restart(CHANGEMENT[1].0, CHANGEMENT[1].1, HZ)
        .expect("changement de taille web");
    assert_eq!(v["initial_counter"].as_u64(), Some(u64::from(suite)));
    emission_web(&mut engine, CHANGEMENT[1], ETATS_CHANGEMENT, &mut web, v);

    // Mode « Rapide » (programme G-A) : mêmes comparaisons, référence native au même programme.
    android.push("vitesse rapide".into());
    web.push("vitesse rapide".into());
    engine.set_speed(Speed::Fast);
    for &zone in &ZONES_RAPIDE {
        emission_android_programme(
            &data,
            zone,
            COMPTEUR,
            ETATS,
            &mut android,
            Some(reglages::FAST_PROGRAM),
        );
        let v = engine
            .start(zone.0, zone.1, HZ, COMPTEUR)
            .expect("démarrage web rapide");
        assert_eq!(v["speed"], "fast");
        emission_web(&mut engine, zone, ETATS, &mut web, v);
    }

    let attendu = lignes(ATTENDU);
    if android != attendu {
        let p = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("attendu_calcule.txt");
        std::fs::write(&p, android.join("\n") + "\n").expect("écriture");
        panic!(
            "émission native différente d'attendu.txt ; calcul écrit dans {}",
            p.display()
        );
    }
    assert_eq!(web, android, "moteur web (natif) et émission Android");
    // 2 lignes d'en-tête, 6 zones (1 + 16 lignes), changement (1 + 2 × (1 + 10)), puis le mode
    // rapide (1 + 4 zones de 1 + 16 lignes).
    assert_eq!(attendu.len(), 2 + 6 * 17 + 1 + 22 + 1 + 4 * 17);
}

#[test]
fn refus_et_continuite() {
    let vide: Arc<[u8]> = Vec::new().into();
    assert!(Engine::prepare("vide.bin", vide, &mut |_, _| {})
        .err()
        .unwrap()
        .contains("vide"));
    let gros: Arc<[u8]> = vec![0u8; MAX_FILE_BYTES as usize + 1].into();
    assert!(Engine::prepare("gros.bin", gros, &mut |_, _| {})
        .err()
        .unwrap()
        .contains("taille maximale"));
    let data: Arc<[u8]> = fichier().into();
    let mut lus = Vec::new();
    let mut e = Engine::prepare(NOM, data, &mut |d, t| lus.push((d, t))).expect("préparation");
    assert_eq!(lus.last().copied(), Some((TAILLE as u64, TAILLE as u64)));
    assert!(e.restart(1264, 704, HZ).unwrap_err().contains("démarrer"));
    let mut buf = Vec::new();
    assert!(e.next_into(&mut buf, PixelFormat::Luma8).is_err());
    assert!(
        fit_zone(300, 200, HZ, Speed::Standard).is_err(),
        "zone sous le minimum de la règle"
    );
    let a = e.start(1904, 1064, HZ, 7).unwrap();
    for _ in 0..3 {
        e.next_into(&mut buf, PixelFormat::Luma8).unwrap().unwrap();
    }
    assert_eq!(buf.len(), 1904 * 1064);
    let b = e.restart(704, 1264, 59.94).unwrap();
    assert_eq!(
        a["file"], b["file"],
        "même fichier, même manifeste, même étiquette"
    );
    assert_eq!(b["initial_counter"], 10);
    let m = e.next_into(&mut buf, PixelFormat::Luma8).unwrap().unwrap();
    assert_eq!((m.seq, m.counter), (0, 10));
    let fw = b["frame_width"].as_u64().unwrap() as usize;
    let fh = b["frame_height"].as_u64().unwrap() as usize;
    assert_eq!(buf.len(), fw * fh);
    e.halt();
    assert!(!e.running());
    assert!(e.next_into(&mut buf, PixelFormat::Luma8).is_err());
    // Reprise après un arrêt : compteur continué.
    assert_eq!(e.restart(1264, 704, HZ).unwrap()["initial_counter"], 11);
}

#[test]
fn exports_c() {
    assert_eq!(exports::vq_web_abi(), 2);
    assert_eq!(exports::vq_web_input(0), 0);
    assert!(exports::last_text().contains("refusé"));
    assert_eq!(exports::vq_web_prepare(), -1);
    assert!(exports::vq_web_fit(1264, 704, 60.0, 0) == 1);
    let v: serde_json::Value = serde_json::from_str(&exports::last_text()).unwrap();
    assert_eq!(v["frame_width"], 1264);
    assert_eq!(exports::vq_web_fit(100, 100, 60.0, 0), -2);
    assert_eq!(
        exports::vq_web_fit(1264, 704, 60.0, 7),
        -2,
        "vitesse inconnue"
    );
    assert!(exports::vq_web_fit(1264, 704, 60.0, 1) == 1);
    let r: serde_json::Value = serde_json::from_str(&exports::last_text()).unwrap();
    assert_eq!(
        (r["speed"].as_str(), r["program"].as_str()),
        (Some("fast"), Some(reglages::FAST_PROGRAM))
    );
    assert_eq!(exports::vq_web_next(3), -2);
    assert_eq!(exports::vq_web_start(1264, 704, 60.0, 1, 0), -1);
    // Nom : réservé à la longueur exacte demandée, refusé au-delà de la borne (aucun débordement
    // possible du tampon par l'hôte ; non-régression de la relecture C3).
    assert_eq!(exports::vq_web_name(exports::MAX_NAME_BYTES + 1), 0);
    assert!(exports::last_text().contains("refusé"));
    assert_ne!(exports::vq_web_name(exports::MAX_NAME_BYTES), 0);
}
