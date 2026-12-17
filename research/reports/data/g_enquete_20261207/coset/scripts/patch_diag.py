#!/usr/bin/env python3
"""Applique, dans la COPIE de travail des sources du commit gelé (jamais dans le dépôt), les
ajouts de DIAGNOSTIC de l'enquête « rejeu en coset ». Hors gel : le binaire qui en sort n'est
pas celui du registre et ne sert qu'au diagnostic.

1. vq-softfec (int.rs) : `IntMinSum::trace_pair`, trajectoire complète, SANS arrêt anticipé,
   de deux décodages menés côte à côte (réel et coset), point de contrôle avant la première
   itération puis après chacune.
2. ff1-labreplay (ff1run.rs), deux réglages par variables d'environnement, inactifs par défaut :
   - VQ_TRACE_DIR=<dossier> : pour chaque bloc du code affiché (piste figée), écrit
     <dossier>/blocs_trace.csv (une ligne par bloc) et <dossier>/trajectoires.csv (toutes les
     itérations des blocs dont l'arrêt réel et l'arrêt en coset diffèrent) ;
   - VQ_COSET_CIBLE=emis : le rejeu en coset du code AFFICHÉ décode vers le mot de code émis
     (LLR ramenés par la seule suite de brouillage, succès = décisions égales au mot émis) au
     lieu du mot nul ; les autres codes ne changent pas.
Usage : patch_diag.py <racine des sources copiées>
"""
import sys
from pathlib import Path

root = Path(sys.argv[1])


def sub(path, old, new, count=1):
    p = root / path
    s = p.read_text(encoding="utf-8")
    n = s.count(old)
    if n != count:
        sys.exit(f"{path} : ancre trouvée {n} fois au lieu de {count} : {old[:60]!r}")
    p.write_text(s.replace(old, new), encoding="utf-8")


INT_ADD = r'''
// ---------------------------------------------------------------------------------------------
// DIAGNOSTIC de l'enquête G (rejeu en coset), HORS GEL : jamais appelé par le produit.

/// Point de contrôle d'une trajectoire (t = 0 avant la première itération, puis après chacune).
#[derive(Clone, Copy, Debug, Default)]
pub struct TraceStep {
    /// Contrôles non satisfaits, décisions `L ≤ 0 → 1`, décodage RÉEL (bits de code).
    pub unsat_real: u32,
    /// Contrôles non satisfaits, décisions `L ≤ 0 → 1`, décodage EN COSET (mot nul).
    pub unsat_coset: u32,
    /// Contrôles non satisfaits du coset PRÉDITS depuis le réel par le miroir exact
    /// (`c = 1 : L ≥ 0 → 1 ; c = 0 : L ≤ 0 → 1`).
    pub unsat_coset_pred: u32,
    /// Bits décidés différents du mot émis `c` (réel).
    pub err_real: u32,
    /// Bits décidés différents de 0 (coset).
    pub err_coset: u32,
    /// A posteriori réels nuls là où `c = 1` (égalité lue juste en réel, fausse en coset).
    pub zeros_c1: u32,
    /// A posteriori réels nuls là où `c = 0` (égalité lue fausse des deux côtés).
    pub zeros_c0: u32,
    /// Plus petit `|L|` réel.
    pub min_abs: i16,
    /// Nombre de `|L| ≤ 2` (réel).
    pub small2: u32,
    /// Positions où `L_coset ≠ (c ? −L_réel : L_réel)`.
    pub mirror_mismatch: u32,
}

impl IntMinSum {
    /// DIAGNOSTIC : mène côte à côte le décodage de `real` (LLR des bits de code, mot visé `c`)
    /// et celui de `coset` (mêmes LLR ramenés au mot nul), `iters` itérations SANS arrêt
    /// anticipé (une voie arrêtée est gelée : les points de contrôle avant l'arrêt sont ceux du
    /// décodage normal), et rend `iters + 1` points de contrôle.
    pub fn trace_pair(
        &self,
        code: &LdpcCode,
        real: &[i8],
        coset: &[i8],
        c: &[u8],
        iters: u32,
    ) -> Vec<TraceStep> {
        let alpha = self.alpha(code);
        let mut a = Core::<1>::default();
        let mut b = Core::<1>::default();
        a.prepare(code);
        b.prepare(code);
        for (d, &x) in a.l.iter_mut().zip(real) {
            *d = [i16::from(x.max(-127))];
        }
        for (d, &x) in b.l.iter_mut().zip(coset) {
            *d = [i16::from(x.max(-127))];
        }
        for x in a.r.iter_mut() {
            *x = [0];
        }
        for x in b.r.iter_mut() {
            *x = [0];
        }
        let m = code.m();
        let n = code.n();
        let keep = [-1i16];
        let mut out = Vec::with_capacity(iters as usize + 1);
        let (mut hr, mut hc, mut hp) = (vec![0u8; n], vec![0u8; n], vec![0u8; n]);
        for t in 0..=iters {
            if t > 0 {
                iterate(&mut a.l, &code.row_ptr[..m + 1], &code.cols, &mut a.r, &mut a.q, &keep, alpha);
                iterate(&mut b.l, &code.row_ptr[..m + 1], &code.cols, &mut b.r, &mut b.q, &keep, alpha);
            }
            let mut s = TraceStep {
                min_abs: i16::MAX,
                ..TraceStep::default()
            };
            for i in 0..n {
                let (la, lb) = (a.l[i][0], b.l[i][0]);
                hr[i] = u8::from(la <= 0);
                hc[i] = u8::from(lb <= 0);
                hp[i] = if c[i] == 1 { u8::from(la >= 0) } else { u8::from(la <= 0) };
                s.err_real += u32::from(hr[i] != c[i]);
                s.err_coset += u32::from(hc[i] != 0);
                if la == 0 {
                    if c[i] == 1 {
                        s.zeros_c1 += 1;
                    } else {
                        s.zeros_c0 += 1;
                    }
                }
                s.min_abs = s.min_abs.min(la.abs());
                s.small2 += u32::from(la.abs() <= 2);
                let want = if c[i] == 1 { -la } else { la };
                s.mirror_mismatch += u32::from(lb != want);
            }
            for r in 0..m {
                let cols = &code.cols[code.row_ptr[r] as usize..code.row_ptr[r + 1] as usize];
                let (mut pr, mut pc, mut pp) = (0u8, 0u8, 0u8);
                for &cc in cols {
                    let cc = cc as usize;
                    pr ^= hr[cc];
                    pc ^= hc[cc];
                    pp ^= hp[cc];
                }
                s.unsat_real += u32::from(pr);
                s.unsat_coset += u32::from(pc);
                s.unsat_coset_pred += u32::from(pp);
            }
            out.push(s);
        }
        out
    }
}
'''

sub("crates/softfec/src/int.rs", "\n/// Opérations élément par élément sur `W` voies",
    INT_ADD + "\n/// Opérations élément par élément sur `W` voies")
sub("crates/softfec/src/lib.rs", "pub use int::{BatchScratch, IntMinSum, IntScratch, BATCH};",
    "pub use int::{BatchScratch, IntMinSum, IntScratch, TraceStep, BATCH};")

# --- ff1run.rs -------------------------------------------------------------------------------

FF1_HELPERS = r'''
// ---------------------------------------------------------------------------------------------
// DIAGNOSTIC de l'enquête G (rejeu en coset), HORS GEL.

/// Fichiers de trace (`VQ_TRACE_DIR`), ouverts une fois.
fn trace_sink() -> Option<&'static std::sync::Mutex<(File, File)>> {
    static SINK: std::sync::OnceLock<Option<std::sync::Mutex<(File, File)>>> =
        std::sync::OnceLock::new();
    SINK.get_or_init(|| {
        let dir = std::env::var_os("VQ_TRACE_DIR")?;
        let dir = PathBuf::from(dir);
        std::fs::create_dir_all(&dir).ok()?;
        let mut a = File::create(dir.join("blocs_trace.csv")).ok()?;
        let mut b = File::create(dir.join("trajectoires.csv")).ok()?;
        use std::io::Write as _;
        writeln!(
            a,
            "compteur,code,bloc,n,chaine_issue,chaine_iter,coset_ok,coset_faux,coset_iter,\
             t_reel,t_coset,t_coset_pred,miroir_ecarts,pred_ecarts,zeros_c1_t,zeros_c0_t,\
             min_abs_t,petits2_t,unsat_coset_t,err_coset_t,unsat_coset_min_apres,\
             unsat_coset_fin,err_coset_fin,err_reel_fin,unsat_reel_fin,unsat_reel_min"
        )
        .ok()?;
        writeln!(
            b,
            "compteur,code,bloc,t,unsat_reel,unsat_coset,unsat_coset_pred,err_reel,err_coset,\
             zeros_c1,zeros_c0,min_abs,petits2,miroir_ecarts"
        )
        .ok()?;
        Some(std::sync::Mutex::new((a, b)))
    })
    .as_ref()
}

/// `VQ_COSET_CIBLE=emis` : rejeu en coset du code affiché vers le mot de code émis.
fn coset_cible_emis() -> bool {
    static V: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *V.get_or_init(|| std::env::var("VQ_COSET_CIBLE").is_ok_and(|v| v == "emis"))
}

/// Décodeur entier par lots, succès = décisions égales à la cible (mot émis).
fn decode_int_cible(code: &LdpcCode, blocks: &[&[i8]], cibles: &[Vec<u8>]) -> Vec<BlockOut> {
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
                        let same = s.hard(l) == cibles[j].as_slice();
                        let o = out[l];
                        (o.converged && same, o.converged && !same, o.iterations)
                    })
                    .collect()
            },
        )
        .collect();
    parts.concat()
}

/// Bits du mot de code émis (`c = t ⊕ s`) des blocs du code affiché, et LLR des bits de code
/// (débrouillés comme `BlockCodec`, `−128` lu `−127`).
fn code_bits_and_real(
    x: &Ctx<'_>,
    llr: &[i8],
    n: usize,
    blocks: usize,
) -> (Vec<Vec<u8>>, Vec<Vec<i8>>) {
    let mut cbits = Vec::with_capacity(blocks);
    let mut real = Vec::with_capacity(blocks);
    for j in 0..blocks {
        let seed = scramble_seed(&x.tag, x.counter, j as u16);
        let mut cb = Vec::with_capacity(n);
        let mut rb = Vec::with_capacity(n);
        for b in 0..n {
            let cell = x.perm[j * n + b] as usize;
            let s = vq_softfec::block::scramble_bit(seed, b);
            cb.push(x.truth.bit(cell) ^ s);
            let v = llr[cell].max(-127);
            rb.push(if s == 1 { -v } else { v });
        }
        cbits.push(cb);
        real.push(rb);
    }
    (cbits, real)
}

/// Écrit la trace des blocs du code affiché (piste figée) d'un état.
#[allow(clippy::too_many_arguments)]
fn trace_state(
    sink: &std::sync::Mutex<(File, File)>,
    code: &LdpcCode,
    code_id: u8,
    counter: u32,
    real: &[Vec<i8>],
    coset: &[&[i8]],
    cbits: &[Vec<u8>],
    chain: &[(ChainOut, u32)],
    res: &[BlockOut],
) {
    use std::io::Write as _;
    let dec = vq_softfec::IntMinSum::default();
    let iters = dec.max_iter;
    let lines: Vec<(String, String)> = (0..real.len())
        .into_par_iter()
        .map(|j| {
            let tr = dec.trace_pair(code, &real[j], coset[j], &cbits[j], iters);
            let first = |f: &dyn Fn(&vq_softfec::TraceStep) -> bool| -> i64 {
                tr.iter().position(f).map_or(-1, |p| p as i64)
            };
            let tr_real = first(&|s| s.unsat_real == 0);
            let tr_cos = first(&|s| s.unsat_coset == 0);
            let tr_pred = first(&|s| s.unsat_coset_pred == 0);
            let mm: u64 = tr.iter().map(|s| u64::from(s.mirror_mismatch)).sum();
            let pe = tr.iter().filter(|s| s.unsat_coset != s.unsat_coset_pred).count();
            let at = if tr_real >= 0 { tr[tr_real as usize] } else { vq_softfec::TraceStep::default() };
            let after_min = if tr_real >= 0 {
                tr[tr_real as usize + 1..]
                    .iter()
                    .map(|s| s.unsat_coset)
                    .min()
                    .map_or(-1, i64::from)
            } else {
                -1
            };
            let last = tr[tr.len() - 1];
            let real_min = tr.iter().map(|s| s.unsat_real).min().unwrap_or(0);
            let (co, ci) = chain.get(j).copied().unwrap_or((ChainOut::Erased, 0));
            let r = res.get(j).copied().unwrap_or((false, false, 0));
            let line = format!(
                "{counter},{code_id},{j},{},{:?},{ci},{},{},{},{tr_real},{tr_cos},{tr_pred},{mm},{pe},{},{},{},{},{},{},{after_min},{},{},{},{},{real_min}\n",
                code.n(),
                co,
                u8::from(r.0),
                u8::from(r.1),
                r.2,
                at.zeros_c1,
                at.zeros_c0,
                if tr_real >= 0 { i64::from(at.min_abs) } else { -1 },
                at.small2,
                at.unsat_coset,
                at.err_coset,
                last.unsat_coset,
                last.err_coset,
                last.err_real,
                last.unsat_real,
            );
            let mut traj = String::new();
            if tr_real != tr_cos || (co == ChainOut::Ok) != r.0 {
                for (t, s) in tr.iter().enumerate() {
                    traj.push_str(&format!(
                        "{counter},{code_id},{j},{t},{},{},{},{},{},{},{},{},{},{}\n",
                        s.unsat_real,
                        s.unsat_coset,
                        s.unsat_coset_pred,
                        s.err_real,
                        s.err_coset,
                        s.zeros_c1,
                        s.zeros_c0,
                        s.min_abs,
                        s.small2,
                        s.mirror_mismatch
                    ));
                }
            }
            (line, traj)
        })
        .collect();
    let mut g = sink.lock().expect("trace");
    for (l, t) in lines {
        g.0.write_all(l.as_bytes()).ok();
        if !t.is_empty() {
            g.1.write_all(t.as_bytes()).ok();
        }
    }
}
'''

sub("crates/fast/labreplay/src/ff1run.rs",
    "\n/// Étalonnage d'un état par l'étalonnage `calib`",
    FF1_HELPERS + "\n/// Étalonnage d'un état par l'étalonnage `calib`")

# Rejeu en coset : cible « mot émis » pour le code affiché (VQ_COSET_CIBLE=emis).
sub("crates/fast/labreplay/src/ff1run.rs",
    """        let blocks: Vec<&[i8]> = stream.chunks(cs.n).collect();
        out.res = decode_int(&cs.code, &blocks);""",
    """        let blocks: Vec<&[i8]> = stream.chunks(cs.n).collect();
        let shown = cs.ff1_id == Some(x.displayed) && self.calib_name == FROZEN_CALIB;
        let need_bits = shown && (coset_cible_emis() || trace_sink().is_some());
        let (cbits, real_blocks) = if need_bits {
            code_bits_and_real(x, llr, cs.n, cs.blocks)
        } else {
            (Vec::new(), Vec::new())
        };
        out.res = if shown && coset_cible_emis() {
            // DIAGNOSTIC : décodage vers le mot émis (LLR débrouillés), succès = mot émis.
            let rb: Vec<&[i8]> = real_blocks.iter().map(Vec::as_slice).collect();
            decode_int_cible(&cs.code, &rb, &cbits)
        } else {
            decode_int(&cs.code, &blocks)
        };""")

sub("crates/fast/labreplay/src/ff1run.rs",
    """            acc.states += 1;
            acc.ms += t.elapsed().as_secs_f64() * 1e3;
        }
        out
    }""",
    """            acc.states += 1;
            acc.ms += t.elapsed().as_secs_f64() * 1e3;
        }
        if let (true, Some(sink), Some(id)) = (shown, trace_sink(), cs.ff1_id) {
            trace_state(
                sink, &cs.code, id, x.counter, &real_blocks, &blocks, &cbits, &out.chain, &out.res,
            );
        }
        out
    }""")

print("ajouts de diagnostic appliqués")
