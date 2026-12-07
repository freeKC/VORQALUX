//! Rejeu en coset et égalités `L = 0` (enquête G du 2026-12-07 ; correction appliquée à
//! ff1run.rs le 2026-12-07).
//!
//! Le décodeur entier est exactement symétrique sous la translation par un mot de code (mêmes
//! modules, signes ramenés : `int.rs`, « aux égalités près »), SAUF sa décision `L ≤ 0 → 1` :
//! un a posteriori nul est lu « 1 ». En réel, une égalité là où le bit de code vaut 1 est lue
//! JUSTE ; ramenée au mot nul, la même égalité est lue FAUSSE. Le décodage réel peut donc
//! s'arrêter (syndrome nul, mot émis) à une itération où le décodage au mot nul voit encore un
//! syndrome non nul ; celui-ci continue, et échoue si le réel s'est arrêté à la DERNIÈRE
//! itération permise. L'inverse est impossible, sauf si le décodage réel s'est arrêté plus tôt
//! sur un AUTRE mot de code (refusé par le CRC) : au mot nul, syndrome nul ET décisions toutes à
//! 0 impliquent, à la même itération, le mot émis sans égalité en réel.
//!
//! Ce test fige : (1) « mot nul réussi ⇒ réel réussi », bloc à bloc ; (2) le décodage « vers le
//! mot émis » (LLR ramenés par la seule suite de brouillage, succès = décisions égales au mot
//! émis) a exactement l'issue ET le nombre d'itérations de `BlockCodec` sur chaque bloc ; (3)
//! au moins un bloc où le mot nul échoue alors que le réel réussit (le défaut, que le rejeu au
//! mot émis supprime pour le code affiché), exigé à 8 itérations au plus (16 blocs sur 2 000), seulement affiché à
//! 50 (1 bloc sur 2 000). Canal ENTIER (bruit d'Irwin-Hall sur entiers, aucun flottant) : les
//! LLR, donc les décomptes, sont identiques sur toute plateforme.

use vq_softfec::block::scramble_bit;
use vq_softfec::prng::SplitMix;
use vq_softfec::{BlockCodec, BlockScratch, DecodeError, IntMinSum, IntScratch, LdpcCode};

/// LLR entiers des bits émis `t` : `±m` plus la somme de 4 entiers uniformes de `[−k, k]`.
fn int_channel(t: &[u8], m: i32, k: i32, seed: u64) -> Vec<i8> {
    let mut rng = SplitMix::new(seed);
    let w = (2 * k + 1) as u64;
    t.iter()
        .map(|&b| {
            let mut v = if b == 0 { m } else { -m };
            for _ in 0..4 {
                v += (rng.next_u64() % w) as i32 - k;
            }
            v.clamp(-127, 127) as i8
        })
        .collect()
}

/// Décode `llr` et compare les décisions à `target` : (réussi, itérations).
fn decode_to(
    dec: &IntMinSum,
    code: &LdpcCode,
    llr: &[i8],
    target: &[u8],
    s: &mut IntScratch,
) -> (bool, u32) {
    let o = dec.decode(code, llr, s).expect("longueur");
    (o.converged && s.hard == target, o.iterations)
}

/// `(blocs, réel réussi, mot nul réussi, désaccords mot nul, désaccords mot émis)`.
fn run(code: LdpcCode, m: i32, k: i32, blocks: u64, max_iter: u32) -> (u64, u64, u64, u64, u64) {
    // Même décodeur entier pour la chaîne réelle et pour les deux rejeux.
    let dec = IntMinSum {
        alpha_q8: None,
        max_iter,
    };
    let codec = BlockCodec::with_decoder(code.clone(), dec).expect("codec");
    let n = code.n();
    let p = codec.payload_len();
    let zero = vec![0u8; n];
    let mut bs = BlockScratch::for_codec(&codec);
    let mut is = IntScratch::for_code(&code);
    let (mut ok_real, mut ok_zero, mut dis_zero, mut dis_emit) = (0, 0, 0, 0);
    for b in 0..blocks {
        let mut rng = SplitMix::new(0xC05E_7E57 ^ b);
        let payload: Vec<u8> = (0..p).map(|_| rng.next_u64() as u8).collect();
        let seed = rng.next_u64();
        let t = codec.encode(&payload, seed).expect("encodage");
        let llr = int_channel(&t, m, k, rng.next_u64());
        // Réel : chaîne complète (débrouillage, LDPC, CRC).
        let mut out = vec![0u8; p];
        let real = codec.decode_into(&llr, seed, &mut bs, &mut out);
        let real_ok = real.is_ok() && out == payload;
        let real_it = match real {
            Ok(d) => Some(d.iterations),
            Err(
                DecodeError::NotConverged { iterations } | DecodeError::CrcMismatch { iterations },
            ) => Some(iterations),
            Err(_) => None,
        };
        // Mot nul (méthode des codes non affichés ; celle du code affiché avant le 2026-12-07) :
        // signes ramenés par les bits émis.
        let zw: Vec<i8> = llr
            .iter()
            .zip(&t)
            .map(|(&v, &tb)| if tb == 1 { v.saturating_neg() } else { v })
            .collect();
        let (z_ok, _) = decode_to(&dec, &code, &zw, &zero, &mut is);
        // Mot émis (rejeu du code affiché de ff1-run depuis le 2026-12-07) : signes ramenés par la
        // seule suite de brouillage.
        let s: Vec<u8> = (0..n).map(|i| scramble_bit(seed, i)).collect();
        let c: Vec<u8> = t.iter().zip(&s).map(|(&tb, &sb)| tb ^ sb).collect();
        let ew: Vec<i8> = llr
            .iter()
            .zip(&s)
            .map(|(&v, &sb)| if sb == 1 { v.saturating_neg() } else { v })
            .collect();
        let (e_ok, e_it) = decode_to(&dec, &code, &ew, &c, &mut is);
        assert!(!z_ok || real_ok, "bloc {b} : mot nul réussi, réel en échec");
        if let Some(it) = real_it {
            assert_eq!(it, e_it, "bloc {b} : itérations mot émis / réel");
        }
        ok_real += u64::from(real_ok);
        ok_zero += u64::from(z_ok);
        dis_zero += u64::from(z_ok != real_ok);
        dis_emit += u64::from(e_ok != real_ok);
    }
    (blocks, ok_real, ok_zero, dis_zero, dis_emit)
}

/// Réglages du test (choisis par `explore_ties` sur la machine de calcul le 2026-12-07) :
/// LDPC(2016, 1008), LLR `±6` plus bruit de `[−4, 4]` × 4.
const CODE_TEST: (usize, u32, u32) = (2016, 1, 2);
const M_TEST: i32 = 6;
const K_TEST: i32 = 4;
const BLOCKS_TEST: u64 = 2000;

fn check(max_iter: u32) -> u64 {
    let code = LdpcCode::standard(CODE_TEST.0, CODE_TEST.1, CODE_TEST.2).expect("code");
    let (b, ok_real, ok_zero, dis_zero, dis_emit) =
        run(code, M_TEST, K_TEST, BLOCKS_TEST, max_iter);
    eprintln!(
        "{max_iter} itérations au plus : blocs {b} ; réel {ok_real} ; mot nul {ok_zero} ; \
         désaccords mot nul {dis_zero} ; mot émis {dis_emit}"
    );
    assert_eq!(
        dis_emit, 0,
        "le décodage vers le mot émis doit être celui de BlockCodec"
    );
    dis_zero
}

#[test]
fn emitted_word_replay_equals_block_codec_and_zero_word_can_only_lose() {
    // Réglage du produit (50 itérations) : le défaut est rare (arrêt réel à la 50e itération
    // ET égalité sur un bit de code à 1) ; plafond bas : beaucoup de blocs s'arrêtent au
    // plafond, le défaut devient fréquent. Dans les deux cas le mot émis ne s'écarte jamais.
    // À 50 itérations, en information seulement : avec ces réglages, 1 bloc sur 2 000 (trop rare
    // pour une assertion robuste). Les contrôles bloc pour bloc de `run` valent quand même.
    let _ = check(50);
    assert!(
        check(8) > 0,
        "défaut non reproduit à 8 itérations (réglages du test)"
    );
}

/// Exploration (ignorée par défaut) :
/// `cargo test --release -p vq-softfec --test coset_egalites -- --ignored --nocapture`.
#[test]
#[ignore]
fn explore_ties() {
    for &max_iter in &[50u32, 8] {
        for &(m, k) in &[(2, 1), (6, 4), (7, 5), (8, 6)] {
            let code = LdpcCode::standard(CODE_TEST.0, CODE_TEST.1, CODE_TEST.2).expect("code");
            let r = run(code, m, k, 2000, max_iter);
            eprintln!("LDPC(2016,1/2) {max_iter} itérations, m {m} k {k} : {r:?}");
        }
    }
}
