//! Entrées de l'hôte et de l'intégrateur : configuration JSON, interface C, jeu de captures rejoué,
//! état d'émission sauvé. Elles ne viennent pas de l'écran filmé.

use std::cell::RefCell;
use std::io::Cursor;
use std::sync::OnceLock;

use vorqalux_rx::runtime::fast::{FastConfig, SourceSpec, MAX_FAST_SOURCES};
use vorqalux_rx::runtime::Config;
use vq_ff1::{Ff1CodeSet, Ff1Program};
use vq_fuzz_capi_rx::{exports, receiver, types};
use vq_phy::profile::Lane;
use vq_replay::{
    meta_dim, plane_offset, read_plane_at, BoundedLines, FrameRecord, Line, MAX_LINE, MAX_SIDE,
};
use vq_sched::{Ff1StateProducer, TxSession};

use crate::emetteur::{format_simple, session, ECRAN_MELE, PROGRAMME};
use crate::lecture::Lecture;

/// Configuration JSON : session P0, session rapide, déclaration de source, configuration avancée de
/// l'interface C.
///
/// Propriétés : une configuration acceptée donne des limites valides et des files et des fils
/// bornés ; la configuration avancée ne peut pas changer le consentement, la reprise ni les
/// budgets fixés par les champs de la structure C.
pub fn cible_config_json(data: &[u8]) {
    let mut l = Lecture::new(data);
    let genre = l.u8() % 4;
    let texte = String::from_utf8_lossy(l.reste());
    match genre {
        0 => {
            if let Ok(c) = Config::parse(&texte) {
                c.limits().validate().expect("limites");
                assert!(c.demod_threads <= 16 && c.backlog_frames <= 64);
            }
        }
        1 => {
            if let Ok(c) = FastConfig::parse(&texte) {
                verifie_rapide(&c);
            }
        }
        2 => {
            if let Ok(s) = SourceSpec::parse(&texte) {
                let forme = s.shape(FastConfig::default().shape());
                assert!(forme.threads() <= 17 && forme.input_queue <= 4096);
            }
        }
        _ => {
            let (budget, taille) = (1 << 30, 1 << 20);
            for consentement in [
                types::VQRX_CONSENT_MANUAL,
                types::VQRX_CONSENT_EXPECTED_SHA256,
                types::VQRX_CONSENT_MANUAL_AUTO_RESUME,
            ] {
                let Ok(json) =
                    receiver::session_config(consentement, budget, taille, [7; 32], &texte)
                else {
                    continue;
                };
                let Ok(c) = FastConfig::parse(&json) else {
                    continue;
                };
                verifie_rapide(&c);
                let v: serde_json::Value = serde_json::from_str(&json).expect("JSON relu");
                let auto = consentement == types::VQRX_CONSENT_MANUAL_AUTO_RESUME;
                assert_eq!(v["resume"] == "auto_unless_offered", auto, "reprise sans accord");
                assert_eq!(c.disk_budget_bytes, Some(budget));
                assert_eq!(c.max_file_size_bytes, taille);
                let attendu =
                    (consentement == types::VQRX_CONSENT_EXPECTED_SHA256).then_some([7; 32]);
                assert_eq!(c.expected_sha256().expect("filtre"), attendu);
                assert_eq!(v["accept"] == "first", attendu.is_some());
            }
        }
    }
}

fn verifie_rapide(c: &FastConfig) {
    c.limits().validate().expect("limites");
    let r = c.realtime();
    assert!(r.input_queue <= 4096 && r.calib_queue <= 64 && r.ldpc_queue <= 64);
    assert!(c.shape().threads() <= 17 && c.pipeline_budget() >= c.shape().threads());
    assert!(c.collector_limits().symbol_window <= 1 << 18);
    assert!(c.standby_exempt.len() <= MAX_FAST_SOURCES);
    assert!(r.receiver.front.purity.is_finite());
}

/// Une réception ouverte pour tout le processus, à une source et sans image : les fonctions de l'ABI
/// 3.4 cherchent la poignée avant de lire leur JSON. Son magasin, vide, reste dans le dossier
/// temporaire du système.
fn reception() -> u64 {
    static POIGNEE: OnceLock<u64> = OnceLock::new();
    *POIGNEE.get_or_init(|| {
        let dossier =
            std::env::temp_dir().join(format!("vq-fuzz-interface-c-{}", std::process::id()));
        let racine = dossier.to_str().expect("dossier temporaire en UTF-8");
        let json = receiver::session_config(types::VQRX_CONSENT_MANUAL, 1 << 20, 0, [0; 32], "")
            .expect("configuration");
        receiver::open(racine, &json).expect("ouverture")
    })
}

/// Interface C : points d'entrée sans session, puis réglages d'une source, état de l'appareil et
/// métadonnées d'une image sur une réception ouverte (ABI 3.4), avec des tailles et des structures
/// quelconques mais des pointeurs valides (le contrat de l'en-tête). `vqrx_start_trace` n'y est pas :
/// son seul argument est un chemin, où elle écrirait.
///
/// Propriétés : un code de la table, jamais `VQ_E_INTERNAL` (panique rattrapée) ; rien n'est écrit
/// au-delà du tampon annoncé.
#[allow(unsafe_code)]
pub fn cible_interface_c(data: &[u8]) {
    let mut l = Lecture::new(data);
    let genre = l.u8() % 4;
    let mut sortie = [0xA5u8; 600];
    let cap = l.parmi(580);
    let mut besoin = 0usize;
    let code = match genre {
        0 => {
            let n = l.parmi(20);
            let nom = l.octets(n);
            let octets = l.reste();
            // SAFETY : longueurs réelles des tranches ; `sortie` a plus de `cap` octets.
            unsafe {
                exports::vqrx_classify_delivered(
                    nom.as_ptr().cast(),
                    nom.len(),
                    octets.as_ptr(),
                    octets.len(),
                    sortie.as_mut_ptr().cast(),
                    cap,
                    &mut besoin,
                )
            }
        }
        1 => {
            // Structure de configuration : `storage_root` vide, donc refusée avant toute ouverture.
            const T: usize = std::mem::size_of::<types::VqrxConfig>();
            let mut c = types::VqrxConfig {
                struct_size: T as u32,
                consent: u32::from(l.u8() % 4),
                storage_root: std::ptr::null(),
                storage_root_len: 0,
                disk_budget: l.u64(),
                max_file_size: l.u64(),
                expected_sha256: l.tableau(),
                advanced_json: std::ptr::null(),
                advanced_json_len: 0,
            };
            if l.oui() {
                c.struct_size = l.u32() % (T as u32 + 1);
            }
            let json = l.reste();
            c.advanced_json = json.as_ptr().cast();
            c.advanced_json_len = json.len();
            let mut poignee = 0u64;
            // SAFETY : structure complète de `T` octets, chaîne de longueur réelle.
            let code = unsafe { exports::vqrx_open(&c, &mut poignee) };
            assert!(code < 0 && poignee == 0, "ouverture sans dossier : {code}");
            code
        }
        3 => plusieurs_sources(&mut l),
        _ => {
            const T: usize = std::mem::size_of::<types::VqrxFrame>();
            let px = [0u8; 64];
            let f = types::VqrxFrame {
                struct_size: T as u32,
                present: l.u32(),
                width: l.u32(),
                height: l.u32(),
                pixel_format: l.u32(),
                row_stride: l.u32(),
                data: px.as_ptr(),
                len: px.len(),
                timestamp_ns: l.u64() as i64,
                frame_number: l.u64(),
                dropped_before: l.u64(),
            };
            // Octet de poids fort nul : jamais la poignée de `reception`, qui porte sa marque de sens.
            // SAFETY : structure complète.
            let code = unsafe { exports::vqrx_submit_frame(l.u64() >> 8, &f) };
            assert!(code < 0, "poignée inventée acceptée");
            code
        }
    };
    assert_ne!(code, vq_abi::status::VQ_E_INTERNAL, "panique rattrapée");
    assert!(
        sortie[cap..].iter().all(|&o| o == 0xA5),
        "écrit hors du tampon"
    );
    if genre == 0 && code == 0 {
        assert!(besoin >= 1 && besoin <= cap && sortie[besoin - 1] == 0);
        serde_json::from_slice::<serde_json::Value>(&sortie[..besoin - 1]).expect("JSON");
    }
}

/// Fonctions de l'ABI 3.4 sur [`reception`]. Seule la source 0, déjà en marche, est décrite : une autre
/// démarrerait des fils à chaque essai. L'image vise donc toujours une source inconnue.
#[allow(unsafe_code)]
fn plusieurs_sources(l: &mut Lecture<'_>) -> i32 {
    let h = reception();
    let choix = l.u8() % 3;
    if choix == 2 {
        const T: usize = std::mem::size_of::<types::VqrxObservation>();
        let o = types::VqrxObservation {
            struct_size: if l.oui() {
                T as u32
            } else {
                l.u32() % (T as u32 + 1)
            },
            present: l.u32(),
            generation: l.u64(),
            exposure_ns: l.u64() as i64,
            iso: l.u32(),
            reserved: u32::from(l.u8()),
        };
        let px = [0u8; 64];
        let f = types::VqrxFrame {
            struct_size: std::mem::size_of::<types::VqrxFrame>() as u32,
            present: 0,
            width: 8,
            height: 8,
            pixel_format: types::VQ_PIXEL_Y8,
            row_stride: 8,
            data: px.as_ptr(),
            len: px.len(),
            timestamp_ns: 0,
            frame_number: 0,
            dropped_before: 0,
        };
        // SAFETY : deux structures complètes, plan de 64 octets.
        let code = unsafe { exports::vqrx_submit_source_frame(h, l.u32().max(1), &f, &o) };
        assert!(code < 0, "source inconnue acceptée");
        return code;
    }
    if choix == 0 {
        const T: usize = std::mem::size_of::<types::VqrxSourceConfig>();
        let c = types::VqrxSourceConfig {
            struct_size: if l.oui() {
                T as u32
            } else {
                l.u32() % (T as u32 + 1)
            },
            front_threads: l.u32(),
            ldpc_threads: l.u32(),
            standby: l.u32(),
        };
        // SAFETY : structure complète.
        let code = unsafe { exports::vqrx_declare_source(h, 0, &c) };
        assert!(code != 0 || (c.front_threads <= 8 && c.ldpc_threads <= 8 && c.standby <= 2));
        return code;
    }
    let json = l.reste();
    // SAFETY : longueur réelle de la tranche.
    let code = unsafe { exports::vqrx_set_device_state(h, json.as_ptr().cast(), json.len()) };
    let texte = std::str::from_utf8(json).unwrap_or_default().trim();
    if code == 0 && !texte.is_empty() {
        let v: serde_json::Value = serde_json::from_str(texte).expect("JSON accepté");
        assert!(v.is_object(), "accepté sans être un objet");
    }
    code
}

/// Jeu de captures rejoué par les outils (`vqlab-capture-1`) : lignes de `frames.jsonl`, dimensions
/// de `meta.json`, positions dans `luma.raw`.
///
/// Propriétés : lignes bornées, rangs croissants ; un plan hors du fichier est une erreur.
pub fn cible_jeu_de_captures(data: &[u8]) {
    let mut l = Lecture::new(data);
    let plan = 1 + l.parmi(512);
    let texte = l.reste();
    if let Ok(j) = serde_json::from_slice::<serde_json::Value>(texte) {
        for k in ["width", "height"] {
            if let Ok(d) = meta_dim(&j, k) {
                assert!((1..=MAX_SIDE).contains(&d));
            }
        }
    }
    let mut lignes = BoundedLines::new(Cursor::new(texte));
    let mut suivant = 0;
    let mut tampon = Vec::new();
    while let Some(ligne) = lignes.next_line().expect("lecture en mémoire") {
        let rang = match ligne {
            Line::TooLong { rank } => rank,
            Line::Text { rank, text } => {
                assert!(text.len() <= 3 * (MAX_LINE + 1));
                let rec = serde_json::from_str(text.trim())
                    .ok()
                    .and_then(|j| FrameRecord::from_json(rank, &j));
                if let Some(r) = rec {
                    let ou = plane_offset(&r, plan as u64);
                    let lu = read_plane_at(&mut Cursor::new(texte), ou, plan, &mut tampon);
                    let tient = ou.saturating_add(plan as u64) <= texte.len() as u64;
                    assert_eq!(lu.is_ok(), tient);
                }
                rank
            }
        };
        assert_eq!(rang, suivant);
        suivant += 1;
    }
}

/// État d'émission sauvé puis relu : carrousel P0, FF1 à un type, FF1 à types mêlés.
///
/// Propriété : l'état relu est refusé, ou l'émission continue sans paniquer.
pub fn cible_etat_emetteur(data: &[u8]) {
    enum Tx {
        P0(Box<TxSession>),
        Ff1(Box<Ff1StateProducer>),
    }
    thread_local! {
        static T: RefCell<[Option<Tx>; 3]> = const { RefCell::new([None, None, None]) };
    }
    let mut l = Lecture::new(data);
    let i = l.parmi(3);
    T.with(|t| {
        let mut t = t.borrow_mut();
        let tx = t[i].get_or_insert_with(|| {
            let s = session(3);
            let (f, jeu) = (format_simple(3), Ff1CodeSet::Decided);
            let producteur = match i {
                0 => return Tx::P0(Box::new(s)),
                1 => Ff1StateProducer::new(s, f, jeu, Default::default(), 9),
                _ => {
                    let p = Ff1Program::parse(PROGRAMME, jeu).expect("programme");
                    let (w, h, m) = ECRAN_MELE;
                    Ff1StateProducer::with_program(s, &p, w, h, m, Default::default(), 9)
                }
            };
            Tx::Ff1(Box::new(producteur.expect("producteur")))
        });
        let mut etat = match tx {
            Tx::P0(s) => s.save_state(),
            Tx::Ff1(p) => p.save_state(),
        };
        let bon = etat.clone();
        match l.u8() % 4 {
            0 => etat = l.reste().to_vec(),
            1 => etat.truncate(l.u32() as usize % (etat.len() + 1)),
            _ => {
                l.altere(&mut etat, 8);
            }
        }
        match tx {
            Tx::P0(s) => {
                let _ = s.restore_state(&etat);
                for voie in Lane::ALL.into_iter().cycle().take(12) {
                    s.next_packet(voie).expect("paquet");
                }
                s.restore_state(&bon).expect("retour à l'état d'origine");
            }
            Tx::Ff1(p) => {
                let _ = p.restore_state(&etat, l.u32());
                for _ in 0..3 {
                    p.next_state().expect("état");
                }
                p.restore_state(&bon, 9).expect("retour à l'état d'origine");
            }
        }
    });
}
