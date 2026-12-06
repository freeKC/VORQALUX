//! Décodeur entier : équivalence exacte lot / bloc seul, entrées invalides, accord avec le
//! décodeur flottant sur des entrées faciles.

use vq_softfec::awgn::{biawgn_sigma_limit, zero_word_llr};
use vq_softfec::{
    quantize_llr, quantize_llrs, BatchScratch, FloatMinSum, FloatScratch, IntMinSum, IntScratch,
    LdpcCode, LLR_SCALE,
};

fn blocks(code: &LdpcCode, count: usize, seed: u64) -> Vec<Vec<i8>> {
    let limit = biawgn_sigma_limit(code.rate());
    let mut v = Vec::new();
    (0..count)
        .map(|b| {
            // Bruits variés autour du seuil : des blocs convergent vite, d'autres échouent.
            let f = [0.70, 0.80, 0.86, 0.90, 0.95, 1.05][b % 6];
            zero_word_llr(limit * f, code.n(), seed, b as u64, &mut v);
            v.iter().map(|&x| quantize_llr(x, LLR_SCALE)).collect()
        })
        .collect()
}

fn check_batch<const W: usize>(code: &LdpcCode, data: &[Vec<i8>]) -> (u32, u32) {
    let dec = IntMinSum::default();
    let mut single = IntScratch::for_code(code);
    let mut batch: BatchScratch<W> = BatchScratch::for_code(code);
    let (mut conv, mut fail) = (0, 0);
    for chunk in data.chunks(W) {
        let refs: Vec<&[i8]> = chunk.iter().map(Vec::as_slice).collect();
        let out = dec.decode_batch(code, &refs, &mut batch).unwrap();
        for (j, l) in chunk.iter().enumerate() {
            let o = dec.decode(code, l, &mut single).unwrap();
            assert_eq!(out[j], o, "{} voie {j}", code.name());
            assert_eq!(batch.hard(j), single.hard.as_slice());
            assert!(batch.posterior(j).eq(single.posterior()));
            if o.converged {
                conv += 1;
            } else {
                fail += 1;
            }
        }
    }
    (conv, fail)
}

#[test]
fn batch_lanes_equal_single_decoding() {
    for (n, a, b) in [(2016, 1, 2), (2016, 5, 6), (2016, 1, 4)] {
        let code = LdpcCode::standard(n, a, b).unwrap();
        // 37 blocs : lots complets et un lot partiel, pour W = 16 et W = 8.
        let data = blocks(&code, 37, 0x7E57_0000 ^ n as u64 ^ u64::from(a));
        let (c16, f16) = check_batch::<16>(&code, &data);
        let (c8, f8) = check_batch::<8>(&code, &data);
        assert_eq!((c16, f16), (c8, f8));
        // Le jeu doit contenir des succès ET des échecs pour que le test ait un sens.
        assert!(
            c16 > 0 && f16 > 0,
            "{} : {c16} convergés, {f16} échecs",
            code.name()
        );
    }
}

#[test]
fn inactive_batch_lanes_are_never_reported_converged() {
    // Revue adverse : un lot partiel rendait ses voies inactives `converged = true`. Un appelant
    // qui parcourt les W issues prendrait une voie vide pour un bloc décodé.
    let code = LdpcCode::standard(2016, 1, 2).unwrap();
    let dec = IntMinSum::default();
    let mut b: BatchScratch = BatchScratch::for_code(&code);
    let bad = vec![-127i8; code.n()];
    let good = vec![127i8; code.n()];
    for llrs in [
        vec![],
        vec![&bad[..]],
        vec![&good[..]],
        vec![&good[..], &bad[..]],
    ] {
        let out = dec.decode_batch(&code, &llrs, &mut b).unwrap();
        for (j, o) in out.iter().enumerate().skip(llrs.len()) {
            assert!(!o.converged, "voie inactive {j} déclarée convergée");
            assert_eq!(o.iterations, 0);
        }
        if let Some(o) = out.first().filter(|_| !llrs.is_empty()) {
            assert_eq!(o.converged, llrs[0][0] == 127);
        }
    }
}

#[test]
fn invalid_lengths_are_errors_not_panics() {
    let code = LdpcCode::standard(2016, 1, 2).unwrap();
    let dec = IntMinSum::default();
    let mut s = IntScratch::default();
    assert!(dec.decode(&code, &[0i8; 10], &mut s).is_err());
    assert!(dec.decode(&code, &[], &mut s).is_err());
    let mut b: BatchScratch = BatchScratch::default();
    let good = vec![10i8; 2016];
    let bad = vec![10i8; 2015];
    assert!(dec
        .decode_batch(&code, &[&good[..], &bad[..]], &mut b)
        .is_err());
    let many: Vec<&[i8]> = (0..17).map(|_| &good[..]).collect();
    assert!(dec.decode_batch(&code, &many, &mut b).is_err());
    // Lot vide : rien à décoder, aucune panique.
    assert!(dec.decode_batch(&code, &[], &mut b).is_ok());
    let f = FloatMinSum::default();
    assert!(f
        .decode(&code, &[0.0f32; 3], &mut FloatScratch::default())
        .is_err());
    let mut q = [0i8; 3];
    assert!(!quantize_llrs(&[1.0, 2.0], LLR_SCALE, &mut q));
}

#[test]
fn erased_and_extreme_inputs() {
    let code = LdpcCode::standard(2016, 1, 2).unwrap();
    let dec = IntMinSum::default();
    let mut s = IntScratch::for_code(&code);
    // Tout effacé : jamais « convergé vers le mot nul » (les égalités décident « 1 »).
    let o = dec.decode(&code, &vec![0i8; code.n()], &mut s).unwrap();
    assert!(!(o.converged && s.hard.iter().all(|&h| h == 0)), "{o:?}");
    // Mot nul sûr : déjà un mot de code, 0 itération.
    let o = dec.decode(&code, &vec![127i8; code.n()], &mut s).unwrap();
    assert!(o.converged && o.iterations == 0 && s.hard.iter().all(|&h| h == 0));
    // −128 est lu −127 (aucun débordement), et tout à « 1 » n'est pas un mot de code.
    let o = dec.decode(&code, &vec![-128i8; code.n()], &mut s).unwrap();
    assert!(!o.converged);
    assert!(!code.is_codeword(&vec![1u8; code.n()]));
    // Effacements épars au milieu de bits sûrs : récupérés.
    let l: Vec<i8> = (0..code.n())
        .map(|i| if i % 50 == 0 { 0 } else { 32 })
        .collect();
    let o = dec.decode(&code, &l, &mut s).unwrap();
    assert!(o.converged && o.iterations > 0 && s.hard.iter().all(|&h| h == 0));
}

#[test]
fn quantization_is_symmetric_and_saturating() {
    assert_eq!(quantize_llr(0.0, LLR_SCALE), 0);
    assert_eq!(quantize_llr(1.0, LLR_SCALE), 8);
    assert_eq!(quantize_llr(-1.0, LLR_SCALE), -8);
    assert_eq!(quantize_llr(1e9, LLR_SCALE), 127);
    assert_eq!(quantize_llr(-1e9, LLR_SCALE), -127);
    assert_eq!(quantize_llr(f32::NAN, LLR_SCALE), 0);
    assert_eq!(quantize_llr(f32::INFINITY, LLR_SCALE), 127);
    for i in -2000..2000 {
        let x = i as f32 * 0.0137;
        assert_eq!(quantize_llr(-x, LLR_SCALE), -quantize_llr(x, LLR_SCALE));
    }
}

#[test]
fn int_and_float_agree_on_easy_blocks() {
    // Bruit faible (σ = 0,6 × limite) : les deux décodeurs rendent le mot nul.
    for (n, a, b) in [(2016, 1, 3), (2016, 3, 4), (16128, 2, 3)] {
        let code = LdpcCode::standard(n, a, b).unwrap();
        let sigma = 0.6 * biawgn_sigma_limit(code.rate());
        let mut fs = FloatScratch::for_code(&code);
        let mut is = IntScratch::for_code(&code);
        let mut v = Vec::new();
        for blk in 0..4 {
            zero_word_llr(sigma, code.n(), 99, blk, &mut v);
            let q: Vec<i8> = v.iter().map(|&x| quantize_llr(x, LLR_SCALE)).collect();
            let of = FloatMinSum::default().decode(&code, &v, &mut fs).unwrap();
            let oi = IntMinSum::default().decode(&code, &q, &mut is).unwrap();
            assert!(of.converged && oi.converged);
            assert!(fs.hard.iter().all(|&h| h == 0) && is.hard.iter().all(|&h| h == 0));
        }
    }
}
