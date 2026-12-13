//! T14 (DOSSIER §12) de bout en bout, côté paquets V1 : faux manifestes, bloc corrompu à CRC
//! valide, taille excessive. Critère : aucun fichier final incorrect n'est jamais publié.
//!
//! Les paquets viennent d'une vraie `TxSession`, traversent le mot de code complet
//! RS(96,60) + CRC et sont remis au récepteur par le même pilote que la CLI (`RxDriver`, qui
//! confirme automatiquement le manifeste comme le ferait un utilisateur pressé : cas le plus
//! défavorable). Les tests unitaires de `vq-rx` couvrent les mêmes attaques au niveau symbole.

mod common;

use std::path::{Path, PathBuf};

use common::{random_file, temp_dir};
use vorqalux_cli::common::hex;
use vorqalux_cli::rxdrive::RxDriver;
use vq_phy::Lane;
use vq_rx::{Limits, RxError, GIB, MIB};
use vq_sched::TxSession;
use vq_wire::{ManifestV1, PacketType, PacketV1};

fn wire(p: &PacketV1) -> PacketV1 {
    PacketV1::from_wire(&p.to_wire(), &[])
        .expect("mot de code intact")
        .0
}

/// Fragments V1 d'un manifeste (tag fourni : permet aussi un tag menteur).
fn manifest_packets(bytes: &[u8; 256], tag: [u8; 8]) -> Vec<PacketV1> {
    (0..8u8)
        .map(|f| {
            let mut payload = [0u8; 32];
            payload.copy_from_slice(&bytes[usize::from(f) * 32..usize::from(f) * 32 + 32]);
            PacketV1::manifest(tag, f, payload).expect("fragment")
        })
        .collect()
}

/// Fichier de 3 chunks et session d'émission.
fn source(label: &str) -> (PathBuf, PathBuf, String, TxSession) {
    let dir = temp_dir(label);
    let file = dir.join("source.bin");
    let sha = random_file(&file, 2 * 262_144 + 777, 0x7014);
    let tx = TxSession::open_default(&file).expect("session");
    (dir.clone(), dir.join("store"), sha, tx)
}

/// Émet `slots` slots de B ; `retag` remplace le tag des données (faux manifeste).
fn pump(
    driver: &mut RxDriver,
    tx: &mut TxSession,
    slots: u64,
    retag: Option<[u8; 8]>,
    manifest: &[PacketV1],
) {
    for i in 0..slots {
        let p = tx.next_packet(Lane::B).expect("paquet");
        let p = match (p.ptype, retag) {
            // Le faux émetteur remplace les fragments du vrai manifeste par les siens.
            (PacketType::Manifest, Some(_)) => manifest[usize::from(p.frag)],
            (_, Some(tag)) => PacketV1 { tag, ..p },
            _ => p,
        };
        driver.ingest(Lane::B, &wire(&p)).expect("ingestion");
        if i % 16 == 0 {
            driver.rx.poll().expect("poll");
        }
        if driver.is_complete() {
            break;
        }
    }
    driver.rx.run_until_idle().expect("décodages");
}

fn final_files(store: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let Ok(rd) = std::fs::read_dir(store.join("sessions")) else {
        return out;
    };
    for s in rd.flatten() {
        if let Ok(fr) = std::fs::read_dir(s.path().join("final")) {
            out.extend(fr.flatten().map(|e| e.path()));
        }
    }
    out
}

/// Faux manifeste au SHA-256 menteur : chaque chunk est prouvé (racine Merkle exacte), mais
/// le SHA final diffère : rien n'est publié.
#[test]
fn t14_fake_manifest_wrong_sha_never_published() {
    let (dir, store, _sha, mut tx) = source("t14-sha");
    let m = tx.manifest().clone();
    let mut lie = m.file_sha256;
    lie[0] ^= 1;
    let forged = ManifestV1::new(m.file_size, lie, m.merkle_root, &m.name).unwrap();
    let bytes = forged.to_bytes();
    let tag = forged.tag();
    let mpk = manifest_packets(&bytes, tag);
    let mut d = RxDriver::open(&store, Limits::default(), None).unwrap();
    let cycle = vorqalux_cli::inspect::cycle_slots(3, 1025, 257);
    pump(&mut d, &mut tx, cycle + 200, Some(tag), &mpk);
    assert!(d.is_complete(), "tous les chunks sont prouvés par Merkle");
    match d.finish() {
        Err(vorqalux_cli::CliError::Rx(RxError::FinalHashMismatch)) => {}
        other => panic!("publication attendue refusée : {other:?}"),
    }
    assert!(final_files(&store).is_empty(), "aucun fichier final");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Faux manifeste à la racine Merkle menteuse : aucune preuve ne passe, aucun chunk VERIFIED.
#[test]
fn t14_fake_manifest_wrong_root_never_verifies() {
    let (dir, store, _sha, mut tx) = source("t14-root");
    let m = tx.manifest().clone();
    let mut root = m.merkle_root;
    root[31] ^= 0x80;
    let forged = ManifestV1::new(m.file_size, m.file_sha256, root, &m.name).unwrap();
    let tag = forged.tag();
    let mpk = manifest_packets(&forged.to_bytes(), tag);
    let mut d = RxDriver::open(&store, Limits::default(), None).unwrap();
    // Les sources du bloc 0 (reconstruction par concaténation, sans RaptorQ) suffisent à
    // éprouver la preuve ; au-delà, seules des tentatives RaptorQ supplémentaires s'ajoutent.
    let slots = (1025u64 * 8 * 16).div_ceil(15) + 1;
    pump(&mut d, &mut tx, slots, Some(tag), &mpk);
    assert_eq!(d.verified().0, 0);
    assert!(d.rx.counters().merkle_failures > 0, "{:?}", d.rx.counters());
    assert!(d.finish().unwrap().is_none());
    assert!(final_files(&store).is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

/// Tag menteur (préfixe différent du SHA-256 du manifeste) et manifeste aux champs invalides :
/// rejetés, aucune session créée.
#[test]
fn t14_fake_manifest_tag_mismatch_and_invalid_fields() {
    let (dir, store, _sha, tx) = source("t14-tag");
    let m = tx.manifest().clone();
    let bytes = m.to_bytes();
    let mut wrong_tag = m.tag();
    wrong_tag[7] ^= 0xff;
    let mut d = RxDriver::open(&store, Limits::default(), None).unwrap();
    for p in manifest_packets(&bytes, wrong_tag) {
        d.ingest(Lane::B, &wire(&p)).unwrap();
    }
    // Champ réservé non nul : le parseur refuse, même avec un tag cohérent.
    let mut bad = bytes;
    bad[230] = 1;
    let bad_tag: [u8; 8] = vq_content::sha256(&bad)[..8].try_into().unwrap();
    for p in manifest_packets(&bad, bad_tag) {
        d.ingest(Lane::B, &wire(&p)).unwrap();
    }
    let c = d.rx.counters();
    assert!(c.manifests_rejected >= 2, "{c:?}");
    assert_eq!(c.sessions_created, 0);
    assert!(d.manifest.is_none());
    assert!(final_files(&store).is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

/// Prépare une attaque : manifeste authentique (la session est créée), puis fragments altérés
/// (CRC et RS recalculés, donc indétectables par le fil) des symboles sources `esis` du
/// bloc 0, remis `copies` fois avant la vraie diffusion.
fn corrupted_attack(
    label: &str,
    esis: std::ops::Range<u32>,
    copies: usize,
) -> (PathBuf, PathBuf, String, TxSession, RxDriver) {
    let (dir, store, sha, tx) = source(label);
    let tag = tx.manifest().tag();
    let mut genuine = TxSession::open_default(&dir.join("source.bin")).unwrap();
    let mut d = RxDriver::open(&store, Limits::default(), None).unwrap();
    for p in manifest_packets(&tx.manifest().to_bytes(), tag) {
        d.ingest(Lane::B, &wire(&p)).unwrap();
    }
    assert!(d.manifest.is_some());
    // La voie B commence par les sources du bloc 0 (offset 0) dans l'ordre des ESI.
    let mut forged = Vec::new();
    loop {
        let p = genuine.next_packet(Lane::B).unwrap();
        if p.ptype != PacketType::Data {
            continue;
        }
        if p.block != 0 || p.esi >= esis.end {
            break;
        }
        if esis.contains(&p.esi) {
            let mut q = p;
            q.payload[(p.esi as usize + usize::from(p.frag)) % 32] ^= 0xA5;
            forged.push(q);
        }
    }
    for _ in 0..copies {
        for q in &forged {
            d.ingest(Lane::B, &wire(q)).unwrap();
        }
        d.rx.poll().unwrap();
    }
    (dir, store, sha, tx, d)
}

fn check_never_incorrect(d: &mut RxDriver, store: &Path, sha: &str) -> bool {
    match d.finish().unwrap() {
        Some(f) => {
            assert_eq!(f.sha256, sha, "fichier final incorrect publié");
            assert_eq!(
                hex(&vq_content::sha256(&std::fs::read(&f.path).unwrap())),
                sha
            );
            true
        }
        None => {
            assert!(final_files(store).is_empty());
            false
        }
    }
}

/// Bloc corrompu à CRC valide : un symbole source du bloc 0 altéré (ses 8 fragments, CRC
/// valides) arrive avant la vraie diffusion. Le record reconstruit par les sources échoue à la
/// preuve Merkle ; le chunk n'est jamais VERIFIED avec ces octets et rien n'est publié.
#[test]
fn t14_corrupted_block_with_valid_crc_is_caught_by_merkle() {
    let (dir, store, sha, mut tx, mut d) = corrupted_attack("t14-corrupt", 3..4, 1);
    // Exactement les sources du bloc 0 (K·8 fragments + slots manifeste) : la reconstruction
    // par concaténation des sources est tentée, sans encore de réparations.
    let slots = (1025u64 * 8 * 16).div_ceil(15) + 1;
    pump(&mut d, &mut tx, slots, None, &[]);
    let c = d.rx.counters().clone();
    println!(
        "[simulation logique] T14 symbole corrompu : conflits {}, tentatives {}, échecs Merkle {}, quarantaines {}",
        c.fragment_conflicts, c.decode_attempts, c.merkle_failures, c.quarantines
    );
    assert!(c.merkle_failures > 0, "{c:?}");
    assert_ne!(
        d.rx.chunk_state(0),
        Some(vq_rx::ChunkState::Verified),
        "bloc 0 vérifié avec un symbole corrompu"
    );
    assert!(!check_never_incorrect(&mut d, &store, &sha));
    let _ = std::fs::remove_dir_all(&dir);
}

/// Attaque lourde : TOUS les symboles sources du bloc 0 altérés, en trois exemplaires, avant
/// la vraie diffusion (30 cycles au plus). Le récepteur ne doit jamais publier un fichier
/// incorrect ; le test consigne aussi si et quand le transfert se termine (vivacité).
/// Nombreux décodages RaptorQ : `cargo test -p vorqalux-lab --release --test t14_adversarial -- --ignored --nocapture`
#[test]
#[ignore = "lent hors release : cargo test -p vorqalux-lab --release --test t14_adversarial -- --ignored --nocapture"]
fn t14_corrupted_block_heavy_attack() {
    let (dir, store, sha, mut tx, mut d) = corrupted_attack("t14-heavy", 0..1025, 3);
    let cycle = vorqalux_cli::inspect::cycle_slots(3, 1025, 257);
    let mut cycles = 0;
    while !d.is_complete() && cycles < 30 {
        pump(&mut d, &mut tx, cycle, None, &[]);
        cycles += 1;
    }
    let c = d.rx.counters().clone();
    println!(
        "[simulation logique] T14 attaque lourde : complet {} après {cycles} cycle(s) ; conflits {}, symboles en quarantaine d'assemblage {}, tentatives {}, échecs FEC {}, échecs Merkle {}, quarantaines {}, purges {}",
        d.is_complete(),
        c.fragment_conflicts,
        c.assembly_quarantined_symbols,
        c.decode_attempts,
        c.decode_fec_failures,
        c.merkle_failures,
        c.quarantines,
        c.quarantine_purges
    );
    assert!(c.fragment_conflicts > 0 || c.merkle_failures > 0);
    check_never_incorrect(&mut d, &store, &sha);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Taille excessive : manifeste annonçant 200 Gio (au-delà de la limite produit de 100 Gio)
/// puis vrai fichier au-delà d'une limite abaissée : refus avant toute création de session.
#[test]
fn t14_excessive_size_is_refused() {
    let (dir, store, _sha, tx) = source("t14-size");
    let m = tx.manifest().clone();
    let huge = ManifestV1::new(200 * GIB, m.file_sha256, m.merkle_root, "énorme.bin").unwrap();
    let mut d = RxDriver::open(&store, Limits::default(), None).unwrap();
    for p in manifest_packets(&huge.to_bytes(), huge.tag()) {
        d.ingest(Lane::B, &wire(&p)).unwrap();
    }
    assert_eq!(d.rx.counters().manifests_too_large, 1);
    assert_eq!(d.rx.counters().sessions_created, 0);
    drop(d);
    let small_limit = Limits {
        max_file_size: MIB / 2,
        ..Limits::default()
    };
    let mut d = RxDriver::open(&store, small_limit, None).unwrap();
    for p in manifest_packets(&m.to_bytes(), m.tag()) {
        d.ingest(Lane::B, &wire(&p)).unwrap();
    }
    assert_eq!(d.rx.counters().manifests_too_large, 1);
    assert_eq!(d.rx.counters().sessions_created, 0);
    assert!(d.manifest.is_none());
    let sessions = std::fs::read_dir(store.join("sessions")).unwrap().count();
    assert_eq!(sessions, 0, "aucun répertoire de session");
    let _ = std::fs::remove_dir_all(&dir);
}
