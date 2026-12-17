#!/usr/bin/env python3
"""Relecture (DIAGNOSTIC, transplantation) : copie d'une capture avec un luma.raw filtré par un noyau
gaussien séparable d'écarts types sx (horizontal) et sy (vertical), en pixels de capture ; aucun bruit
ajouté ; arrondi et écrêtage à [0, 255]. Usage : src dst sx sy"""
import sys, json, shutil, os, numpy as np
src, dst, sx, sy = sys.argv[1], sys.argv[2], float(sys.argv[3]), float(sys.argv[4])
os.makedirs(dst, exist_ok=True)
for f in ('meta.json', 'frames.jsonl'):
    shutil.copyfile(os.path.join(src, f), os.path.join(dst, f))
m = json.load(open(os.path.join(src, 'meta.json'))); w, h = m['width'], m['height']
raw = np.memmap(os.path.join(src, 'luma.raw'), dtype=np.uint8, mode='r')
n = raw.size // (w * h)
def g1(s):
    r = max(1, int(np.ceil(3 * s))); x = np.arange(-r, r + 1); k = np.exp(-x * x / (2 * s * s)); return k / k.sum()
kx = g1(sx) if sx > 0 else None
ky = g1(sy) if sy > 0 else None
with open(os.path.join(dst, 'luma.raw'), 'wb') as out:
    for i in range(n):
        a = np.asarray(raw[i*w*h:(i+1)*w*h], dtype=np.float32).reshape(h, w)
        if kx is not None:
            r = len(kx) // 2; p = np.pad(a, ((0, 0), (r, r)), mode='edge')
            a = sum(kx[j] * p[:, j:j + w] for j in range(len(kx)))
        if ky is not None:
            r = len(ky) // 2; p = np.pad(a, ((r, r), (0, 0)), mode='edge')
            a = sum(ky[j] * p[j:j + h, :] for j in range(len(ky)))
        out.write(np.clip(np.rint(a), 0, 255).astype(np.uint8).tobytes())
print(f'{n} images filtrées (sx {sx}, sy {sy})')
