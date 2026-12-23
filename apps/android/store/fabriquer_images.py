"""Fabrique les images de la fiche Google Play de l'application Android VORQALUX.

Usage : python fabriquer_images.py --captures DOSSIER_DES_CAPTURES_BRUTES
        python fabriquer_images.py --captures-en DOSSIER_DES_CAPTURES_BRUTES_EN_ANGLAIS

- --captures : captures du téléphone en français, recadrage seul (aucun texte ajouté, aucune
  retouche), converties en RGB sans transparence, vers images/phone/fr-FR/ ; refait aussi les
  images de présentation et l'icône.
- --captures-en : mêmes noms, mêmes boîtes de recadrage, vers images/phone/en-US/ ; employée seule,
  elle ne touche à aucune autre image.
- --seulement NOM.png [NOM.png ...] : dossier incomplet permis, limité aux captures brutes nommées ;
  aucune autre image n'est refaite. Sans cette option, les quatre captures sont exigées et rien
  n'est écrit s'il en manque une.
- Image de présentation (1024 x 500) en français et en anglais, et icône 512 x 512 : formes du
  kit graphique (assets/brand/banner-*-dark.svg et app-icon-dark.svg) redessinées à l'identique
  en sur-échantillonnage x4 (mêmes tracés, couleurs, épaisseurs et opacités), texte en Arial
  gras comme dans le kit. Seule dépendance : Pillow.
"""

import argparse
import os
import sys

from PIL import Image, ImageDraw, ImageFont

ICI = os.path.dirname(os.path.abspath(__file__))
IMAGES = os.path.join(ICI, "images")

# Couleurs de la charte (assets/palette.json).
DEEP_SPACE = (7, 24, 39)
PHOTON_BLUE = (67, 221, 255)
SPECTRUM_PALE = (179, 163, 255)  # #B3A3FF, courbes violettes de la bannière du kit
BLANC = (255, 255, 255)

SS = 4  # facteur de sur-échantillonnage

# Recadrages des captures brutes (gauche, haut, droite, bas), en pixels de la capture.
# Portrait 1440 x 3120 -> 1440 x 2880 : barre d'état retirée (icônes jusqu'à y = 91), haut de
# l'accent de « À propos » à y = 230 gardé, icônes de navigation (y 2996 à 3064) gardées.
# Paysage 3120 x 1440 -> 2880 x 1440 : poignée latérale (x 0 à 17) et barre de navigation
# (icônes à partir de x = 2997) retirées ; bouton « Arrêter » ou « Stop »
# (jusqu'à x = 2924) gardé.
CAPTURES = [
    ("01-accueil.png", "01-accueil.png", (0, 210, 1440, 3090)),
    ("02-envoi-en-cours.png", "02-envoi.png", (81, 0, 2961, 1440)),
    ("03-envoi-termine.png", "03-envoi-termine.png", (81, 0, 2961, 1440)),
    ("04-a-propos.png", "04-a-propos.png", (0, 210, 1440, 3090)),
]

POLICES_GRAS = ["arialbd.ttf", "Arial Bold.ttf", "LiberationSans-Bold.ttf", "DejaVuSans-Bold.ttf"]


def police(taille):
    for nom in POLICES_GRAS:
        try:
            return ImageFont.truetype(nom, taille)
        except OSError:
            continue
    sys.exit("police grasse introuvable (Arial gras ou équivalent)")


def opaque_rgb(im):
    """RGB sans transparence ; refuse une capture dont un pixel n'est pas opaque."""
    if im.mode in ("RGBA", "LA") or "transparency" in im.info:
        a = im.convert("RGBA").getchannel("A")
        lo, _ = a.getextrema()
        if lo != 255:
            sys.exit("capture avec des pixels transparents : à examiner avant recadrage")
    return im.convert("RGB")


def captures(dossier, langue, noms):
    choisies = [c for c in CAPTURES if c[0] in noms]
    absentes = [c[0] for c in choisies if not os.path.isfile(os.path.join(dossier, c[0]))]
    if absentes:
        sys.exit(f"captures absentes pour {langue} : {', '.join(absentes)} ; rien n'est écrit (dossier incomplet : --seulement)")
    sortie = os.path.join(IMAGES, "phone", langue)
    os.makedirs(sortie, exist_ok=True)
    for source, cible, boite in choisies:
        im = opaque_rgb(Image.open(os.path.join(dossier, source)))
        out = im.crop(boite)
        out.save(os.path.join(sortie, cible), optimize=True)
        print(f"{langue}/{cible} : {im.size[0]} x {im.size[1]} -> {out.size[0]} x {out.size[1]}, boîte {boite}")


# ------------------------------------------------------------------ dessin vectoriel minimal


class Toile:
    """Image RGB sur-échantillonnée ; chaque tracé est composé avec son opacité."""

    def __init__(self, largeur, hauteur, fond):
        self.l, self.h = largeur, hauteur
        self.im = Image.new("RGB", (largeur * SS, hauteur * SS), fond)

    def _compose(self, masque, couleur, opacite):
        if opacite < 1.0:
            masque = masque.point(lambda v: int(round(v * opacite)))
        self.im.paste(Image.new("RGB", self.im.size, couleur), (0, 0), masque)

    def trait(self, points, epaisseur, couleur, opacite=1.0, ferme=False):
        """Polyligne à jointures et extrémités rondes (stroke-linejoin/linecap round)."""
        m = Image.new("L", self.im.size, 0)
        d = ImageDraw.Draw(m)
        pts = [(x * SS, y * SS) for x, y in points]
        if ferme:
            pts = pts + [pts[0]]
        w = max(1, round(epaisseur * SS))
        d.line(pts, fill=255, width=w)
        r = epaisseur * SS / 2
        for x, y in pts:
            d.ellipse((x - r, y - r, x + r, y + r), fill=255)
        self._compose(m, couleur, opacite)

    def trait_fin(self, points, epaisseur, couleur, opacite=1.0):
        """Courbe échantillonnée (extrémités sans arrondi, comme stroke-linecap par défaut)."""
        m = Image.new("L", self.im.size, 0)
        d = ImageDraw.Draw(m)
        d.line([(x * SS, y * SS) for x, y in points], fill=255, width=max(1, round(epaisseur * SS)), joint="curve")
        self._compose(m, couleur, opacite)

    def disque(self, cx, cy, r, couleur, opacite=1.0):
        m = Image.new("L", self.im.size, 0)
        ImageDraw.Draw(m).ellipse(((cx - r) * SS, (cy - r) * SS, (cx + r) * SS, (cy + r) * SS), fill=255)
        self._compose(m, couleur, opacite)

    def texte(self, x, y_ligne_de_base, chaine, taille, couleur, espacement=0.0):
        """Texte en gras, ancré sur la ligne de base, espacement entre lettres comme letter-spacing."""
        f = police(taille * SS)
        d = ImageDraw.Draw(self.im)
        cx = x * SS
        for c in chaine:
            d.text((cx, y_ligne_de_base * SS), c, font=f, fill=couleur, anchor="ls")
            cx += f.getlength(c) + espacement * SS

    def largeur_texte(self, chaine, taille, espacement=0.0):
        f = police(taille * SS)
        return (sum(f.getlength(c) for c in chaine) / SS) + espacement * max(0, len(chaine) - 1)

    def finir(self):
        return self.im.resize((self.l, self.h), Image.LANCZOS)


def quadratique(p0, c, p1, n=64):
    return [
        ((1 - t) ** 2 * p0[0] + 2 * (1 - t) * t * c[0] + t * t * p1[0],
         (1 - t) ** 2 * p0[1] + 2 * (1 - t) * t * c[1] + t * t * p1[1])
        for t in (i / n for i in range(n + 1))
    ]


def symbole(toile, tx, ty, k):
    """Symbole « V » du kit (repère 150 x 100), transform translate(tx ty) scale(k)."""
    p = lambda x, y: (tx + x * k, ty + y * k)  # noqa: E731
    for y, a, b, c, e in [(28, 12, 43, 107, 138), (38, 16, 50, 100, 134), (48, 20, 57, 93, 130),
                          (58, 24, 64, 86, 126), (68, 28, 71, 79, 122)]:
        toile.trait([p(a, y), p(b, y)], 1.3 * k, PHOTON_BLUE, 0.55)
        toile.trait([p(c, y), p(e, y)], 1.3 * k, PHOTON_BLUE, 0.55)
    toile.trait([p(20, 14), p(75, 88), p(130, 14), p(75, 54)], 3.5 * k, PHOTON_BLUE, ferme=True)
    toile.trait([p(40, 14), p(75, 65), p(110, 14)], 3.5 * k, BLANC)


# Points lumineux de la bannière du kit (cx, cy, r), opacité 0,4.
POINTS_BANNIERE = [
    (760, 22, 1.0), (839, 59, 1.45), (918, 96, 1.9), (997, 133, 1.0), (1076, 170, 1.45),
    (1155, 207, 1.9), (1234, 244, 1.0), (813, 281, 1.45), (892, 318, 1.9), (971, 355, 1.0),
    (1050, 54, 1.45), (1129, 91, 1.9), (1208, 128, 1.0), (787, 165, 1.45), (866, 202, 1.9),
    (945, 239, 1.0), (1024, 276, 1.45), (1103, 313, 1.9), (1182, 350, 1.0), (761, 49, 1.45),
    (840, 86, 1.9), (919, 123, 1.0), (998, 160, 1.45), (1077, 197, 1.9), (1156, 234, 1.0),
    (1235, 271, 1.45), (814, 308, 1.9), (893, 345, 1.0), (972, 44, 1.45), (1051, 81, 1.9),
]


def presentation(lignes, chemin):
    """Image de présentation 1024 x 500 : partie droite de la bannière du kit, nom et phrase."""
    W, H = 1024, 500
    t = Toile(W, H, DEEP_SPACE)
    # Repère de la bannière (1280 x 380) : bord droit sur le bord droit, centre des courbes
    # (y = 190) au milieu de la hauteur, échelle K.
    K = 1.05
    X = lambda x: W + (x - 1280) * K  # noqa: E731
    Y = lambda y: H / 2 + (y - 190) * K  # noqa: E731
    for i, y in enumerate(range(32, 343, 31)):
        couleur = PHOTON_BLUE if i % 2 == 0 else SPECTRUM_PALE
        ep = 1.5 if i % 3 == 0 else 0.7
        p0, c1, mid = (740, y), (960, y), (1010, 190)
        c2, p1 = (2 * 1010 - 960, 2 * 190 - y), (1280, y)  # « T » : contrôle réfléchi
        pts = quadratique(p0, c1, mid) + quadratique(mid, c2, p1)[1:]
        t.trait_fin([(X(x), Y(yy)) for x, yy in pts], ep * K, couleur, 0.28)
    for cx, cy, r in POINTS_BANNIERE:
        t.disque(X(cx), Y(cy), r * K, PHOTON_BLUE, 0.4)
    symbole(t, X(816), Y(75), 2.35 * K)

    # Bloc de texte à gauche, centré verticalement : nom (blanc) puis phrase (Photon Blue).
    nom_taille, nom_esp = 64, 4.0
    phr_taille, interligne = 34, 44
    hauteur_cap = 0.716 * nom_taille
    ecart = 62  # ligne de base du nom -> ligne de base de la première ligne de phrase
    hauteur_bloc = hauteur_cap + ecart + interligne * (len(lignes) - 1) + 0.21 * phr_taille
    base_nom = (H - hauteur_bloc) / 2 + hauteur_cap
    x0 = 56
    t.texte(x0, base_nom, "VORQALUX", nom_taille, BLANC, nom_esp)
    for i, ligne in enumerate(lignes):
        t.texte(x0, base_nom + ecart + i * interligne, ligne, phr_taille, PHOTON_BLUE)
    larg = max([t.largeur_texte("VORQALUX", nom_taille, nom_esp)] + [t.largeur_texte(s, phr_taille) for s in lignes])
    print(f"{os.path.relpath(chemin, ICI)} : bloc de texte de x = {x0} à {x0 + larg:.0f}, symbole à partir de x = {X(816 + 12 * 2.35):.0f}")
    os.makedirs(os.path.dirname(chemin), exist_ok=True)
    t.finir().save(chemin, optimize=True)


def icone(chemin):
    """Icône 512 x 512 : app-icon-dark.svg du kit, fond carré plein (le masque est appliqué par la boutique)."""
    t = Toile(512, 512, DEEP_SPACE)
    symbole(t, 40, 109, 2.88)
    os.makedirs(os.path.dirname(chemin), exist_ok=True)
    t.finir().convert("RGBA").save(chemin, optimize=True)  # PNG 32 bits, entièrement opaque
    print(f"{os.path.relpath(chemin, ICI)} : 512 x 512 RGBA opaque")


def main():
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--captures", help="dossier des captures brutes du téléphone, interface en français")
    ap.add_argument("--captures-en", help="dossier des captures brutes, interface en anglais")
    tous = [c[0] for c in CAPTURES]
    ap.add_argument("--seulement", nargs="+", choices=tous, metavar="NOM.png",
                    help="captures brutes à prendre, parmi : " + ", ".join(tous))
    a = ap.parse_args()
    noms = a.seulement or tous
    if not (a.captures or a.captures_en):
        ap.error("donner --captures, --captures-en ou les deux")
    if a.captures_en:
        captures(a.captures_en, "en-US", noms)
    if a.captures:
        captures(a.captures, "fr-FR", noms)
    if a.seulement or not a.captures:
        return
    presentation(["Vos fichiers voyagent", "par la lumière."],
                 os.path.join(IMAGES, "feature-graphic", "fr-FR", "01-presentation.png"))
    presentation(["Data travels as light."],
                 os.path.join(IMAGES, "feature-graphic", "en-US", "01-presentation.png"))
    icone(os.path.join(IMAGES, "icone", "icone-512.png"))


if __name__ == "__main__":
    main()
