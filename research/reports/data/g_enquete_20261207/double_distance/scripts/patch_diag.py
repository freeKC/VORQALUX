#!/usr/bin/env python3
"""Rustine de DIAGNOSTIC (hors gel) sur une COPIE des sources ec2a81c : sans variable d'environnement,
le comportement est inchangé ; VQ_DIAG_AMIN remplace le seuil d'amplitude 8,0 des règles,
VQ_DIAG_PURITY la pureté 0,95 des rangées propres, VQ_DIAG_DUMP écrit une ligne par image analysée
(amplitudes, bruit et puretés des deux règles, rangées propres)."""
import sys, pathlib
root = pathlib.Path(sys.argv[1])
f = root / 'crates/fast/src/front.rs'
s = f.read_text()
assert s.count('(a > 8.0).then_some((rb, a))') == 1
s = s.replace('(a > 8.0).then_some((rb, a))', '(a > diag::amin()).then_some((rb, a))')
anchor = '    ys.iter()\n        .zip(pre.iter().zip(&gains))'
assert s.count(anchor) == 1
s = s.replace(anchor, '''    {
        let mut amps: [Vec<f32>; 2] = [Vec::new(), Vec::new()];
        for r in &raw {
            for side in 0..2 {
                if let Some(d) = r[side] {
                    let rb = RowBits::new(d);
                    let mut st: Vec<f32> = (0..nb)
                        .filter(|&i| rb.stable >> i & 1 == 1)
                        .map(|i| d[i].abs())
                        .collect();
                    if !st.is_empty() {
                        amps[side].push(median_f32(&mut st));
                    }
                }
            }
        }
        let mut rd = diag::RulerDiag { rows: ys.len() as u32, ..Default::default() };
        for side in 0..2 {
            rd.read[side] = pre.iter().filter(|r| r[side].is_some()).count() as u32;
            rd.sampled[side] = amps[side].len() as u32;
            rd.amp_med[side] = if amps[side].is_empty() { f32::NAN } else { median_f32(&mut amps[side]) };
            rd.noise[side] = noise[side];
        }
        diag::LAST.with(|c| *c.borrow_mut() = rd);
    }
''' + anchor)
anchor2 = '/// Tolérance de modèle sur un gain de bit de transition emprunté (voir le labo).'
assert s.count(anchor2) == 1
s = s.replace(anchor2, '''/// DIAGNOSTIC d'enquête (hors gel) : seuils remplaçables par variables d'environnement.
pub mod diag {
    use std::cell::RefCell;
    use std::sync::OnceLock;
    /// Seuil d'amplitude des règles (défaut 8,0).
    pub fn amin() -> f32 {
        static V: OnceLock<f32> = OnceLock::new();
        *V.get_or_init(|| std::env::var("VQ_DIAG_AMIN").ok().and_then(|s| s.parse().ok()).unwrap_or(8.0))
    }
    /// Pureté d'une rangée propre (défaut : celle des options).
    pub fn purity() -> Option<f32> {
        static V: OnceLock<Option<f32>> = OnceLock::new();
        *V.get_or_init(|| std::env::var("VQ_DIAG_PURITY").ok().and_then(|s| s.parse().ok()))
    }
    /// Relevé du dernier appel de `read_rulers` sur ce fil.
    #[derive(Clone, Copy, Default, Debug)]
    pub struct RulerDiag {
        pub rows: u32,
        pub sampled: [u32; 2],
        pub read: [u32; 2],
        pub amp_med: [f32; 2],
        pub noise: [f32; 2],
    }
    thread_local! {
        pub static LAST: RefCell<RulerDiag> = RefCell::new(RulerDiag::default());
    }
}

''' + anchor2)
f.write_text(s)

g = root / 'crates/fast/src/ff1/front.rs'
t = g.read_text()
a = 'let samples = read_rulers(&sensor, &fg, layout, &ys, &mut self.gains);'
assert t.count(a) == 1
t = t.replace(a, a + '\n        let diag_r = crate::front::diag::LAST.with(|c| *c.borrow());')
b = 'let mut st = resolve_row(s, reference, total, self.opts.purity);'
assert t.count(b) == 1
t = t.replace(b, 'let mut st = resolve_row(s, reference, total, crate::front::diag::purity().unwrap_or(self.opts.purity));')
c = '''        let mut counts: BTreeMap<u64, usize> = BTreeMap::new();
        for (p, clean, _) in row_state.iter().flatten() {'''
assert t.count(c) == 1
t = t.replace(c, '''        if let Ok(path) = std::env::var("VQ_DIAG_DUMP") {
            use std::io::Write as _;
            static F: std::sync::OnceLock<Mutex<std::fs::File>> = std::sync::OnceLock::new();
            let f = F.get_or_init(|| {
                let mut f = std::fs::File::create(&path).expect("VQ_DIAG_DUMP");
                writeln!(f, "index,echelle,rangees,lues_g,lues_d,ampl_g,ampl_d,bruit_g,bruit_d,pur_med_g,pur_med_d,pur_ok_g,pur_ok_d,resolues,propres,desaccords,fraction_propres,bandeau_h,bandeau_b").ok();
                Mutex::new(f)
            });
            let thr = crate::front::diag::purity().unwrap_or(self.opts.purity);
            let mut pur: [Vec<f32>; 2] = [Vec::new(), Vec::new()];
            let mut ok = [0u32; 2];
            for s in &samples {
                for side in 0..2 {
                    if let Some((_, p)) = s.side[side] {
                        pur[side].push(p);
                        ok[side] += u32::from(p >= thr);
                    }
                }
            }
            let med = |v: &mut Vec<f32>| -> f32 {
                if v.is_empty() { return f32::NAN; }
                v.sort_by(|a, b| a.total_cmp(b));
                v[v.len() / 2]
            };
            let (m0, m1) = (med(&mut pur[0]), med(&mut pur[1]));
            let resolved = row_state.iter().filter(|r| r.is_some()).count();
            let dis = row_state.iter().filter(|r| matches!(r, Some((_, false, p)) if *p == 0.0)).count();
            let mut g = f.lock().unwrap_or_else(|e| e.into_inner());
            writeln!(g, "{},{:.5},{},{},{},{:.2},{:.2},{:.4},{:.4},{:.4},{:.4},{},{},{},{},{},{:.4},{},{}",
                input.index, fg.scale, diag_r.rows, diag_r.read[0], diag_r.read[1],
                diag_r.amp_med[0], diag_r.amp_med[1], diag_r.noise[0], diag_r.noise[1],
                m0, m1, ok[0], ok[1], resolved, clean_rows, dis, out.clean_row_fraction,
                u8::from(hpos[0].is_some()), u8::from(hpos[1].is_some())).ok();
        }
''' + c)
g.write_text(t)
print('rustine appliquée')
