//! Tests d'intégration de la façade `vorqalux-tx` (étape MIG-1b), sans écran ni optique (TEST) :
//! l'émission passe par la façade seule, puis le même fichier est émis par les crates d'origine
//! (`vq_sched`, `vq_phy`, `vq_fast`, dépendances normales de la façade, nommées seulement dans les
//! fonctions `origine_*`) ; les sorties doivent être identiques octet pour octet.
//!
//! 1. P0 : fichier de 3 chunks, manifeste, premiers paquets V1 de chaque voie, puis premières
//!    présentations du diffuseur (fenêtre conjointe par défaut, 120 Hz) rendues par le
//!    modulateur en canvas sRGB 8 bits.
//! 2. FF1 : même fichier, producteur d'états (code 1, écran 1280 × 720) et rendu des premiers
//!    états ; chaque image est aussi comparée à la fonction de rendu unique `render_state`.
//!
//! Fichiers temporaires sous CARGO_TARGET_TMPDIR (moins de 1 Mio), supprimés par `tempfile`.

use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

use vorqalux_tx::ff1::{
    render_state, FastConfig, Ff1CodeSet, Ff1Format, Ff1Geometry, Ff1Header, Ff1Renderer,
    Ff1StateProducer,
};
use vorqalux_tx::p0::{BroadcastConfig, Broadcaster, LaneSet, Modulator, CANVAS_H, CANVAS_W};
use vorqalux_tx::wire::PacketV1;
use vorqalux_tx::{PolicyChoice, TxConfig, TxSession};

/// Trois chunks de 256 Kio, le dernier incomplet.
const TAILLE: usize = 600_000;
/// Paquets lus par voie, présentations P0 et états FF1 comparés.
const PAQUETS: usize = 40;
const PRESENTATIONS: usize = 12;
const ETATS: usize = 4;
/// Compteur initial FF1 (l'émetteur de bureau le tire au hasard ; fixé ici).
const COMPTEUR: u32 = 0x0123_4567;

/// SplitMix64 déterministe.
fn remplir(seed: u64, b: &mut [u8]) {
    let mut s = seed;
    for c in b.chunks_mut(8) {
        s = s.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = s;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        let v = (z ^ (z >> 31)).to_le_bytes();
        c.copy_from_slice(&v[..c.len()]);
    }
}

fn source(dir: &Path, seed: u64) -> PathBuf {
    let mut data = vec![0u8; TAILLE];
    remplir(seed, &mut data);
    let p = dir.join("source.bin");
    std::fs::write(&p, &data).expect("écriture de la source");
    p
}

fn tempdir() -> tempfile::TempDir {
    tempfile::Builder::new()
        .prefix("vorqalux-tx-facade-")
        .tempdir_in(env!("CARGO_TARGET_TMPDIR"))
        .expect("dossier temporaire")
}

fn config(policy: PolicyChoice) -> TxConfig {
    TxConfig {
        policy,
        ..TxConfig::default()
    }
}

/// Session ouverte par la façade.
fn ouvrir(path: &Path, policy: PolicyChoice) -> TxSession {
    TxSession::open(
        path,
        &config(policy),
        &mut |_, _| {},
        &AtomicBool::new(false),
    )
    .expect("session par la façade")
}

/// Session ouverte par la crate d'origine (même type : la façade n'enveloppe rien).
fn origine_ouvrir(path: &Path, policy: PolicyChoice) -> vq_sched::TxSession {
    vq_sched::TxSession::open(
        path,
        &vq_sched::TxConfig {
            policy,
            ..vq_sched::TxConfig::default()
        },
        &mut |_, _| {},
        &AtomicBool::new(false),
    )
    .expect("session par vq-sched")
}

/// Sortie P0 comparée : manifeste, paquets par voie, canvas sRGB des présentations.
#[derive(Debug, PartialEq, Eq)]
struct SortieP0 {
    manifeste: Vec<u8>,
    paquets: Vec<PacketV1>,
    images: Vec<Vec<u8>>,
}

fn p0_par_la_facade(path: &Path) -> SortieP0 {
    let mut session = ouvrir(path, TxConfig::default().policy);
    let manifeste = session.manifest_bytes().to_vec();
    let mut paquets = Vec::new();
    for lane in LaneSet::ALL.iter() {
        for _ in 0..PAQUETS {
            paquets.push(session.next_packet(lane).expect("paquet par la façade"));
        }
    }
    // Diffusion sur une session neuve : les curseurs de voie repartent du début.
    let mut diffuseur = Broadcaster::new(
        ouvrir(path, TxConfig::default().policy),
        BroadcastConfig::p0_120hz(LaneSet::ALL),
    )
    .expect("diffuseur par la façade");
    let mut modulateur = Modulator::new();
    let mut images = Vec::new();
    for _ in 0..PRESENTATIONS {
        let tick = diffuseur.step().expect("présentation par la façade");
        modulateur.render(&tick.state);
        images.push(modulateur.srgb8().to_vec());
    }
    SortieP0 {
        manifeste,
        paquets,
        images,
    }
}

fn origine_p0(path: &Path) -> SortieP0 {
    let policy = vq_sched::TxConfig::default().policy;
    let mut session = origine_ouvrir(path, policy);
    let manifeste = session.manifest_bytes().to_vec();
    let mut paquets = Vec::new();
    for lane in vq_sched::LaneSet::ALL.iter() {
        for _ in 0..PAQUETS {
            paquets.push(session.next_packet(lane).expect("paquet par vq-sched"));
        }
    }
    let mut diffuseur = vq_sched::Broadcaster::new(
        origine_ouvrir(path, policy),
        vq_sched::BroadcastConfig::p0_120hz(vq_sched::LaneSet::ALL),
    )
    .expect("diffuseur par vq-sched");
    let mut modulateur = vq_phy::Modulator::new();
    let mut images = Vec::new();
    for _ in 0..PRESENTATIONS {
        let tick = diffuseur.step().expect("présentation par vq-sched");
        modulateur.render(&tick.state);
        images.push(modulateur.srgb8().to_vec());
    }
    SortieP0 {
        manifeste,
        paquets,
        images,
    }
}

#[test]
fn p0_paquets_et_canvas_par_la_facade() {
    let dir = tempdir();
    let path = source(dir.path(), 0x7a11);
    let facade = p0_par_la_facade(&path);

    // Contrôles de vraisemblance : 4 voies, canvas complet, images qui changent.
    assert_eq!(facade.manifeste.len(), 256);
    assert_eq!(facade.paquets.len(), 4 * PAQUETS);
    let canvas = (CANVAS_W * CANVAS_H) as usize;
    assert!(facade.images.iter().all(|i| i.len() == canvas));
    assert!(
        facade.images.windows(2).any(|w| w[0] != w[1]),
        "les présentations P0 devraient changer"
    );

    assert_eq!(
        facade,
        origine_p0(&path),
        "sortie P0 différente de vq-sched + vq-phy"
    );
}

/// Images FF1 des premiers états ; chacune est aussi rendue par `render_state` (référence).
fn ff1_par_la_facade(path: &Path) -> Vec<Vec<u8>> {
    let format = Ff1Format {
        code: 1,
        ..Ff1Format::default_for(1280, 720)
    };
    let session = ouvrir(path, PolicyChoice::P0Carousel);
    let mut producteur = Ff1StateProducer::new(
        session,
        format,
        Ff1CodeSet::Decided,
        FastConfig::default(),
        COMPTEUR,
    )
    .expect("producteur par la façade");
    let geo = Arc::new(Ff1Geometry::new_in(format, Ff1CodeSet::Decided).expect("géométrie"));
    let (tag, flags) = (producteur.tag(), producteur.flags());
    let mut rendu = Ff1Renderer::new(geo, flags, tag).expect("rendu par la façade");
    let mut images = Vec::new();
    for i in 0..ETATS {
        let etat = producteur.next_state().expect("état par la façade");
        assert_eq!(etat.counter, COMPTEUR.wrapping_add(i as u32));
        let refs = etat.payload_refs();
        let image = rendu
            .render_state(etat.counter, &refs)
            .expect("rendu de l'état")
            .to_vec();
        let header = Ff1Header {
            format: etat.format,
            flags,
            counter: etat.counter,
            tag,
        };
        let unique = render_state(&header, &refs).expect("rendu unique");
        assert_eq!(
            image, unique,
            "état {i} : rendu réutilisable et rendu unique diffèrent"
        );
        images.push(image);
    }
    images
}

fn origine_ff1(path: &Path) -> Vec<Vec<u8>> {
    let format = vq_fast::ff1::Ff1Format {
        code: 1,
        ..vq_fast::ff1::Ff1Format::default_for(1280, 720)
    };
    let session = origine_ouvrir(path, vq_sched::PolicyChoice::P0Carousel);
    let mut producteur = vq_sched::Ff1StateProducer::new(
        session,
        format,
        vq_fast::ff1::Ff1CodeSet::Decided,
        vq_sched::FastConfig::default(),
        COMPTEUR,
    )
    .expect("producteur par vq-sched");
    let geo = Arc::new(
        vq_fast::ff1::Ff1Geometry::new_in(format, vq_fast::ff1::Ff1CodeSet::Decided)
            .expect("géométrie"),
    );
    let mut rendu = vq_fast::ff1::Ff1Renderer::new(geo, producteur.flags(), producteur.tag())
        .expect("rendu par vq-fast");
    (0..ETATS)
        .map(|_| {
            let etat = producteur.next_state().expect("état par vq-sched");
            let refs = etat.payload_refs();
            rendu
                .render_state(etat.counter, &refs)
                .expect("rendu de l'état")
                .to_vec()
        })
        .collect()
}

#[test]
fn ff1_etats_par_la_facade() {
    let dir = tempdir();
    let path = source(dir.path(), 0xf1f1);
    let facade = ff1_par_la_facade(&path);

    assert_eq!(facade.len(), ETATS);
    assert!(facade.iter().all(|i| i.len() == 1280 * 720));
    assert!(
        facade.windows(2).all(|w| w[0] != w[1]),
        "deux états FF1 consécutifs ne devraient pas être identiques"
    );

    assert_eq!(
        facade,
        origine_ff1(&path),
        "états FF1 différents de vq-sched + vq-fast"
    );
}
