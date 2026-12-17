//! Non-régression du seuil (SYNTHÉTIQUE, BI-AWGN) sur un petit nombre de blocs.
//!
//! Points : σ des seuils publiés par le labo pour SON décodeur (CODES.md §4.1, BLER ≈ 1 %).
//! - 0,5 dB plus favorable que ce seuil, le décodeur entier doit faire au plus `easy_max` blocs
//!   faux (2 % des 400 blocs en 2 016 bits, 3 sur 96 en 16 128 bits ; attendu : bien moins) ;
//! - au seuil, sur les MÊMES blocs, le décodeur entier ne doit pas faire plus de `extra_max`
//!   blocs faux de plus que le décodeur flottant de référence (8 sur 400, 4 sur 96).
//!
//! Robustesse et sensibilité RÉELLES de ces marges (balayage `false_alarm_and_sensitivity`,
//! ignoré par défaut, SYNTHÉTIQUE, 300 graines indépendantes des graines officielles, voir
//! ADR 0011) : décodeur correct, 0 échec sur 300 tirages pour chacun des quatre codes (borne à
//! 95 % : 1 %) ; perte simulée de 0,2 dB de l'entier détectée 300 / 300 en 16 128 bits, 240 et
//! 272 / 300 en 2 016 bits ; perte de 0,1 dB détectée 214 et 173 / 300 en 16 128 bits, 1 et
//! 9 / 300 en 2 016 bits. Les anciennes marges (2 % : 1 bloc en 16 128 bits) donnaient 2 fausses
//! alarmes sur 300 pour LDPC(16128,4032). Le test attrape donc un décodeur cassé ou dégradé de
//! l'ordre de 0,2 dB ; les écarts plus fins se mesurent avec `softfec_bench grid`.
//!
//! Le test est déterministe (graines fixes) ; ce sont les changements qui modifient le flux de
//! LLR (générateur, libm, égalités) qui le font retomber sur un autre tirage.
//!
//! Balayage : `cargo test --release -p vq-softfec --test threshold -- --ignored --nocapture`
//! (`SOFTFEC_SWEEP_SEEDS` = nombre de graines, 300 par défaut).

use rayon::prelude::*;
use vq_softfec::awgn::{sigma_shift_db, zero_word_llr};
use vq_softfec::prng::mix64;
use vq_softfec::{
    quantize_llr, BatchScratch, FloatMinSum, FloatScratch, IntMinSum, LdpcCode, LLR_SCALE,
};

/// (blocs faux du flottant au bruit `sigma_f`, blocs faux de l'entier au bruit `sigma_i`) sur
/// `blocks` blocs. Mêmes nombres aléatoires pour les deux décodeurs (le bruit du bloc `b` ne
/// dépend que de `(seed, b)`) : `sigma_i ≠ sigma_f` simule une perte de l'entier. `sigma_f`
/// `None` : flottant non évalué.
fn failures(
    code: &LdpcCode,
    sigma_f: Option<f64>,
    sigma_i: f64,
    blocks: u64,
    seed: u64,
) -> (u64, u64) {
    let chunks: Vec<u64> = (0..blocks).step_by(16).collect();
    chunks
        .par_iter()
        .map(|&start| {
            let end = (start + 16).min(blocks);
            let mut fs = FloatScratch::for_code(code);
            let mut bs: BatchScratch = BatchScratch::for_code(code);
            let mut v = Vec::new();
            let mut q = Vec::new();
            let mut ff = 0;
            for b in start..end {
                if let Some(sf) = sigma_f {
                    zero_word_llr(sf, code.n(), seed, b, &mut v);
                    let o = FloatMinSum::default().decode(code, &v, &mut fs).unwrap();
                    ff += u64::from(!(o.converged && fs.hard.iter().all(|&h| h == 0)));
                }
                zero_word_llr(sigma_i, code.n(), seed, b, &mut v);
                q.push(
                    v.iter()
                        .map(|&x| quantize_llr(x, LLR_SCALE))
                        .collect::<Vec<i8>>(),
                );
            }
            let refs: Vec<&[i8]> = q.iter().map(Vec::as_slice).collect();
            let out = IntMinSum::default()
                .decode_batch(code, &refs, &mut bs)
                .unwrap();
            let fi = (0..refs.len())
                .filter(|&j| !(out[j].converged && bs.hard(j).iter().all(|&h| h == 0)))
                .count() as u64;
            (ff, fi)
        })
        .reduce(|| (0, 0), |a, b| (a.0 + b.0, a.1 + b.1))
}

/// Configuration d'un contrôle : code, σ du seuil du labo, blocs, marges.
#[derive(Clone, Copy)]
struct Cfg {
    n: usize,
    a: u32,
    b: u32,
    lab_sigma: f64,
    blocks: u64,
    easy_max: u64,
    extra_max: u64,
}

const SHORT: [Cfg; 2] = [
    Cfg {
        n: 2016,
        a: 1,
        b: 2,
        lab_sigma: 0.8282,
        blocks: 400,
        easy_max: 8,
        extra_max: 8,
    },
    Cfg {
        n: 2016,
        a: 5,
        b: 6,
        lab_sigma: 0.5231,
        blocks: 400,
        easy_max: 8,
        extra_max: 8,
    },
];

const LONG: [Cfg; 2] = [
    Cfg {
        n: 16128,
        a: 1,
        b: 4,
        lab_sigma: 1.2715,
        blocks: 96,
        easy_max: 3,
        extra_max: 4,
    },
    Cfg {
        n: 16128,
        a: 2,
        b: 3,
        lab_sigma: 0.7067,
        blocks: 96,
        easy_max: 3,
        extra_max: 4,
    },
];

/// Codes FF1 à charge alignée (ADR 0012 D4, lot L3). Point de référence : seuil du labo du
/// LDPC(16128) de même rendement (1/3 : 1,1099 ; 1/2 : 0,8841) ; pour 4/7, que le labo n'a pas
/// publié, seuil à BLER 1 % du flottant mesuré par `softfec_bench ff1` (0,7979 ; SYNTHÉTIQUE,
/// 2 000 blocs ; `research/reports/FF1_L3_format.md`). Mêmes marges que les codes de 16 128 bits.
const FF1: [Cfg; 3] = [
    Cfg {
        n: 18720,
        a: 1,
        b: 3,
        lab_sigma: 1.1099,
        blocks: 96,
        easy_max: 3,
        extra_max: 4,
    },
    Cfg {
        n: 16576,
        a: 1,
        b: 2,
        lab_sigma: 0.8841,
        blocks: 96,
        easy_max: 3,
        extra_max: 4,
    },
    Cfg {
        n: 18088,
        a: 4,
        b: 7,
        lab_sigma: 0.7979,
        blocks: 96,
        easy_max: 3,
        extra_max: 4,
    },
];

/// Codes FF1 EXPÉRIMENTAUX de rendement élevé (identifiants 3, 4 et 6, lot « hauts
/// rendements »). Point de référence : seuil du labo du LDPC(16128) de même rendement (2/3 :
/// 0,7067 ; 3/4 : 0,6281 ; 5/6 : 0,5507). Mêmes marges. Le 4/5 (identifiant 5) est à part
/// ([`FF1_HR_SELF`]) : sa référence n'est pas celle du labo.
const FF1_HR: [Cfg; 3] = [
    Cfg {
        n: 18576,
        a: 2,
        b: 3,
        lab_sigma: 0.7067,
        blocks: 96,
        easy_max: 3,
        extra_max: 4,
    },
    Cfg {
        n: 16512,
        a: 3,
        b: 4,
        lab_sigma: 0.6281,
        blocks: 96,
        easy_max: 3,
        extra_max: 4,
    },
    Cfg {
        n: 19776,
        a: 5,
        b: 6,
        lab_sigma: 0.5507,
        blocks: 96,
        easy_max: 3,
        extra_max: 4,
    },
];

impl Cfg {
    fn code(&self) -> LdpcCode {
        LdpcCode::standard(self.n, self.a, self.b).unwrap()
    }

    fn official_seed(&self) -> u64 {
        0x7E57_5EED ^ self.n as u64 ^ u64::from(self.a * 10 + self.b)
    }

    /// Comptes des deux points pour une graine et une perte simulée de l'entier (`loss_db`) :
    /// (entier faux au point facile, flottant faux au seuil, entier faux au seuil).
    fn counts(&self, code: &LdpcCode, seed: u64, loss_db: f64) -> (u64, u64, u64) {
        let easy_sigma = sigma_shift_db(self.lab_sigma, 0.5 - loss_db);
        let (_, easy) = failures(code, None, easy_sigma, self.blocks, seed);
        let si = sigma_shift_db(self.lab_sigma, -loss_db);
        let (ff, fi) = failures(code, Some(self.lab_sigma), si, self.blocks, seed ^ 1);
        (easy, ff, fi)
    }

    /// Verdict des deux assertions avec les marges `(easy_max, extra_max)`.
    fn verdict(
        &self,
        code: &LdpcCode,
        (easy, ff, fi): (u64, u64, u64),
        (easy_max, extra_max): (u64, u64),
    ) -> Result<(), String> {
        if easy > easy_max {
            return Err(format!(
                "{} à seuil labo − 0,5 dB : {easy} / {} blocs faux (au plus {easy_max})",
                code.name(),
                self.blocks
            ));
        }
        if fi > ff + extra_max {
            return Err(format!(
                "{} au seuil labo : entier {fi}, flottant {ff} sur {} (écart au plus {extra_max})",
                code.name(),
                self.blocks
            ));
        }
        Ok(())
    }

    fn check_official(&self) {
        let code = self.code();
        let c = self.counts(&code, self.official_seed(), 0.0);
        if let Err(e) = self.verdict(&code, c, (self.easy_max, self.extra_max)) {
            panic!("{e}");
        }
    }
}

#[test]
fn short_codes_hold_their_threshold() {
    for c in SHORT {
        c.check_official();
    }
}

#[test]
fn long_codes_hold_their_threshold() {
    for c in LONG {
        c.check_official();
    }
}

#[test]
fn ff1_aligned_codes_hold_the_threshold_of_their_rate() {
    for c in FF1 {
        c.check_official();
    }
}

#[test]
fn ff1_high_rate_codes_hold_the_threshold_of_their_rate() {
    for c in FF1_HR {
        c.check_official();
    }
}

/// Code FF1 EXPÉRIMENTAL 4/5 (identifiant 5, LDPC(18040, 14432)) : AUTO-RÉFÉRENCÉ. Le labo n'a
/// évalué aucun code 4/5 (16 128 n'est pas divisible par 5) : le point de référence est le
/// seuil à BLER 1 % du décodeur FLOTTANT DU PRODUIT lui-même, mesuré par
/// `softfec_bench ff1 --ids 3,4,5,6` (0,5851 ; SYNTHÉTIQUE, 2 000 blocs ;
/// `research/reports/FF1_hauts_rendements.md`). Ce test contrôle donc l'entier contre le flottant
/// et la non-régression du code, PAS que ce code atteint un seuil attendu du labo : un code 4/5
/// plus faible que prévu ne le ferait pas échouer. Sa construction est, elle, celle du labo
/// (vecteurs `lab_ldpc_ff1_hr_vectors.txt`).
const FF1_HR_SELF: Cfg = Cfg {
    n: 18040,
    a: 4,
    b: 5,
    lab_sigma: 0.5851,
    blocks: 96,
    easy_max: 3,
    extra_max: 4,
};

#[test]
fn ff1_4_5_code_holds_its_own_float_threshold_self_referenced() {
    FF1_HR_SELF.check_official();
}

/// Balayage de graines (SYNTHÉTIQUE) : taux de fausses alarmes du test avec le décodeur correct
/// (perte 0) et taux de détection d'une perte simulée de 0,1 et 0,2 dB, pour les marges
/// actuelles et pour les anciennes (2 % des blocs : `blocks / 50` pour les deux assertions).
/// N'échoue jamais : il MESURE la robustesse des marges et l'imprime.
#[test]
#[ignore = "balayage long (minutes) : cargo test --release ... -- --ignored --nocapture"]
fn false_alarm_and_sensitivity() {
    let seeds: u64 = std::env::var("SOFTFEC_SWEEP_SEEDS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(300);
    println!("sweep,code,loss_db,seeds,echecs_marges_actuelles,echecs_anciennes_marges");
    for c in SHORT.iter().chain(LONG.iter()) {
        let code = c.code();
        let old = (c.blocks / 50, c.blocks / 50);
        for loss in [0.0, 0.1, 0.2] {
            let (mut new_f, mut old_f) = (0, 0);
            for s in 0..seeds {
                let k = c.counts(&code, mix64(0x5EE9_5EE9_0000_0000 ^ s), loss);
                new_f += u32::from(c.verdict(&code, k, (c.easy_max, c.extra_max)).is_err());
                old_f += u32::from(c.verdict(&code, k, old).is_err());
            }
            println!("sweep,\"{}\",{loss},{seeds},{new_f},{old_f}", code.name());
        }
    }
}
