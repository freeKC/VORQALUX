#!/usr/bin/env python3
"""D1 (DIAGNOSTIC, transplantation) : copie d'une capture (meta.json, frames.jsonl) avec un luma.raw
dégradé : bruit gaussien blanc ajouté, d'écart type sigma(niveau) interpolé linéairement entre
(niveau 12, s_noir) et (niveau 220, s_blanc), puis flou gaussien facultatif (sigma_flou, pixels de
capture) appliqué AVANT le bruit ; arrondi et écrêtage à [0, 255]. Graine fixe."""
import sys, json, shutil, os, numpy as np
src, dst, s_noir, s_blanc, s_flou = sys.argv[1], sys.argv[2], float(sys.argv[3]), float(sys.argv[4]), float(sys.argv[5])
os.makedirs(dst, exist_ok=True)
for f in ('meta.json', 'frames.jsonl'):
    shutil.copyfile(os.path.join(src, f), os.path.join(dst, f))
m = json.load(open(os.path.join(src, 'meta.json'))); w, h = m['width'], m['height']
raw = np.memmap(os.path.join(src, 'luma.raw'), dtype=np.uint8, mode='r')
n = raw.size // (w * h)
rng = np.random.default_rng(20261207)
def gauss1d(s):
    r = max(1, int(np.ceil(3 * s))); x = np.arange(-r, r + 1); k = np.exp(-x * x / (2 * s * s)); return k / k.sum()
k = gauss1d(s_flou) if s_flou > 0 else None
with open(os.path.join(dst, 'luma.raw'), 'wb') as out:
    for i in range(n):
        a = np.asarray(raw[i*w*h:(i+1)*w*h], dtype=np.float32).reshape(h, w)
        if k is not None:
            r = len(k) // 2
            p = np.pad(a, ((0, 0), (r, r)), mode='edge')
            a = sum(k[j] * p[:, j:j + w] for j in range(len(k)))
            p = np.pad(a, ((r, r), (0, 0)), mode='edge')
            a = sum(k[j] * p[j:j + h, :] for j in range(len(k)))
        sig = s_noir + (s_blanc - s_noir) * np.clip((a - 12.0) / 208.0, 0, 1)
        a = a + rng.standard_normal(a.shape, dtype=np.float32) * sig
        out.write(np.clip(np.rint(a), 0, 255).astype(np.uint8).tobytes())
print(f'{n} images écrites dans {dst} (bruit {s_noir}/{s_blanc}, flou {s_flou})')
