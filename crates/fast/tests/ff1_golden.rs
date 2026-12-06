//! Lot L3, critère (d) : vecteurs dorés FIGÉS du format FF1 (`tests/vectors/ff1_golden_vectors.txt`).
//!
//! Pour trois réglages (1280 × 800 ; M = 8 ou 12 ; c = 2 ou 3 ; codes 0, 1, 2 ; une session de
//! fichier et une mire), le fichier fige : le message du bandeau, l'empreinte CRC32C de l'image
//! rendue (codage LDPC, CRC32C, brouillage, bourrage, π, pilotes, règles, bandeaux, gabarit),
//! l'empreinte de π, des bits de bourrage, trois graines de brouillage, et la CRC32C de chaque
//! charge utile. Le test vérifie le rendu (image → empreinte), puis l'aller-retour image →
//! charges utiles par le récepteur complet (caméra identité) : chaque charge rendue doit avoir
//! l'empreinte figée. Toute modification du format, du codec ou du récepteur qui change un
//! octet est donc détectée. Lot « hauts rendements » : deux réglages ajoutés À LA FIN (codes
//! expérimentaux 4 et 6) ; les lignes des trois premiers réglages sont inchangées.
//!
//! Régénération (seulement après un changement VOULU du format, à justifier) :
//! `cargo test -p vq-fast --test ff1_golden -- --ignored regenerate`.

#[path = "common/ff1sim.rs"]
mod ff1sim;

use std::fmt::Write as _;
use std::sync::Arc;

use ff1sim::{input, payloads};
use vq_fast::ff1::{
    mire_payload, scramble_seed, Ff1CodeSet, Ff1Format, Ff1Geometry, Ff1Header, Ff1Receiver,
    Ff1ReceiverConfig, Ff1Renderer, FLAG_MIRE,
};
use vq_softfec::prng::mix64;

const FROZEN: &str = include_str!("vectors/ff1_golden_vectors.txt");

fn configs() -> Vec<Ff1Header> {
    let f = |module, cell_px, code| Ff1Format {
        width: 1280,
        height: 800,
        module,
        cell_px,
        code,
    };
    vec![
        Ff1Header {
            format: f(8, 2, 0),
            flags: 0,
            counter: 0xFFFF_FFFE,
            tag: *b"\xF1\x0A\x11\x22\x33\x44\x55\x66",
        },
        Ff1Header {
            format: f(12, 3, 1),
            flags: 0,
            counter: 7,
            tag: *b"GOLDEN-1",
        },
        Ff1Header {
            format: f(8, 2, 2),
            flags: FLAG_MIRE,
            counter: 1234,
            tag: [0; 8],
        },
        // Lot « hauts rendements » (réglages ajoutés À LA FIN : les trois premiers sont
        // inchangés) : code 4 (3/4) en 2 px, code 6 (5/6) en 3 px à M = 12.
        Ff1Header {
            format: f(8, 2, 4),
            flags: 0,
            counter: 0x0001_0203,
            tag: *b"HIGHRATE",
        },
        Ff1Header {
            format: f(12, 3, 6),
            flags: 0,
            counter: 0x7FFF_FFFF,
            tag: *b"HR-5/6-3",
        },
    ]
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

/// Charges du réglage `h` (mire : charges publiques).
fn config_payloads(h: &Ff1Header, geo: &Ff1Geometry) -> Vec<Vec<u8>> {
    if h.mire() {
        (0..geo.capacity.blocks)
            .map(|j| mire_payload(&h.tag, h.counter, j as u16, geo.payload_len()))
            .collect()
    } else {
        payloads(geo, h.counter, 0x601D)
    }
}

/// Texte des vecteurs (et image rendue de chaque réglage).
fn generate() -> (String, Vec<Vec<u8>>) {
    let mut s = String::from(
        "# vq-fast : vecteurs dorés FIGÉS du format FF1 (lot L3, ADR 0012), produits par\n\
         # tests/ff1_golden.rs (regenerate). Charges : tests/common/ff1sim.rs::payloads (graine\n\
         # 0x601D) ou mire_payload. Empreintes CRC32C (vq_wire::crc32c) ; perm = mix64 chaîné.\n",
    );
    let mut imgs = Vec::new();
    for h in configs() {
        // Codes expérimentaux 4 et 6 des deux derniers réglages admis explicitement.
        let geo = Arc::new(Ff1Geometry::new_in(h.format, Ff1CodeSet::WithExperimental).unwrap());
        let mut r = Ff1Renderer::new(Arc::clone(&geo), h.flags, h.tag).unwrap();
        let pl = config_payloads(&h, &geo);
        let refs: Vec<&[u8]> = pl.iter().map(Vec::as_slice).collect();
        let img = r.render_state(h.counter, &refs).unwrap().to_vec();
        let f = h.format;
        let perm = geo
            .perm()
            .iter()
            .fold(0u64, |a, &x| mix64(a ^ u64::from(x)));
        let _ = writeln!(
            s,
            "config {} {} {} {} {} {} {} {}",
            f.width,
            f.height,
            f.module,
            f.cell_px,
            f.code,
            h.flags,
            h.counter,
            hex(&h.tag)
        );
        let _ = writeln!(s, "banner {}", hex(&h.to_message()));
        let _ = writeln!(
            s,
            "sizes {} {} {} {}",
            geo.capacity.data_cells,
            geo.capacity.blocks,
            geo.capacity.padding,
            geo.payload_len()
        );
        let _ = writeln!(s, "image {:08x}", vq_wire::crc32c(&img));
        let _ = writeln!(s, "perm {perm:016x}");
        let _ = writeln!(
            s,
            "padding {:08x}",
            vq_wire::crc32c(&geo.padding_bits(&h.tag, h.counter))
        );
        let last = (geo.capacity.blocks - 1) as u16;
        let _ = writeln!(
            s,
            "seeds {:016x} {:016x} {:016x}",
            scramble_seed(&h.tag, h.counter, 0),
            scramble_seed(&h.tag, h.counter, 1),
            scramble_seed(&h.tag, h.counter, last)
        );
        let crcs: Vec<String> = pl
            .iter()
            .map(|p| format!("{:08x}", vq_wire::crc32c(p)))
            .collect();
        let _ = writeln!(s, "payloads {}", crcs.join(" "));
        imgs.push(img);
    }
    (s, imgs)
}

#[test]
fn rendering_and_decoding_match_the_frozen_vectors() {
    let (text, imgs) = generate();
    let frozen: Vec<&str> = FROZEN.lines().filter(|l| !l.starts_with('#')).collect();
    let mine: Vec<&str> = text.lines().filter(|l| !l.starts_with('#')).collect();
    assert_eq!(frozen.len(), mine.len());
    for (a, b) in frozen.iter().zip(&mine) {
        assert_eq!(a, b, "vecteur doré différent");
    }
    // Image → charges utiles : le récepteur complet, sans rien savoir de l'émetteur.
    let payload_lines: Vec<Vec<&str>> = frozen
        .iter()
        .filter_map(|l| l.strip_prefix("payloads "))
        .map(|l| l.split(' ').collect())
        .collect();
    for ((h, img), want) in configs().iter().zip(&imgs).zip(&payload_lines) {
        let mut rx = Ff1Receiver::new(Ff1ReceiverConfig {
            codes: Ff1CodeSet::WithExperimental,
            ..Ff1ReceiverConfig::default()
        });
        let (w, hh) = (usize::from(h.format.width), usize::from(h.format.height));
        let mut states = rx.push_frame(&input(img, w, hh, 0, Some(0))).states;
        states.extend(rx.flush());
        assert_eq!(states.len(), 1);
        let s = &states[0];
        assert_eq!(s.report.counter, h.counter);
        assert_eq!(s.report.decoded, want.len(), "{:?}", s.report);
        for b in &s.blocks {
            assert_eq!(
                format!("{:08x}", vq_wire::crc32c(&b.payload)),
                want[b.index]
            );
        }
        assert_eq!(rx.session().copied().map(|x| x.tag), Some(h.tag));
    }
}

#[test]
#[ignore = "réécrit les vecteurs dorés"]
fn regenerate() {
    let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("vectors")
        .join("ff1_golden_vectors.txt");
    std::fs::write(&p, generate().0).expect("écriture");
}
