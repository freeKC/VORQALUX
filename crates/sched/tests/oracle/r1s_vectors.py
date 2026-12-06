"""Oracle indépendant de la dérivation R1-S (permutation affine par tour).

Méthode (identique à la documentation de `vq_sched::r1s_affine_params`) :
  s = SHA256(manifest_id || b"VQ-R1S-AFFINE-v1" || u64be(round) || u8(lane))
  flux : SHA256(s || u64be(compteur)), compteur = 0, 1, ... ; 4 mots u64 BE par condensé
  uniforme [0, n) : rejet des mots >= floor(2^64/n)*n, puis mot mod n
  a : premier tirage x dans [0, C) tel que gcd(x, C) == 1 ; c : tirage suivant dans [0, C)
  C == 1 : (1, 0)

Usage : python -I r1s_vectors.py   (imprime des lignes Rust à coller dans tests/r1s.rs)
"""
import hashlib
import math

DOMAIN = b"VQ-R1S-AFFINE-v1"


def stream(seed):
    counter = 0
    while True:
        d = hashlib.sha256(seed + counter.to_bytes(8, "big")).digest()
        counter += 1
        for i in range(4):
            yield int.from_bytes(d[8 * i:8 * i + 8], "big")


def uniform(words, n):
    zone = (2**64 // n) * n
    while True:
        w = next(words)
        if w < zone:
            return w % n


def params(manifest_id, rnd, lane, c):
    if c <= 1:
        return (1, 0)
    seed = hashlib.sha256(manifest_id + DOMAIN + rnd.to_bytes(8, "big") + bytes([lane])).digest()
    words = stream(seed)
    while True:
        x = uniform(words, c)
        if math.gcd(x, c) == 1:
            a = x
            break
    return (a, uniform(words, c))


def main():
    mid = bytes(range(32))
    for c in [1, 2, 5, 12, 1024, 40960, 0xFFFFFFFE]:
        for rnd in [0, 1, 7, 2**40 + 3]:
            for lane in range(4):
                a, b = params(mid, rnd, lane, c)
                print(f"    ({c}, {rnd}, {lane}, {a}, {b}),")


if __name__ == "__main__":
    main()
