#!/usr/bin/env python3
"""Complément 3 de la rustine de DIAGNOSTIC : composantes de la pureté par rangée (terme de
transition, excès du pire bit stable) et vidage par rangée (VQ_DIAG_ROWS, une image sur
VQ_DIAG_ROWS_EVERY) ; sans variable, comportement inchangé."""
import sys, pathlib
root = pathlib.Path(sys.argv[1])
f = root / 'crates/fast/src/front.rs'
s = f.read_text()
a = '''        (1.0 - transitions - (worst_stable - 1.6 * sc).max(0.0)).clamp(0.0, 1.0)
    }
}'''
assert s.count(a) == 1
s = s.replace(a, '''        (1.0 - transitions - (worst_stable - 1.6 * sc).max(0.0)).clamp(0.0, 1.0)
    }

    /// DIAGNOSTIC : (terme de transition, excès du pire bit stable, bruit sc).
    fn purity_parts(&self, g: &[f32], noise: f32) -> (f32, f32, f32) {
        let nb = RULER_BITS as usize;
        let mut rel: Vec<f32> = (0..nb)
            .filter(|&i| self.stable >> i & 1 == 1)
            .map(|i| self.d[i].abs() / g[i])
            .collect();
        let scale = if rel.is_empty() { 1.0 } else { median_f32(&mut rel).max(0.3) };
        let sc = noise.max(0.0) / 2.0;
        let mut transitions = 0f32;
        let mut worst_stable = 0f32;
        for i in 0..nb {
            let s = (self.d[i] / (g[i] * scale)).clamp(-1.0, 1.0);
            let c = (1.0 - s.abs()) / 2.0;
            if self.stable >> i & 1 == 1 {
                worst_stable = worst_stable.max(c);
            } else {
                transitions += (c - sc).max(0.0);
            }
        }
        (transitions, (worst_stable - 1.6 * sc).max(0.0), sc)
    }
}''')
b = '''                sample.side[side] = Some((rb.code, rb.purity(g, noise[side])));'''
assert s.count(b) == 1
s = s.replace(b, b + '''
                let pp = rb.purity_parts(g, noise[side]);
                diag::ROWS.with(|c| c.borrow_mut().push((y, side as u8, rb.code, pp.0, pp.1, pp.2)));''')
c = '''    ys.iter()
        .zip(pre.iter().zip(&gains))'''
assert s.count(c) == 1
s = s.replace(c, '''    diag::ROWS.with(|c| c.borrow_mut().clear());
''' + c)
d = '''    thread_local! {
        pub static LAST: RefCell<RulerDiag> = RefCell::new(RulerDiag::default());
    }'''
assert s.count(d) == 1
s = s.replace(d, d + '''
    thread_local! {
        /// Par rangée et par côté lu : (y écran, côté, code, transition, excès stable, sc).
        pub static ROWS: RefCell<Vec<(f64, u8, u8, f32, f32, f32)>> = RefCell::new(Vec::new());
    }''')
f.write_text(s)

g = root / 'crates/fast/src/ff1/front.rs'
t = g.read_text()
e = '''        let mut counts: BTreeMap<u64, usize> = BTreeMap::new();
        for (p, clean, _) in row_state.iter().flatten() {'''
assert t.count(e) == 1
t = t.replace(e, '''        if let Ok(path) = std::env::var("VQ_DIAG_ROWS") {
            use std::io::Write as _;
            let every: u64 = std::env::var("VQ_DIAG_ROWS_EVERY").ok().and_then(|s| s.parse().ok()).unwrap_or(25);
            static F2: std::sync::OnceLock<Mutex<std::fs::File>> = std::sync::OnceLock::new();
            let f = F2.get_or_init(|| {
                let mut f = std::fs::File::create(&path).expect("VQ_DIAG_ROWS");
                writeln!(f, "index,y,cote,code,transition,exces_stable,sc").ok();
                Mutex::new(f)
            });
            let rows = crate::front::diag::ROWS.with(|c| c.borrow().clone());
            let mut g = f.lock().unwrap_or_else(|e| e.into_inner());
            // Tous les compteurs de composantes (toutes images) dans le vidage par image n'existent
            // pas : on écrit ici les rangées d'une image sur `every`, et un résumé pour chaque image.
            let (mut nt, mut ns, mut nb, mut n) = ([0u32; 2], [0u32; 2], [0u32; 2], [0u32; 2]);
            for &(_, side, _, tr, se, _) in &rows {
                let k = usize::from(side);
                n[k] += 1;
                let (a, b) = (tr >= 0.025, se >= 0.025);
                nt[k] += u32::from(a && !b);
                ns[k] += u32::from(b && !a);
                nb[k] += u32::from(a && b);
            }
            writeln!(g, "{},-1,9,0,{},{},{}", input.index,
                format!("{}|{}|{}|{}", n[0], nt[0], ns[0], nb[0]),
                format!("{}|{}|{}|{}", n[1], nt[1], ns[1], nb[1]), 0).ok();
            if input.index % every == 0 {
                for (y, side, code, tr, se, sc) in rows {
                    writeln!(g, "{},{y:.1},{side},{code},{tr:.4},{se:.4},{sc:.4}", input.index).ok();
                }
            }
        }
''' + e)
g.write_text(t)
print('complément 3 appliqué')
