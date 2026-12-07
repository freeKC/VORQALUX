#!/usr/bin/env python3
"""Complément 4 de la rustine de DIAGNOSTIC : VQ_DIAG_RULER_SEARCH=1 recale horizontalement la
lecture de chaque règle, image par image : décalage écran dx dans [−4 ; 4] px au pas de 0,5 qui
maximise la somme des |v(2i) − v(2i+1)| sur une rangée sur quatre ; puis lecture normale à ce
décalage. Sans la variable : comportement inchangé."""
import sys, pathlib
f = pathlib.Path(sys.argv[1]) / 'crates/fast/src/front.rs'
s = f.read_text()
old = '''    let raw: Vec<[Option<[f32; RULER_BITS as usize]>; 2]> = crate::par::map_collect(ys, |&y| {
        let mut out = [None; 2];
        for (side, o) in out.iter_mut().enumerate() {
            let mut vals = [0f32; RULER_STRIPES as usize];
            let mut ok = true;
            for (k, v) in vals.iter_mut().enumerate() {
                let x = layout.ruler_stripe_center(side, k as u32);'''
new = '''    let mut shift = [0f64; 2];
    if std::env::var("VQ_DIAG_RULER_SEARCH").is_ok() {
        for (side, sh) in shift.iter_mut().enumerate() {
            let mut best: (f64, f64) = (f64::NEG_INFINITY, 0.0);
            for j in -8i32..=8 {
                let dxs = f64::from(j) * 0.5;
                let mut tot = 0f64;
                for &y in ys.iter().step_by(4) {
                    let mut vals = [0f32; RULER_STRIPES as usize];
                    for (k, v) in vals.iter_mut().enumerate() {
                        let x = layout.ruler_stripe_center(side, k as u32) + dxs;
                        let mut acc = 0f32;
                        for dx in [-half, 0.0, half] {
                            acc += geo.map(x + dx, y).and_then(|(u, v)| sensor.y(u, v)).unwrap_or(0.0);
                        }
                        *v = acc / 3.0;
                    }
                    for i in 0..RULER_BITS as usize {
                        tot += f64::from((vals[2 * i] - vals[2 * i + 1]).abs());
                    }
                }
                if tot > best.0 + 1e-9 || (tot >= best.0 - 1e-9 && dxs.abs() < best.1.abs()) {
                    if tot > best.0 + 1e-9 { best = (tot, dxs); } else { best.1 = dxs; }
                }
            }
            *sh = best.1;
        }
        diag::SHIFT.with(|c| *c.borrow_mut() = shift);
    }
    let raw: Vec<[Option<[f32; RULER_BITS as usize]>; 2]> = crate::par::map_collect(ys, |&y| {
        let mut out = [None; 2];
        for (side, o) in out.iter_mut().enumerate() {
            let mut vals = [0f32; RULER_STRIPES as usize];
            let mut ok = true;
            for (k, v) in vals.iter_mut().enumerate() {
                let x = layout.ruler_stripe_center(side, k as u32) + shift[side];'''
assert s.count(old) == 1
s = s.replace(old, new)
d = '''    thread_local! {
        pub static LAST: RefCell<RulerDiag> = RefCell::new(RulerDiag::default());
    }'''
assert s.count(d) == 1
s = s.replace(d, d + '''
    thread_local! {
        /// Décalages de lecture des règles retenus (px écran), recherche activée.
        pub static SHIFT: RefCell<[f64; 2]> = const { RefCell::new([0.0; 2]) };
    }''')
f.write_text(s)
g = pathlib.Path(sys.argv[1]) / 'crates/fast/src/ff1/front.rs'
t = g.read_text()
a = 'bandeau_h,bandeau_b,u0,v0,u1,v1,u2,v2,u3,v3,uc,vc").ok();'
assert t.count(a) == 1
t = t.replace(a, 'bandeau_h,bandeau_b,u0,v0,u1,v1,u2,v2,u3,v3,uc,vc,dx_g,dx_d").ok();')
b = '''                    line.push_str(&format!(",{u:.3},{v:.3}"));
                }'''
assert t.count(b) == 1
t = t.replace(b, b + '''
                let sh = crate::front::diag::SHIFT.with(|c| *c.borrow());
                line.push_str(&format!(",{:.1},{:.1}", sh[0], sh[1]));''')
g.write_text(t)
print('complément 4 appliqué')
