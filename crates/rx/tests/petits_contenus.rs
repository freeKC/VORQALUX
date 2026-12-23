//! Voie courte des petits contenus (ADR 0022) contre un oracle indépendant.
//!
//! `petits_contenus/vecteurs.json` est écrit par `petits_contenus/oracle.py`, qui réécrit le code
//! RaptorQ depuis le texte de la RFC 6330, sans la crate `raptorq` ni aucun code Rust ; `tools/ci.sh`
//! le recalcule. Ici, l'émetteur et le récepteur réels doivent donner les mêmes symboles, et finir
//! au symbole exact où l'oracle dit que le contenu devient calculable : ni avant, ni après.

mod common;

use std::fs;
use std::path::Path;

use common::{announce, check_decode_counters, Tx};
use serde_json::Value;
use vq_rx::{ChunkState, Limits, Receiver};

fn vecteurs() -> Value {
    let p = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/petits_contenus/vecteurs.json");
    serde_json::from_slice(&fs::read(p).expect("vecteurs")).expect("JSON")
}

/// Contenu de l'oracle : SHA-256(« graine:0 ») ‖ SHA-256(« graine:1 ») ‖ …, tronqué.
fn contenu(graine: &str, taille: usize) -> Vec<u8> {
    let mut out = Vec::new();
    let mut i = 0;
    while out.len() < taille {
        out.extend_from_slice(&vq_content::sha256(format!("{graine}:{i}").as_bytes()));
        i += 1;
    }
    out.truncate(taille);
    out
}

fn u(v: &Value) -> usize {
    v.as_u64().expect("entier") as usize
}

fn emetteur(dir: &Path, v: &Value) -> (Vec<u8>, Tx) {
    let data = contenu(v["graine"].as_str().expect("graine"), u(&v["taille"]));
    let tx = Tx::from_bytes(dir, "petit.bin", &data);
    (data, tx)
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

#[test]
fn symboles_emis_egaux_a_ceux_de_l_oracle() {
    let dir = tempfile::tempdir().expect("tempdir");
    let v = vecteurs();
    let mut vus = 0;
    for c in v["contenus"].as_array().expect("contenus") {
        let (_, mut tx) = emetteur(dir.path(), c);
        assert_eq!(tx.k() as usize, u(&c["k"]));
        let dernier = tx.c() - 1;
        for s in c["symboles"].as_array().expect("symboles") {
            let esi = u(&s[0]) as u32;
            assert_eq!(
                hex(&tx.symbol(dernier, esi)),
                s[1].as_str().expect("hexadécimal"),
                "{} octets, ESI {esi}",
                c["taille"]
            );
            vus += 1;
        }
    }
    assert!(vus >= 20);
}

#[test]
fn reparations_muettes_a_un_symbole() {
    let dir = tempfile::tempdir().expect("tempdir");
    let v = vecteurs();
    let m = &v["muettes_a_un_symbole"];
    let (_, mut tx) = emetteur(dir.path(), m);
    let nulles: Vec<usize> = (u(&m["de"])..=u(&m["a"]))
        .filter(|&esi| tx.symbol(0, esi as u32) == [0; 256])
        .collect();
    let attendues: Vec<usize> = m["esis"].as_array().expect("esis").iter().map(u).collect();
    assert!(!attendues.is_empty());
    assert_eq!(nulles, attendues);
}

#[test]
fn le_recepteur_finit_au_symbole_que_donne_l_oracle() {
    let dir = tempfile::tempdir().expect("tempdir");
    let v = vecteurs();
    let suites = v["suites"].as_array().expect("suites");
    assert!(suites.len() >= 30);
    for (n, s) in suites.iter().enumerate() {
        let (data, mut tx) = emetteur(dir.path(), s);
        let dernier = tx.c() - 1;
        let mut rx =
            Receiver::open(&dir.path().join(format!("rx{n}")), Limits::default()).expect("open");
        announce(&mut rx, &tx);
        let esis = s["esis"].as_array().expect("esis");
        assert_eq!(esis.len(), u(&s["fin"]));
        let qui = format!("suite {n} : {} octets, besoin {}", s["taille"], s["besoin"]);
        for (i, esi) in esis.iter().enumerate() {
            let esi = u(esi) as u32;
            let sym = tx.symbol(dernier, esi);
            rx.ingest_symbol(tx.tag, dernier, esi, &sym);
            rx.run_until_idle().expect("décodage");
            let prouve = rx.chunk_state(dernier) == Some(ChunkState::Verified);
            assert_eq!(prouve, i + 1 == esis.len(), "{qui}, symbole {}", i + 1);
        }
        let c = rx.short_path_counters();
        assert_eq!((c.successes, c.merkle_failures), (1, 0), "{qui} : {c:?}");
        check_decode_counters(&rx);
        if tx.c() == 1 {
            let f = rx.finalize().expect("finalisation");
            assert!(fs::read(&f.path).expect("lecture") == data, "{qui}");
        }
    }
}
