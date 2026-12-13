//! Émission depuis une source en mémoire par la façade (étape MIG-9b), sans écran ni optique
//! (TEST) : `TxSession::from_source` sur une `MemorySource` et `TxSession::open` sur le fichier
//! de même contenu et de même nom doivent produire le même manifeste, les mêmes paquets et
//! présentations P0, et les mêmes états FF1 rendus hors écran (empreintes SHA-256 des images).
//!
//! Fichier temporaire sous CARGO_TARGET_TMPDIR (moins de 1 Mio), supprimé par `tempfile`.

use std::path::Path;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

use vorqalux_tx::content::MemorySource;
use vorqalux_tx::ff1::{
    FastConfig, Ff1CodeSet, Ff1Format, Ff1Geometry, Ff1Renderer, Ff1StateProducer,
};
use vorqalux_tx::p0::{BroadcastConfig, Broadcaster, LaneSet, Modulator};
use vorqalux_tx::wire::PacketV1;
use vorqalux_tx::{PolicyChoice, TxConfig, TxSession};

/// Trois chunks de 256 Kio, le dernier incomplet.
const TAILLE: usize = 600_000;
const NOM: &str = "source.bin";
const PAQUETS: usize = 40;
const PRESENTATIONS: usize = 12;
const ETATS: usize = 6;
const COMPTEUR: u32 = 0x0123_4567;

/// SplitMix64 déterministe.
fn contenu(seed: u64) -> Vec<u8> {
    let mut b = vec![0u8; TAILLE];
    let mut s = seed;
    for c in b.chunks_mut(8) {
        s = s.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = s;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        let v = (z ^ (z >> 31)).to_le_bytes();
        c.copy_from_slice(&v[..c.len()]);
    }
    b
}

/// Ouverture par un chemin ou depuis la mémoire.
enum Origine<'a> {
    Fichier(&'a Path),
    Memoire(&'a [u8]),
}

fn ouvrir(origine: &Origine<'_>, policy: PolicyChoice) -> TxSession {
    let config = TxConfig {
        policy,
        ..TxConfig::default()
    };
    let annuler = AtomicBool::new(false);
    match origine {
        Origine::Fichier(p) => TxSession::open(p, &config, &mut |_, _| {}, &annuler),
        Origine::Memoire(d) => TxSession::from_source(
            NOM,
            Box::new(MemorySource::new(*d)),
            &config,
            &mut |_, _| {},
            &annuler,
        ),
    }
    .expect("session")
}

#[derive(Debug, PartialEq, Eq)]
struct Sortie {
    manifeste: Vec<u8>,
    paquets: Vec<PacketV1>,
    images_p0: Vec<[u8; 32]>,
    etats_ff1: Vec<[u8; 32]>,
}

fn emettre(origine: &Origine<'_>) -> Sortie {
    let mut session = ouvrir(origine, TxConfig::default().policy);
    let manifeste = session.manifest_bytes().to_vec();
    let mut paquets = Vec::new();
    for lane in LaneSet::ALL.iter() {
        for _ in 0..PAQUETS {
            paquets.push(session.next_packet(lane).expect("paquet"));
        }
    }
    let mut diffuseur = Broadcaster::new(
        ouvrir(origine, TxConfig::default().policy),
        BroadcastConfig::p0_120hz(LaneSet::ALL),
    )
    .expect("diffuseur");
    let mut modulateur = Modulator::new();
    let mut images_p0 = Vec::new();
    for _ in 0..PRESENTATIONS {
        let tick = diffuseur.step().expect("présentation");
        modulateur.render(&tick.state);
        images_p0.push(vq_content::sha256(modulateur.srgb8()));
    }

    // FF1 hors écran : producteur d'états puis rendu en mémoire.
    let format = Ff1Format {
        code: 1,
        ..Ff1Format::default_for(1280, 720)
    };
    let mut producteur = Ff1StateProducer::new(
        ouvrir(origine, PolicyChoice::P0Carousel),
        format,
        Ff1CodeSet::Decided,
        FastConfig::default(),
        COMPTEUR,
    )
    .expect("producteur");
    let geo = Arc::new(Ff1Geometry::new_in(format, Ff1CodeSet::Decided).expect("géométrie"));
    let mut rendu = Ff1Renderer::new(geo, producteur.flags(), producteur.tag()).expect("rendu");
    let mut etats_ff1 = Vec::new();
    for _ in 0..ETATS {
        let etat = producteur.next_state().expect("état");
        let refs = etat.payload_refs();
        let image = rendu
            .render_state(etat.counter, &refs)
            .expect("rendu de l'état");
        etats_ff1.push(vq_content::sha256(image));
    }
    Sortie {
        manifeste,
        paquets,
        images_p0,
        etats_ff1,
    }
}

#[test]
fn memoire_et_fichier_emettent_les_memes_paquets_et_etats() {
    let dir = tempfile::Builder::new()
        .prefix("vorqalux-tx-source-")
        .tempdir_in(env!("CARGO_TARGET_TMPDIR"))
        .expect("dossier temporaire");
    let data = contenu(0x5005);
    let path = dir.path().join(NOM);
    std::fs::write(&path, &data).expect("écriture de la source");

    let fichier = emettre(&Origine::Fichier(&path));
    assert_eq!(fichier.paquets.len(), 4 * PAQUETS);
    assert!(fichier.etats_ff1.windows(2).all(|w| w[0] != w[1]));
    assert!(fichier.images_p0.windows(2).any(|w| w[0] != w[1]));

    let memoire = emettre(&Origine::Memoire(&data));
    assert_eq!(fichier, memoire, "émission depuis la mémoire différente");
}
