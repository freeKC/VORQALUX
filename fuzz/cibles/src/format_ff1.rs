//! Format FF1 : bandeau, charge d'un bloc, programme de types, bloc LDPC.

use std::cell::RefCell;

use vq_ff1::header::{decode_bits, message_bits};
use vq_ff1::packet::{build_payload, payload_len, BlockView};
use vq_ff1::program::MAX_PROGRAM_TEXT;
use vq_ff1::universal::{UpHeader, HEADER_VERSION, PROFILE};
use vq_ff1::{Ff1CodeSet, Ff1Header, Ff1Program};
use vq_softfec::block::{BlockCodec, BlockScratch};
use vq_softfec::LdpcCode;

use crate::lecture::{Alea, Lecture};

/// Bandeau FF1 : 256 décisions brutes, puis un message de 20 octets au CRC juste.
///
/// Propriétés : un bandeau accepté a une géométrie valide et bornée et se réécrit à l'identique ;
/// quatre octets faux au plus le rendent inchangé ; un bandeau de labo ne panique pas davantage ; un
/// en-tête du profil universel candidat a les mêmes propriétés, et aucun mot n'est lu par les deux formats.
pub fn cible_bandeau_ff1(data: &[u8]) {
    let mut l = Lecture::new(data);
    let bits: Vec<bool> = data
        .iter()
        .flat_map(|o| (0..8).rev().map(move |b| (o >> b) & 1 == 1))
        .take(256)
        .collect();
    let _ = decode_bits(&bits);
    if let Ok(h) = Ff1Header::decode_bits(&bits) {
        verifie_bandeau(&h);
        assert!(UpHeader::decode_bits(&bits).is_err());
    }
    let mut m = l.tableau::<20>();
    verifie_en_tete_candidat(m);
    if l.oui() {
        // Version et drapeaux admis : le contrôle des réglages est atteint.
        m[0] = 0xF1;
        m[1] &= 0x0F;
    }
    for jeu in [Ff1CodeSet::Decided, Ff1CodeSet::WithExperimental] {
        let Ok(h) = Ff1Header::from_message_in(&m, jeu) else {
            continue;
        };
        if jeu == Ff1CodeSet::Decided {
            verifie_bandeau(&h);
        }
        assert_eq!(h.to_message(), m, "bandeau réécrit autrement");
        let mut mot = message_bits(&m);
        for _ in 0..l.parmi(5) {
            let (o, b) = (l.parmi(32), l.parmi(8));
            mot[8 * o + b] ^= true;
        }
        assert_eq!(Ff1Header::decode_bits_in(&mot, jeu), Ok(h));
    }
}

/// En-tête du profil universel candidat (ADR 0023), tel quel puis avec sa version, son profil et une
/// révision admise : le contrôle des types et des dimensions est atteint.
fn verifie_en_tete_candidat(brut: [u8; 20]) {
    let mut force = brut;
    force[0] = HEADER_VERSION;
    force[1] = PROFILE;
    force[2] = 0x10 | (brut[2] & 3);
    for m in [brut, force] {
        let Ok(h) = UpHeader::from_message(&m) else {
            continue;
        };
        assert_eq!(h.to_message(), m, "en-tête réécrit autrement");
        assert!(h.format().capacity().expect("format accepté").blocks >= 1);
        assert_eq!(UpHeader::decode_bits(&h.bits()), Ok(h));
        assert!(Ff1Header::decode_bits(&h.bits()).is_err());
    }
}

fn verifie_bandeau(h: &Ff1Header) {
    let c = h.format.capacity().expect("format accepté");
    assert!(c.blocks >= 1 && c.data_cells <= vq_ff1::geometry::MAX_DATA_CELLS);
    assert_eq!(c.blocks * c.n + c.padding, c.data_cells);
    let t = h.format.layout().expect("trame");
    let (l, k) = (u32::from(h.format.width), u32::from(h.format.height));
    let rects = t.marker_quiet.iter().chain(&t.header).chain(&t.ramp);
    for r in rects.chain(&t.ruler).chain([&t.data]) {
        assert!(r.x0 < r.x1 && r.y0 < r.y1 && r.x1 <= l && r.y1 <= k);
    }
    assert_eq!(h.mixed(), h.period().is_some());
    assert!(h.same_session_key(h));
}

/// Charge d'un bloc FF1 : le premier octet donne le code, le reste est la charge, complétée par
/// des zéros à la longueur du code (ou laissée telle quelle).
///
/// Propriétés : une charge acceptée hors bourrage se réécrit octet pour octet et ses ESI tiennent
/// en 24 bits.
pub fn cible_bloc_ff1(data: &[u8]) {
    let mut l = Lecture::new(data);
    let choix = l.u8();
    let m = Ff1CodeSet::WithExperimental
        .symbols_per_block(choix % 7)
        .expect("code connu");
    let mut charge = l.reste().to_vec();
    let _ = BlockView::parse(&charge, m);
    let _ = BlockView::parse(&charge, usize::from(choix));
    charge.resize(payload_len(m), 0);
    let Ok(v) = BlockView::parse(&charge, m) else {
        return;
    };
    let symboles: Vec<(u32, [u8; 256])> = v.symbols().map(|(e, s)| (e, *s)).collect();
    assert_eq!(symboles.len(), v.header.data_symbols(m));
    if symboles.is_empty() {
        return;
    }
    for (k, (e, _)) in symboles.iter().enumerate() {
        assert_eq!(*e, v.header.first_esi + k as u32);
        assert!(*e <= vq_ff1::packet::MAX_ESI);
    }
    let corps: Vec<[u8; 256]> = symboles.iter().map(|s| s.1).collect();
    let mut autre = vec![0xAA; charge.len()];
    build_payload(&v.header, v.manifest(), &corps, m, &mut autre).expect("réécriture");
    assert_eq!(autre, charge);
}

/// Texte d'un programme de types (réglage de l'émetteur).
///
/// Propriétés : un programme accepté a une période admise, une table complète, et sa forme
/// canonique se relit à l'identique.
pub fn cible_programme_ff1(data: &[u8]) {
    let texte = String::from_utf8_lossy(data);
    let jeu = Ff1CodeSet::WithExperimental;
    let Ok(p) = Ff1Program::parse(&texte, jeu) else {
        return;
    };
    assert!(texte.len() <= MAX_PROGRAM_TEXT);
    assert!(matches!(p.period(), 16 | 32 | 64));
    let total: u32 = p.entries().iter().map(|e| e.count).sum();
    assert_eq!(total, p.period());
    for (i, e) in p.entries().iter().enumerate() {
        let vus = p.slots().iter().filter(|&&s| usize::from(s) == i).count();
        assert_eq!(vus as u32, e.count, "table T incomplète");
    }
    assert_eq!(p.is_mixed(), p.flags() != 0);
    assert_eq!(Ff1Program::parse(&p.to_string(), jeu), Ok(p.clone()));
    let _ = p.capacities(1280, 800, 8);
}

/// Bloc LDPC : décisions souples quelconques, puis un bloc valide bruité.
///
/// Propriétés : le décodeur s'arrête et ne rend une charge que si son CRC est juste ; un bloc
/// valide dont peu de bits sont faux rend la charge émise.
pub fn cible_bloc_ldpc(data: &[u8]) {
    thread_local! {
        static T: RefCell<[Option<(BlockCodec, BlockScratch)>; 4]> =
            const { RefCell::new([None, None, None, None]) };
    }
    let mut l = Lecture::new(data);
    let id = l.u8() & 3;
    let graine = l.u64();
    T.with(|t| {
        let mut t = t.borrow_mut();
        let (codec, place) = t[usize::from(id)].get_or_insert_with(|| {
            let c = BlockCodec::new(LdpcCode::ff1(id).expect("code")).expect("codec");
            let s = BlockScratch::for_codec(&c);
            (c, s)
        });
        let n = codec.coded_bits();
        if l.oui() {
            // Décisions brutes : l'entrée, répétée jusqu'à la longueur du bloc.
            let brut = l.reste();
            let llr: Vec<i8> = (0..n)
                .map(|i| brut.get(i % brut.len().max(1)).map_or(0, |&o| o as i8))
                .collect();
            let _ = codec.decode(&llr, graine, place);
            let _ = codec.decode(&llr[..n - 1], graine, place);
            return;
        }
        let mut charge = l.octets(64).to_vec();
        charge.resize(codec.payload_len(), 0x5A);
        let bits = codec.encode(&charge, graine).expect("codage");
        let mut llr: Vec<i8> = bits
            .iter()
            .map(|&b| if b == 1 { -40 } else { 40 })
            .collect();
        let droit = codec.decode(&llr, graine, place);
        assert_eq!(droit.as_deref(), Ok(&charge[..]), "aller-retour");
        // Trente-deux signes faux à des places tirées au hasard, sur plus de 16 000 : bien en deçà
        // de ce que le code corrige.
        let mut alea = Alea::new(graine);
        for _ in 0..32 {
            let i = alea.sous(n);
            llr[i] = -llr[i];
        }
        let bruite = codec.decode(&llr, graine, place);
        assert_eq!(bruite.as_deref(), Ok(&charge[..]), "bloc peu bruité perdu");
        // Places et valeurs choisies par l'entrée : le bloc peut être perdu, jamais rendu faux.
        for _ in 0..l.parmi(256) {
            let i = usize::from(l.u16()) % n;
            llr[i] = l.u8() as i8;
        }
        if let Ok(rendue) = codec.decode(&llr, graine, place) {
            assert_eq!(rendue, charge, "charge fausse rendue");
        }
    });
}
