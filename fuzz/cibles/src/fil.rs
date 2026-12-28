//! Formats de fil : code de Reed-Solomon, paquets V1, V2 et E3, manifeste V1.

use vq_wire::e3::{equation_mapping, MAX_CHUNK_COUNT, MAX_K};
use vq_wire::{crc32c, BulkV2, E3Packet, ManifestV1, PacketV1, RsCodec, WireError};

use crate::lecture::Lecture;

/// Positions distinctes de `0..n` lues dans l'entrée, `max` au plus.
fn positions(l: &mut Lecture<'_>, n: usize, max: usize) -> Vec<usize> {
    let mut v = Vec::new();
    for _ in 0..l.parmi(max + 1) {
        let p = l.parmi(n);
        if !v.contains(&p) {
            v.push(p);
        }
    }
    v
}

/// Code de Reed-Solomon de paramètres quelconques.
///
/// Propriétés : un mot altéré dans la capacité (2 × erreurs + effacements ≤ n − k) est rendu à
/// l'identique ; un mot quelconque est refusé sans être modifié, ou devient un mot de code.
pub fn cible_reed_solomon(data: &[u8]) {
    let mut l = Lecture::new(data);
    let (n, k) = (usize::from(l.u8()), usize::from(l.u8()));
    let Ok(codec) = RsCodec::new(n, k) else {
        assert!(k == 0 || k >= n, "paramètres valides refusés : {n}, {k}");
        return;
    };
    let mut message = vec![0u8; k];
    let lus = l.octets(k);
    message[..lus.len()].copy_from_slice(lus);
    let juste = codec.encode(&message);
    assert!(codec.is_codeword(&juste));

    // Dans la capacité du code.
    let parite = codec.parity_len();
    let effaces = positions(&mut l, n, parite);
    let fautes = positions(&mut l, n, (parite - effaces.len()) / 2);
    let mut mot = juste.clone();
    for &p in effaces.iter().chain(&fautes) {
        mot[p] ^= l.u8();
    }
    codec.decode(&mut mot, &effaces).expect("dans la capacité");
    assert_eq!(mot, juste, "mauvaise correction dans la capacité");

    // Mot et effacements quelconques (positions hors du mot comprises).
    let mut brut = juste;
    for o in brut.iter_mut() {
        *o ^= l.u8();
    }
    let avant = brut.clone();
    let ailleurs: Vec<usize> = (0..l.parmi(16)).map(|_| usize::from(l.u16())).collect();
    match codec.decode(&mut brut, &ailleurs) {
        Ok(_) => assert!(codec.is_codeword(&brut)),
        Err(_) => assert_eq!(brut, avant, "mot modifié malgré l'erreur"),
    }
}

/// Paquet V1 : message de 60 octets et mot de 96 octets.
///
/// Propriétés : tout message accepté se réécrit octet pour octet et repasse par le fil ; un mot
/// altéré sur 18 octets au plus rend le paquet d'origine.
pub fn cible_paquet_v1(data: &[u8]) {
    let mut l = Lecture::new(data);
    let _ = PacketV1::parse_slice(data);
    let effacements: Vec<usize> = (0..l.parmi(40)).map(|_| usize::from(l.u8())).collect();
    let _ = PacketV1::from_wire_slice(l.reste(), &effacements);

    // Message dont le CRC est rendu juste : l'analyse des champs est atteinte à chaque fois.
    let mut m = l.tableau::<60>();
    if l.oui() {
        m[..3].copy_from_slice(b"VQ\x01");
        m[21..24].fill(0);
    }
    let crc = crc32c(&m[..56]).to_be_bytes();
    m[56..].copy_from_slice(&crc);
    let Ok(p) = PacketV1::parse_message(&m) else {
        return;
    };
    p.validate().expect("paquet accepté");
    assert_eq!(p.to_message(), m, "message réécrit autrement");
    let mut mot = p.to_wire();
    for &i in &positions(&mut l, 96, 18) {
        mot[i] ^= l.u8();
    }
    let (q, _) = PacketV1::from_wire(&mot, &[]).expect("18 octets faux au plus");
    assert_eq!(p, q);
}

/// Paquet V2 (« bulk ») : message de 288 octets et mot de 384 octets en deux moitiés.
///
/// Propriétés : comme [`cible_paquet_v1`], avec 24 octets faux au plus par moitié.
pub fn cible_paquet_v2(data: &[u8]) {
    let mut l = Lecture::new(data);
    let _ = BulkV2::parse_slice(data);
    let effacements: Vec<usize> = (0..l.parmi(64)).map(|_| usize::from(l.u16())).collect();
    let _ = BulkV2::from_wire_slice(l.reste(), &effacements);

    let mut m = l.tableau::<288>();
    if l.oui() {
        m[..3].copy_from_slice(b"VQ\x02");
        m[19] = 0;
        m[22..24].fill(0);
        m[284..].fill(0);
    }
    let crc = crc32c(&m[..280]).to_be_bytes();
    m[280..284].copy_from_slice(&crc);
    let Ok(p) = BulkV2::parse_message(&m) else {
        return;
    };
    p.validate().expect("paquet accepté");
    assert_eq!(p.to_message(), m, "message réécrit autrement");
    let mut mot = p.to_wire();
    for moitie in 0..2 {
        for &i in &positions(&mut l, 192, 24) {
            mot[moitie * 192 + i] ^= l.u8();
        }
    }
    let (q, _) = BulkV2::from_wire(&mot, &[]).expect("24 octets faux au plus par moitié");
    assert_eq!(p, q);
}

/// Paquet expérimental E3 et tirage de son équation.
///
/// Propriétés : aller-retour octet pour octet ; une équation tirée est triée, sans doublon, de
/// degré 128 au plus et dans les bornes annoncées.
pub fn cible_paquet_e3(data: &[u8]) {
    let mut l = Lecture::new(data);
    let _ = E3Packet::parse_slice(data);
    let mut m = l.tableau::<304>();
    if l.oui() {
        m[..4].copy_from_slice(&[b'V', b'Q', E3Packet::VERSION, E3Packet::TYPE_EXT_XOR]);
    }
    let crc = crc32c(&m[..300]).to_be_bytes();
    m[300..].copy_from_slice(&crc);
    let Ok(p) = E3Packet::parse(&m) else { return };
    assert_eq!(p.to_bytes(), m);
    let (c, k) = (l.u32(), l.u32());
    match equation_mapping(&p.manifest_id, p.equation_id, c, k) {
        Ok(e) => {
            assert!((1..=128).contains(&e.blocks.len()));
            assert!(e.blocks.windows(2).all(|w| w[0] < w[1]));
            assert!(e.blocks.iter().all(|&b| b < c) && e.stripe < k);
        }
        Err(_) => assert!(c == 0 || c > MAX_CHUNK_COUNT || k == 0 || k > MAX_K),
    }
}

/// Manifeste V1 : 256 octets bruts, puis un manifeste dont les champs sont tirés de l'entrée.
///
/// Propriétés : un manifeste accepté se réécrit octet pour octet ; ses grandeurs déduites sont
/// cohérentes entre elles et bornées ; la longueur des chunks fait celle du fichier.
pub fn cible_manifeste(data: &[u8]) {
    if let Ok(m) = ManifestV1::parse_slice(data) {
        verifie_manifeste(&m);
        assert_eq!(&m.to_bytes()[..], data, "manifeste réécrit autrement");
    }
    let mut l = Lecture::new(data);
    // Tailles de tous les ordres de grandeur : 64 bits décalés.
    let taille = l.u64() >> (l.u8() % 64);
    let (sha, racine) = (l.tableau(), l.tableau());
    let nom = String::from_utf8_lossy(l.octets(200)).into_owned();
    match ManifestV1::new(taille, sha, racine, &nom) {
        Ok(m) => {
            verifie_manifeste(&m);
            let octets = m.to_bytes();
            assert_eq!(ManifestV1::parse(&octets).as_ref(), Ok(&m));
            // Un seul octet changé : refusé, ou un autre manifeste valide, jamais le même.
            let mut autre = octets;
            let i = l.parmi(256);
            autre[i] ^= l.u8() | 1;
            if let Ok(n) = ManifestV1::parse(&autre) {
                verifie_manifeste(&n);
                assert_ne!(n, m);
                assert_eq!(n.to_bytes(), autre);
            }
        }
        Err(e) => assert!(
            matches!(
                e,
                WireError::FileTooLarge(_) | WireError::NameTooLong(_) | WireError::NameNul
            ),
            "refus inattendu : {e}"
        ),
    }
}

fn verifie_manifeste(m: &ManifestV1) {
    m.validate().expect("manifeste accepté");
    let c = m.chunk_count;
    assert!(c >= 1 && m.file_size <= ManifestV1::MAX_FILE_SIZE);
    assert!(m.merkle_depth() <= 32);
    assert!((1024..=1028).contains(&m.symbols_per_block()));
    let dernier = u64::from(m.chunk_len(c - 1).expect("dernier chunk"));
    let pleins = u64::from(c - 1) * u64::from(ManifestV1::CHUNK_SIZE);
    assert_eq!(pleins + dernier, m.file_size);
    assert_eq!(m.chunk_len(c), None);
    assert!(m.name.len() <= ManifestV1::MAX_NAME_LEN);
    crate::contenu::verifie_nom(&m.name);
}
