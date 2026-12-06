//! TxSession : manifeste, génération des fragments, cache d'encodeurs, détection d'un fichier
//! source modifié, reprise depuis l'état sérialisé.

mod common;

use std::sync::atomic::AtomicBool;

use common::{random_file, temp_dir};
use vq_fountain::BlockEncoder;
use vq_sched::{Lane, PolicyChoice, TxConfig, TxError, TxSession};
use vq_wire::{ManifestV1, PacketType};

fn open(path: &std::path::Path, config: TxConfig) -> Result<TxSession, TxError> {
    TxSession::open(path, &config, &mut |_, _| {}, &AtomicBool::new(false))
}

#[test]
fn manifest_name_size_hashes_and_fragments() {
    let (path, data) = random_file("sess-manifest", "rapport final.pdf", 300_000, 5);
    let mut progress = Vec::new();
    let s = TxSession::open(
        &path,
        &TxConfig::default(),
        &mut |done, total| progress.push((done, total)),
        &AtomicBool::new(false),
    )
    .unwrap();
    let m = &s.manifest().clone();
    assert_eq!(m.name, "rapport final.pdf");
    assert_eq!(m.file_size, 300_000);
    assert_eq!(m.chunk_count, 2);
    assert_eq!(m.file_sha256, vq_content::sha256(&data));
    assert_eq!(progress.last(), Some(&(300_000, 300_000)));
    assert_eq!(s.manifest_bytes(), &m.to_bytes());
    assert_eq!(s.manifest_id(), &m.id());
    // Défaut de l'émetteur depuis l'ADR 0010 : fenêtre conjointe, hors P0.
    assert!(!s.is_reference_p0());
    assert_eq!(s.policy_choice(), vq_sched::PolicyChoice::default());
    let mut s = s;
    // Les 8 premiers slots manifeste de la voie H reconstituent les 256 octets.
    let mut bytes = [0u8; 256];
    let mut seen = 0;
    for _ in 0..128 {
        let p = s.next_packet(Lane::H).unwrap();
        assert_eq!(p.tag, m.tag());
        if p.ptype == PacketType::Manifest {
            bytes[p.frag as usize * 32..p.frag as usize * 32 + 32].copy_from_slice(&p.payload);
            seen += 1;
        }
    }
    assert_eq!(seen, 8);
    assert_eq!(ManifestV1::parse(&bytes).unwrap(), *m);
}

#[test]
fn manifest_name_is_nfc_file_name_only() {
    let dir = temp_dir("sess-nfc");
    let sub = dir.join("sous-dossier");
    std::fs::create_dir_all(&sub).unwrap();
    // « é » décomposé (e + accent combinant) : le manifeste porte la forme NFC.
    let path = sub.join("e\u{301}te\u{301}.txt");
    std::fs::write(&path, b"ete").unwrap();
    let s = TxSession::open_default(&path).unwrap();
    assert_eq!(s.manifest().name, "\u{e9}t\u{e9}.txt");
    // Nom de plus de 128 octets : forme assainie et tronquée, toujours acceptée.
    let long = format!("{}.bin", "n".repeat(150));
    let path = dir.join(&long);
    std::fs::write(&path, b"x").unwrap();
    let s = TxSession::open_default(&path).unwrap();
    assert!(s.manifest().name.len() <= 128);
    assert!(s.manifest().name.starts_with("nnn"));
}

#[test]
fn not_a_file_and_cancel() {
    let dir = temp_dir("sess-errors");
    assert!(matches!(
        TxSession::open_default(&dir),
        Err(TxError::NotAFile | TxError::Io(_))
    ));
    let (path, _) = random_file("sess-cancel", "a.bin", 1000, 1);
    let cancel = AtomicBool::new(true);
    let r = TxSession::open(&path, &TxConfig::default(), &mut |_, _| {}, &cancel);
    assert!(matches!(r, Err(TxError::Cancelled)));
    let bad = TxConfig {
        encoder_cache: 0,
        ..TxConfig::default()
    };
    assert!(matches!(open(&path, bad), Err(TxError::Config(_))));
}

/// Chaque symbole n'est calculé qu'une fois pour ses 8 fragments ; les fragments sont les
/// tranches exactes du symbole RaptorQ ; 4 voies sur 4 blocs ne font pas thrasher le cache.
#[test]
fn symbols_computed_once_and_payloads_exact() {
    let (path, _) = random_file("sess-symbols", "s.bin", 4 * 262_144, 8);
    let mut s = TxSession::open_default(&path).unwrap();
    let mut file = std::fs::File::open(&path).unwrap();
    let mut encoders = std::collections::HashMap::new();
    let mut data_packets = [0u64; 4];
    for i in 0..40_000 {
        let lane = Lane::ALL[i % 4];
        let p = s.next_packet(lane).unwrap();
        if p.ptype != PacketType::Data {
            continue;
        }
        data_packets[lane.index()] += 1;
        let enc = encoders.entry(p.block).or_insert_with(|| {
            let record = s.prepared().read_record(&mut file, p.block).unwrap();
            BlockEncoder::new(&record).unwrap()
        });
        let sym = enc.symbol(p.esi);
        assert_eq!(
            p.payload[..],
            sym[p.frag as usize * 32..p.frag as usize * 32 + 32]
        );
    }
    let st = s.stats();
    // Un calcul par groupe de 8 fragments ; le dernier symbole de chaque voie est entamé.
    let expected: u64 = data_packets.iter().map(|d| d.div_ceil(8)).sum();
    assert_eq!(st.symbols_computed, expected);
    // Chaque voie n'a visité qu'un bloc (10 000 slots < 10 256 fragments par visite) : un
    // record lu par voie, aucune éviction.
    assert_eq!(st.records_read, 4);
    assert_eq!(st.encoder_evictions, 0);
    assert_eq!(st.packets, [10_000; 4]);
}

/// Modification du contenu à taille et date identiques : détectée à la relecture du record
/// (feuille Merkle), erreur explicite, puis session arrêtée.
#[test]
fn modified_content_with_same_size_and_mtime_is_detected() {
    let (path, mut data) = random_file("sess-mod", "m.bin", 2 * 262_144, 3);
    let mtime = std::fs::metadata(&path).unwrap().modified().unwrap();
    let mut s = TxSession::open_default(&path).unwrap();
    for _ in 0..100 {
        s.next_packet(Lane::B).unwrap();
    }
    data[5] ^= 0xff;
    std::fs::write(&path, &data).unwrap();
    let f = std::fs::OpenOptions::new().write(true).open(&path).unwrap();
    f.set_modified(mtime).unwrap();
    drop(f);
    s.drop_encoders();
    let err = (0..100)
        .find_map(|_| s.next_packet(Lane::B).err())
        .expect("erreur attendue");
    assert!(
        matches!(
            err,
            TxError::SourceChanged(vq_content::SourceChange::ChunkContent { index: 0 })
        ),
        "{err:?}"
    );
    assert!(matches!(s.next_packet(Lane::H), Err(TxError::Halted(_))));
    assert!(s.halted().is_some());
}

/// Modification de taille : détectée par le contrôle périodique même sans changement de bloc.
#[test]
fn appended_file_is_detected_by_periodic_check() {
    let (path, _) = random_file("sess-grow", "g.bin", 50_000, 4);
    let config = TxConfig {
        source_check_interval: 16,
        ..TxConfig::default()
    };
    let mut s = open(&path, config).unwrap();
    for _ in 0..40 {
        s.next_packet(Lane::B).unwrap();
    }
    use std::io::Write;
    let mut f = std::fs::OpenOptions::new()
        .append(true)
        .open(&path)
        .unwrap();
    f.write_all(b"ajout").unwrap();
    drop(f);
    let err = (0..32)
        .find_map(|_| s.next_packet(Lane::B).err())
        .expect("erreur attendue");
    assert!(matches!(err, TxError::SourceChanged(_)), "{err:?}");
    assert!(s.stats().source_checks >= 2);
}

/// Reprise : une autre session du même fichier, restaurée depuis l'état, produit la suite
/// exacte ; un état d'un autre fichier ou d'une autre politique est refusé.
#[test]
fn save_and_restore_state_across_sessions() {
    let (path, _) = random_file("sess-resume", "r.bin", 3 * 262_144 + 7, 21);
    for policy in [
        PolicyChoice::P0Carousel,
        PolicyChoice::R1sAffine,
        PolicyChoice::Interleaved { window: 2 },
    ] {
        let config = TxConfig {
            policy,
            ..TxConfig::default()
        };
        let mut a = open(&path, config).unwrap();
        for i in 0..30_001 {
            a.next_packet(Lane::ALL[(i * 3 + i / 7) % 4]).unwrap();
        }
        let saved = a.save_state();
        let mut b = open(&path, config).unwrap();
        b.restore_state(&saved).unwrap();
        for i in 0..20_000 {
            let lane = Lane::ALL[i % 4];
            assert_eq!(
                a.next_packet(lane).unwrap(),
                b.next_packet(lane).unwrap(),
                "{policy:?}"
            );
        }
        // Autre politique : refusé.
        let other = if policy == PolicyChoice::P0Carousel {
            PolicyChoice::R1sAffine
        } else {
            PolicyChoice::P0Carousel
        };
        let mut c = open(
            &path,
            TxConfig {
                policy: other,
                ..config
            },
        )
        .unwrap();
        assert!(c.restore_state(&saved).is_err());
    }
    // Autre fichier : manifest_id différent, refusé.
    let (other_path, _) = random_file("sess-resume2", "r2.bin", 1000, 22);
    let a = TxSession::open_default(&path).unwrap();
    let mut o = TxSession::open_default(&other_path).unwrap();
    assert!(o.restore_state(&a.save_state()).is_err());
    assert!(o.restore_state(&[1, 2, 3]).is_err());
}

/// L'entrelacement relève la capacité du cache à 4 × W pour ne pas reconstruire d'encodeur
/// à chaque symbole.
#[test]
fn interleaved_policy_raises_cache_capacity() {
    let (path, _) = random_file("sess-cache", "c.bin", 9 * 262_144, 30);
    let config = TxConfig {
        policy: PolicyChoice::Interleaved { window: 5 },
        encoder_cache: 2,
        ..TxConfig::default()
    };
    let mut s = open(&path, config).unwrap();
    assert_eq!(s.encoder_cache_capacity(), 20);
    for i in 0..40_000 {
        s.next_packet(Lane::ALL[i % 4]).unwrap();
    }
    // 5 blocs par voie et par fenêtre, chaque fenêtre lue une seule fois.
    assert!(s.stats().records_read <= 4 * 5 * 2, "{:?}", s.stats());
}

/// Mémoire bornée (DOSSIER §1.1 « RAM bornée », §8 « ne pas garder le RaptorQ de milliers de
/// blocs en RAM ») :
/// la fenêtre d'entrelacement et la capacité demandée du cache sont plafonnées, la capacité
/// effective ne croît jamais avec C.
#[test]
fn encoder_cache_is_bounded() {
    use vq_sched::session::{MAX_ENCODER_CACHE, MAX_INTERLEAVE_WINDOW};
    let (path, _) = random_file("sess-cache-bound", "c.bin", 9 * 262_144, 31);
    for window in [u32::MAX, 1 << 20, MAX_INTERLEAVE_WINDOW + 1] {
        let config = TxConfig {
            policy: PolicyChoice::Interleaved { window },
            ..TxConfig::default()
        };
        assert!(
            matches!(open(&path, config), Err(TxError::Config(_))),
            "W={window}"
        );
    }
    for encoder_cache in [usize::MAX, MAX_ENCODER_CACHE + 1] {
        let config = TxConfig {
            encoder_cache,
            ..TxConfig::default()
        };
        assert!(
            matches!(open(&path, config), Err(TxError::Config(_))),
            "cache={encoder_cache}"
        );
    }
    // Aux bornes : accepté, capacité ≤ MAX_ENCODER_CACHE (ici 4 × min(W, C) = 36).
    let s = open(
        &path,
        TxConfig {
            policy: PolicyChoice::Interleaved {
                window: MAX_INTERLEAVE_WINDOW,
            },
            ..TxConfig::default()
        },
    )
    .unwrap();
    assert_eq!(s.encoder_cache_capacity(), 36);
    let s = open(
        &path,
        TxConfig {
            encoder_cache: MAX_ENCODER_CACHE,
            ..TxConfig::default()
        },
    )
    .unwrap();
    assert_eq!(s.encoder_cache_capacity(), MAX_ENCODER_CACHE);
    assert!(4 * MAX_INTERLEAVE_WINDOW as usize <= MAX_ENCODER_CACHE);
}
