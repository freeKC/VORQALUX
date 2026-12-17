#!/usr/bin/env python3
"""Fabrique, HORS DÉPÔT, les deux propositions de correction de ff1-run à partir de la copie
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
//! sans les états en cause) ; 7 référence cohérente, chaîne rejouée identique au produit, écart du
//! SEUL rejeu en coset du code affiché (blocs listés, par type, dans `verdict.json` →
//! `types[].coset_only_blocks` / `product_only_blocks`) ; 8 comme 7 avec une référence
//! partiellement incohérente ; 1 erreur. Avant le 2026-12-07 (proposition de l'enquête G),
//! les cas 7 et 8 rendaient 4 ; `agreement.states_disagree` garde son sens d'origine (somme des
//! deux sortes d'écarts) et deux champs le décomposent (`states_disagree_chain`,
//! `states_disagree_coset_only`).""")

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
            "states_disagree_coset_only": a.states_disagree_coset_only,""")

a = sub(a, """    if a.states_disagree > 0 {
        let v = if partial {""", """    if a.states_disagree_chain > 0 {
        let v = if partial {""")

a = sub(a, """        return finish(&mut summary, &v, 4, extra);
    }
    if partial {""", """        return finish(&mut summary, &v, 4, extra);
    }
    if a.states_disagree_coset_only > 0 {
        // Chaîne rejouée identique au produit ; seul le rejeu en coset du code affiché diffère.
        let what = "ÉCART DU SEUL REJEU EN COSET (chaîne rejouée identique au produit ; voir \\
                    produit_rejeu.csv et verdict.json → types)";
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
b = a
b = sub(b, """//!    bits affichés (mot nul) puis décodeur entier par lots de 16 (`entier_lot16` du mode `run`) ;""",
"""//!    bits affichés (mot nul) puis décodeur entier par lots de 16 (`entier_lot16` du mode `run`) ;
//!    pour le code AFFICHÉ, LLR ramenés par la seule suite de brouillage et succès = mot de code
//!    émis (depuis le 2026-12-07, enquête G : le mot nul lisait faux les égalités `L = 0` que le
//!    décodage réel lit justes, et rendait des écarts au seuil ; les autres codes gardent le mot
//!    nul, voir `coset_stream`) ;""")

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
        out.res = decode_int(&cs.code, &blocks);""",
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
        };""")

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
    if cs.ff1_id == Some(x.displayed) {
        let mut stream = Vec::with_capacity(used);
        let mut target = Vec::with_capacity(used);
        for j in 0..cs.blocks {
            let key = vq_softfec::block::scramble_key(scramble_seed(&x.tag, x.counter, j as u16));
            for b in 0..cs.n {
                let cell = x.perm[j * cs.n + b] as usize;
                let s = ((vq_softfec::prng::word(key, (b / 64) as u64) >> (b % 64)) & 1) as u8;
                let v = llr[cell];
                stream.push(if s == 1 { v.saturating_neg() } else { v });
                target.push(x.truth.bit(cell) ^ s);
            }
        }
        (stream, Some(target))
    } else {
        let stream = x.perm[..used]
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
        (stream, None)
    }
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

(base / "ab").mkdir(exist_ok=True)
(base / "ab" / "ff1run.rs").write_text(b, encoding="utf-8", newline="\n")
print("a/ff1run.rs et ab/ff1run.rs écrits")
