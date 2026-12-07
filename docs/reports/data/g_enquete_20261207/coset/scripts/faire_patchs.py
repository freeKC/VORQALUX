#!/usr/bin/env python3
"""Fabrique, HORS DÉPÔT (version corrigée après relecture, 2026-12-07), les deux propositions de correction de ff1-run à partir de la copie
gelée de ff1run.rs (commit ec2a81c) : patch/a/ff1run.rs (code de retour distinct) et
patch/ab/ff1run.rs (a + rejeu en coset du code affiché vers le mot émis). Les .patch sont
ensuite produits par `diff -u`. Rien n'est appliqué au dépôt.
Usage : faire_patchs.py <dossier patch>
"""
import sys
from pathlib import Path

base = Path(sys.argv[1])
orig = (base / "orig" / "ff1run.rs").read_text(encoding="utf-8")


def sub(s, old, new):
    n = s.count(old)
    if n != 1:
        sys.exit(f"ancre trouvée {n} fois : {old[:70]!r}")
    return s.replace(old, new)


# --------------------------------------------------------------------------------- patch (a)
a = orig
a = sub(a, """//! Codes de retour : 0 référence cohérente ; 3 RÉFÉRENCE INCOHÉRENTE ; 4 écarts entre le rejeu
//! et le décodage du produit (à expliquer) ; 5 aucun état décodé par le produit ; 6 RÉFÉRENCE
//! PARTIELLEMENT INCOHÉRENTE (tableaux écrits sans les états en cause) ; 1 erreur.""",
"""//! Codes de retour : 0 référence cohérente ; 3 RÉFÉRENCE INCOHÉRENTE ; 4 écarts entre la chaîne
//! rejouée et le décodage du produit (rejeu réel, étalonnage, charges ou décomptes : à expliquer) ;
//! 5 aucun état décodé par le produit ; 6 RÉFÉRENCE PARTIELLEMENT INCOHÉRENTE (tableaux écrits
//! sans les états en cause) ; 7 référence cohérente, rejeu réel, étalonnages, charges et
//! décomptes identiques au produit rejoué ET, avec `--fast-decode`, produit rejoué identique au
//! rapport comparé (`identical` = `compared`), écart du SEUL rejeu en coset du code affiché
//! (blocs listés, par type, dans `verdict.json` → `types[].coset_only_blocks` /
//! `product_only_blocks`) ; 8 comme 7 avec une référence partiellement incohérente ; 1 erreur.
//! Avant le 2026-12-07 (proposition de l'enquête G), les cas 7 et 8 rendaient 4 ; avec
//! `--fast-decode`, un écart au rapport comparé (`agreement.fast_decode_differ` > 0) interdit 7
//! et 8 : le code reste alors 4 (sans écart en coset, le code 0 ou 6 est rendu comme avant et
//! `identical` = `compared` reste contrôlé par le bilan) ; `agreement.states_disagree` garde son
//! sens d'origine (somme des deux sortes d'écarts) et deux champs le décomposent
//! (`states_disagree_chain`, `states_disagree_coset_only`).""")

a = sub(a, """    calib_diff: u64,
    product_wrong_payload: u64,
}""", """    calib_diff: u64,
    product_wrong_payload: u64,
    /// États dont la chaîne rejouée diffère du produit (rejeu réel, étalonnage, charges,
    /// décomptes) : c'est ce qui atteste, ou non, que le rejeu est la chaîne du produit.
    states_disagree_chain: u64,
    /// États dont SEUL le rejeu en coset du code affiché diffère du produit (chaîne identique).
    states_disagree_coset_only: u64,
}""")

a = sub(a, """    /// affiché (`perm[..blocs·n]`, bourrage exclu) : celle de la clause (a) (D1).
    gmi_coded: Gmi,
}""", """    /// affiché (`perm[..blocs·n]`, bourrage exclu) : celle de la clause (a) (D1).
    gmi_coded: Gmi,
    /// Blocs décodés par le rejeu en coset et pas par le produit, et l'inverse (ce type).
    coset_only_blocks: u64,
    product_only_blocks: u64,
    /// États de ce type dont seul le rejeu en coset diffère du produit.
    states_disagree_coset_only: u64,
}""")

a = sub(a, """            let disagree = real_diff > 0
                || !coset_only.is_empty()
                || !prod_only.is_empty()
                || !calib_same
                || pwrong > 0
                || (!dt.chain.is_empty() && !counts_same)
                || coset_und != r.lost_crc;
            a.states_disagree += u64::from(disagree);""",
"""            // Deux sortes d'écarts, comptées à part : la chaîne rejouée (rejeu réel, étalonnage,
            // charges, décomptes), qui atteste que le rejeu est la chaîne du produit, et le seul
            // rejeu en coset du code affiché (enquête G, 2026-12-07 : écart par les égalités
            // `L = 0`, voir `decode_int`).
            let chain_disagree = real_diff > 0
                || !calib_same
                || pwrong > 0
                || (!dt.chain.is_empty() && !counts_same);
            let coset_disagree =
                !coset_only.is_empty() || !prod_only.is_empty() || coset_und != r.lost_crc;
            let disagree = chain_disagree || coset_disagree;
            a.states_disagree += u64::from(disagree);
            a.states_disagree_chain += u64::from(chain_disagree);
            a.states_disagree_coset_only += u64::from(coset_disagree && !chain_disagree);""")

a = sub(a, """            ta.coset_ok += cset.len() as u64;
            ta.real_ok += real_ok as u64;""", """            ta.coset_ok += cset.len() as u64;
            ta.real_ok += real_ok as u64;
            ta.coset_only_blocks += coset_only.len() as u64;
            ta.product_only_blocks += prod_only.len() as u64;
            ta.states_disagree_coset_only += u64::from(coset_disagree && !chain_disagree);""")

a = sub(a, """            "product_decoded": t.product_decoded, "coset_ok": t.coset_ok,
            "gmi_bits": t.gmi.result().gmi,""", """            "product_decoded": t.product_decoded, "coset_ok": t.coset_ok,
            "gmi_bits": t.gmi.result().gmi,
            "coset_only_blocks": t.coset_only_blocks,
            "product_only_blocks": t.product_only_blocks,
            "states_disagree_coset_only": t.states_disagree_coset_only,""")

a = sub(a, """        "agreement": {"states": a.states, "states_disagree": a.states_disagree,""",
"""        "agreement": {"states": a.states, "states_disagree": a.states_disagree,
            "states_disagree_chain": a.states_disagree_chain,
            "states_disagree_coset_only": a.states_disagree_coset_only,
            "fast_decode_differ": fd_gap,""")

# Écart au rapport `--fast-decode` (états en commun dont les décomptes diffèrent) : il interdit
# d'attester la chaîne, donc les codes 7 et 8 (relecture du 2026-12-07 : GA-E3 rejoué sous Linux,
# 1 080 / 1 081, rendait 7).
a = sub(a, """    let mut fd_note = serde_json::Value::Null;""",
"""    let mut fd_note = serde_json::Value::Null;
    // États en commun avec le rapport `--fast-decode` dont les décomptes diffèrent (0 sans
    // l'option) : un écart interdit d'attester la chaîne (codes 7 et 8).
    let mut fd_gap = 0u64;""")
a = sub(a, """        fd_note =
            serde_json::json!({"compared": cmp, "identical": same, "fast_decode_states": fd.len()});""",
"""        fd_note =
            serde_json::json!({"compared": cmp, "identical": same, "fast_decode_states": fd.len()});
        fd_gap = cmp - same;""")

a = sub(a, """    if a.states_disagree > 0 {
        let v = if partial {
            format!("{partial_v}, ÉCARTS ENTRE LE REJEU ET LE PRODUIT (voir produit_rejeu.csv)")
        } else {
            "RÉFÉRENCE COHÉRENTE, ÉCARTS ENTRE LE REJEU ET LE PRODUIT (voir produit_rejeu.csv)"
                .to_string()
        };""", """    if a.states_disagree_chain > 0 || (a.states_disagree_coset_only > 0 && fd_gap > 0) {
        // Écart de la chaîne rejouée, ou écart du seul coset alors que le produit rejoué diffère
        // du rapport comparé (chaîne non attestée) : code 4, comme avant la proposition.
        let what = if a.states_disagree_chain > 0 {
            "ÉCARTS ENTRE LE REJEU ET LE PRODUIT (voir produit_rejeu.csv)".to_string()
        } else {
            format!(
                "ÉCARTS ENTRE LE REJEU ET LE PRODUIT (seul le rejeu en coset diffère du produit \\
                 rejoué, mais le produit rejoué diffère du rapport fast-decode sur {fd_gap} états : \\
                 chaîne non attestée ; voir produit_rejeu.csv)"
            )
        };
        let v = if partial {
            format!("{partial_v}, {what}")
        } else {
            format!("RÉFÉRENCE COHÉRENTE, {what}")
        };""")

a = sub(a, """        return finish(&mut summary, &v, 4, extra);
    }
    if partial {""", """        return finish(&mut summary, &v, 4, extra);
    }
    if a.states_disagree_coset_only > 0 {
        // Rejeu réel, étalonnages, charges et décomptes identiques au produit rejoué (et, avec
        // `--fast-decode`, produit rejoué identique au rapport) ; seul le rejeu en coset du code
        // affiché diffère.
        let what = format!(
            "ÉCART DU SEUL REJEU EN COSET (rejeu réel identique au produit rejoué{} ; voir \\
             produit_rejeu.csv et verdict.json → types)",
            if o.fast_decode.is_some() {
                ", produit rejoué identique au rapport fast-decode"
            } else {
                ""
            }
        );
        return if partial {
            finish(&mut summary, &format!("{partial_v}, {what}"), 8, extra)
        } else {
            finish(&mut summary, &format!("RÉFÉRENCE COHÉRENTE, {what}"), 7, extra)
        };
    }
    if partial {""")

a = sub(a, """         blocs différents rejeu réel / produit {} ; rejeu coset / produit {} ; étalonnages \\
         différents {} ; charges décodées par le produit différentes de celles de l'émetteur {}",""",
"""         blocs différents rejeu réel / produit {} ; rejeu coset / produit {} ; étalonnages \\
         différents {} ; charges décodées par le produit différentes de celles de l'émetteur {} \\
         (états : chaîne différente {}, seul le rejeu en coset différent {})",""")
a = sub(a, """        a.calib_diff,
        a.product_wrong_payload
    )
    .ok();""", """        a.calib_diff,
        a.product_wrong_payload,
        a.states_disagree_chain,
        a.states_disagree_coset_only
    )
    .ok();""")

(base / "a").mkdir(exist_ok=True)
(base / "a" / "ff1run.rs").write_text(a, encoding="utf-8", newline="\n")

# -------------------------------------------------------------------------------- patch (ab)
# Version corrigée après relecture (2026-12-07) : (b) garde, pour le code affiché, le décodage au
# mot nul comme mesure publiée du biais (sans effet sur le code de retour), et les deux flux sont
# produits par des fonctions pures, testées bloc pour bloc contre `decode_blocks`.
b = a
b = sub(b, """//!    bits affichés (mot nul) puis décodeur entier par lots de 16 (`entier_lot16` du mode `run`) ;""",
"""//!    bits affichés (mot nul) puis décodeur entier par lots de 16 (`entier_lot16` du mode `run`) ;
//!    pour le code AFFICHÉ, LLR ramenés par la seule suite de brouillage et succès = mot de code
//!    émis (depuis le 2026-12-07, enquête G : le mot nul lisait faux les égalités `L = 0` que le
//!    décodage réel lit justes, et rendait des écarts au seuil ; les autres codes gardent le mot
//!    nul, voir `coset_stream`) ; le décodage au mot nul du code affiché est gardé à côté, publié
//!    par type (`verdict.json` → `types[].coset_mot_nul_corrects`, `produit_seulement_mot_nul`,
//!    `coset_seulement_mot_nul`), pour mesurer sur chaque prise le biais qui touche encore les
//!    codes non affichés ; il n'entre pas dans le code de retour ;""")

b = sub(b, """    gmi_state: f64,
    /// GMI de l'état (piste figée du code affiché seulement : cumul par type).""",
"""    gmi_state: f64,
    /// Code affiché, étalonnage figé : décodage AU MOT NUL (méthode des codes non affichés),
    /// gardé pour mesurer son biais ; sans effet sur le code de retour. `None` ailleurs.
    res_nul: Option<Vec<BlockOut>>,
    /// GMI de l'état (piste figée du code affiché seulement : cumul par type).""")

b = sub(b, """                chain: Vec::new(),
                gmi_state: f64::NAN,
                gmi: None,
                gmi_coded: None,
            };""", """                chain: Vec::new(),
                gmi_state: f64::NAN,
                res_nul: None,
                gmi: None,
                gmi_coded: None,
            };""")
b = sub(b, """            chain: Vec::new(),
            gmi_state: f64::NAN,
            gmi: None,
            gmi_coded: None,
        };
        if !x.decode {""", """            chain: Vec::new(),
            gmi_state: f64::NAN,
            res_nul: None,
            gmi: None,
            gmi_coded: None,
        };
        if !x.decode {""")

b = sub(b, """        // Coset : LLR signés par les bits affichés, mot nul visé.
        let t = Instant::now();
        let stream: Vec<i8> = x.perm[..used]
            .iter()
            .map(|&c| {
                let v = llr[c as usize];
                if x.truth.bit(c as usize) == 1 {
                    v.saturating_neg()
                } else {
                    v
                }
            })
            .collect();
        let blocks: Vec<&[i8]> = stream.chunks(cs.n).collect();
        out.res = decode_int(&cs.code, &blocks);
        self.decode_ms += t.elapsed().as_secs_f64() * 1e3;""",
"""        // Coset. Code affiché : vers le mot de code émis (fidèle bloc à bloc au décodage réel,
        // égalités comprises). Autres codes : LLR signés par les bits affichés, mot nul visé.
        let t = Instant::now();
        let (stream, target) = coset_stream(cs, x, llr, used);
        let blocks: Vec<&[i8]> = stream.chunks(cs.n).collect();
        out.res = match &target {
            Some(c) => {
                let refs: Vec<&[u8]> = c.chunks(cs.n).collect();
                decode_int_target(&cs.code, &blocks, &refs)
            }
            None => decode_int(&cs.code, &blocks),
        };
        self.decode_ms += t.elapsed().as_secs_f64() * 1e3;
        if target.is_some() && self.calib_name == FROZEN_CALIB {
            // Mesure du biais du mot nul sur le code affiché (hors durée de décodage).
            let zs = zero_word_stream(&x.perm[..used], llr, |c| x.truth.bit(c));
            let zb: Vec<&[i8]> = zs.chunks(cs.n).collect();
            out.res_nul = Some(decode_int(&cs.code, &zb));
        }""")

b = sub(b, """/// Étalonnage d'un état par l'étalonnage `calib`""",
"""/// Flux du rejeu en coset d'un code et, pour le code AFFICHÉ, le mot de code émis visé.
///
/// Le décodeur entier est symétrique sous la translation par un mot de code SAUF sa décision
/// `L ≤ 0 → 1` (`vq_softfec::int`, « aux égalités près ») : ramené au mot nul, un a posteriori
/// nul là où le bit de code vaut 1 est lu faux alors que le décodage réel le lit juste ; le
/// décodage au mot nul peut alors manquer l'arrêt du décodage réel et ne plus converger
/// (enquête G du 2026-12-07 : 14 blocs de `c2:2` sur GC-E3, 1 de `c2:3` sur GA-E3, 9 de `c2:2`
/// sur GC-E2 sans égaliseur, tous « produit seulement »). Pour le code affiché, le mot émis est
/// connu (`c = t ⊕ s`, `s` = suite de brouillage du bloc) : on ramène les LLR par `s` seulement
/// (exactement le débrouillage de `BlockCodec`, `−128` lu `−127`) et le succès est « décisions =
/// `c` ». Pour les autres codes, les bits affichés ne sont pas un mot de ce code : mot nul, qui
/// lit FAUSSES toutes les égalités (estimation légèrement pessimiste au seuil).
fn coset_stream(
    cs: &CodeSpec,
    x: &Ctx<'_>,
    llr: &[i8],
    used: usize,
) -> (Vec<i8>, Option<Vec<u8>>) {
    let bit = |c: usize| x.truth.bit(c);
    if cs.ff1_id == Some(x.displayed) {
        let (stream, target) =
            emitted_word_stream(cs.n, cs.blocks, x.perm, llr, bit, &x.tag, x.counter);
        (stream, Some(target))
    } else {
        (zero_word_stream(&x.perm[..used], llr, bit), None)
    }
}

/// Rejeu au mot nul : LLR des cellules `perm` signés par les bits affichés `bit`.
fn zero_word_stream(perm: &[u32], llr: &[i8], bit: impl Fn(usize) -> u8) -> Vec<i8> {
    perm.iter()
        .map(|&c| {
            let v = llr[c as usize];
            if bit(c as usize) == 1 {
                v.saturating_neg()
            } else {
                v
            }
        })
        .collect()
}

/// Rejeu vers le mot émis (code affiché) : LLR ramenés par la seule suite de brouillage de
/// chaque bloc (`scramble_seed(tag, counter, j)`, celle de la chaîne `BlockCodec`), et mot de
/// code émis `c = t ⊕ s` de chaque bloc, bout à bout.
fn emitted_word_stream(
    n: usize,
    blocks: usize,
    perm: &[u32],
    llr: &[i8],
    bit: impl Fn(usize) -> u8,
    tag: &[u8; 8],
    counter: u32,
) -> (Vec<i8>, Vec<u8>) {
    let mut stream = Vec::with_capacity(blocks * n);
    let mut target = Vec::with_capacity(blocks * n);
    for j in 0..blocks {
        let key = vq_softfec::block::scramble_key(scramble_seed(tag, counter, j as u16));
        for b in 0..n {
            let cell = perm[j * n + b] as usize;
            let s = ((vq_softfec::prng::word(key, (b / 64) as u64) >> (b % 64)) & 1) as u8;
            let v = llr[cell];
            stream.push(if s == 1 { v.saturating_neg() } else { v });
            target.push(bit(cell) ^ s);
        }
    }
    (stream, target)
}

/// Comme `decode_int`, succès = décisions égales au mot visé `target[i]` (et non au mot nul).
fn decode_int_target(code: &LdpcCode, blocks: &[&[i8]], target: &[&[u8]]) -> Vec<BlockOut> {
    let dec = vq_softfec::IntMinSum::default();
    let idx: Vec<usize> = (0..blocks.len()).collect();
    let parts: Vec<Vec<BlockOut>> = idx
        .par_chunks(vq_softfec::BATCH)
        .map_init(
            || vq_softfec::BatchScratch::<{ vq_softfec::BATCH }>::for_code(code),
            |s, ch| {
                let ll: Vec<&[i8]> = ch.iter().map(|&j| blocks[j]).collect();
                let out = dec.decode_batch(code, &ll, s).expect("longueurs vérifiées");
                ch.iter()
                    .enumerate()
                    .map(|(l, &j)| {
                        let same = s.hard(l) == target[j];
                        let o = out[l];
                        (o.converged && same, o.converged && !same, o.iterations)
                    })
                    .collect()
            },
        )
        .collect();
    parts.concat()
}

/// Étalonnage d'un état par l'étalonnage `calib`""")

# Cumul par type du rejeu au mot nul du code affiché (mesure du biais).
b = sub(b, """    /// États de ce type dont seul le rejeu en coset diffère du produit.
    states_disagree_coset_only: u64,
}""", """    /// États de ce type dont seul le rejeu en coset diffère du produit.
    states_disagree_coset_only: u64,
    /// Rejeu au mot nul du code affiché, gardé pour mesurer son biais (sans effet sur le code de
    /// retour) : états, blocs corrects, mots faux, blocs « coset seulement » et « produit
    /// seulement », états en écart.
    nul_states: u64,
    nul_ok: u64,
    nul_wrong: u64,
    nul_coset_only: u64,
    nul_product_only: u64,
    nul_states_disagree: u64,
}""")

b = sub(b, """            ta.states_disagree_coset_only += u64::from(coset_disagree && !chain_disagree);
            if let Some(g) = &dt.gmi {""", """            ta.states_disagree_coset_only += u64::from(coset_disagree && !chain_disagree);
            if let Some(rn) = &dt.res_nul {
                let nset: BTreeSet<usize> = rn
                    .iter()
                    .enumerate()
                    .filter(|(_, r)| r.0)
                    .map(|(j, _)| j)
                    .collect();
                let (zc, zp) = (
                    nset.difference(&pset).count() as u64,
                    pset.difference(&nset).count() as u64,
                );
                ta.nul_states += 1;
                ta.nul_ok += nset.len() as u64;
                ta.nul_wrong += rn.iter().filter(|r| r.1).count() as u64;
                ta.nul_coset_only += zc;
                ta.nul_product_only += zp;
                ta.nul_states_disagree += u64::from(zc + zp > 0);
            }
            if let Some(g) = &dt.gmi {""")

b = sub(b, """            "coset_only_blocks": t.coset_only_blocks,
            "product_only_blocks": t.product_only_blocks,
            "states_disagree_coset_only": t.states_disagree_coset_only,""",
"""            "coset_only_blocks": t.coset_only_blocks,
            "product_only_blocks": t.product_only_blocks,
            "states_disagree_coset_only": t.states_disagree_coset_only,
            "coset_mot_nul_corrects": (t.nul_states > 0).then_some(t.nul_ok),
            "coset_mot_nul_mots_faux": (t.nul_states > 0).then_some(t.nul_wrong),
            "produit_seulement_mot_nul": (t.nul_states > 0).then_some(t.nul_product_only),
            "coset_seulement_mot_nul": (t.nul_states > 0).then_some(t.nul_coset_only),
            "etats_ecart_mot_nul": (t.nul_states > 0).then_some(t.nul_states_disagree),""")

b = sub(b, """    write(&o.out, "types_rejeu.csv", &tcsv)?;""",
"""    // Rejeu au mot nul du code affiché : mesure du biais (sans effet sur le code de retour).
    for t in diag.types.iter().filter(|t| t.nul_states > 0) {
        writeln!(
            summary,
            "  rejeu au mot nul du code affiché (mesure du biais, sans effet sur le code de \\
             retour) : type {} : corrects {} ; mots faux {} ; produit seulement {} ; coset \\
             seulement {} ; états en écart {}",
            t.label,
            t.nul_ok,
            t.nul_wrong,
            t.nul_product_only,
            t.nul_coset_only,
            t.nul_states_disagree
        )
        .ok();
    }
    write(&o.out, "types_rejeu.csv", &tcsv)?;""")

# Test unitaire : les fonctions RÉELLES du rejeu (flux vers le mot émis, `decode_int_target`)
# contre la chaîne `decode_blocks` du produit, bloc pour bloc, sur des états synthétiques.
b = b.rstrip("\n") + """

#[cfg(test)]
mod coset_tests {
    //! Rejeu en coset du code affiché vers le mot émis (proposition (b) de l'enquête G du
    //! 2026-12-07) : bloc pour bloc, même issue et même nombre d'itérations que la chaîne
    //! `BlockCodec` du produit (`decode_blocks`), égalités `L = 0` comprises ; et le rejeu au mot
    //! nul ne réussit jamais là où la chaîne échoue. Canal ENTIER (aucun flottant).
    use super::*;

    /// LLR entiers des bits émis : `±m` plus la somme de 4 entiers uniformes de `[−k, k]`.
    fn channel(t: &[u8], m: i32, k: i32, rng: &mut SplitMix) -> Vec<i8> {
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

    #[test]
    fn emitted_word_replay_matches_block_codec_block_by_block() {
        let code = LdpcCode::standard(2016, 1, 2).expect("code");
        let codec = BlockCodec::new(code.clone()).expect("codec");
        let (n, p) = (codec.coded_bits(), codec.payload_len());
        let tag = *b"enqueteG";
        let (mut checked, mut real_ok_total, mut nul_lost) = (0u64, 0u64, 0u64);
        for state in 0..8u32 {
            let counter = 337_257_000 + state;
            let blocks = 64usize;
            let mut rng = SplitMix::new(0xC05E_7E57 ^ u64::from(counter));
            let seeds: Vec<u64> =
                (0..blocks).map(|j| scramble_seed(&tag, counter, j as u16)).collect();
            // Cellules permutées (comme `perm`) : le bit affiché de la cellule perm[i] est t[i].
            let total = blocks * n;
            let mut perm: Vec<u32> = (0..total as u32).collect();
            for i in (1..total).rev() {
                perm.swap(i, (rng.next_u64() % (i as u64 + 1)) as usize);
            }
            let mut shown = vec![0u8; total];
            let mut payloads = Vec::new();
            for (j, &seed) in seeds.iter().enumerate() {
                let pl: Vec<u8> = (0..p).map(|_| rng.next_u64() as u8).collect();
                let t = codec.encode(&pl, seed).expect("encodage");
                for (b, &tb) in t.iter().enumerate() {
                    shown[perm[j * n + b] as usize] = tb;
                }
                payloads.push(pl);
            }
            let by_cell = shown;
            let t_seq: Vec<u8> = perm.iter().map(|&c| by_cell[c as usize]).collect();
            let llr_seq = channel(&t_seq, 6, 4, &mut rng);
            let mut llr = vec![0i8; total];
            for (i, &c) in perm.iter().enumerate() {
                llr[c as usize] = llr_seq[i];
            }
            let bit = |c: usize| by_cell[c];
            // Produit : chaîne BlockCodec sur les LLR dans l'ordre de `perm`.
            let (outp, res) = decode_blocks(&codec, &llr_seq, &seeds);
            // Rejeu vers le mot émis : fonctions du rejeu.
            let (stream, target) =
                emitted_word_stream(n, blocks, &perm, &llr, bit, &tag, counter);
            let bl: Vec<&[i8]> = stream.chunks(n).collect();
            let tg: Vec<&[u8]> = target.chunks(n).collect();
            let replay = decode_int_target(&code, &bl, &tg);
            // Rejeu au mot nul (méthode des codes non affichés).
            let zs = zero_word_stream(&perm, &llr, bit);
            let zb: Vec<&[i8]> = zs.chunks(n).collect();
            let nul = decode_int(&code, &zb);
            for j in 0..blocks {
                let (real_ok, real_conv, real_it) = match &res[j] {
                    Ok(d) => (outp[j * p..(j + 1) * p] == payloads[j][..], true, d.iterations),
                    Err(DecodeError::NotConverged { iterations }) => (false, false, *iterations),
                    Err(DecodeError::CrcMismatch { iterations }) => (false, true, *iterations),
                    Err(e) => panic!("bloc {j} : {e:?}"),
                };
                let (ok, wrong, it) = replay[j];
                assert_eq!(ok, real_ok, "état {state} bloc {j} : issue");
                assert_eq!(ok || wrong, real_conv, "état {state} bloc {j} : convergence");
                assert_eq!(it, real_it, "état {state} bloc {j} : itérations");
                assert!(!nul[j].0 || real_ok, "état {state} bloc {j} : mot nul seul réussi");
                checked += 1;
                real_ok_total += u64::from(real_ok);
                nul_lost += u64::from(real_ok && !nul[j].0);
            }
        }
        eprintln!(
            "blocs {checked} ; chaîne réussie {real_ok_total} ; perdus au seul mot nul {nul_lost}"
        );
        // Le canal doit être au seuil : ni tout réussi, ni tout perdu.
        assert!(real_ok_total > 0 && real_ok_total < checked, "canal hors du seuil");
    }
}
"""

(base / "ab").mkdir(exist_ok=True)
(base / "ab" / "ff1run.rs").write_text(b, encoding="utf-8", newline="\n")
print("a/ff1run.rs et ab/ff1run.rs écrits")
