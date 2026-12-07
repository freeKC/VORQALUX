#!/usr/bin/env python3
"""D2 (DIAGNOSTIC, transplantation) : réduit une capture 1280 × 720 de près (GC-E4) d'un facteur 2
en 640 × 360, par moyenne 2 × 2 (« moyenne ») ou par un pixel sur deux (« decimation »), pour
obtenir l'échelle de GC-E5p / GC-E5 (≈ 0,157 px par px écran) à partir des pixels du mode 1280 × 720
filmé de près. Facultatif : flou gaussien (sigma, pixels 1280 × 720) appliqué AVANT la réduction,
pour émuler le flou du capteur doublé par rapport à l'écran à double distance. meta.json et
frames.jsonl réécrits (dimensions, luma_offset)."""
import sys, json, os, numpy as np
src, dst, mode = sys.argv[1], sys.argv[2], sys.argv[3]
sig = float(sys.argv[4]) if len(sys.argv) > 4 else 0.0
if sig > 0:
    r = max(1, int(np.ceil(3 * sig))); xk = np.arange(-r, r + 1); ker = np.exp(-xk * xk / (2 * sig * sig)); ker /= ker.sum()
os.makedirs(dst, exist_ok=True)
m = json.load(open(os.path.join(src, 'meta.json'))); w, h = m['width'], m['height']
m2 = dict(m); m2['width'], m2['height'] = w // 2, h // 2
m2['notes'] = m.get('notes', '') + f',diagnostic=reduction_{mode}_flou{sig}'
json.dump(m2, open(os.path.join(dst, 'meta.json'), 'w'))
raw = np.memmap(os.path.join(src, 'luma.raw'), dtype=np.uint8, mode='r')
lines = [json.loads(l) for l in open(os.path.join(src, 'frames.jsonl')) if l.strip()]
with open(os.path.join(dst, 'luma.raw'), 'wb') as out, open(os.path.join(dst, 'frames.jsonl'), 'w') as fj:
    for k, rec in enumerate(lines):
        o = rec['luma_offset']
        a = np.asarray(raw[o:o + w*h]).reshape(h, w)
        if sig > 0:
            f = a.astype(np.float32)
            p = np.pad(f, ((0, 0), (r, r)), mode='edge'); f = sum(ker[j] * p[:, j:j + w] for j in range(len(ker)))
            p = np.pad(f, ((r, r), (0, 0)), mode='edge'); f = sum(ker[j] * p[j:j + h, :] for j in range(len(ker)))
            a = np.clip(np.rint(f), 0, 255).astype(np.uint8)
        if mode == 'moyenne':
            b = a.reshape(h//2, 2, w//2, 2).astype(np.float32).mean(axis=(1, 3))
            b = np.clip(np.rint(b), 0, 255).astype(np.uint8)
        else:
            b = np.ascontiguousarray(a[0::2, 0::2])
        rec = dict(rec); rec['luma_offset'] = k * (w//2) * (h//2)
        out.write(b.tobytes()); fj.write(json.dumps(rec) + '\n')
print(f'{len(lines)} images réduites ({mode}, flou {sig}) dans {dst}')
