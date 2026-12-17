"""Ajoute les légendes au schéma explicatif (illustration sans texte) : une image par langue.

Usage : legender.py ILLUSTRATION DOSSIER_DE_SORTIE
Sortie : schema-fr.png et schema-en.png, 2560 x 1440, RVB sans transparence.
"""
import os
import sys

from PIL import Image, ImageDraw, ImageFont

SRC, OUT = sys.argv[1], sys.argv[2]
W, H = 2560, 1440
DEEP = (7, 24, 39)
BLUE = (67, 221, 255)
WHITE = (241, 245, 249)
MUTED = (166, 187, 208)
# Police du système (pile système de la charte) : Segoe UI sous Windows.
FONTS = os.path.join(os.environ.get("WINDIR", ""), "Fonts")
BOLD = os.path.join(FONTS, "segoeuib.ttf")
REG = os.path.join(FONTS, "segoeui.ttf")

TEXTS = {
    "fr": {
        "title": "Vos fichiers voyagent par la lumière",
        "steps": [
            ("1", "Un écran affiche le fichier", "sous forme d'images qui changent très vite"),
            ("2", "La lumière porte les données", "aucune liaison radio nécessaire\nau transfert, aucun câble"),
            ("3", "Une caméra les lit", "le fichier est reconstruit puis vérifié"),
        ],
        "foot": "Sans réseau. Sans câble. Sans compte.",
    },
    "en": {
        "title": "Your files travel as light",
        "steps": [
            ("1", "A screen shows the file", "as images that change very fast"),
            ("2", "Light carries the data", "no radio link needed\nfor the transfer, no cable"),
            ("3", "A camera reads it", "the file is rebuilt, then verified"),
        ],
        "foot": "No network. No cable. No account.",
    },
}


def font(path, size):
    return ImageFont.truetype(path, size)


def centered(draw, cx, y, text, f, fill):
    w = draw.textlength(text, font=f)
    draw.text((cx - w / 2, y), text, font=f, fill=fill)


def build(lang):
    t = TEXTS[lang]
    src = Image.open(SRC).convert("RGB")
    # L'illustration (16:9) remplit la largeur ; les légendes vont dans ses marges vides.
    img = src.resize((W, H), Image.LANCZOS)
    d = ImageDraw.Draw(img)
    centered(d, W / 2, 96, t["title"], font(BOLD, 104), WHITE)
    # Colonnes : téléphone à gauche, faisceau au centre, ordinateur à droite.
    xs = [int(W * 0.195), int(W * 0.50), int(W * 0.79)]
    y0 = 1045
    for (num, head, sub), cx in zip(t["steps"], xs):
        r = 44
        d.ellipse((cx - r, y0 - r, cx + r, y0 + r), outline=BLUE, width=5)
        centered(d, cx, y0 - 38, num, font(BOLD, 56), BLUE)
        centered(d, cx, y0 + 70, head, font(BOLD, 54), WHITE)
        # Sous-titre sur une ou deux lignes (« \n ») : une ligne trop longue toucherait la colonne voisine.
        for i, line in enumerate(sub.split("\n")):
            centered(d, cx, y0 + 146 + i * 52, line, font(REG, 40), MUTED)
    centered(d, W / 2, 1330, t["foot"], font(BOLD, 52), BLUE)
    assert img.size == (W, H) and img.mode == "RGB"
    img.save(f"{OUT}/schema-{lang}.png", optimize=True)
    print("ok", lang)


for lang in TEXTS:
    build(lang)
