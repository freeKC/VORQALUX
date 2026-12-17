//! T01 : concordance octet pour octet avec les fixtures du kit (`docs/spec/fixtures/v1.json`,
//! `docs/spec/fixtures/research_v2.json`), produites par les oracles Python indépendants.

mod common;

use common::{fixture, hex, str_field, unhex, unhex_array};
use sha2::{Digest, Sha256};
use vq_wire::e3::{equation_mapping, E3Equation};
use vq_wire::{crc32c, rs, BulkV2, E3Packet, ManifestV1, PacketType, PacketV1, WireError};

fn sha256(data: &[u8]) -> [u8; 32] {
    Sha256::digest(data).into()
}

/// Racine Merkle VQ d'un fichier d'un seul chunk (C = 1, d = 0) : la feuille elle-même.
fn single_chunk_root(data: &[u8]) -> [u8; 32] {
    let mut leaf = vec![0u8];
    leaf.extend_from_slice(&0u32.to_be_bytes());
    leaf.extend_from_slice(&(data.len() as u32).to_be_bytes());
    leaf.extend_from_slice(data);
    sha256(&leaf)
}

fn small_manifest(v1: &serde_json::Value) -> (Vec<u8>, ManifestV1) {
    let data = unhex(str_field(v1, "small_file_hex"));
    let m = ManifestV1::new(
        data.len() as u64,
        sha256(&data),
        single_chunk_root(&data),
        "fixture.bin",
    )
    .expect("manifeste valide");
    (data, m)
}

#[test]
fn crc32c_vector() {
    let v1 = fixture("v1.json");
    assert_eq!(
        format!("{:08x}", crc32c(b"123456789")),
        str_field(&v1, "crc32c_123456789")
    );
}

#[test]
fn manifest_matches_fixture() {
    let v1 = fixture("v1.json");
    let (_, m) = small_manifest(&v1);
    let bytes = m.to_bytes();
    assert_eq!(hex(&bytes), str_field(&v1, "manifest_hex"));
    assert_eq!(hex(&m.id()), str_field(&v1, "manifest_id_hex"));
    assert_eq!(hex(&m.tag()), str_field(&v1, "manifest_tag_hex"));
    assert_eq!(ManifestV1::parse(&bytes), Ok(m.clone()));
    assert_eq!(
        (
            m.chunk_count,
            m.merkle_depth(),
            m.record_len(),
            m.symbols_per_block()
        ),
        (1, 0, 262_144, 1024)
    );
    assert_eq!(m.chunk_len(0), Some(17));
}

#[test]
fn empty_manifest_matches_fixture() {
    let v1 = fixture("v1.json");
    let m = ManifestV1::new(0, sha256(b""), single_chunk_root(b""), "empty.bin").expect("valide");
    assert_eq!(m.chunk_count, 1, "le fichier vide a C = 1");
    let expected: [u8; 256] = unhex_array(str_field(&v1, "empty_manifest_hex"));
    assert_eq!(m.to_bytes(), expected);
    assert_eq!(ManifestV1::parse(&expected), Ok(m));
}

#[test]
fn v1_packets_match_fixture() {
    let v1 = fixture("v1.json");
    let (data, m) = small_manifest(&v1);
    let manifest_bytes = m.to_bytes();
    let tag = m.tag();

    let mut fragment = [0u8; 32];
    fragment.copy_from_slice(&manifest_bytes[..32]);
    let mut symbol_fragment = [0u8; 32];
    symbol_fragment[..data.len()].copy_from_slice(&data);

    let cases = [
        (
            "manifest_fragment_0",
            PacketV1::manifest(tag, 0, fragment).expect("valide"),
            PacketType::Manifest,
        ),
        (
            "data_fragment_0",
            PacketV1::data(tag, 0, 0, 0, symbol_fragment).expect("valide"),
            PacketType::Data,
        ),
        ("idle", PacketV1::idle(tag), PacketType::Idle),
    ];
    for (name, packet, ptype) in cases {
        let f = &v1["packets"][name];
        let message: [u8; 60] = unhex_array(str_field(f, "message_hex"));
        let wire: [u8; 96] = unhex_array(str_field(f, "rs96_hex"));

        assert_eq!(packet.ptype, ptype);
        assert_eq!(packet.to_message(), message, "{name} : message");
        assert_eq!(packet.to_wire(), wire, "{name} : mot RS(96,60)");
        assert_eq!(
            hex(&message[56..]),
            str_field(f, "crc32c_hex"),
            "{name} : CRC"
        );
        assert_eq!(
            rs::v1().encode(&message),
            wire.to_vec(),
            "{name} : encodeur RS seul"
        );
        assert!(rs::v1().is_codeword(&wire));

        assert_eq!(
            PacketV1::parse_message(&message),
            Ok(packet),
            "{name} : parseur"
        );
        assert_eq!(
            PacketV1::from_wire(&wire, &[]),
            Ok((packet, 0)),
            "{name} : from_wire"
        );

        // L'oracle vérifie qu'un bit inversé rend les syndromes non nuls ; ici le décodeur le
        // corrige et le signale.
        let mut bad = wire;
        bad[0] ^= 1;
        assert!(!rs::v1().is_codeword(&bad));
        assert_eq!(
            PacketV1::from_wire(&bad, &[]),
            Ok((packet, 1)),
            "{name} : un bit corrigé"
        );
    }
}

#[test]
fn bulk_v2_layout_follows_dossier() {
    let v1 = fixture("v1.json");
    let (_, m) = small_manifest(&v1);
    let manifest_bytes = m.to_bytes();
    let packet = BulkV2::manifest(m.tag(), manifest_bytes);
    let msg = packet.to_message();
    assert_eq!(&msg[0..4], &[0x56, 0x51, 2, 0]);
    assert_eq!(&msg[4..12], &m.tag());
    assert_eq!(&msg[12..16], &[0xff; 4]);
    assert_eq!(&msg[16..20], &[0, 0, 0, 0]);
    assert_eq!(
        &msg[20..24],
        &[0x01, 0x00, 0, 0],
        "payload_len = 256 big-endian"
    );
    assert_eq!(&msg[24..280], &manifest_bytes[..]);
    assert_eq!(
        u32::from_be_bytes([msg[280], msg[281], msg[282], msg[283]]),
        crc32c(&msg[..280])
    );
    assert_eq!(&msg[284..], &[0; 4]);

    let wire = packet.to_wire();
    assert_eq!(&wire[..144], &msg[..144]);
    assert_eq!(&wire[192..336], &msg[144..]);
    assert_eq!(rs::v2_half().encode(&msg[..144]), wire[..192].to_vec());
    assert_eq!(rs::v2_half().encode(&msg[144..]), wire[192..].to_vec());
    assert_eq!(BulkV2::from_wire(&wire, &[]), Ok((packet, 0)));

    let idle = BulkV2::idle(m.tag()).to_message();
    assert_eq!(
        &idle[19..24],
        &[0; 5],
        "idle : fragment 0, payload_len 0, réservés nuls"
    );
}

#[test]
fn e3_packets_match_research_fixture() {
    let r2 = fixture("research_v2.json");
    let mid: [u8; 32] = unhex_array(str_field(&r2, "manifest_id"));

    // Le manifest_id des fixtures est celui du manifeste V1 de 'VORQALUX research fixture'.
    let data = b"VORQALUX research fixture";
    let m = ManifestV1::new(
        data.len() as u64,
        sha256(data),
        single_chunk_root(data),
        "research.bin",
    )
    .expect("valide");
    assert_eq!(m.id(), mid);

    let cases = r2["cases"].as_array().expect("cases");
    assert_eq!(cases.len(), 7);
    for case in cases {
        let bytes: [u8; 304] = unhex_array(str_field(case, "packet_hex"));
        let eid = case["equation_id"].as_u64().expect("equation_id");
        let p = E3Packet::parse(&bytes).expect("paquet E3 valide");
        assert_eq!(p.manifest_id, mid);
        assert_eq!(p.equation_id, eid);
        assert_eq!(hex(&sha256(&p.payload)), str_field(case, "payload_sha256"));
        assert_eq!(p.to_bytes(), bytes, "resérialisation exacte");

        let c = case["C"].as_u64().expect("C") as u32;
        let k = case["K"].as_u64().expect("K") as u32;
        let blocks: Vec<u32> = case["blocks"]
            .as_array()
            .expect("blocks")
            .iter()
            .map(|b| b.as_u64().expect("bloc") as u32)
            .collect();
        let stripe = case["stripe"].as_u64().expect("stripe") as u32;
        assert_eq!(
            equation_mapping(&mid, eid, c, k),
            Ok(E3Equation { stripe, blocks }),
            "équation {eid}"
        );

        // Mutation de l'octet 60 (comme l'oracle) : rejet par CRC.
        let mut bad = bytes;
        bad[60] ^= 1;
        assert!(matches!(E3Packet::parse(&bad), Err(WireError::Crc { .. })));
    }
    assert!(equation_mapping(&mid, 0, 0, 1).is_err());
    assert!(equation_mapping(&mid, 0, 0xffff_ffff, 1).is_err());
    assert!(equation_mapping(&mid, 0, 1, 0).is_err());
    assert!(equation_mapping(&mid, 0, 1, 0x100_0000).is_err());
}

/// Recalcule le CRC d'un message pour isoler la validation des champs.
fn with_crc(mut msg: Vec<u8>, crc_at: usize) -> Vec<u8> {
    let crc = crc32c(&msg[..crc_at]);
    msg[crc_at..crc_at + 4].copy_from_slice(&crc.to_be_bytes());
    msg
}

#[test]
fn formats_never_accept_each_other() {
    let r2 = fixture("research_v2.json");
    let v1 = fixture("v1.json");
    let e3: [u8; 304] = unhex_array(str_field(&r2["cases"][0], "packet_hex"));
    let v1_msg: [u8; 60] = unhex_array(str_field(&v1["packets"]["data_fragment_0"], "message_hex"));
    let (_, m) = small_manifest(&v1);
    let bulk = BulkV2::data(m.tag(), 0, 0, [9; 256])
        .expect("valide")
        .to_message();

    // Longueurs différentes : rejet immédiat.
    assert!(matches!(
        PacketV1::parse_slice(&e3),
        Err(WireError::Length { .. })
    ));
    assert!(matches!(
        BulkV2::parse_slice(&e3),
        Err(WireError::Length { .. })
    ));
    assert!(matches!(
        E3Packet::parse_slice(&v1_msg),
        Err(WireError::Length { .. })
    ));
    assert!(matches!(
        E3Packet::parse_slice(&bulk),
        Err(WireError::Length { .. })
    ));

    // Même avec la bonne longueur et un CRC recalculé, la version distingue les formats.
    let e3_as_v1 = with_crc(e3[..60].to_vec(), 56);
    assert_eq!(
        PacketV1::parse_slice(&e3_as_v1),
        Err(WireError::Version {
            expected: 1,
            got: 3
        })
    );
    let e3_as_bulk = with_crc(e3[..288].to_vec(), 280);
    assert_eq!(
        BulkV2::parse_slice(&e3_as_bulk),
        Err(WireError::Version {
            expected: 2,
            got: 3
        })
    );
    let mut v1_as_e3 = v1_msg.to_vec();
    v1_as_e3.resize(304, 0);
    let v1_as_e3 = with_crc(v1_as_e3, 300);
    assert_eq!(
        E3Packet::parse_slice(&v1_as_e3),
        Err(WireError::Version {
            expected: 3,
            got: 1
        })
    );
    let mut bulk_as_e3 = bulk.to_vec();
    bulk_as_e3.resize(304, 0);
    let bulk_as_e3 = with_crc(bulk_as_e3, 300);
    assert_eq!(
        E3Packet::parse_slice(&bulk_as_e3),
        Err(WireError::Version {
            expected: 3,
            got: 2
        })
    );
    let bulk_as_v1 = with_crc(bulk[..60].to_vec(), 56);
    assert_eq!(
        PacketV1::parse_slice(&bulk_as_v1),
        Err(WireError::Version {
            expected: 1,
            got: 2
        })
    );
    let mut v1_as_bulk = v1_msg.to_vec();
    v1_as_bulk.resize(288, 0);
    let v1_as_bulk = with_crc(v1_as_bulk, 280);
    assert_eq!(
        BulkV2::parse_slice(&v1_as_bulk),
        Err(WireError::Version {
            expected: 2,
            got: 1
        })
    );

    // Type EXT_XOR (3) refusé par V1/V2 même sous leur propre version.
    let mut t3 = v1_msg.to_vec();
    t3[3] = 3;
    assert_eq!(
        PacketV1::parse_slice(&with_crc(t3, 56)),
        Err(WireError::PacketType(3))
    );
}
