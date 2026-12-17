"""Fabrique une fois les images dérivées du site (icônes, captures et schémas allégés).

Outil facultatif : il demande Pillow, ce que la construction du site (build.py) ne demande pas.
Les fichiers produits sont versionnés dans site/static/img/ ; ne relancer ce script que si une
image source change.

    python site/tools/derive_images.py

Sources (dans le dépôt, jamais modifiées) :
- assets/brand/app-icon-dark.png : icônes 32, 180, 192 et 512 px ;
- apps/android/store/images/phone/<langue>/ : captures de l'application Android (interface en
  français, identiques dans les deux dossiers) et deux schémas portrait traduits (principe,
  appareils) ;
- assets/diagrams/07-principe-<langue>.png : schéma de principe paysage.

Chaque image est réduite puis écrite en WebP (qualité 80) et en PNG de repli réduit à 256 couleurs.
"""

from pathlib import Path

from PIL import Image

RACINE = Path(__file__).resolve().parents[2]
SORTIE = RACINE / "site" / "static" / "img"
PHONE = RACINE / "apps" / "android" / "store" / "images" / "phone"
LANGUES = {"en": "en-US", "fr": "fr-FR"}

# (nom de sortie, source relative, largeur cible, par langue ?)
TRAVAUX = [
    ("app-home", "{d}/01-accueil.png", 420, False),
    ("app-send", "{d}/02-envoi.png", 960, False),
    ("app-sent", "{d}/03-envoi-termine.png", 960, False),
    # « À propos » (04-a-propos.png) n'est plus repris : l'écran affiche « Prototype de recherche ».
    ("app-principle-{l}", "{d}/00a-principe.png", 420, True),
    ("app-devices-{l}", "{d}/00b-appareils.png", 420, True),
]


def ecrire(img: Image.Image, nom: str) -> None:
    img.save(SORTIE / f"{nom}.webp", "WEBP", quality=80, method=6)
    img.quantize(colors=256, method=Image.Quantize.MEDIANCUT, dither=Image.Dither.NONE).save(
        SORTIE / f"{nom}.png", optimize=True)


def reduire(src: Path, largeur: int) -> Image.Image:
    img = Image.open(src).convert("RGB")
    hauteur = round(img.height * largeur / img.width)
    return img.resize((largeur, hauteur), Image.LANCZOS)


def icones() -> None:
    src = Image.open(RACINE / "assets" / "brand" / "app-icon-dark.png").convert("RGBA")
    for cote in (32, 180, 192, 512):
        img = src if cote == src.width else src.resize((cote, cote), Image.LANCZOS)
        img.save(SORTIE / f"icon-{cote}.png", optimize=True)


def captures() -> None:
    for nom, motif, largeur, par_langue in TRAVAUX:
        langues = LANGUES.items() if par_langue else [("fr", "fr-FR")]
        for l, d in langues:
            ecrire(reduire(PHONE / motif.format(d=d), largeur), nom.format(l=l))
    for l in LANGUES:
        ecrire(reduire(RACINE / "assets" / "diagrams" / f"07-principe-{l}.png", 1280), f"principle-{l}")
    # Trame FF1 réelle seule, découpée dans la capture de l'émission (bornes mesurées sur l'image :
    # pixels clairs de la trame, (53, 48) à (2581, 1392)), pour la planche annotée.
    trame = Image.open(PHONE / "fr-FR" / "02-envoi.png").convert("RGB").crop((53, 48, 2581, 1392))
    trame = trame.resize((1200, round(trame.height * 1200 / trame.width)), Image.LANCZOS)
    trame.save(SORTIE / "frame-ff1.webp", "WEBP", quality=82, method=6)
    trame.convert("L").save(SORTIE / "frame-ff1.png", optimize=True)


if __name__ == "__main__":
    SORTIE.mkdir(parents=True, exist_ok=True)
    for ancien in ("android-home-fr.webp", "android-send-fr.webp"):
        (SORTIE / ancien).unlink(missing_ok=True)
    icones()
    captures()
    total = 0
    for f in sorted(SORTIE.iterdir()):
        total += f.stat().st_size
        print(f"{f.name}: {f.stat().st_size} octets")
    print(f"total : {total} octets")
