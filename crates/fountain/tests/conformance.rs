//! Vérifications de conformité RFC 6330 accessibles hors ligne.
//!
//! La crate `raptorq` 2.0.2 ne livre aucun vecteur de référence public (ni interop avec une
//! autre implémentation) dans ses sources ; on vérifie ici ce qui peut l'être sans oracle
//! externe : table K' (RFC 6330 table 2), caractère systématique, mapping ESI -> ISI cohérent
//! entre encodeur et décodeur (chemins de code distincts), linéarité, et identité avec les
//! points d'entrée haut niveau de `raptorq` construits sur le même OTI explicite.

mod common;

use common::{record, Rng};
use raptorq::{Decoder, Encoder, EncodingPacket, SourceBlockEncoder};
use vq_fountain::{esi, BlockDecoder, BlockEncoder, BlockParams, MAX_ESI, SYMBOL_SIZE};

#[test]
fn extended_k_follows_rfc_table_2() {
    // Premières lignes de RFC 6330 table 2 (K' = 10, 12, 18, 20, 26) et ligne K'max = 56403 ;
    // 1032 encadre les records du protocole (K = 1024..1028).
    for (k, kp) in [
        (1, 10),
        (10, 10),
        (11, 12),
        (12, 12),
        (13, 18),
        (19, 20),
        (21, 26),
        (1024, 1032),
        (1026, 1032),
        (1028, 1032),
        (56_403, 56_403),
    ] {
        let p = BlockParams::new(u64::from(k) * 256).unwrap();
        assert_eq!((p.k(), p.k_prime()), (k, kp), "K={k}");
    }
}

#[test]
fn identical_to_raptorq_high_level_encoder() {
    // `raptorq::Encoder` découpe l'objet à partir du même OTI explicite (calculate_block_offsets)
    // et produit les paquets source puis réparation : ils doivent coïncider avec notre accès
    // par ESI, octet pour octet.
    for f in [1000usize, 10_240, 262_144 + 32 * 16] {
        let rec = record(f, 31);
        let ours = BlockEncoder::new(&rec).unwrap();
        let k = ours.k();
        let theirs = Encoder::new(&rec, ours.params().oti());
        assert_eq!(theirs.get_block_encoders().len(), 1, "Z=1");
        let packets = theirs.get_encoded_packets(40);
        assert_eq!(packets.len(), k as usize + 40);
        for p in &packets {
            let e = esi::from_payload_id(p.payload_id()).unwrap();
            assert_eq!(&ours.symbol(e)[..], p.data(), "F={f} ESI={e}");
        }
        // Chemin sans plan explicite (cache interne de raptorq) : mêmes symboles hauts.
        let mut padded = rec.clone();
        padded.resize(ours.params().padded_len(), 0);
        let sbe = SourceBlockEncoder::new(0, &ours.params().oti(), &padded);
        let high = MAX_ESI - k - 3;
        for p in sbe.repair_packets(high - k, 4) {
            let e = esi::from_payload_id(p.payload_id()).unwrap();
            assert_eq!(&ours.symbol(e)[..], p.data(), "F={f} ESI={e}");
        }
    }
}

#[test]
fn raptorq_high_level_decoder_accepts_our_symbols() {
    // Interop dans les deux sens au niveau du FEC Payload ID sérialisé (RFC 6330 §3.2).
    let f = 262_144 + 32 * 16;
    let rec = record(f, 32);
    let ours = BlockEncoder::new(&rec).unwrap();
    let k = ours.k();
    let mut dec = Decoder::new(ours.params().oti());
    let mut result = None;
    for e in (k / 2..k).chain(0x00f0_0000..0x00f0_0000 + k) {
        let id = esi::to_payload_id(e).unwrap();
        let mut wire = id.serialize().to_vec();
        wire.extend_from_slice(&ours.symbol(e));
        result = dec.decode(EncodingPacket::deserialize(&wire));
        if result.is_some() {
            break;
        }
    }
    assert_eq!(result.unwrap(), rec);
}

#[test]
fn repair_only_decode_validates_esi_to_isi_mapping() {
    // Le décodeur construit ses équations à partir des ISI (ESI + K' - K) par un chemin
    // distinct de l'encodeur. Si l'encodeur utilisait l'ISI brut = ESI, le décodage par
    // réparations seules donnerait un résultat faux ou échouerait.
    for f in [1000usize, 10_240, 262_144] {
        let rec = record(f, 33);
        let enc = BlockEncoder::new(&rec).unwrap();
        let k = enc.k();
        let mut dec = BlockDecoder::new(f as u64).unwrap();
        let mut out = None;
        for e in k..k + k + 8 {
            dec.push(e, &enc.symbol(e));
            out = dec.try_decode();
            if out.is_some() {
                break;
            }
        }
        assert_eq!(out.unwrap(), rec, "F={f}");
    }
}

#[test]
fn code_is_linear_over_xor() {
    // RaptorQ est linéaire sur GF(256) : enc(A xor B) = enc(A) xor enc(B) pour tout ESI.
    // Un plan d'encodage appliqué de travers (ou une dépendance aux données) casserait cela.
    let f = 10_240;
    let a = record(f, 34);
    let b = record(f, 35);
    let x: Vec<u8> = a.iter().zip(&b).map(|(p, q)| p ^ q).collect();
    let (ea, eb, ex) = (
        BlockEncoder::new(&a).unwrap(),
        BlockEncoder::new(&b).unwrap(),
        BlockEncoder::new(&x).unwrap(),
    );
    let mut rng = Rng::new(36);
    for _ in 0..500 {
        let e = rng.below(u64::from(MAX_ESI) + 1) as u32;
        let (sa, sb, sx) = (ea.symbol(e), eb.symbol(e), ex.symbol(e));
        for i in 0..SYMBOL_SIZE {
            assert_eq!(sa[i] ^ sb[i], sx[i], "ESI={e}");
        }
    }
    let zero = BlockEncoder::new(&vec![0u8; f]).unwrap();
    for e in [0, 39, 40, 41, 1_000_000, MAX_ESI] {
        assert_eq!(zero.symbol(e), [0u8; SYMBOL_SIZE]);
    }
}
