//! Vecteurs FIGÉS du décodeur entier (`tests/vectors/int_decoder_vectors.txt`) : toute
//! modification du résultat du décodeur entier (décisions, itérations, a posteriori) sur
//! n'importe quelle plateforme fait échouer ce test. Format : `src/selftest.rs`.
//!
//! Régénération (seulement après un changement VOULU du décodeur, à justifier) :
//! `cargo test -p vq-softfec --test int_vectors -- --ignored regenerate`.

const FROZEN: &str = include_str!("vectors/int_decoder_vectors.txt");

#[test]
fn frozen_int_decoder_vectors_match() {
    match vq_softfec::selftest::check_int_vectors(FROZEN) {
        // 39 cas des codes standard + 9 des codes FF1 0 à 2 (lot L3, ajoutés à la fin) + 12 des
        // codes FF1 3 à 6 (lot « hauts rendements », ajoutés à la fin ; 3 décidé depuis le
        // 2026-12-03, sans changement des lignes).
        Ok(k) => assert_eq!(k, 60),
        Err(e) => panic!("décodeur entier différent des vecteurs figés :\n{e}"),
    }
}

#[test]
#[ignore = "réécrit les vecteurs figés"]
fn regenerate() {
    let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("vectors")
        .join("int_decoder_vectors.txt");
    std::fs::write(&p, vq_softfec::selftest::generate_int_vectors()).expect("écriture");
}
