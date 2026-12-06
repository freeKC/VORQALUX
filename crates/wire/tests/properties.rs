//! Propriétés vérifiées par générateur seedé : aller-retour de tous les types, absence de
//! panique des parseurs sur entrée arbitraire, rejet de toute mutation d'un octet.

mod common;

use common::Rng;
use vq_wire::e3::E3Packet;
use vq_wire::{crc32c, BulkV2, ManifestV1, PacketType, PacketV1, NO_BLOCK};

fn random_v1(rng: &mut Rng) -> PacketV1 {
    let tag = rng.bytes();
    match rng.below(3) {
        0 => PacketV1::manifest(tag, rng.below(8) as u8, rng.bytes()).expect("valide"),
        1 => PacketV1::data(
            tag,
            (rng.next_u64() as u32).min(NO_BLOCK - 1),
            rng.below(1 << 24) as u32,
            rng.below(8) as u8,
            rng.bytes(),
        )
        .expect("valide"),
        _ => PacketV1::idle(tag),
    }
}

fn random_bulk(rng: &mut Rng) -> BulkV2 {
    let tag = rng.bytes();
    match rng.below(3) {
        0 => BulkV2::manifest(tag, rng.bytes()),
        1 => BulkV2::data(
            tag,
            (rng.next_u64() as u32).min(NO_BLOCK - 1),
            rng.below(1 << 24) as u32,
            rng.bytes(),
        )
        .expect("valide"),
        _ => BulkV2::idle(tag),
    }
}

fn random_e3(rng: &mut Rng) -> E3Packet {
    E3Packet {
        manifest_id: rng.bytes(),
        equation_id: rng.next_u64(),
        payload: rng.bytes(),
    }
}

fn random_name(rng: &mut Rng) -> String {
    const ALPHABET: [&str; 10] = [
        "a",
        "Z",
        "0",
        ".",
        "-",
        "é",
        "e\u{301}",
        "€",
        "日本",
        "\u{1f600}",
    ];
    let mut name = String::new();
    for _ in 0..rng.below(60) {
        name.push_str(ALPHABET[rng.below(ALPHABET.len())]);
    }
    name
}

fn random_manifest(rng: &mut Rng) -> ManifestV1 {
    let size = match rng.below(6) {
        0 => 0,
        1 => rng.below(1 << 20) as u64,
        2 => 262_144 * rng.below(1000) as u64 + rng.below(3) as u64,
        3 => ManifestV1::MAX_FILE_SIZE - rng.below(1000) as u64,
        _ => rng.next_u64() % ManifestV1::MAX_FILE_SIZE,
    };
    loop {
        if let Ok(m) = ManifestV1::new(size, rng.bytes(), rng.bytes(), &random_name(rng)) {
            return m;
        }
    }
}

#[test]
fn round_trips() {
    let mut rng = Rng::new(0x9a09_0001);
    for _ in 0..5000 {
        let p = random_v1(&mut rng);
        assert_eq!(PacketV1::parse_message(&p.to_message()), Ok(p));
        assert_eq!(PacketV1::from_wire(&p.to_wire(), &[]), Ok((p, 0)));

        let b = random_bulk(&mut rng);
        assert_eq!(BulkV2::parse_message(&b.to_message()), Ok(b));
        assert_eq!(BulkV2::from_wire(&b.to_wire(), &[]), Ok((b, 0)));

        let e = random_e3(&mut rng);
        assert_eq!(E3Packet::parse(&e.to_bytes()), Ok(e));

        let m = random_manifest(&mut rng);
        let bytes = m.to_bytes();
        assert_eq!(ManifestV1::parse(&bytes).as_ref(), Ok(&m));
        assert_eq!(
            m.chunk_count,
            ManifestV1::chunk_count_for(m.file_size).expect("valide")
        );
        let last = m.chunk_len(m.chunk_count - 1).expect("dernier chunk");
        let full = u64::from(m.chunk_count - 1) * 262_144;
        assert_eq!(full + u64::from(last), m.file_size);
    }
}

/// Recalcule le CRC pour que les tirages aléatoires atteignent la validation des champs.
fn fix_crc(buf: &mut [u8], at: usize) {
    let crc = crc32c(&buf[..at]);
    buf[at..at + 4].copy_from_slice(&crc.to_be_bytes());
}

#[test]
fn parsers_never_panic_on_arbitrary_input() {
    let mut rng = Rng::new(0x9a09_0002);
    let mut accepted = [0usize; 4];
    for i in 0..100_000 {
        let len = rng.below(400);
        let mut buf = vec![0u8; len];
        rng.fill(&mut buf);
        // La moitié des tirages part d'un en-tête plausible pour aller plus loin dans le parseur.
        if i % 2 == 0 && len >= 4 {
            buf[0..2].copy_from_slice(b"VQ");
            buf[2] = rng.below(5) as u8;
            buf[3] = rng.below(5) as u8;
        }
        let _ = PacketV1::parse_slice(&buf);
        let _ = BulkV2::parse_slice(&buf);
        let _ = E3Packet::parse_slice(&buf);
        let _ = ManifestV1::parse_slice(&buf);

        let mut v1 = [0u8; 60];
        rng.fill(&mut v1);
        v1[0..3].copy_from_slice(&[b'V', b'Q', 1]);
        v1[3] = rng.below(4) as u8;
        if rng.below(2) == 0 {
            v1[19..24].fill(0);
            v1[20] = 32 * rng.below(2) as u8;
        }
        fix_crc(&mut v1, 56);
        accepted[0] += usize::from(PacketV1::parse_message(&v1).is_ok());

        let mut bulk = [0u8; 288];
        rng.fill(&mut bulk);
        bulk[0..3].copy_from_slice(&[b'V', b'Q', 2]);
        bulk[3] = rng.below(4) as u8;
        if rng.below(2) == 0 {
            bulk[19..24].copy_from_slice(&[0, 1, 0, 0, 0]);
            bulk[284..288].fill(0);
        }
        fix_crc(&mut bulk, 280);
        accepted[1] += usize::from(BulkV2::parse_message(&bulk).is_ok());

        let mut manifest = random_manifest(&mut rng).to_bytes();
        for _ in 0..1 + rng.below(3) {
            let p = rng.below(256);
            manifest[p] = rng.byte();
        }
        if let Ok(m) = ManifestV1::parse(&manifest) {
            // Un manifeste accepté est canonique : il se resérialise à l'identique.
            assert_eq!(m.to_bytes(), manifest);
            accepted[2] += 1;
        }

        if i % 10 == 0 {
            let mut wire = [0u8; 96];
            rng.fill(&mut wire);
            let erasures: Vec<usize> = (0..rng.below(50))
                .map(|_| {
                    if rng.below(20) == 0 {
                        rng.next_u64() as usize
                    } else {
                        rng.below(96)
                    }
                })
                .collect();
            accepted[3] += usize::from(PacketV1::from_wire(&wire, &erasures).is_ok());
            let mut wire = [0u8; 384];
            rng.fill(&mut wire);
            let erasures: Vec<usize> = (0..rng.below(120)).map(|_| rng.below(400)).collect();
            let _ = BulkV2::from_wire(&wire, &erasures);
            let _ = PacketV1::from_wire_slice(&buf, &erasures);
            let _ = BulkV2::from_wire_slice(&buf, &erasures);
        }
    }
    println!(
        "acceptés : v1 {} / bulk {} / manifestes mutés {} / mots aléatoires {}",
        accepted[0], accepted[1], accepted[2], accepted[3]
    );
    assert!(
        accepted[0] > 0 && accepted[1] > 0,
        "les tirages doivent aussi atteindre le cas valide"
    );
}

#[test]
fn any_single_byte_mutation_is_rejected() {
    let mut rng = Rng::new(0x9a09_0003);
    for _ in 0..30 {
        let msg = random_v1(&mut rng).to_message();
        for pos in 0..60 {
            for delta in [1u8, 0x80, rng.nonzero_byte()] {
                let mut bad = msg;
                bad[pos] ^= delta;
                assert!(PacketV1::parse_message(&bad).is_err(), "V1 octet {pos}");
            }
        }
        let msg = random_bulk(&mut rng).to_message();
        for pos in 0..288 {
            let mut bad = msg;
            bad[pos] ^= rng.nonzero_byte();
            assert!(BulkV2::parse_message(&bad).is_err(), "bulk octet {pos}");
        }
        let msg = random_e3(&mut rng).to_bytes();
        for pos in 0..304 {
            let mut bad = msg;
            bad[pos] ^= rng.nonzero_byte();
            assert!(E3Packet::parse(&bad).is_err(), "E3 octet {pos}");
        }
    }
}

#[test]
fn manifest_mutations_are_rejected_or_canonical() {
    let mut rng = Rng::new(0x9a09_0004);
    for _ in 0..200 {
        let m = random_manifest(&mut rng);
        let bytes = m.to_bytes();
        let name_end = 96 + m.name.len();
        for pos in 0..256 {
            let mut bad = bytes;
            bad[pos] ^= rng.nonzero_byte();
            // Champs fixes, C, N, bourrage du nom et réservés : toujours rejetés. Les autres
            // octets (S, empreintes, nom) peuvent donner un autre manifeste valide, mais
            // jamais le même identifiant.
            let fixed =
                pos < 12 || (20..30).contains(&pos) || (94..96).contains(&pos) || pos >= name_end;
            if let Ok(other) = ManifestV1::parse(&bad) {
                assert!(!fixed, "octet {pos} muté accepté");
                assert_eq!(other.to_bytes(), bad);
                assert_ne!(other.id(), m.id());
            }
        }
    }
}

#[test]
fn packet_types_are_exhaustive() {
    for v in 0..=255u8 {
        match PacketType::from_u8(v) {
            Some(t) => assert_eq!(t.as_u8(), v),
            None => assert!(v > 2),
        }
    }
}
