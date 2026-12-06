"""Vecteur de la permutation π de FF1, recalculé indépendamment du code Rust (spéc. §2.4)."""
import sys

G = 0x9E3779B97F4A7C15
MASK = (1 << 64) - 1
SEED = 0x4646315045524D31


def mix64(z):
    z = ((z ^ (z >> 30)) * 0xBF58476D1CE4E5B9) & MASK
    z = ((z ^ (z >> 27)) * 0x94D049BB133111EB) & MASK
    return z ^ (z >> 31)


def perm(d):
    p = list(range(d))
    s = SEED ^ d
    for i in range(d - 1, 0, -1):
        s = (s + G) & MASK
        j = (mix64(s) * (i + 1)) >> 64
        p[i], p[j] = p[j], p[i]
    return p


for d in (16, 1102500):
    p = perm(d)
    print(d, p[:16], p[-4:])
sys.stdout.flush()
