#!/usr/bin/env python3
"""Oracle indépendant de la voie courte des petits contenus (ADR 0022, critère 6 du lot 1).

Réécrit l'encodeur RaptorQ depuis le TEXTE de la RFC 6330 (sections 5.3.3.3, 5.3.5 et 5.7 ; tables
extraites du texte par extraire_tables.py, jamais de la crate `raptorq`), l'arbre de preuves depuis
docs/spec/DOSSIER.md § 6, et la zone de bourrage connue depuis l'ADR 0022 (décision § 3, règle 1).
Aucun code Rust n'est appelé.

Il établit deux choses, écrites dans vecteurs.json et rejouées par crates/rx/tests/petits_contenus.rs
contre l'encodeur et le récepteur réels :

- la valeur des symboles émis (sources, preuve, réparations) de quelques contenus ;
- pour des suites d'ESI, le rang d'arrivée du symbole qui rend le contenu calculable : c'est celui
  où la matrice, sur le corps à 256 éléments, qui relie les symboles reçus aux symboles inconnus
  (hors bourrage) atteint son rang plein. Le récepteur réel doit finir à ce symbole, ni avant, ni
  après.

Usage :
    python -I -X utf8 crates/rx/tests/petits_contenus/oracle.py --check     (lancé par tools/ci.sh)
    python -I -X utf8 crates/rx/tests/petits_contenus/oracle.py --ecrire

--check recalcule tout et compare à vecteurs.json. Code de retour : 0 si tout concorde, 1 sinon,
2 pour une entrée illisible. Bibliothèque standard seulement ; aucun accès réseau.
"""

import argparse
import hashlib
import json
import random
import re
import sys
from pathlib import Path

ICI = Path(__file__).resolve().parent
T = 256
CHUNK = 262_144

# --- Corps à 256 éléments (§ 5.7.2 : x^8 + x^4 + x^3 + x^2 + 1) ---------------------------------
EXP = [1]
for _ in range(509):
    x = EXP[-1] << 1
    EXP.append(x ^ 0x11D if x & 0x100 else x)
LOG = {EXP[i]: i for i in range(255)}


def mul(a, b):
    return EXP[LOG[a] + LOG[b]] if a and b else 0


def inverse(a):
    return EXP[255 - LOG[a]]


# FOIS[a] : table de `bytes.translate` qui multiplie chaque octet par a.
FOIS = [bytes(mul(a, b) for b in range(256)) for a in range(256)]


def xor(a, b):
    return (int.from_bytes(a, "little") ^ int.from_bytes(b, "little")).to_bytes(len(a), "little")


# --- Code de la RFC 6330 ------------------------------------------------------------------------
class Code:
    """Coefficients des symboles d'un bloc de K sources, pour K' = 1032 et les K qui y mènent."""

    def __init__(self, tables):
        self.v = [tables[f"V{i}"] for i in range(4)]
        self.f = tables["table1_f"]
        if tables["OCT_EXP"] != EXP:
            raise ValueError("OCT_EXP de la RFC différente du corps calculé")
        ligne = next(l for l in tables["table2"] if l[0] >= 1024)
        self.kp, self.j, self.s, self.h, self.w = ligne
        self.l = self.kp + self.s + self.h
        self.p = self.l - self.w
        self.p1 = next(n for n in range(self.p, 2 * self.p) if all(n % d for d in range(2, n)))
        self.b = self.w - self.s
        self.intermediaires = self.resoudre()

    def rand(self, y, i, m):
        r = 0
        for n in range(4):
            r ^= self.v[n][((y >> (8 * n)) + i) & 255]
        return r % m

    def colonnes(self, x):
        """Symboles intermédiaires sommés par Enc[] pour l'ISI x (§ 5.3.5.3 et 5.3.5.4)."""
        a_ = 53591 + self.j * 997
        a_ += a_ % 2 == 0
        y = (10267 * (self.j + 1) + x * a_) % 2**32
        v = self.rand(y, 0, 2**20)
        d = min(next(d for d in range(1, 31) if self.f[d - 1] <= v < self.f[d]), self.w - 2)
        a, b = 1 + self.rand(y, 1, self.w - 1), self.rand(y, 2, self.w)
        d1 = 2 + self.rand(x, 3, 2) if d < 4 else 2
        a1, b1 = 1 + self.rand(x, 4, self.p1 - 1), self.rand(x, 5, self.p1)
        out = [b]
        for _ in range(1, d):
            b = (b + a) % self.w
            out.append(b)
        while b1 >= self.p:
            b1 = (b1 + a1) % self.p1
        out.append(self.w + b1)
        for _ in range(1, d1):
            b1 = (b1 + a1) % self.p1
            while b1 >= self.p:
                b1 = (b1 + a1) % self.p1
            out.append(self.w + b1)
        return out

    def resoudre(self):
        """Les L symboles intermédiaires, chacun comme combinaison des K' sources étendues."""
        kp, s, h, w, l = self.kp, self.s, self.h, self.w, self.l
        # Équations binaires : L bits d'inconnues, puis K' bits de second membre.
        lignes = [1 << (self.b + i) for i in range(s)]
        for i in range(self.b):
            a, b = 1 + i // s, i % s
            for _ in range(3):
                lignes[b] ^= 1 << i
                b = (b + a) % s
        for i in range(s):
            lignes[i] ^= (1 << (w + i % self.p)) ^ (1 << (w + (i + 1) % self.p))
        for x in range(kp):
            eq = 1 << (l + x)
            for c in self.colonnes(x):
                eq ^= 1 << c
            lignes.append(eq)
        masque = (1 << l) - 1
        pivots = {}
        for n, eq in enumerate(lignes):
            for c, m in pivots.items():
                if eq >> c & 1:
                    eq ^= lignes[m]
            if not eq & masque:
                raise ValueError("équations binaires dépendantes")
            c = ((eq & masque) & -(eq & masque)).bit_length() - 1
            for m in range(n):
                if lignes[m] >> c & 1:
                    lignes[m] ^= eq
            lignes[n] = eq
            pivots[c] = n
        libres = [c for c in range(l) if c not in pivots]

        # Relations HDPC : MT * GAMMA, ligne par ligne, de la dernière colonne à la première.
        m = kp + s
        g = [[0] * l for _ in range(h)]
        for i in range(h):
            g[i][m + i] = 1
            acc = EXP[i]
            g[i][m - 1] = acc
            for j in range(m - 2, -1, -1):
                r6, r7 = self.rand(j + 1, 6, h), self.rand(j + 1, 7, h - 1)
                acc = mul(2, acc) ^ (i in (r6, (r6 + r7 + 1) % h))
                g[i][j] = acc

        def membre(eq):
            bits = eq >> l
            return bytes(bits >> x & 1 for x in range(kp))

        seconds = {c: membre(lignes[n]) for c, n in pivots.items()}
        systeme = []
        for i in range(h):
            coefs = [g[i][c] for c in libres]
            droite = bytes(kp)
            for c, n in pivots.items():
                a = g[i][c]
                if a:
                    droite = xor(droite, seconds[c].translate(FOIS[a]))
                    for q, cl in enumerate(libres):
                        if lignes[n] >> cl & 1:
                            coefs[q] ^= a
            systeme.append((bytes(coefs), droite))
        for q in range(len(libres)):
            p = next(i for i in range(q, h) if systeme[i][0][q])
            systeme[q], systeme[p] = systeme[p], systeme[q]
            f = FOIS[inverse(systeme[q][0][q])]
            systeme[q] = tuple(x.translate(f) for x in systeme[q])
            for i in range(h):
                a = systeme[i][0][q]
                if i != q and a:
                    systeme[i] = tuple(
                        xor(x, y.translate(FOIS[a])) for x, y in zip(systeme[i], systeme[q]))
        c_ = dict(zip(libres, (d for _, d in systeme)))
        for c, n in pivots.items():
            v = seconds[c]
            for cl in libres:
                if lignes[n] >> cl & 1:
                    v = xor(v, c_[cl])
            c_[c] = v
        return [c_[c] for c in range(l)]

    def coefficients(self, k, esi):
        """Combinaison des K' sources étendues qui donne le symbole `esi` d'un bloc de K sources."""
        if esi < k:
            return bytes(esi) + b"\1" + bytes(self.kp - esi - 1)
        v = bytes(self.kp)
        for c in self.colonnes(esi + self.kp - k):
            v = xor(v, self.intermediaires[c])
        return v


# --- Contenus et records (DOSSIER § 6) ----------------------------------------------------------
def octets(graine, taille):
    """SHA-256(« graine:0 ») ‖ SHA-256(« graine:1 ») ‖ …, tronqué."""
    out = bytearray()
    i = 0
    while len(out) < taille:
        out += hashlib.sha256(f"{graine}:{i}".encode()).digest()
        i += 1
    return bytes(out[:taille])


def dernier_record(contenu):
    """Record du dernier chunk (données, zéros, preuve), pour un ou deux chunks."""
    chunks = [contenu[i:i + CHUNK] for i in range(0, len(contenu), CHUNK)] or [b""]
    if len(chunks) > 2:
        raise ValueError("un ou deux chunks")
    preuve = b""
    if len(chunks) == 2:
        c = chunks[0]
        preuve = hashlib.sha256(b"\0" + bytes(4) + len(c).to_bytes(4, "big") + c).digest()
    record = chunks[-1].ljust(CHUNK, b"\0") + preuve
    return record, len(chunks[-1])


class Bloc:
    """Dernier bloc d'un contenu : K, symboles source, ESI inconnus du récepteur."""

    def __init__(self, code, graine, taille):
        self.code = code
        record, longueur = dernier_record(octets(graine, taille))
        self.k = -(-len(record) // T)
        record = record.ljust(self.k * T, b"\0")
        self.sources = [record[i * T:(i + 1) * T] for i in range(self.k)]
        # ADR 0022, règle 1 : bourrage connu de ceil(longueur / 256) à 1023.
        self.inconnus = [*range(-(-longueur // T)), *range(CHUNK // T, self.k)]
        assert not any(any(s) for e, s in enumerate(self.sources) if e not in set(self.inconnus))

    def symbole(self, esi):
        v = bytes(T)
        for a, s in zip(self.code.coefficients(self.k, esi), self.sources):
            if a:
                v = xor(v, s.translate(FOIS[a]))
        return v

    def equation(self, esi):
        c = self.code.coefficients(self.k, esi)
        return bytes(c[i] for i in self.inconnus)

    def fin(self, esis):
        """Rang d'arrivée (à partir de 1) où les inconnus deviennent calculables, ou None."""
        base = []
        for n, esi in enumerate(esis, 1):
            v = self.equation(esi)
            for p, b in base:
                if v[p]:
                    v = xor(v, b.translate(FOIS[v[p]]))
            p = next((i for i, x in enumerate(v) if x), None)
            if p is not None:
                base.append((p, v.translate(FOIS[inverse(v[p])])))
                if len(base) == len(self.inconnus):
                    return n
        return None


# --- Vecteurs -----------------------------------------------------------------------------------
def engendrer(code):
    contenus, suites = [], []

    def symboles(graine, taille, esis):
        b = Bloc(code, graine, taille)
        contenus.append({
            "graine": graine, "taille": taille, "k": b.k, "besoin": len(b.inconnus),
            "symboles": [[e, b.symbole(e).hex()] for e in esis],
        })

    symboles("texte", 55, [0, 1, 1023, 1024, 1025, 1026, 5000, 16_777_215])
    symboles("dix", 10_240, [0, 39, 40, 1024, 1025, 2047, 70_000, 16_777_215])
    symboles("deux", 307_200, [0, 175, 176, 1024, 1025, 1026, 9999])

    # u = 1 : ESI de réparation qui ne disent rien du seul symbole utile (coefficient nul).
    un = Bloc(code, "texte", 55)
    muettes = [e for e in range(1024, 4024) if not any(un.equation(e))]

    def suite(b, graine, taille, esis):
        fin = b.fin(esis)
        ajouter(b, graine, taille, esis, fin)

    def ajouter(b, graine, taille, esis, fin):
        suites.append({"graine": graine, "taille": taille, "besoin": len(b.inconnus),
                       "fin": fin, "esis": esis[:fin]})

    suite(un, "texte", 55, [1024])
    for m in muettes[:4]:
        suite(un, "texte", 55, list(range(m, m + 9)))
    suite(un, "texte", 55, muettes[:6] + [1, 2, 1023, 0])

    # Réparations consécutives, comme à l'écran. Les départs où il faut plus que u symboles sont
    # rares (moins de 1 %) : on les cherche, pour les faire rejouer au récepteur réel.
    for graine, taille, departs, gardes in [
        ("deux-symboles", 500, 1500, 3), ("trois", 700, 1500, 3), ("huit", 2000, 700, 3),
        ("dix", 10_240, 400, 2), ("deux", 307_200, 8, 1), ("cent", 102_400, 4, 1),
    ]:
        b = Bloc(code, graine, taille)
        u = len(b.inconnus)
        ordinaires = rares = 0
        for i in range(departs):
            debut = b.k + 37 * i
            esis = list(range(debut, debut + u + 6))
            fin = b.fin(esis)
            if fin == u and ordinaires < 2:
                ordinaires += 1
            elif fin != u and rares < gardes:
                rares += 1
            else:
                continue
            ajouter(b, graine, taille, esis, fin)

    # Sources, bourrage et réparations mélangés.
    r = random.Random(22)
    for graine, taille, n in [("texte", 55, 3), ("dix", 10_240, 3), ("deux", 307_200, 2)]:
        b = Bloc(code, graine, taille)
        for _ in range(n):
            suite(b, graine, taille, r.sample(range(b.k + 600), 1500))
    return {
        "lisez_moi": "écrit par oracle.py --ecrire ; ne pas modifier à la main",
        "muettes_a_un_symbole": {"graine": "texte", "taille": 55, "de": 1024, "a": 4023,
                                 "esis": muettes},
        "contenus": contenus,
        "suites": suites,
    }


def main():
    p = argparse.ArgumentParser()
    g = p.add_mutually_exclusive_group(required=True)
    g.add_argument("--check", action="store_true")
    g.add_argument("--ecrire", action="store_true")
    args = p.parse_args()
    chemin = ICI / "vecteurs.json"
    try:
        tables = json.loads((ICI / "tables.json").read_text(encoding="utf-8"))
        ecrits = json.loads(chemin.read_text(encoding="utf-8")) if args.check else None
    except (OSError, ValueError) as e:
        print(f"entrée illisible : {e}")
        return 2
    calcules = engendrer(Code(tables))
    if args.ecrire:
        corps = json.dumps(calcules, ensure_ascii=False, indent=1)
        # Une ligne par liste d'ESI ou par symbole : le fichier reste relisible.
        corps = compacter(corps)
        chemin.write_text(corps + "\n", encoding="utf-8", newline="\n")
        print(f"{chemin.name} écrit")
        return 0
    ecarts = [c for c in calcules if calcules[c] != ecrits.get(c)] + [
        c for c in ecrits if c not in calcules]
    en_plus = sum(1 for s in calcules["suites"]
                  if min(s["esis"]) >= 1024 and s["fin"] > s["besoin"])
    n = sum(len(c["symboles"]) for c in calcules["contenus"])
    print(f"symboles : {n} ; suites : {len(calcules['suites'])} (dont {en_plus} de réparations où "
          f"u symboles ne suffisent pas) ; ESI muets à un symbole : "
          f"{len(calcules['muettes_a_un_symbole']['esis'])} sur 3000")
    if ecarts:
        print(f"ÉCHEC : vecteurs.json différent du calcul pour {', '.join(ecarts)}")
        return 1
    print("oracle des petits contenus : vecteurs.json conforme au calcul depuis la RFC 6330")
    return 0


def compacter(corps):
    return re.sub(r"\[\s+([^\[\]{}]*?)\s+\]",
                  lambda m: "[" + re.sub(r"\s*\n\s*", " ", m.group(1)) + "]", corps)


if __name__ == "__main__":
    sys.exit(main())
