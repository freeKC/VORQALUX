#!/usr/bin/env python3
"""RELECTURE ADVERSE de l'enquête « rejeu en coset » : expérience d'intervention, HORS GEL.

Applique, dans une COPIE des sources du commit gelé (jamais dans le dépôt), un seul changement :
quand la variable d'environnement VQ_EGALITE0=1 est posée, le décodage EN COSET (fonction
`decode_int` de ff1-labreplay, mot NUL visé, LLR signés par les bits affichés, inchangés) lit une
égalité `L = 0` comme « 0 » au lieu de « 1 » (règle `L < 0 → 1`), pour le test d'arrêt ET les
décisions finales. Le décodage réel (`BlockCodec`) et le produit ne changent pas : le drapeau est
local au fil, posé juste autour de l'appel `decode_batch` du coset.

Prédiction tirée de la cause annoncée (miroir exact L' = ±L, seule rupture = décision des
égalités) : avec cette règle, coset réussi ⇔ erreurs réelles ⊆ égalités sur des bits c = 0 ; donc
« produit seulement » = 0 exactement (réel réussi ⇒ coset réussi au plus tard à la même
itération). « Coset seulement » devient possible (égalités sur c = 0, blocs effacés lus mot nul).
Si « produit seulement » reste > 0, la cause annoncée est réfutée.

Usage : patch_egalite0.py <racine des sources copiées>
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


INT = "crates/softfec/src/int.rs"
sub(INT, "pub const BATCH: usize = 16;\n",
    "pub const BATCH: usize = 16;\n\n"
    "thread_local! {\n"
    "    /// RELECTURE (hors gel) : si vrai, une égalité `L = 0` est lue « 0 » (`L < 0 → 1`).\n"
    "    pub static EGALITE0: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };\n"
    "}\n\n"
    "fn egalite0() -> bool {\n"
    "    EGALITE0.with(std::cell::Cell::get)\n"
    "}\n")
sub(INT, "        let mut bad = [0i16; W];\n        let idle",
    "        let mut bad = [0i16; W];\n        let tz = egalite0();\n        let idle")
sub(INT, "bad = lane::or(&bad, &row_parity(&self.l, cols));",
    "bad = lane::or(&bad, &row_parity(&self.l, cols, tz));")
sub(INT, "fn row_parity<const W: usize>(l: &[[i16; W]], cols: &[u32]) -> [i16; W] {",
    "fn row_parity<const W: usize>(l: &[[i16; W]], cols: &[u32], tz: bool) -> [i16; W] {")
sub(INT, "        par = lane::xor(&par, &lane::le0(&l[c as usize]));",
    "        let d = if tz { lane::lt0(&l[c as usize]) } else { lane::le0(&l[c as usize]) };\n"
    "        par = lane::xor(&par, &d);")
sub(INT, "            *h = u8::from(x[0] <= 0);",
    "            *h = u8::from(if egalite0() { x[0] < 0 } else { x[0] <= 0 });")
sub(INT, "        s.hard.resize(W, Vec::new());\n",
    "        s.hard.resize(W, Vec::new());\n        let tz = egalite0();\n")
sub(INT, "                *hb = u8::from(x[j] <= 0);",
    "                *hb = u8::from(if tz { x[j] < 0 } else { x[j] <= 0 });")
sub(INT, "    /// −1 si `a ≤ 0` (décision « 1 »), 0 sinon.\n",
    "    /// RELECTURE : −1 si `a < 0`, 0 sinon.\n"
    "    #[inline(always)]\n"
    "    pub fn lt0<const W: usize>(a: &[i16; W]) -> [i16; W] {\n"
    "        map!(W, |j| -i16::from(a[j] < 0))\n"
    "    }\n"
    "    /// −1 si `a ≤ 0` (décision « 1 »), 0 sinon.\n")

LIB = "crates/softfec/src/lib.rs"
sub(LIB, "pub use int::{BatchScratch, IntMinSum, IntScratch, BATCH};",
    "pub use int::{BatchScratch, IntMinSum, IntScratch, BATCH, EGALITE0};")

MAIN = "crates/fast/labreplay/src/main.rs"
sub(MAIN,
    "                let out = dec.decode_batch(code, ch, s).expect(\"longueurs vérifiées\");\n"
    "                (0..ch.len())",
    "                let tz = std::env::var(\"VQ_EGALITE0\").is_ok_and(|v| v == \"1\");\n"
    "                vq_softfec::EGALITE0.with(|c| c.set(tz));\n"
    "                let out = dec.decode_batch(code, ch, s).expect(\"longueurs vérifiées\");\n"
    "                vq_softfec::EGALITE0.with(|c| c.set(false));\n"
    "                (0..ch.len())")
print("relecture : règle d'égalité du coset commutable (VQ_EGALITE0=1)")
