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
//!    Windows), compteur qui passe par 2³² − 1. Mêmes comparaisons pour la vitesse « Rapide » et,
//!    depuis l'émetteur Web 0.4, pour la vitesse « webcam » (programme à un type `c6:0x16`,
//!    référence : émission Android du même programme), changement de taille compris.
//! 3. Contrôles du moteur : refus (fichier vide, trop gros, reprise sans démarrage), même
//!    manifeste et compteur continué après un changement de taille, exports C.
//! 4. Tours du carrousel (`tours_du_carrousel`) : compte des tours achevés rendu avec chaque
//!    état, remis à zéro par une reprise ; reprise d'une session à un type
//!    (`reprise_a_un_type_reemet_le_debut_du_tour`) : la nouvelle session repart des mêmes
//!    symboles, à l'inverse d'une session mêlée.

use std::collections::HashSet;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use std::time::Duration;

use sha2::{Digest, Sha256};
use vorqalux_tx::content::MemorySource;
use vorqalux_tx::ff1::Ff1StateProducer;
use vorqalux_tx::runtime::fast_prod::producer_and_renderer;
use vorqalux_tx::runtime::fast_settings::{fast_config, framing_for};
use vorqalux_tx::runtime::surface::fit_surface;
use vorqalux_tx::runtime::TxPlatform;
use vorqalux_tx::{PolicyChoice, TxConfig, TxSession};
use vq_ffi_tx::settings::{resolve, EmitSettings};
use vq_ffi_tx::{PixelFormat as NativeFormat, Stage, TxEngine, Vsync};
use vq_web_tx::moteur::{fit_zone, plan_zone, Engine, PixelFormat, ZoneRefusal, MAX_FILE_BYTES};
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
/// Zones de la vitesse « webcam » (émetteur Web 0.4), toutes acceptées (c6:0) : module demandé
/// (1904 × 1064, 3184 × 1896, 1704 × 960), module réduit (1264 × 752 : M 7) et portrait
/// (1064 × 1904 : M 10). Les zones où la règle remplacerait c6:0 sont refusées
/// (`plans_webcam_par_zone`).
const ZONES_WEBCAM: [(u32, u32); 5] = [
    (1904, 1064),
    (3184, 1896),
    (1704, 960),
    (1264, 752),
    (1064, 1904),
];
/// Changement de taille en vitesse « webcam » : zones (toutes deux au module demandé).
const CHANGEMENT_WEBCAM: [(u32, u32); 2] = [(3184, 1896), (1904, 1064)];
/// Changement de taille en vitesse « webcam » : compteur initial.
const COMPTEUR_CHANGEMENT_WEBCAM: u32 = 0x0BAD_CAFE;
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
        // Vitesse « webcam » : mêmes réglages qu'Android avec le programme à un type c6:0x16
        // (session FF1 à un type des deux côtés).
        let android_webcam = resolve(
            &EmitSettings {
                initial_counter: Some(42),
                render_threads: 1,
                program: Some(reglages::WEBCAM_PROGRAM.into()),
                ..EmitSettings::default()
            },
            hz,
        )
        .expect("réglages Android, programme webcam");
        assert!(android_webcam.program.is_none());
        assert_eq!(
            reglages::requested_for(Speed::Webcam, hz, Some(42)).unwrap(),
            android_webcam,
            "webcam, {hz} Hz"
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

    // Vitesse « webcam » (programme à un type c6:0x16, émetteur Web 0.4) : mêmes comparaisons,
    // référence native au même programme, puis un changement de taille.
    android.push("vitesse webcam".into());
    web.push("vitesse webcam".into());
    engine.set_speed(Speed::Webcam);
    for &zone in &ZONES_WEBCAM {
        emission_android_programme(
            &data,
            zone,
            COMPTEUR,
            ETATS,
            &mut android,
            Some(reglages::WEBCAM_PROGRAM),
        );
        let v = engine
            .start(zone.0, zone.1, HZ, COMPTEUR)
            .expect("démarrage web webcam");
        assert_eq!(v["speed"], "webcam");
        assert_eq!(v["single_type"], true);
        emission_web(&mut engine, zone, ETATS, &mut web, v);
    }
    android.push("changement de taille webcam".into());
    web.push("changement de taille webcam".into());
    emission_android_programme(
        &data,
        CHANGEMENT_WEBCAM[0],
        COMPTEUR_CHANGEMENT_WEBCAM,
        ETATS_CHANGEMENT,
        &mut android,
        Some(reglages::WEBCAM_PROGRAM),
    );
    let suite_webcam = COMPTEUR_CHANGEMENT_WEBCAM.wrapping_add(ETATS_CHANGEMENT as u32);
    emission_android_programme(
        &data,
        CHANGEMENT_WEBCAM[1],
        suite_webcam,
        ETATS_CHANGEMENT,
        &mut android,
        Some(reglages::WEBCAM_PROGRAM),
    );
    let v = engine
        .start(
            CHANGEMENT_WEBCAM[0].0,
            CHANGEMENT_WEBCAM[0].1,
            HZ,
            COMPTEUR_CHANGEMENT_WEBCAM,
        )
        .expect("démarrage web webcam");
    emission_web(
        &mut engine,
        CHANGEMENT_WEBCAM[0],
        ETATS_CHANGEMENT,
        &mut web,
        v,
    );
    let v = engine
        .restart(CHANGEMENT_WEBCAM[1].0, CHANGEMENT_WEBCAM[1].1, HZ)
        .expect("changement de taille web webcam");
    assert_eq!(v["initial_counter"].as_u64(), Some(u64::from(suite_webcam)));
    emission_web(
        &mut engine,
        CHANGEMENT_WEBCAM[1],
        ETATS_CHANGEMENT,
        &mut web,
        v,
    );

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
    // rapide (1 + 4 zones de 1 + 16 lignes), puis la vitesse webcam (1 + 5 zones de 1 + 16
    // lignes) et son changement de taille (1 + 2 × (1 + 10)).
    assert_eq!(
        attendu.len(),
        2 + 6 * 17 + 1 + 22 + 1 + 4 * 17 + 1 + 5 * 17 + 1 + 22
    );
}

/// Tours achevés rendus avec chaque état (`StateMeta::tours`) : 0 au départ, jamais en recul,
/// au plus un tour de plus par état dans ces trames, trois tours atteints, longueur d'un tour
/// à 10 % près du CALCUL `lap_states` du module (chunks × quota ÷ symboles de données par état) ;
/// remis à 0 par une reprise (nouvelle session, première fenêtre). Trois vitesses. La durée
/// minimale `min_seconds` du composant (taille du fichier au débit NET) n'est relevée que pour
/// mémoire : elle compte la taille réelle du dernier chunk, le carrousel le quota du plus grand.
#[test]
fn tours_du_carrousel() {
    let data: Arc<[u8]> = fichier().into();
    for speed in [Speed::Standard, Speed::Fast, Speed::Webcam] {
        let mut e = Engine::prepare(NOM, Arc::clone(&data), &mut |_, _| {}).expect("préparation");
        e.set_speed(speed);
        let v = e.start(1904, 1064, HZ, 0x1357_9BDF).expect("démarrage");
        let calcul = v["lap_states"].as_f64().expect("lap_states");
        let duree = v["min_seconds"].as_f64().unwrap() * v["states_per_s"].as_f64().unwrap();
        let mut buf = Vec::new();
        let mut precedent = 0u64;
        let mut fins = Vec::new();
        let mut suite = Vec::new();
        for i in 0..6000u64 {
            let m = e.next_into(&mut buf, PixelFormat::Luma8).unwrap().unwrap();
            suite.push(m.tours);
            assert!(
                m.tours >= precedent,
                "{speed:?} : tour en recul à l'état {i}"
            );
            assert!(
                m.tours <= precedent + 1,
                "{speed:?} : plus d'un tour par état"
            );
            if m.tours > precedent {
                fins.push(i + 1);
            }
            precedent = m.tours;
            if fins.len() == 3 {
                break;
            }
        }
        assert_eq!(fins.len(), 3, "{speed:?} : trois tours achevés");
        // Frontière exacte : chaque état porte le compte recalculé d'après les groupes émis
        // (l'état qui achève un tour est celui qui porte le dernier groupe du tour).
        let modele = tours_modele(speed, (1904, 1064), 0x1357_9BDF, suite.len());
        assert_eq!(
            suite, modele,
            "{speed:?} : tours du moteur et tours recalculés"
        );
        let attendues: [u64; 3] = match speed {
            Speed::Standard => [61, 124, 188],
            Speed::Fast => [37, 73, 109],
            Speed::Webcam => [1132, 2264, 3396],
        };
        assert_eq!(
            fins, attendues,
            "{speed:?} : fins de tour relevées le 2026-12-20"
        );
        let longueurs: Vec<u64> = std::iter::once(fins[0])
            .chain(fins.windows(2).map(|w| w[1] - w[0]))
            .collect();
        eprintln!(
            "{speed:?} 1904x1064 ({}) : tours achevés aux états {fins:?} (longueurs {longueurs:?}) ; CALCUL lap_states {calcul:.1} états ; durée minimale × états/s {duree:.1}",
            v["program"]
        );
        for &l in &longueurs {
            let r = l as f64 / calcul;
            assert!(
                (0.9..=1.1).contains(&r),
                "{speed:?} : tour de {l} états pour {calcul:.1} calculés"
            );
        }
        // Reprise : nouvelle session, tours remis à 0.
        e.halt();
        e.restart(1264, 752, HZ).expect("reprise");
        let m = e.next_into(&mut buf, PixelFormat::Luma8).unwrap().unwrap();
        assert_eq!(m.tours, 0, "{speed:?} : tours remis à 0 par la reprise");
    }
}

/// Producteur d'une émission neuve du fichier d'essai (chaîne de `Engine::start` : session, trame
/// décidée, producteur au compteur `compteur`).
fn producteur(speed: Speed, zone: (u32, u32), compteur: u32) -> Ff1StateProducer {
    let data: Arc<[u8]> = fichier().into();
    let session = TxSession::from_source(
        NOM,
        Box::new(MemorySource::new(data)),
        &TxConfig {
            policy: PolicyChoice::P0Carousel,
            ..TxConfig::default()
        },
        &mut |_, _| {},
        &AtomicBool::new(false),
    )
    .expect("session");
    let fit = fit_surface(
        zone.0,
        zone.1,
        HZ,
        &reglages::requested_for(speed, HZ, Some(compteur)).unwrap(),
    )
    .expect("trame");
    let s = fit.settings.clone();
    let framing =
        framing_for(u32::from(fit.frame.0), u32::from(fit.frame.1), &s).expect("trame contrôlée");
    let config = fast_config(&s, session.manifest().chunk_count);
    let (producer, _rendu) =
        producer_and_renderer(session, &framing, s.codes, config, compteur).expect("producteur");
    producer
}

/// Charges des blocs des `n` premiers états d'une émission neuve du fichier d'essai.
fn charges(speed: Speed, zone: (u32, u32), compteur: u32, n: usize) -> Vec<Vec<Vec<u8>>> {
    let mut producer = producteur(speed, zone, compteur);
    (0..n)
        .map(|_| producer.next_state().expect("état").payloads.to_vec())
        .collect()
}

/// Tours achevés après chacun des `n` premiers états, recalculés SANS le compteur de tours du
/// carrousel, d'après les seuls groupes de symboles émis (ce que reçoit un récepteur) : un tour
/// est achevé dès que chaque chunk a reçu, depuis le tour précédent, au moins le quota d'un
/// passage ; les groupes suivants du même état comptent pour le tour suivant. Fichier d'une
/// seule fenêtre (vérifié), sans rattrapage (ρ = 0 : vérifié par l'absence de groupe de
/// rattrapage).
fn tours_modele(speed: Speed, zone: (u32, u32), compteur: u32, n: usize) -> Vec<u64> {
    let mut producer = producteur(speed, zone, compteur);
    let (quota, chunks, fenetres) = {
        let c = producer.carousel();
        (c.quota_symbols(), c.params().chunk_count, c.windows())
    };
    assert_eq!(fenetres, 1, "modèle écrit pour une seule fenêtre");
    let mut recus = vec![0u32; chunks as usize];
    let mut tours = 0u64;
    let mut out = Vec::with_capacity(n);
    for _ in 0..n {
        let st = producer.next_state().expect("état");
        for g in st.specs.iter().filter_map(|b| b.group()) {
            assert!(!g.catchup, "aucun rattrapage attendu");
            recus[g.chunk as usize] += g.count;
            if recus.iter().all(|&r| r >= quota) {
                tours += 1;
                recus.iter_mut().for_each(|r| *r = 0);
            }
        }
        out.push(tours);
    }
    out
}

/// Reprise (arrêt puis « Recommencer l'envoi », ou changement de taille) d'une session À UN TYPE
/// (vitesse « webcam ») : le carrousel de la nouvelle session repart des MÊMES symboles (aucun
/// décalage de tour tiré du compteur à un type), si bien qu'un récepteur qui poursuit la session
/// ne reçoit d'abord que des symboles déjà émis. Session mêlée (« Standard », « Rapide ») : le
/// tour de départ suit le compteur, les symboles d'après la reprise sont neufs.
#[test]
fn reprise_a_un_type_reemet_le_debut_du_tour() {
    const AVANT: usize = 40;
    const APRES: usize = 8;
    for speed in [Speed::Webcam, Speed::Standard, Speed::Fast] {
        let c0 = 0x0102_0304u32;
        let premiere = charges(speed, (1904, 1064), c0, AVANT);
        let deja: HashSet<&[u8]> = premiere.iter().flatten().map(Vec::as_slice).collect();
        let reprise = charges(speed, (1904, 1064), c0.wrapping_add(AVANT as u32), APRES);
        let total = reprise.iter().map(Vec::len).sum::<usize>();
        let repetes = reprise
            .iter()
            .flatten()
            .filter(|c| deja.contains(c.as_slice()))
            .count();
        eprintln!("{speed:?} : après la reprise, {repetes} blocs sur {total} déjà émis avant elle");
        if speed == Speed::Webcam {
            assert_eq!(repetes, total, "à un type : mêmes symboles qu'au départ");
            assert_eq!(reprise[..], premiere[..APRES]);
        } else {
            assert_eq!(repetes, 0, "{speed:?} : symboles neufs après la reprise");
        }
    }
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
    assert_eq!(exports::vq_web_abi(), 3);
    assert_eq!(exports::vq_web_state_tours(), -1.0, "aucun état");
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
    assert_eq!(exports::vq_web_fit(1264, 704, 60.0, 3), -2, "vitesse 3");
    assert_eq!(
        exports::vq_web_fit(1264, 704, 60.0, 2),
        -5,
        "webcam : c2:0 refusé"
    );
    assert!(exports::last_text().contains("c6:0"));
    assert!(exports::vq_web_fit(1904, 1064, 60.0, 2) == 1);
    let w: serde_json::Value = serde_json::from_str(&exports::last_text()).unwrap();
    assert_eq!(
        (w["speed"].as_str(), w["requested_program"].as_str()),
        (Some("webcam"), Some(reglages::WEBCAM_PROGRAM))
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

/// Plein écran de quelques écrans courants (pixels physiques ; zone = écran moins 16 px de large,
/// moins la barre de 32 px CSS et 16 px de haut) : (écran, échelle, zone).
const PLEIN_ECRAN: [(&str, u32, u32); 17] = [
    ("1280x720 100 %", 1264, 672),
    ("1280x800 100 %", 1264, 752),
    ("1366x768 100 %", 1350, 720),
    ("1440x900 100 %", 1424, 852),
    ("1536x864 100 %", 1520, 816),
    ("1600x900 100 %", 1584, 852),
    ("1680x1050 100 %", 1664, 1002),
    ("1920x1080 100 %", 1904, 1032),
    ("1920x1080 125 %", 1904, 1024),
    ("1920x1080 150 %", 1904, 1016),
    ("1920x1200 100 %", 1904, 1152),
    ("2560x1440 100 %", 2544, 1392),
    ("2560x1440 150 %", 2544, 1376),
    ("2560x1600 200 %", 2544, 1520),
    ("3200x2000 200 %", 3184, 1920),
    ("3840x2160 150 %", 3824, 2096),
    ("3840x2160 200 %", 3824, 2080),
];

/// Plan de la vitesse « webcam » : « refus », « c6:0 M n » (n < 20) ou « c6:0 M 20 ».
fn plan_webcam(w: u32, h: u32) -> String {
    match plan_zone(w, h, HZ, Speed::Webcam) {
        Err(ZoneRefusal::Webcam(_)) => "refus webcam".into(),
        Err(ZoneRefusal::Rule(_)) => "refus règle".into(),
        Ok(f) => {
            assert_eq!(f.program_text(), reglages::WEBCAM_TYPE);
            format!("c6:0 M {}", f.module)
        }
    }
}

/// Vitesse « webcam » selon la zone : refus (−5) quand la règle remplacerait c6:0, c6:0 à module
/// réduit, c6:0 au module demandé ; plein écran d'écrans courants et balayage des zones 16:9.
#[test]
fn plans_webcam_par_zone() {
    // Valeurs relevées le 2026-12-20 et figées (README de l'émetteur, § 4).
    let attendus = [
        "refus webcam",
        "c6:0 M 7",
        "c6:0 M 7",
        "c6:0 M 8",
        "c6:0 M 8",
        "c6:0 M 8",
        "c6:0 M 10",
        "c6:0 M 20",
        "c6:0 M 20",
        "c6:0 M 20",
        "c6:0 M 20",
        "c6:0 M 20",
        "c6:0 M 20",
        "c6:0 M 20",
        "c6:0 M 20",
        "c6:0 M 20",
        "c6:0 M 20",
    ];
    for ((nom, w, h), attendu) in PLEIN_ECRAN.iter().zip(attendus) {
        let p = plan_webcam(*w, *h);
        eprintln!("PLAN webcam plein écran {nom} : zone {w}x{h} : {p}");
        assert_eq!(p, attendu, "plein écran {nom}");
    }
    for ((w, h), attendu) in [
        ((1264u32, 704u32), "refus webcam"),
        ((704, 1264), "refus webcam"),
        ((518, 291), "refus webcam"),
        ((1238, 752), "c6:0 M 6"),
        ((1064, 1904), "c6:0 M 10"),
        ((300, 200), "refus règle"),
    ] {
        let p = plan_webcam(w, h);
        eprintln!("PLAN webcam zone {w}x{h} : {p}");
        assert_eq!(p, attendu, "zone {w}x{h}");
    }
    // « Standard » et « Rapide » ne sont pas concernés : la même zone est acceptée.
    assert!(plan_zone(1264, 704, HZ, Speed::Standard).is_ok());
    assert!(plan_zone(1264, 704, HZ, Speed::Fast).is_ok());
    // Le moteur refuse aussi (reprise, changement de taille) : aucun état produit ensuite.
    let data: Arc<[u8]> = fichier().into();
    let mut e = Engine::prepare(NOM, data, &mut |_, _| {}).expect("préparation");
    e.set_speed(Speed::Webcam);
    e.start(1904, 1064, HZ, 5).expect("zone acceptée");
    let refus = e.restart(1264, 704, HZ).unwrap_err();
    assert!(refus.contains("c6:0"), "{refus}");
    let mut buf = Vec::new();
    assert!(
        e.next_into(&mut buf, PixelFormat::Luma8).is_err(),
        "aucun état après le refus"
    );
    let mut derniere_refusee = 0;
    let mut derniere_reduite = 0;
    for w in (518..=3840u32).step_by(2) {
        let h = w * 9 / 16;
        let p = plan_webcam(w, h);
        if p.starts_with("refus") {
            derniere_refusee = w;
        }
        if p != "c6:0 M 20" {
            derniere_reduite = w;
        }
    }
    eprintln!(
        "PLAN webcam 16:9 (largeur paire de 518 à 3840) : dernière zone refusée {derniere_refusee}, dernière zone sous le module 20 {derniere_reduite}"
    );
    assert_eq!((derniere_refusee, derniere_reduite), (1270, 1678));
}
