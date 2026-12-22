#!/usr/bin/env python3
"""Oracle indépendant de la règle de reconnaissance du contenu livré (ADR 0019).

Réécrit la règle de docs/adr/0019-textes-et-liens-partages.md (« Décision proposée », point 1)
sans reprendre le code Rust (crates/rx/src/delivered.rs) : le lien est reconnu par expressions
régulières construites depuis la grammaire de la RFC 3986 et la RFC 4291, l'IPv6 par
l'énumération des formes de la RFC 3986 (« IPv6address ») puis le module `ipaddress` pour les
plages qui cachent une IPv4 ; l'affichage par une table des catégories Cc et Cf épinglée à
Unicode 16.0.0 (CF_PLAGES), écrite ici d'après `unicodedata` et non lue dans le code Rust. Il
relit vecteurs.json (même dossier) et corpus.json (cas engendrés par genere_corpus.py), et
confronte ses résultats aux résultats attendus ; les mêmes fichiers sont relus par l'essai Rust
crates/rx/tests/contenu_livre.rs. Lancé par tools/ci.sh.

Indépendant de la version du Python qui le lance : la vérité est la table épinglée. Si
`unicodedata.unidata_version` est la version épinglée, la table est en plus confrontée à
`unicodedata` sur tous les points de code (écart : échec) ; sinon ce contrôle est sauté, dit en
une ligne, sans faire échouer l'oracle.

Usage :
    python -I -X utf8 crates/rx/tests/contenu_livre/oracle.py --check [FICHIER.json ...]

Code de retour : 0 si tous les cas concordent, 1 sinon, 2 pour une entrée illisible.
Bibliothèque standard seulement ; aucune écriture, aucun accès réseau.
"""

import argparse
import ipaddress
import json
import re
import unicodedata
import sys
from pathlib import Path

MAX_TEXTE = 65536
MAX_LIEN = 2048
REMPLACEMENT = "�"

# --- RFC 3986 ---------------------------------------------------------------------------------
NON_RESERVE = r"[A-Za-z0-9\-._~]"
POURCENT = r"%[0-9A-Fa-f]{2}"
SOUS_DELIM = r"[!$&'()*+,;=]"
PCHAR = rf"(?:{NON_RESERVE}|{POURCENT}|{SOUS_DELIM}|[:@])"
CHEMIN = rf"(?:/{PCHAR}*)*"
REQUETE = rf"(?:{PCHAR}|[/?])*"

OCTET = r"(?:25[0-5]|2[0-4][0-9]|1[0-9][0-9]|[1-9][0-9]|[0-9])"
IPV4 = rf"{OCTET}\.{OCTET}\.{OCTET}\.{OCTET}"
H16 = r"[0-9A-Fa-f]{1,4}"
LS32 = rf"(?:{H16}:{H16}|{IPV4})"
# Les neuf formes de « IPv6address » de la RFC 3986, § 3.2.2.
IPV6 = "|".join([
    rf"(?:{H16}:){{6}}{LS32}",
    rf"::(?:{H16}:){{5}}{LS32}",
    rf"(?:{H16})?::(?:{H16}:){{4}}{LS32}",
    rf"(?:(?:{H16}:){{0,1}}{H16})?::(?:{H16}:){{3}}{LS32}",
    rf"(?:(?:{H16}:){{0,2}}{H16})?::(?:{H16}:){{2}}{LS32}",
    rf"(?:(?:{H16}:){{0,3}}{H16})?::{H16}:{LS32}",
    rf"(?:(?:{H16}:){{0,4}}{H16})?::{LS32}",
    rf"(?:(?:{H16}:){{0,5}}{H16})?::{H16}",
    rf"(?:(?:{H16}:){{0,6}}{H16})?::",
])

# Nom d'hôte : libellés de 1 à 63 caractères, lettres, chiffres et tirets, sans tiret de bord.
LIBELLE = r"[A-Za-z0-9](?:[A-Za-z0-9\-]{0,61}[A-Za-z0-9])?"
NOM = rf"{LIBELLE}(?:\.{LIBELLE})*"

RE_LIEN = re.compile(
    rf"(?P<schema>[Hh][Tt][Tt][Pp][Ss]?)://"
    rf"(?P<hote>\[(?:{IPV6})\]|{NOM})"
    rf"(?::(?P<port>[0-9]{{1,5}}))?"
    rf"(?P<reste>{CHEMIN}(?:\?{REQUETE})?(?:#{REQUETE})?)"
)
RE_IPV4 = re.compile(IPV4)
# Hôte montré seul : A à Z ramenées en a à z, aucune règle Unicode ; l'adresse garde sa casse.
MINUSCULES_ASCII = {o: o + 0x20 for o in range(0x41, 0x5B)}


def lien(texte):
    """(url, hôte à montrer) ou None."""
    s = texte.strip(" \t\n\r\f")
    if len(s.encode("utf-8")) > MAX_LIEN:
        return None
    if any(not (0x21 <= ord(c) <= 0x7E) for c in s):
        return None
    m = RE_LIEN.fullmatch(s)
    if not m:
        return None
    hote = m.group("hote")
    if m.group("port") is not None and not 1 <= int(m.group("port")) <= 65535:
        return None
    if hote.startswith("["):
        valeur = int(ipaddress.IPv6Address(hote[1:-1]))
        # ::ffff:0:0/96 (IPv4 projetée) et ::/96 (IPv4 compatible, :: compris), sauf ::1.
        if valeur >> 32 == 0xFFFF or (valeur >> 32 == 0 and valeur != 1):
            return None
    else:
        if len(hote) > 253:
            return None
        dernier = hote.split(".")[-1]
        if (dernier.isdigit() or dernier.lower().startswith("0x")) and not RE_IPV4.fullmatch(hote):
            return None
    url = m.group("schema").lower() + s[len(m.group("schema")):]
    return url, hote.translate(MINUSCULES_ASCII)


def classer(nom, octets):
    if not nom.lower().endswith(".txt") or len(octets) > MAX_TEXTE:
        return {"kind": "file"}
    if octets.startswith(b"\xef\xbb\xbf"):
        octets = octets[3:]
    try:
        texte = octets.decode("utf-8", errors="strict")
    except UnicodeDecodeError:
        return {"kind": "file"}
    trouve = lien(texte)
    if trouve:
        return {"kind": "link", "url": trouve[0], "host": trouve[1]}
    return {"kind": "text", "text": texte}


# Affichage : catégories Cc (U+0000 à U+001F, U+007F à U+009F) et Cf, plus toute la plage des
# caractères d'étiquette U+E0000 à U+E007F, sauf trois caractères de format gardés (émojis
# composés, persan, césure). Table Cf épinglée : relevé de unicodedata 16.0.0 (Python 3.14).
UNICODE_EPINGLE = "16.0.0"
CF_PLAGES = [
    (0x00AD, 0x00AD), (0x0600, 0x0605), (0x061C, 0x061C), (0x06DD, 0x06DD), (0x070F, 0x070F),
    (0x0890, 0x0891), (0x08E2, 0x08E2), (0x180E, 0x180E), (0x200B, 0x200F), (0x202A, 0x202E),
    (0x2060, 0x2064), (0x2066, 0x206F), (0xFEFF, 0xFEFF), (0xFFF9, 0xFFFB), (0x110BD, 0x110BD),
    (0x110CD, 0x110CD), (0x13430, 0x1343F), (0x1BCA0, 0x1BCA3), (0x1D173, 0x1D17A),
    (0xE0001, 0xE0001), (0xE0020, 0xE007F),
]
CF = {cp for a, b in CF_PLAGES for cp in range(a, b + 1)}
GARDES = {"\u00ad", "\u200c", "\u200d"}


def est_cc(o):
    return o < 0x20 or 0x7F <= o <= 0x9F


def cache(c):
    if c in GARDES:
        return False
    o = ord(c)
    return est_cc(o) or o in CF or 0xE0000 <= o <= 0xE007F


def controle_unicodedata():
    """Table épinglée contre unicodedata, seulement si les versions d'Unicode sont égales."""
    vivante = unicodedata.unidata_version
    if vivante != UNICODE_EPINGLE:
        print(f"contrôle de la table épinglée contre unicodedata SAUTÉ : Unicode {vivante} dans ce "
              f"Python ({sys.version.split()[0]}), table épinglée {UNICODE_EPINGLE}")
        return 0
    for cp in range(0x110000):
        if 0xD800 <= cp <= 0xDFFF:
            continue
        cat = unicodedata.category(chr(cp))
        if (cat == "Cf") != (cp in CF) or (cat == "Cc") != est_cc(cp):
            print(f"ÉCHEC table épinglée : U+{cp:04X} est {cat} pour unicodedata {vivante}")
            return 1
    print(f"table épinglée identique à unicodedata {vivante} (Cc et Cf, tous les points de code)")
    return 0


def affichage(texte):
    sortie = []
    for i, c in enumerate(texte):
        if c in "\n\t" or (c == "\r" and texte[i + 1:i + 2] == "\n"):
            sortie.append(c)
        elif cache(c):
            sortie.append(REMPLACEMENT)
        else:
            sortie.append(c)
    return "".join(sortie)


def segments(liste):
    out = bytearray()
    for s in liste:
        un = s["utf8"].encode("utf-8") if "utf8" in s else bytes.fromhex(s["hex"])
        out += un * s.get("repeat", 1)
    return bytes(out)


def chaine(v):
    return v if isinstance(v, str) else segments(v).decode("utf-8")


def verifier(chemin):
    try:
        v = json.loads(Path(chemin).read_text(encoding="utf-8"))
    except (OSError, ValueError) as e:
        print(f"vecteurs illisibles : {e}")
        return 2
    echecs = 0
    cas = v["classification"]
    for c in cas:
        e = c["expected"]
        attendu = {"kind": e["kind"]}
        if e["kind"] == "text":
            attendu["text"] = chaine(e["text"])
        elif e["kind"] == "link":
            attendu["url"] = chaine(e["url"])
            attendu["host"] = chaine(e["host"])
        obtenu = classer(c["name"], segments(c["content"]))
        if obtenu != attendu:
            echecs += 1
            court = {k: (x[:80] + "…" if isinstance(x, str) and len(x) > 80 else x) for k, x in obtenu.items()}
            print(f"ÉCHEC {c['id']} : obtenu {court}")
    affi = v.get("display", [])
    for c in affi:
        if affichage(chaine(c["input"])) != chaine(c["expected"]):
            echecs += 1
            print(f"ÉCHEC {c['id']} (affichage)")
    total = len(cas) + len(affi)
    print(f"{Path(chemin).name} : {total - echecs}/{total} cas concordants ({len(cas)} de "
          f"classification, {len(affi)} d'affichage)")
    plages = v.get("hidden")
    if plages is not None:
        if v.get("unicode") != UNICODE_EPINGLE:
            print(f"ÉCHEC {Path(chemin).name} : plages pour Unicode {v.get('unicode')}, "
                  f"table épinglée {UNICODE_EPINGLE}")
            return 1
        dedans = set()
        for a, b in plages:
            dedans.update(range(a, b + 1))
        for cp in range(0x110000):
            if 0xD800 <= cp <= 0xDFFF or cp == 0xFFFD:
                continue
            if (affichage(chr(cp)) == REMPLACEMENT) != (cp in dedans):
                print(f"ÉCHEC {Path(chemin).name} : plages cachées, premier écart U+{cp:04X}")
                return 1
        print(f"{Path(chemin).name} : plages cachées conformes à la table épinglée "
              f"(Unicode {UNICODE_EPINGLE}, tous les points de code)")
    return 1 if echecs else 0


def main():
    p = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    p.add_argument("--check", action="store_true", required=True)
    p.add_argument("fichiers", nargs="*", default=[str(Path(__file__).with_name("vecteurs.json")),
                                                   str(Path(__file__).with_name("corpus.json"))])
    a = p.parse_args()
    codes = [verifier(f) for f in a.fichiers]
    codes.append(controle_unicodedata())
    return max(codes)


if __name__ == "__main__":
    sys.exit(main())
