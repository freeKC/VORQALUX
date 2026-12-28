# -*- coding: utf-8 -*-
"""CALCUL du candidat au profil universel (docs/adr/0023-designation-du-profil-universel-candidat.md).

Python standard seulement ; aucune capture lue, aucune mesure, le moteur n'est pas exécuté.
Formules : docs/spec/1.0/05-optical-ff1.md (§ 5.3, § 5.7), annex-b (§ B.3), 01-introduction.md
(§ 1.5) ; NET D5 : ADR 0013 D1 (ε = 10 %, 0,998) ; plancher D_min : ADR 0015, CU-2.

Usage : python -I -B -X utf8 candidat.py > candidat.out
"""
import sys

sys.stdout.reconfigure(encoding="utf-8", newline="\n")

CODES = {0: (18720, 3), 1: (16576, 4), 2: (18088, 5), 3: (18576, 6)}  # code : (n, m)
D_MIN = 1.25 * 512 / 60  # Kio/s, ADR 0013 D-k7 (iii)
PUBLIE = [(2, 3, 4), (2, 2, 3), (4, 3, 4), (6, 0, 5)]  # (cellule, code, états sur 16)
RAPIDES = ((2, 3), (2, 2), (4, 3))
# k_U -> états de c2:3, c2:2 et c4:3
REPARTITION = {3: (5, 4, 4), 4: (5, 3, 4), 5: (4, 3, 4), 6: (4, 3, 3), 7: (4, 2, 3), 8: (3, 2, 3),
               9: (3, 2, 2), 10: (3, 1, 2)}


def fr(v, d=2):
    return f"{v:.{d}f}".replace(".", ",")


def capacite(L, H, M, c, code):
    """(D, B, symboles par état) ; B = 0 si aucun bloc, None si la trame est refusée."""
    if not 6 <= M <= 64 or L < 84 * M or H < 30 * M:
        return None
    n, m = CODES[code]
    cols, rows = (L - 20 * M) // c, (H - 20 * M) // c
    D = cols * rows - ((cols + 3) // 8) * ((rows + 3) // 8)
    B = D // n
    return D, B, (B * m - 1 if B else 0)


def net(symboles, etats_par_s):
    return symboles * 0.25 * etats_par_s * 0.998 / 1.10


def tient(L, H, M, c, code, blocs=1):
    r = capacite(L, H, M, c, code)
    return r is not None and r[1] >= blocs


def ajuste_publie(L, H):
    """Règle des émetteurs publiés (annexe B.3), M demandé = 20."""
    haut = min(20, max(6, min(L, H) // 100))
    tous = lambda ts, M: all(tient(L, H, M, c, k) for c, k, _ in ts)
    if tous(PUBLIE, 20):
        return 20, PUBLIE
    for M in range(haut, 5, -1):
        if tous(PUBLIE, M):
            return M, PUBLIE
    reste = [t for t in PUBLIE if tient(L, H, 6, t[0], t[1])]
    if not reste:
        return None, []
    perdus = 16 - sum(t[2] for t in reste)
    rob = max(reste, key=lambda t: (t[0], -t[1]))
    reste = [(c, k, s + (perdus if (c, k) == rob[:2] else 0)) for c, k, s in reste]
    for M in range(haut, 5, -1):
        if tous(reste, M):
            return M, reste
    return None, []


def modules(L, H):
    """Modules proportionnels : petit côté / 100, par excès puis par défaut, dans [6, 20]."""
    e = min(L, H)
    return list(dict.fromkeys(min(20, max(6, m)) for m in (-(-e // 100), e // 100)))


def part(B):
    """Part recommandée k_U (états universels sur 16), manifeste dans chaque état."""
    return {2: 9, 3: 6}.get(B, 4)


def choisit(L, H, cellules, premiers=()):
    """Première cellule de `cellules` ((c, B minimal), ...) qu'un module admet avec les types
    rapides ; puis le module de plus petite part, le premier à égalité."""
    for c, blocs in cellules:
        choix = []
        for rang, M in enumerate((list(premiers) if c == cellules[0][0] else []) + modules(L, H)):
            r = capacite(L, H, M, c, 0)
            if (r and r[1] >= blocs
                    and all(tient(L, H, M, a, b) and capacite(L, H, M, a, b)[0] <= 4194304
                            for a, b in RAPIDES)):
                choix.append((rang if premiers else part(r[1]), rang, M, r))
        if choix:
            _, _, M, r = min(choix)
            return M, c, r[1], r[2]
    return None


CANDIDAT = ((8, 3), (6, 2), (4, 2))


def ajuste_candidat(L, H):
    """UP-10 : (M, cellule universelle, B, S), ou None hors du profil."""
    return choisit(L, H, CANDIDAT)


def debit_total(L, H, M, c, k, f=20):
    S = capacite(L, H, M, c, 0)[2]
    return net(S, f * k / 16) + sum(
        net(capacite(L, H, M, a, b)[2], f * n / 16) for (a, b), n in zip(RAPIDES, REPARTITION[k]))


def debit_publie(L, H):
    M, ts = ajuste_publie(L, H)
    return M, sum(net(capacite(L, H, M, c, k)[2], 20 * n / 16) for c, k, n in ts)


def clopper(perdus, total):
    """Borne haute unilatérale à 95 % (Clopper-Pearson), par dichotomie."""
    import math

    def cdf(p):
        return sum(
            math.exp(math.lgamma(total + 1) - math.lgamma(i + 1) - math.lgamma(total - i + 1)
                     + i * math.log(p) + (total - i) * math.log1p(-p))
            for i in range(perdus + 1))

    a, b = 1e-9, 1 - 1e-9
    for _ in range(200):
        x = (a + b) / 2
        a, b = (x, b) if cdf(x) > 0.05 else (a, x)
    return a


print("# 1. Signal publié : type c6:0 selon la surface (20 états/s ; plancher D_min = "
      + fr(D_MIN) + " Kio/s)")
SURFACES = [(3200, 2000), (3184, 1984), (3184, 1650), (2938, 1344), (2880, 1094), (2560, 1440),
            (2528, 1344), (1920, 1080), (1904, 1064), (1536, 864), (1366, 768), (1280, 720),
            (1264, 704)]
for L, H in SURFACES:
    M, ts = ajuste_publie(L, H)
    total = sum(net(capacite(L, H, M, c, k)[2], 20 * s / 16) for c, k, s in ts)
    r = capacite(L, H, M, 6, 0)
    if any(c == 6 for c, _, _ in ts):
        print(f"{L} x {H} : M = {M}, B = {r[1]}, {r[2]} symboles ; 5/16 : {fr(net(r[2], 6.25))} ; "
              f"tous les états : {fr(net(r[2], 20))} ; total {fr(total, 1)}")
    else:
        print(f"{L} x {H} : M = {M}, c6:0 retiré ; programme "
              + ",".join(f"c{c}:{k}x{s}" for c, k, s in ts) + f" ; total {fr(total, 1)}")

print("\n# 2. c6:0 sur 1280 x 720 (M = 6, 1 bloc de 3 cases), tous les états au type c6:0, 20 états/s")
for nom, S in (("manifeste dans chaque état (carrousel publié)", 2), ("manifeste un état sur quatre", 2.75),
               ("sans manifeste", 3)):
    print(f"{nom} : {fr(net(S, 20))} Kio/s ; à 5 états sur 16 : {fr(net(S, 6.25))} ; part qui atteint "
          f"{fr(D_MIN)} : {fr(100 * D_MIN / net(S, 20), 0)} %")
print("c4:3 sur 1264 x 704, M = 7, 9 états sur 16 : "
      + fr(net(capacite(1264, 704, 7, 4, 3)[2], 20 * 9 / 16)))

print("\n# 3. Règles comparées, part minimale à 18 états/s ; débit total à 20 états/s (Kio/s), écart "
      "au signal publié")
TRAMES = [(5120, 2880), (3840, 2160), (3200, 2000), (3184, 1984), (3184, 1650), (2938, 1344),
          (2880, 1094), (2560, 1440), (2528, 1344), (1920, 1200), (1920, 1080), (1904, 1064),
          (1680, 1050), (1600, 900), (1536, 864), (1366, 768), (1280, 720), (1264, 704),
          (1424, 3104), (1344, 2528), (1163, 2540), (1064, 2324), (1080, 1920), (720, 1280),
          (1024, 576), (640, 480)]
REGLES = (("A. M = 20 d'abord, c6 puis c4", ((6, 2), (4, 2)), (20,)),
          ("B. module proportionnel, c6 puis c4", ((6, 2), (4, 2)), ()),
          ("C. candidat : proportionnel, c8 (3 blocs), c6, c4", CANDIDAT, ()),
          ("D. proportionnel, c8 (2 blocs), c6, c4", ((8, 2), (6, 2), (4, 2)), ()))
for L, H in TRAMES:
    Mp, avant = debit_publie(L, H) if ajuste_publie(L, H)[0] else (None, None)
    print(f"{L} x {H} : publié M {Mp}, " + (fr(avant, 1) if avant else "refus"))
    for nom, cel, prem in REGLES:
        r = choisit(L, H, cel, prem)
        if r is None:
            print(f"    {nom[:2]} hors du profil")
            continue
        M, c, B, S = r
        k = max(part(B), 5) if prem else part(B)
        t = debit_total(L, H, M, c, k)
        px = min(640 / max(L, H), 360 / min(L, H)) * c
        print(f"    {nom[:2]} M {M}, c{c}:0, B {B}, S {S}, k_U {k} ; D_U {fr(net(S, 20 * k / 16))} "
              f"(18 états/s : {fr(net(S, 18 * k / 16))}) ; total {fr(t, 1)} "
              f"({100 * (t / avant - 1):+.0f} %) ; {fr(px)} px par cellule en 640 x 360")
for nom, _, _ in REGLES:
    print(nom)

print("\n# 4. Étendue du profil")
for L in range(640, 1400):
    if all(ajuste_candidat(x, -(-x * 9 // 16)) for x in range(L, L + 40)):
        print(f"plus petite trame 16:9 : {L} x {-(-L * 9 // 16)}")
        break
refus, pire = 0, 1e9
for L in range(1208, 5121, 8):
    r = ajuste_candidat(L, -(-L * 9 // 16))
    refus += r is None
    if r:
        pire = min(pire, net(r[3], 18 * part(r[2]) / 16))
print(f"balayage 16:9 de 1208 à 5120, pas de 8 : {refus} refus ; plus petit D_U à 18 états/s : {fr(pire)}")
for W in (720, 734, 1064, 1163):
    h = next((h for h in range(200, 3200) if ajuste_candidat(W, h) and ajuste_candidat(W, h + 20)), None)
    print(f"largeur {W} : hauteur minimale {h}")
print("7680 x 4320 : " + str(ajuste_candidat(7680, 4320)) + " (c2 dépasse 4194304 cellules)")
print("c8:0 sur 1280 x 720, blocs par module 6 à 15 : "
      + " ".join(str(capacite(1280, 720, M, 8, 0)[1]) for M in range(6, 16)))

print("\n# 5. Part du type universel : minimum, valeur recommandée, coût")
for L, H in ((3200, 2000), (2560, 1440), (1424, 3104), (1920, 1080), (1280, 720)):
    M, c, B, S = ajuste_candidat(L, H)
    mini = next(k for k in range(3, 17) if net(S, 20 * k / 16) >= D_MIN)
    k, tm = part(B), debit_total(L, H, M, c, mini)
    t, suivant = debit_total(L, H, M, c, k), debit_total(L, H, M, c, k + 1)
    points = 6.25 * (k - mini)
    print(f"{L} x {H}, c{c}:0, M {M} : minimum à 20 états/s {mini}/16 (D_U {fr(net(S, 20 * mini / 16))}, "
          f"total {fr(tm, 1)}) ; recommandé {k}/16 ({fr(net(S, 20 * k / 16))}, total {fr(t, 1)}) ; "
          + (f"écart {fr(tm - t, 1)} Kio/s ({fr(100 * (tm - t) / tm, 1)} %), soit {fr((tm - t) / points, 1)} Kio/s "
             f"({fr(100 * (tm - t) / tm / points, 2)} %) par point" if points else "les deux sont égaux")
          + f" ; un état de plus que recommandé : {fr(suivant - t, 1)} Kio/s ({fr(100 * (suivant - t) / t, 1)} %)")
print("autre choix sur 3200 x 2000, c6:0 à 4/16 : D_U " + fr(net(17, 5)) + ", total "
      + fr(debit_total(3200, 2000, 20, 6, 4), 1))
print("autre choix sur 1920 x 1080, c4:0 à 4/16 : D_U " + fr(net(capacite(1920, 1080, 11, 4, 0)[2], 5))
      + ", total " + fr(debit_total(1920, 1080, 11, 4, 4), 1))
print("règle k_U x S x f / 16 >= 48 symboles par seconde : D_U >= " + fr(net(48, 1)))
for hz in (48, 50, 60, 70, 75, 85, 90, 120, 144, 165, 240):
    x = 50 * hz / 1000
    t = round(x) if abs(x - round(x)) < 0.02 else int(x) + 1
    f = hz / t
    print(f"  {hz} Hz : {t} rafraîchissements, {fr(f, 1)} états/s ; "
          + " ; ".join(f"B {B} : k_U >= {next(k for k in range(4, 17) if k * (3 * B - 1) * f / 16 >= 48)}"
                       for B in (2, 3, 4)))
print("manifeste un état universel sur quatre, 18 états/s : "
      + " ; ".join(f"B {B} : k_U >= {next(k for k in range(4, 17) if k * (3 * B - .25) * 18 / 16 >= 48)}"
                   for B in (2, 3, 4)))

print("\n# 6. Ordre des états ; états universels par reste modulo 4 ; capture à 15 images/s")
from itertools import combinations


def ecarts(ch):
    return [(ch[(i + 1) % len(ch)] - ch[i]) % 16 or 16 for i in range(len(ch))]


def table(k):
    """Places universelles : au plus ceil(k/4) par reste modulo 4, plus grand écart minimal, puis
    plus petit écart maximal. Puis chaque type rapide, du plus rare au plus fréquent, de même."""
    T = [None] * 16
    for nom, n in [("U", k)] + sorted(zip("ABC", REPARTITION[k]), key=lambda x: (x[1], x[0])):
        libres = [i for i in range(16) if T[i] is None]
        cle = lambda ch: (max(sum(x % 4 == r for x in ch) for r in range(4)) > -(-n // 4),
                          max(ecarts(ch)), -min(ecarts(ch)), ch)
        for i in min(combinations(libres, n), key=cle):
            T[i] = nom
    return T


for k in (4, 6, 9):
    T = table(k)
    u = [sum(T[i] == "U" and i % 4 == r for i in range(16)) for r in range(4)]
    print(f"k_U = {k} : {' '.join(T)} ; par reste {u} ; vus au pire {k - max(u)}/{k}")
print("publié (annexe B.2) : c6:0 par reste [0, 2, 3, 0] ; vus au pire 2/5")
print("part des états jamais vus à 15 images/s et 20 états/s : 25 % (au plus 10 % admis par D-k2 (b))")
for L, H in ((3200, 2000), (1920, 1080), (1280, 720)):
    M, c, B, S = ajuste_candidat(L, H)
    k = part(B)
    print(f"  {L} x {H} : au pire {fr(net(S, 20 * (k - -(-k // 4)) / 16))} Kio/s, hors admission")

print("\n# 7. Pertes relevées (pièces citées dans l'ADR), sur les états VUS ; borne haute de Clopper-Pearson")
for nom, dec, vus in (("2026-12-13, c6:0x16", 1613, 1680), ("2026-12-13, étape 4", 1607, 1830),
                      ("2026-12-13, parcours simples", 847, 970), ("2026-12-22", 421, 492),
                      ("2026-12-23 au soir", 169, 200),
                      ("même sonde du 2026-12-13, c6:0", 219, 258),
                      ("même sonde du 2026-12-13, c8:0", 82, 86),
                      ("c8:0, 640 x 360, séance G", 1046, 1086),
                      ("c8:0, 640 x 360, séance H, prise 1", 874, 1086),
                      ("c8:0, 640 x 360, séance H, prise 2", 991, 1086),
                      ("c8:0, mêmes prises de H rejouées au seuil 0,70", 1086, 1086),
                      ("c8:0, séance I, 1280 x 720 à 64 cm, temps réel, au pire", 778, 783)):
    print(f"{nom} : {vus - dec} perdus sur {vus}, {fr(100 * (vus - dec) / vus, 1)} % ; borne "
          f"{fr(100 * clopper(vus - dec, vus), 1)} %")

print("\n# 8. En-tête commun : message, CRC32C, parité RS(32, 24)")


def crc32c(data):
    crc = 0xFFFFFFFF
    for o in data:
        crc ^= o
        for _ in range(8):
            crc = (crc >> 1) ^ (0x82F63B78 if crc & 1 else 0)
    return crc ^ 0xFFFFFFFF


EXP, LOG = [0] * 512, [0] * 256
x = 1
for i in range(255):
    EXP[i], LOG[x] = x, i
    x = (x << 1) ^ (0x11D if x & 0x80 else 0)
for i in range(255, 512):
    EXP[i] = EXP[i - 255]
mul = lambda a, b: EXP[LOG[a] + LOG[b]] if a and b else 0


def rs(msg, r=8):
    g = [1]
    for i in range(r):
        g = [(g[j] if j < len(g) else 0) ^ (mul(g[j - 1], EXP[i]) if j else 0)
             for j in range(len(g) + 1)]
    reste = [0] * r
    for o in msg:
        t = o ^ reste[0]
        reste = [reste[j + 1] ^ mul(t, g[j + 1]) if j + 1 < r else mul(t, g[r]) for j in range(r)]
    return bytes(reste)


def bandeau(msg):
    c = crc32c(msg).to_bytes(4, "big")
    return c.hex(), rs(msg + c).hex()


assert crc32c(b"123456789") == 0xE3069283
# Contrôle contre l'annexe A.8 (bandeaux FF1 déjà calculés par deux programmes).
assert bandeau(bytes.fromhex("f100050003200820fffffffef10a112233445566")) == (
    "b8f4c4c9", "75e5a75f4929b48f")
assert bandeau(bytes.fromhex("f102078004381422000000003cae81ac4aa00539")) == (
    "0a0f9d5e", "652dc36cb33c8039")
print("contrôle contre l'annexe A.8 : deux bandeaux retrouvés")


def entete(v, prof, rev, fl, L, H, M, uni, typ, compteur, tag):
    geo = ((L - 1) << 19) | ((H - 1) << 6) | (M - 1)
    return (bytes([v, prof, rev << 4 | fl]) + geo.to_bytes(4, "big") + bytes([uni << 7 | typ])
            + compteur.to_bytes(4, "big") + bytes.fromhex(tag))


TAG = "3cae81ac4aa00539"
for titre, m in (
        ("3200 x 2000, M 20, c8:0 universel, compteur 0",
         entete(3, 1, 1, 0, 3200, 2000, 20, 1, 0x12, 0, TAG)),
        ("3200 x 2000, M 20, c2:3, compteur 1",
         entete(3, 1, 1, 0, 3200, 2000, 20, 0, 0x01, 1, TAG)),
        ("1280 x 720, M 8, c4:0 universel, compteur 2",
         entete(3, 1, 1, 0, 1280, 720, 8, 1, 0x11, 2, TAG))):
    print(f"{titre} : {m.hex()} ; CRC32C {bandeau(m)[0]} ; parité {bandeau(m)[1]}")

print("\n# 9. Générateur : domaine du candidat, étiquette " + TAG + ", compteur 0")
W = (1 << 64) - 1
G = 0x9E3779B97F4A7C15


def mix(z):
    z = (z ^ (z >> 30)) * 0xBF58476D1CE4E5B9 & W
    z = (z ^ (z >> 27)) * 0x94D049BB133111EB & W
    return z ^ (z >> 31)


mot = lambda cle, i: mix((cle + (i + 1) * G) & W)
absorbe = lambda k, v: mix(k ^ mix((v + G) & W))


def cle_flux(domaine, compteur, flux):
    k = absorbe(mix((int(TAG, 16) + G) & W), domaine)
    return absorbe(absorbe(k, compteur), flux)


assert cle_flux(0xF1, 0, 3) == 0x6DE917134FDC2D1B  # annexe A.8
GEN = int.from_bytes(b"UP01GEN1", "big")
SCR = int.from_bytes(b"UP01SCR1", "big")
PRM = int.from_bytes(b"UP01PRM1", "big")
print(f"GEN = 0x{GEN:016X}, SCR = 0x{SCR:016X}, PRM = 0x{PRM:016X}")
kp, kb = cle_flux(GEN, 0, 3), cle_flux(GEN, 0, 4)
pil = "".join(str(mot(kp, 3 * i // 4) >> (16 * (3 * i % 4)) & 1) for i in range(16))
pad = "".join(str(mot(kb, i // 64) >> (i % 64) & 1) for i in range(16))
print(f"flux 3 (pilotes) : clé 0x{kp:016x}, 16 premiers pilotes {pil}")
print(f"flux 4 (bourrage) : clé 0x{kb:016x}, 16 premiers bits {pad}")
seed = mix(int(TAG, 16) ^ mix(0))
print(f"brouillage du bloc 0 : graine 0x{seed:016x}, clé 0x{mix(seed ^ SCR):016x}")
for L, H, M, c in ((3200, 2000, 20, 8), (1280, 720, 8, 4)):
    D = capacite(L, H, M, c, 0)[0]
    perm, i0 = list(range(D)), 0
    for i in range(D - 1, 0, -1):
        j = mot(PRM ^ D, i0) * (i + 1) >> 64
        i0 += 1
        perm[i], perm[j] = perm[j], perm[i]
    print(f"permutation D = {D} ({L} x {H}, M {M}, cellule {c}) : perm[0..7] = {perm[:8]}")

print("\n# 10. Durées des séances (3,71 min de conduite par prise, ADR 0013 Rév. i, plus la réception)")
DUREE = lambda mio, d: 1.25 * 1024 * mio / d
GRANDE, PETITE = net(8, 7.5), net(5, 11.25)
print(f"1 Mio au type universel seul : {fr(DUREE(1, GRANDE), 0)} s en 3200 x 2000, "
      f"{fr(DUREE(1, PETITE), 0)} s en 1920 x 1080 et 1280 x 720 ; 10 Mio : "
      f"{fr(DUREE(10, GRANDE) / 60, 0)} et {fr(DUREE(10, PETITE) / 60, 0)} min ; 4 Mio : "
      f"{fr(DUREE(4, GRANDE) / 60, 0)} et {fr(DUREE(4, PETITE) / 60, 0)} min")
for nom, prises, s in (
        ("PU-1", 12, 12 * DUREE(1, PETITE)),
        ("PU-1W", 2, 2 * DUREE(1, GRANDE)),
        ("PU-2", 14, 10 * DUREE(1, GRANDE) + 2 * DUREE(10, GRANDE) + 120),
        ("PU-2W", 7, 5 * DUREE(1, GRANDE) + DUREE(10, GRANDE) + 60),
        ("PU-3", 17, 15 * DUREE(1, PETITE) + DUREE(10, PETITE) + 60),
        ("PU-4", 17, 15 * DUREE(1, PETITE) + DUREE(10, PETITE) + 60),
        ("PU-5", 8, 8 * (DUREE(1, PETITE) + 120)),
        ("PU-6", 6, 4 * DUREE(4, PETITE) + 4 * 600 + 120)):
    print(f"{nom} : {prises} prises, {fr(prises * 3.71 + s / 60, 0)} min")
