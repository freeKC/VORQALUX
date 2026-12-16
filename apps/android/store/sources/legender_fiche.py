"""Légende les deux schémas de la fiche de boutique (illustrations sans texte), en portrait
1440 x 2560, une image par langue :

  01 : le principe, de téléphone à téléphone (titre, trois temps numérotés) ;
  02 : les combinaisons d'appareils (téléphone ou ordinateur, dans les deux sens).

Usage : legender_fiche.py DOSSIER_DES_SOURCES DOSSIER_DE_SORTIE
Sources attendues : schema-telephone-telephone.png (9:16) et schema-combinaisons.png (2:3).
Sortie : principe-fr.png, principe-en.png, appareils-fr.png, appareils-en.png (RVB opaque).
"""
import os
import sys

from PIL import Image, ImageChops, ImageDraw, ImageFont

SRC, OUT = sys.argv[1], sys.argv[2]
W, H = 1440, 2560
BLUE = (67, 221, 255)
WHITE = (241, 245, 249)
MUTED = (166, 187, 208)
# Police du système (pile système de la charte) : Segoe UI sous Windows.
FONTS = os.path.join(os.environ.get("WINDIR", ""), "Fonts")
BOLD = os.path.join(FONTS, "segoeuib.ttf")
REG = os.path.join(FONTS, "segoeui.ttf")

PRINCIPE = {
    "fr": {
        "title": ["Vos fichiers voyagent", "par la lumière"],
        "steps": ["Un écran affiche le fichier", "La lumière porte les données", "Une caméra le lit et le vérifie"],
        "foot": "Sans réseau. Sans câble. Sans compte.",
    },
    "en": {
        "title": ["Your files travel", "as light"],
        "steps": ["A screen shows the file", "Light carries the data", "A camera reads and verifies it"],
        "foot": "No network. No cable. No account.",
    },
}
# Pastilles posées à côté de l'émetteur, du faisceau et du récepteur (fractions de l'image).
PRINCIPE_BADGES = [(0.075, 0.272), (0.290, 0.415), (0.215, 0.640)]

APPAREILS = {
    "fr": {
        "title": ["Entre tous", "vos appareils"],
        "sub": "Téléphone ou ordinateur, dans les deux sens",
        "rows": ["De téléphone à téléphone", "Du téléphone à l'ordinateur", "De l'ordinateur au téléphone"],
        "foot": "Il suffit d'un écran et d'une caméra.",
    },
    "en": {
        "title": ["Between all", "your devices"],
        "sub": "Phone or computer, in both directions",
        "rows": ["From phone to phone", "From phone to computer", "From computer to phone"],
        "foot": "All it takes is a screen and a camera.",
    },
}
# Les trois bandes de l'illustration sont redécoupées puis empilées avec le même écart, pour
# laisser la place d'une légende sous chacune.
APPAREILS_FIRST_ROW_TOP = 560
APPAREILS_ROW_GAP = 104


def font(path, size):
    return ImageFont.truetype(path, size)


def centered(draw, cx, y, text, f, fill):
    w = draw.textlength(text, font=f)
    draw.text((cx - w / 2, y), text, font=f, fill=fill)


def badge(draw, cx, cy, num, bg, r=46):
    draw.ellipse((cx - r, cy - r, cx + r, cy + r), fill=bg, outline=BLUE, width=5)
    f = font(BOLD, 58)
    w = draw.textlength(num, font=f)
    draw.text((cx - w / 2, cy - 41), num, font=f, fill=BLUE)


def save(img, name):
    assert img.size == (W, H) and img.mode == "RGB"
    img.save(os.path.join(OUT, name), optimize=True)
    print("ok", name)


def principe(lang):
    t = PRINCIPE[lang]
    src = Image.open(os.path.join(SRC, "schema-telephone-telephone.png")).convert("RGB")
    bg = src.getpixel((4, 4))
    img = src.resize((W, H), Image.LANCZOS)
    d = ImageDraw.Draw(img)
    for i, line in enumerate(t["title"]):
        centered(d, W / 2, 96 + i * 128, line, font(BOLD, 106), WHITE)
    for i, (fx, fy) in enumerate(PRINCIPE_BADGES):
        badge(d, int(W * fx), int(H * fy), str(i + 1), bg)
    f = font(BOLD, 58)
    gap = 32
    block = max(d.textlength(s, font=f) for s in t["steps"]) + 92 + gap
    x0 = (W - block) / 2
    y = 2134
    for i, s in enumerate(t["steps"]):
        badge(d, int(x0 + 46), y + 40, str(i + 1), bg)
        d.text((x0 + 92 + gap, y), s, font=f, fill=WHITE)
        y += 108
    centered(d, W / 2, 2470, t["foot"], font(REG, 46), BLUE)
    save(img, f"principe-{lang}.png")


def bands(src, bg):
    """Bandes horizontales non vides de l'illustration (les trois lignes d'appareils)."""
    diff = ImageChops.difference(src, Image.new("RGB", src.size, bg)).convert("L")
    col = diff.point(lambda v: 255 if v > 48 else 0).resize((1, src.height), Image.BOX)
    rows = [col.getpixel((0, y)) > 0 for y in range(src.height)]
    out, start = [], None
    for y, on in enumerate(rows + [False]):
        if on and start is None:
            start = y
        elif not on and start is not None:
            if y - start > 40:
                out.append((start, y))
            start = None
    return out


def appareils(lang):
    t = APPAREILS[lang]
    src = Image.open(os.path.join(SRC, "schema-combinaisons.png")).convert("RGB")
    bg = src.getpixel((4, 4))
    found = bands(src, bg)
    assert len(found) == 3, found
    k = W / src.width
    img = Image.new("RGB", (W, H), bg)
    d = ImageDraw.Draw(img)
    for i, line in enumerate(t["title"]):
        centered(d, W / 2, 110 + i * 128, line, font(BOLD, 106), WHITE)
    centered(d, W / 2, 392, t["sub"], font(REG, 52), MUTED)
    top = APPAREILS_FIRST_ROW_TOP
    for (y0, y1), row in zip(found, t["rows"]):
        m = 12
        band = src.crop((0, max(0, y0 - m), src.width, min(src.height, y1 + m)))
        band = band.resize((W, round(band.height * k)), Image.LANCZOS)
        img.paste(band, (0, top))
        centered(d, W / 2, top + band.height + 18, row, font(BOLD, 56), WHITE)
        top += band.height + 18 + 56 + APPAREILS_ROW_GAP
    centered(d, W / 2, 2400, t["foot"], font(REG, 50), BLUE)
    save(img, f"appareils-{lang}.png")


for lang in ("fr", "en"):
    principe(lang)
    appareils(lang)
