#!/usr/bin/env python3
"""Complément de la rustine de DIAGNOSTIC : ajoute à chaque ligne du vidage les positions capteur
(homographie du front) des centres des quatre marqueurs et du centre de l'écran."""
import sys, pathlib
g = pathlib.Path(sys.argv[1]) / 'crates/fast/src/ff1/front.rs'
t = g.read_text()
a = 'pur_ok_g,pur_ok_d,resolues,propres,desaccords,fraction_propres,bandeau_h,bandeau_b").ok();'
assert t.count(a) == 1
t = t.replace(a, 'pur_ok_g,pur_ok_d,resolues,propres,desaccords,fraction_propres,bandeau_h,bandeau_b,u0,v0,u1,v1,u2,v2,u3,v3,uc,vc").ok();')
b = '''                u8::from(hpos[0].is_some()), u8::from(hpos[1].is_some())).ok();'''
assert t.count(b) == 1
t = t.replace(b, '''                u8::from(hpos[0].is_some()), u8::from(hpos[1].is_some())).ok();
            {
                let (lw, lh) = (f64::from(layout.width), f64::from(layout.height));
                let m5 = 5.0 * f64::from(layout.module);
                let pts = [(m5, m5), (lw - m5, m5), (lw - m5, lh - m5), (m5, lh - m5), (lw / 2.0, lh / 2.0)];
                let mut line = String::new();
                for (x, y) in pts {
                    let (u, v) = fg.map(x, y).unwrap_or((f64::NAN, f64::NAN));
                    line.push_str(&format!(",{u:.3},{v:.3}"));
                }
                // La ligne précédente se termine par un saut : on le remplace.
                let _ = &line;
                DIAG_TAIL.with(|c| *c.borrow_mut() = line);
            }''')
t = t.replace('''            let mut g = f.lock().unwrap_or_else(|e| e.into_inner());
            writeln!(g, "{},{:.5},''', '''            let mut g = f.lock().unwrap_or_else(|e| e.into_inner());
            write!(g, "{},{:.5},''')
# remplace writeln par write pour la ligne principale, puis écrit la fin
t = t.replace('''                u8::from(hpos[0].is_some()), u8::from(hpos[1].is_some())).ok();
            {''', '''                u8::from(hpos[0].is_some()), u8::from(hpos[1].is_some())).ok();
            #[allow(clippy::items_after_statements)]
            {''')
t = t.replace('''                DIAG_TAIL.with(|c| *c.borrow_mut() = line);
            }''', '''                writeln!(g, "{line}").ok();
            }''')
t = t.replace('''                // La ligne précédente se termine par un saut : on le remplace.
                let _ = &line;
''', '')
g.write_text(t)
print('complément appliqué')
