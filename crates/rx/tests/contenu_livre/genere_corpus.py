#!/usr/bin/env python3
"""Écrit corpus.json : cas engendrés pour la règle du contenu livré (ADR 0019).

Complète vecteurs.json (écrit à la main) par quelques centaines de cas tirés de classes
d'entrées hostiles (schémas, parties utilisateur, hôtes, ports, queues, blancs de bord,
mutations), d'après le générateur de la relecture adverse du lot. Tirage déterministe (graine
fixe) ; résultats attendus calculés par l'oracle Python du même dossier (oracle.py). Le corpus
est relu par l'essai Rust crates/rx/tests/contenu_livre.rs : c'est la confrontation du code
Rust à l'oracle sur ces entrées.

Le corpus contient aussi `hidden`, les plages de caractères qu'un rendu d'affichage remplace
(seul dans un texte), calculées par l'oracle sur sa table épinglée (version écrite dans le champ
`unicode`, celle de l'oracle, quel que soit le Python qui lance ce programme) : l'essai Rust les
confronte à display_text sur tous les points de code.

Écarte tout cas qui contiendrait une forme refusée par la barrière de publication du dépôt
public (adresse de courrier, IPv4 privée ou de lien local en clair) ou un tiret cadratin ;
écrit en ASCII (échappements JSON). Bibliothèque standard seulement.

Usage :
    python -I -X utf8 crates/rx/tests/contenu_livre/genere_corpus.py [--sortie FICHIER]
"""

import argparse
import importlib.util
import json
import random
import re
import sys
from pathlib import Path

sys.dont_write_bytecode = True
ICI = Path(__file__).resolve().parent
_spec = importlib.util.spec_from_file_location("oracle_contenu_livre", ICI / "oracle.py")
oracle = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(oracle)

GRAINE = 0x0019
# Quotas par issue attendue : un tirage au hasard donne surtout des textes.
QUOTAS = {"link": 120, "file": 60, "text": 220}

BARRIERE = re.compile(
    r"[A-Za-z0-9._%+-]+@[A-Za-z0-9-]+(\.[A-Za-z0-9-]+)*\.[A-Za-z]{2,}"
    r"|(^|[^0-9.])(10\.[0-9]+\.[0-9]+\.[0-9]+|172\.(1[6-9]|2[0-9]|3[01])\.[0-9]+\.[0-9]+"
    r"|192\.168\.[0-9]+\.[0-9]+|169\.254\.[0-9]+\.[0-9]+)")

SCHEMAS = ["http://", "https://", "HTTP://", "HtTpS://", "http:/", "http:\\\\", "http:", "http:///",
           "https:\\/", "http//", "hxxp://", "http://http://", "ftp://", "javascript:", "https\t://",
           "h\nttp://", " http://", "http:/\\", "https:////", "Http://", "httpS://", "http\u0000://",
           "\u0130ttp://", "ht\u200btp://", "https://\t"]
USERS = ["", "", "", "", "@", "banque.example@", ":@", "u:p@", "banque.example%40",
         "banque.example\\@", "@@"]
HOTES = [
    "example.com", "EXAMPLE.com", "a..b", "-a.example", "a-.example", ".example.com", "xn--",
    "xn--a", "xn--zz-zzz.example", "a" * 63 + ".com", "a" * 64 + ".com", ("abcdefghi." * 30) + "com",
    "1.2.3.4", "01.2.3.4", "1.2.3.04", "1.2.3.256", "0.0.0.0", "127.0.0.1", "255.255.255.255",
    "1.2.3", "1.2.3.4.5", "0x7f.0.0.1", "0x7f.1", "1.0x7f", "example.0x", "example.0", "example.09",
    "example.1e3", "example.123abc", "0177.0.0.1", "3232235777", "1.2.3.4.example", "example.4",
    "1.2.3.4.", "%31.2.3.4", "exa%6dple.com", "exa\tmple.com", "[::1]", "[::ffff:127.0.0.1]",
    "[::ffff:7f00:1]", "[::127.0.0.1]", "[fe80::1%25eth0]", "[fe80::1%eth0]", "[::1]x", "[1::2::3]",
    "[v1.x]", "[::1.2.3.4]", "[0:0:0:0:0:0:0:1]", "[::FFFF:1.2.3.4]", "[1:2:3:4:5:6:7:8]",
    "[1:2:3:4:5:6:7::]", "[::01.2.3.4]", "[]", "[::1", "::1]", "[[::1]]", "localhost",
    "LOCALHOST", "example.com.", "example.com..", "a_b.example", "\u4f8b\u3048.jp", "ex ample",
    "\\\\server", "example.com\\@evil", "0", "00", "0x", "0X0", "4294967295", "4294967296",
    "1.256", "1.2.65536", "0xffffffff", "1.2.3.0x4", "1.2.3.4x", "[::1]]", "[:1]",
    "[1:2:3:4:5:6:7:1.2.3.4]", "[1:2:3:4:5:6:1.2.3.4]", "[::ffff:1.2.3]", "[::ffff:1.2.3.4.5]",
    "[12345::]", "[::g]", "[1:::2]", "[::1:2:3:4:5:6:7]", "[1:2:3:4::5:6:7]", "[::%31]",
    "exampl\u0435.com", "xn--80ak6aa92e.com", "example\u3002com", "example.com\u200b",
    "EXAMPLE.COM", "a-b.c-d", "-", ".", "..", "a.", "8.8.8.8", "192.0.2.1", "198.51.100.7",
    "1.2.3.4.5.6", "0.0.0.0.0", "example.0X10", "a.0xg", "0x.example", "2130706433",
    "017700000001", "0x7f000001", "1.1", "127.1", "[::1]:", "[v7.abc]", "example.com.example",
    "XN--CAF-DMA.example", "[1:2:3:4:5:6:7:8::]", "[::1:2:3:4:5:6:7:8]", "[1:2:3:4::5:6:7:8]",
    "[1:2:3:4:5:6::1.2.3.4]", "[1::2:3:4:5:6:1.2.3.4]", "[1:2:3:4:5::1.2.3.4]", "[::ffff:c000:201]",
    "[::c000:201]", "[::]", "[::ffff:203.0.113.5]", "[2001:db8::1]", "[64:ff9b::c000:201]",
    "[::2]", "[::1:0:0:1]", ("x" * 63 + ".") * 3 + "y" * 61, ("x" * 63 + ".") * 3 + "y" * 62,
]
PORTS = ["", "", "", ":80", ":0", ":65535", ":65536", ":", ":00080", ":123456", ":-1", ":+80",
         ":8 0", ":0x50", ":\uff18\uff10", "::80", ":443", ":99999", ":00000", ":1:2", ":80a", ":1"]
QUEUES = ["", "", "/", "/a", "?q", "#f", "/a?b#c", "/a#b#c", "/%zz", "/%4", "/%41", "/[x]", "/\\evil",
          "/a b", "/a\tb", "/a\nb", "/\u00e9", "?a=<script>", "/a\"b", "/a{b}", "/a|b", "/a^b", "/`",
          "#\u0000", "/..%2f..", "/@evil.example", "?@evil", "#@evil", "/%00", "/a\u202eb",
          "/../../x", "//evil.example", "?x#y?z/w", "/%", "/%%41", "/~user", "/a;b=c,d",
          "?a[]=1", "#a]", "/'", "/(x)", "/*", "/a+b", "/%C3%A9", "/a\x7f", "/\u00a0",
          "#\\", "?\\", "/a:b@c", "/" + "a" * 2100, "/" + "a" * 2020]
BLANCS_BORD = ["", "", "", " ", "\t", "\n", "\r\n", "\f", "\v", "\u00a0", "\ufeff", "\u2028",
               "\u3000", "\x00", "\x1f", "\u200b", "\x85", " \t\r\n\f"]
ALPHABET = list("aZ09.-_~:/?#[]@!$&'()*+,;=%\\ \t\n\r\x0b\x00\x7f\"<>^`{|}") + [
    "\u00e9", "\u202e", "\u200b", "\ufeff", "\u00a0", "\u2028", "\U000e0041", "\u200d"]
NOMS = ["partage.txt", "partage.txt", "partage.txt", "X.TXT", ".txt", "txt", "x.txt.bin", "x.t\u0445t",
        "a.text"]


def entree_lien(r):
    return (r.choice(BLANCS_BORD) + r.choice(SCHEMAS) + r.choice(USERS) + r.choice(HOTES)
            + r.choice(PORTS) + r.choice(QUEUES) + r.choice(BLANCS_BORD))


def muter(s, r):
    s = list(s)
    for _ in range(r.randint(1, 3)):
        op = r.randrange(3)
        i = r.randrange(len(s) + 1)
        if op == 0:
            s.insert(i, r.choice(ALPHABET))
        elif op == 1 and i < len(s):
            del s[i]
        elif i < len(s):
            s[i] = r.choice(ALPHABET)
    return "".join(s)


def octets_texte(r):
    """Cas de texte : UTF-8 invalide, marques, bornes de taille."""
    choix = r.randrange(6)
    if choix == 0:
        return r.choice([b"\xc0\xaf", b"\xe0\x80\xaf", b"\xf0\x80\x80\xaf", b"\xed\xa0\x80",
                         b"\xf4\x90\x80\x80", b"abc\xff", b"\xc3"])
    if choix == 1:
        return r.choice([b"\xef\xbb\xbf\xef\xbb\xbfhttps://example.com/", b"\xef\xbb\xbf",
                         b"\xfe\xffh\x00", b"\xef\xbb\xbf  https://example.com/  "])
    if choix == 2:
        n = r.choice([65533, 65534, 65535, 65536, 65537])
        marque = r.choice([b"", b"\xef\xbb\xbf"])
        return marque + b"a" * (n - len(marque))
    if choix == 3:
        # Caractère de trois octets à cheval sur la borne de 64 Kio.
        return b"a" * 65534 + "\u20ac".encode()
    if choix == 4:
        return "".join(r.choice(ALPHABET) for _ in range(r.randint(0, 20))).encode()
    return r.choice(["Regarde : https://example.com/", "https://example.com/\nsuite",
                     "https://a.example/ https://b.example/", ""]).encode()


def segments(octets):
    """Segments de vecteurs.json : utf8 si possible, hex sinon ; grandes répétitions compactées."""
    try:
        texte = octets.decode("utf-8")
    except UnicodeDecodeError:
        return [{"hex": octets.hex()}]
    m = re.fullmatch(r"(\ufeff?)(a{100,})(.*)", texte, re.S)
    if m:
        seg = []
        if m.group(1):
            seg.append({"utf8": m.group(1)})
        seg.append({"utf8": "a", "repeat": len(m.group(2))})
        if m.group(3):
            seg.append({"utf8": m.group(3)})
        return seg
    m = re.fullmatch(r"(.*?)(a{100,})(.*)", texte, re.S)
    if m:
        seg = [{"utf8": m.group(1)}] if m.group(1) else []
        seg.append({"utf8": "a", "repeat": len(m.group(2))})
        if m.group(3):
            seg.append({"utf8": m.group(3)})
        return seg
    return [{"utf8": texte}]


def refuse_par_barriere(*chaines):
    return any(BARRIERE.search(c) or "\u2014" in c for c in chaines if c)


def plages_cachees():
    plages, debut, prec = [], None, None
    for cp in range(0x110000):
        # U+FFFD est le signe de remplacement lui-même : gardé, mais indiscernable ici.
        if 0xD800 <= cp <= 0xDFFF or cp == 0xFFFD:
            continue
        if oracle.affichage(chr(cp)) == oracle.REMPLACEMENT:
            if debut is not None and cp == prec + 1:
                prec = cp
                continue
            if debut is not None:
                plages.append([debut, prec])
            debut = prec = cp
    plages.append([debut, prec])
    return plages


def main():
    p = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    p.add_argument("--sortie", default=str(ICI / "corpus.json"))
    a = p.parse_args()
    r = random.Random(GRAINE)
    cas, vus = [], set()
    compte = {k: 0 for k in QUOTAS}
    while any(compte[k] < QUOTAS[k] for k in QUOTAS):
        tirage = r.randrange(10)
        if tirage < 3:
            # Adresse plausible : schéma et hôte bien formés le plus souvent (liens).
            texte = (r.choice(["", "", " ", "\n"]) + r.choice(["http://", "https://", "HTTP://"])
                     + r.choice(HOTES) + r.choice(["", "", ":80", ":8443", ":00080", ":0"])
                     + r.choice(["", "/", "/a?b#c", "/%41", "/(x)", "?q=1", "/@x"]))
            octets = texte.encode("utf-8")
        elif tirage < 6:
            texte = entree_lien(r)
            if r.randrange(3) == 0:
                texte = muter(texte, r)
            octets = texte.encode("utf-8")
        elif tirage < 8:
            octets = octets_texte(r)
        else:
            octets = muter(entree_lien(r), r).encode("utf-8")
        nom = r.choice(NOMS)
        cle = (nom, octets)
        if cle in vus:
            continue
        attendu = oracle.classer(nom, octets)
        if compte[attendu["kind"]] >= QUOTAS[attendu["kind"]]:
            continue
        brut = octets.decode("utf-8", errors="replace")
        if refuse_par_barriere(brut, attendu.get("url"), attendu.get("host"), attendu.get("text")):
            continue
        vus.add(cle)
        compte[attendu["kind"]] += 1
        e = {"kind": attendu["kind"]}
        if attendu["kind"] == "text":
            e["text"] = segments(attendu["text"].encode("utf-8"))
        elif attendu["kind"] == "link":
            e["url"] = segments(attendu["url"].encode("utf-8"))
            e["host"] = attendu["host"]
        cas.append({"id": f"corpus-{len(cas):03d}", "name": nom, "content": segments(octets),
                    "expected": e})
    sortie = {
        "format": "vorqalux-contenu-livre-corpus-1",
        "origine": "engendré par genere_corpus.py (graine 0x0019) ; attendus de oracle.py ; ne pas "
                   "retoucher à la main, relancer le générateur",
        "unicode": oracle.UNICODE_EPINGLE,
        "hidden": plages_cachees(),
        "classification": cas,
    }
    tete = {k: v for k, v in sortie.items() if k not in ("hidden", "classification")}
    lignes = ["{"] + [f"{json.dumps(k)}: {json.dumps(v, ensure_ascii=True)}," for k, v in tete.items()]
    lignes.append(f'"hidden": {json.dumps(sortie["hidden"])},')
    lignes.append('"classification": [')
    lignes += [json.dumps(c, ensure_ascii=True) + ("," if i + 1 < len(cas) else "")
               for i, c in enumerate(cas)]
    lignes += ["]", "}"]
    texte = "\n".join(lignes)
    json.loads(texte)
    if refuse_par_barriere(texte):
        print("forme refusée par la barrière dans la sortie")
        return 1
    Path(a.sortie).write_text(texte + "\n", encoding="ascii", newline="\n")
    sortes = {}
    for c in cas:
        sortes[c["expected"]["kind"]] = sortes.get(c["expected"]["kind"], 0) + 1
    print(f"{len(cas)} cas ({sortes}), {len(sortie['hidden'])} plages cachées -> {a.sortie}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
