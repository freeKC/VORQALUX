"""Contrôle le contenu de la fiche Google Play (textes et images). Rend 0 si tout est conforme.

Usage : python verifier.py      (seule dépendance hors bibliothèque standard : Pillow)
"""

import codecs
import json
import os
import re
import sys

from PIL import Image

ICI = os.path.dirname(os.path.abspath(__file__))
RACINE = os.path.normpath(os.path.join(ICI, "..", "..", ".."))
LANGUES = ["fr-FR", "en-US"]
LIMITES = {"title": 30, "shortDescription": 80, "fullDescription": 4000}
LIMITE_NOTES = 500

TIRETS_INTERDITS = {"\u2014": "tiret cadratin U+2014", "\u2013": "tiret demi-cadratin U+2013"}

# Mots de réclame (toute la fiche et les notes), insensibles à la casse.
RECLAME = [
    r"meilleure?s?", r"r[ée]volutionnaires?", r"ultimes?", r"n\s*°\s*1", r"num[ée]ro\s+(un|1)",
    r"incroyables?", r"exceptionnel(le)?s?", r"in[ée]gal[ée]e?s?", r"le\s+plus\s+rapide",
    r"best", r"revolutionary", r"ultimate", r"#\s*1", r"number\s+one", r"amazing", r"fastest",
    r"unbeatable", r"world'?s\s+first",
]
# Marques de tiers et termes promotionnels interdits dans le titre et la description courte.
MARQUES_COURTES = [
    r"android", r"google", r"play", r"windows", r"microsoft", r"wi-?fi", r"bluetooth", r"apple",
    r"iphone", r"ios", r"github", r"samsung", r"galaxy", r"gratuite?s?", r"free",
]
# Mentions interdites par le propriétaire dans ses fiches et son dépôt, codées en ROT13 pour
# que ce fichier ne les contienne pas lui-même ; les deux premières sont sensibles à la casse.
MENTIONS = [
    "VN",
    "NV",
    "vagryyvtrapr negvsvpvryyr",
    "negvsvpvny vagryyvtrapr",
    "pynhqr",
    "naguebcvp",
    "pungtcg",
    "tcg",
    "trzvav",
    "pbcvybg",
    "bcranv",
    "yyz",
    "nffvfgnag",
]
MENTIONS = [r"\s+".join(codecs.decode(m, "rot13").split()) for m in MENTIONS]
# Adresse de contact publique du projet, admise dans la seule politique de confidentialité (une
# politique sans contact serait refusée) ; toute autre adresse, et celle-ci partout ailleurs, reste
# une erreur.
CONTACT_PUBLIC = "@".join(["helpdesk", "aprogsys.com"])
EMAIL = re.compile(r"[\w.+-]+@[\w-]+(\.[\w-]+)+")
IPV4 = re.compile(r"(?<![\d.])(\d{1,3}\.){3}\d{1,3}(?![\d.])")
IPV6 = re.compile(r"(?<![\w:])([0-9A-Fa-f]{1,4}:){2,7}[0-9A-Fa-f]{1,4}(?![\w:])")

erreurs = []


def erreur(msg):
    erreurs.append(msg)
    print("ÉCHEC  " + msg)


def ok(msg):
    print("ok     " + msg)


def mots(motifs, texte, sensible=False):
    trouves = []
    for m in motifs:
        if re.search(r"(?<![\w#])" + m + r"(?!\w)", texte, 0 if sensible else re.IGNORECASE):
            trouves.append(m)
    return trouves


def tiret_phrase(texte):
    """« - » entouré d'espaces dans une phrase (une puce « - » en début de ligne est permise)."""
    fautes = []
    for n, ligne in enumerate(texte.split("\n"), 1):
        corps = re.sub(r"^\s*- ", "", ligne)
        if re.search(r"(^|\s)-(\s|$)", corps):
            fautes.append(n)
    return fautes


def controle_texte(nom, texte, phrases=True, admises=()):
    for c, lib in TIRETS_INTERDITS.items():
        if c in texte:
            erreur(f"{nom} : {lib}")
    if phrases:
        fautes = tiret_phrase(texte)
        if fautes:
            erreur(f"{nom} : « - » entouré d'espaces, lignes {fautes}")
    for adresse in sorted({m.group(0).rstrip(".") for m in EMAIL.finditer(texte)} - set(admises)):
        erreur(f"{nom} : adresse e-mail ({adresse})")
    if IPV4.search(texte) or IPV6.search(texte):
        erreur(f"{nom} : adresse IP")
    interdites = mots(MENTIONS[:2], texte, sensible=True) + mots(MENTIONS[2:], texte)
    if interdites:
        erreur(f"{nom} : mention interdite {interdites}")


def fiches():
    for lg in LANGUES:
        chemin = os.path.join(ICI, "fiches", lg + ".json")
        if not os.path.isfile(chemin):
            erreur(f"fiche {lg} absente")
            continue
        with open(chemin, encoding="utf-8") as f:
            d = json.load(f)
        if set(d) != set(LIMITES):
            erreur(f"fiche {lg} : clés {sorted(d)} au lieu de {sorted(LIMITES)}")
            continue
        for cle, lim in LIMITES.items():
            v = d[cle]
            if not v.strip():
                erreur(f"fiche {lg} {cle} : vide")
            elif len(v) > lim:
                erreur(f"fiche {lg} {cle} : {len(v)} caractères > {lim}")
            else:
                ok(f"fiche {lg} {cle} : {len(v)} / {lim} caractères")
            controle_texte(f"fiche {lg} {cle}", v)
            r = mots(RECLAME, v)
            if r:
                erreur(f"fiche {lg} {cle} : mot de réclame {r}")
        if not d["title"].startswith("VORQALUX"):
            erreur(f"fiche {lg} : le titre ne commence pas par VORQALUX")
        for cle in ("title", "shortDescription"):
            m = mots(MARQUES_COURTES, d[cle])
            if m:
                erreur(f"fiche {lg} {cle} : marque ou terme interdit {m}")
        ok(f"fiche {lg} : tirets, réclame, marques, e-mail, IP, mentions interdites contrôlés")


def notes():
    for lg in LANGUES:
        chemin = os.path.join(ICI, "notes", lg + ".txt")
        if not os.path.isfile(chemin):
            erreur(f"notes {lg} absentes")
            continue
        with open(chemin, encoding="utf-8") as f:
            t = f.read().rstrip("\n")
        if not t.strip() or len(t) > LIMITE_NOTES:
            erreur(f"notes {lg} : {len(t)} caractères (1 à {LIMITE_NOTES})")
        else:
            ok(f"notes {lg} : {len(t)} / {LIMITE_NOTES} caractères")
        controle_texte(f"notes {lg}", t)
        r = mots(RECLAME, t)
        if r:
            erreur(f"notes {lg} : mot de réclame {r}")


def autres_textes():
    chemins = [os.path.join(RACINE, "docs", "PRIVACY.md"), os.path.join(RACINE, "docs", "PRIVACY.fr.md")]
    for base, _, fichiers in os.walk(ICI):
        for n in fichiers:
            if n.endswith((".md", ".py")):
                chemins.append(os.path.join(base, n))
    for c in sorted(chemins):
        nom = os.path.relpath(c, RACINE).replace(os.sep, "/")
        if not os.path.isfile(c):
            erreur(f"{nom} absent")
            continue
        with open(c, encoding="utf-8") as f:
            t = f.read()
        # Les scripts contiennent des soustractions et ce fichier les listes de motifs.
        if c.endswith(".py"):
            for ch, lib in TIRETS_INTERDITS.items():
                if ch in t:
                    erreur(f"{nom} : {lib}")
            continue
        avant = len(erreurs)
        controle_texte(nom, t, admises=(CONTACT_PUBLIC,) if nom.startswith("docs/PRIVACY") else ())
        if len(erreurs) == avant:
            ok(f"{nom} : tirets, e-mail, IP, mentions interdites contrôlés")


def sans_transparence(im):
    """Ni canal alpha ni couleur transparente déclarée (captures et image de présentation)."""
    return "transparency" not in im.info and im.mode in ("RGB", "L", "P")


def images():
    racine = os.path.join(ICI, "images")
    phones = 0
    for base, _, fichiers in os.walk(racine):
        for n in sorted(fichiers):
            c = os.path.join(base, n)
            rel = os.path.relpath(c, ICI).replace(os.sep, "/")
            if not n.lower().endswith(".png"):
                erreur(f"{rel} : pas un PNG")
                continue
            with Image.open(c) as im:
                im.load()
                if im.format != "PNG":
                    erreur(f"{rel} : format {im.format}")
                w, h = im.size
                if rel.startswith("images/phone/"):
                    phones += 1
                    if not (320 <= min(w, h) and max(w, h) <= 3840):
                        erreur(f"{rel} : côtés {w} x {h} hors de 320 à 3840")
                    elif max(w, h) > 2 * min(w, h):
                        erreur(f"{rel} : rapport {max(w, h) / min(w, h):.3f} > 2")
                    elif not sans_transparence(im):
                        erreur(f"{rel} : transparence (mode {im.mode})")
                    else:
                        ok(f"{rel} : {w} x {h}, rapport {max(w, h) / min(w, h):.3f}, {im.mode} sans transparence")
                elif rel.startswith("images/feature-graphic/"):
                    if (w, h) != (1024, 500):
                        erreur(f"{rel} : {w} x {h} au lieu de 1024 x 500")
                    elif not sans_transparence(im):
                        erreur(f"{rel} : transparence (mode {im.mode})")
                    else:
                        ok(f"{rel} : 1024 x 500, {im.mode} sans transparence")
                elif rel.startswith("images/icone/"):
                    if (w, h) != (512, 512):
                        erreur(f"{rel} : {w} x {h} au lieu de 512 x 512")
                    elif im.mode != "RGBA":
                        erreur(f"{rel} : mode {im.mode} au lieu de RGBA (PNG 32 bits)")
                    else:
                        ok(f"{rel} : 512 x 512, RGBA 32 bits")
                else:
                    erreur(f"{rel} : emplacement inattendu")
    if phones < 2:
        erreur(f"captures de téléphone : {phones} (2 au moins)")
    for lg in LANGUES:
        if not os.path.isfile(os.path.join(racine, "feature-graphic", lg, "01-presentation.png")):
            erreur(f"image de présentation {lg} absente")
    if not os.path.isfile(os.path.join(racine, "icone", "icone-512.png")):
        erreur("icône 512 absente")


def main():
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(encoding="utf-8")
    fiches()
    notes()
    autres_textes()
    images()
    print(f"\n{len(erreurs)} échec(s)" if erreurs else "\nTout est conforme.")
    return 1 if erreurs else 0


if __name__ == "__main__":
    sys.exit(main())
