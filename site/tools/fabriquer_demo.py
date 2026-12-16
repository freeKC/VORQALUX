"""Fabrique le fichier de démonstration du site : une courte vidéo avec musique aux couleurs de
VORQALUX, de moins de 1 Mo (images et son entièrement synthétisés ici, logo du kit graphique).

Usage, depuis la racine du dépôt :

    python -B site/tools/fabriquer_demo.py <dossier de sortie> [--gras POLICE.ttf] [--normal POLICE.ttf]

Produit <dossier>/vorqalux-demo.mp4 (H.264 + AAC), à copier dans site/static/demo-media/. Demande
Pillow, numpy et ffmpeg. Le logo est pris dans assets/brand/ du dépôt ; les deux polices sont
celles du système (Segoe UI gras et normal par défaut sous Windows), à donner en paramètre
ailleurs. Images et son sont déterministes (graine fixe) ; les octets du fichier final dépendent
de la version de ffmpeg et des polices.
Aucune image ne clignote : particules et fondus lents seulement.
"""
import argparse
import math
import os
import subprocess
import sys
import wave
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFilter, ImageFont

W, H, FPS, DUREE = 960, 540, 30, 9.0
N = int(FPS * DUREE)
FOND = (7, 24, 39)          # Deep Space
BLEU = (67, 221, 255)       # Photon Blue
VIOLET = (146, 116, 255)    # Spectrum
ENCRE = (241, 245, 249)
SOURDINE = (166, 187, 208)
RACINE = Path(__file__).resolve().parents[2]   # racine du dépôt (site/tools/ -> ..)
LOGO = RACINE / "assets" / "brand" / "logo-stacked-dark.png"
POLICES = Path(os.environ.get("WINDIR", r"C:\Windows")) / "Fonts"
GRAS = str(POLICES / "segoeuib.ttf")
NORMAL = str(POLICES / "segoeui.ttf")
LIMITE = 1_000_000


def lisse(x):
    x = min(1.0, max(0.0, x))
    return x * x * (3 - 2 * x)


def fondu(t, debut, montee, fin=None, descente=0.6):
    a = lisse((t - debut) / montee)
    if fin is not None:
        a *= 1.0 - lisse((t - fin) / descente)
    return a


def fond():
    y, x = np.mgrid[0:H, 0:W].astype(np.float32)
    img = np.zeros((H, W, 3), np.float32) + np.array(FOND, np.float32)
    for cx, cy, r, coul, f in ((W * 0.18, H * 0.30, 520, BLEU, 0.10), (W * 0.86, H * 0.72, 560, VIOLET, 0.12)):
        d = np.sqrt((x - cx) ** 2 + (y - cy) ** 2) / r
        g = np.clip(1 - d, 0, 1) ** 2 * f
        img += g[..., None] * np.array(coul, np.float32)
    return np.clip(img, 0, 255)


def particules(rng, n=150):
    """Trajets de gauche à droite, légèrement courbes, qui convergent vers le centre."""
    return {
        "y0": rng.uniform(0.12, 0.88, n) * H,
        "amp": rng.uniform(-70, 70, n),
        "phase": rng.uniform(0, 1, n),
        "vit": rng.uniform(0.10, 0.19, n),
        "taille": rng.uniform(1.2, 3.2, n),
        "mix": rng.uniform(0, 1, n),
    }


def dessine_particules(couche, p, t, force):
    d = ImageDraw.Draw(couche)
    for i in range(len(p["y0"])):
        u = (p["phase"][i] + t * p["vit"][i]) % 1.0
        x = -40 + u * (W + 80)
        # resserrement vers l'axe au milieu de l'image : le faisceau
        serre = 1.0 - 0.72 * math.exp(-((u - 0.5) / 0.22) ** 2)
        y = H / 2 + (p["y0"][i] - H / 2) * serre + p["amp"][i] * math.sin(u * math.pi) * 0.35
        a = math.sin(u * math.pi) ** 0.8 * force
        m = p["mix"][i] * 0.5 + u * 0.5
        c = tuple(int(BLEU[k] * (1 - m) + VIOLET[k] * m) for k in range(3))
        r = p["taille"][i]
        d.ellipse((x - r, y - r, x + r, y + r), fill=c + (int(255 * a),))
        # traînée courte
        d.line((x - 16 * r, y, x, y), fill=c + (int(90 * a),), width=1)


def texte_centre(couche, y, texte, police, couleur, alpha, espacement=0):
    d = ImageDraw.Draw(couche)
    if espacement:
        largeur = sum(d.textlength(ch, font=police) + espacement for ch in texte) - espacement
        x = (W - largeur) / 2
        for ch in texte:
            d.text((x, y), ch, font=police, fill=couleur + (int(255 * alpha),))
            x += d.textlength(ch, font=police) + espacement
    else:
        largeur = d.textlength(texte, font=police)
        d.text(((W - largeur) / 2, y), texte, font=police, fill=couleur + (int(255 * alpha),))


def images(dossier):
    rng = np.random.default_rng(20261216)
    base = Image.fromarray(fond().astype(np.uint8), "RGB")
    p = particules(rng)
    logo = Image.open(LOGO).convert("RGBA")
    titre = ImageFont.truetype(GRAS, 46)
    sous = ImageFont.truetype(NORMAL, 25)
    petit = ImageFont.truetype(GRAS, 17)
    for n in range(N):
        t = n / FPS
        img = base.convert("RGBA")
        # 1. le faisceau : particules, plus denses au début, discrètes ensuite
        force = 0.35 + 0.65 * fondu(t, 0.0, 0.8, 2.6, 1.2)
        couche = Image.new("RGBA", (W, H), (0, 0, 0, 0))
        dessine_particules(couche, p, t, force)
        lueur = couche.filter(ImageFilter.GaussianBlur(5))
        img = Image.alpha_composite(img, lueur)
        img = Image.alpha_composite(img, couche)
        # 2. le logo se forme au centre
        a = fondu(t, 1.6, 1.4, 4.4, 0.7)
        if a > 0:
            l = logo.copy()
            l.putalpha(l.getchannel("A").point(lambda v: int(v * a)))
            img.alpha_composite(l, ((W - logo.width) // 2, (H - logo.height) // 2 - 10))
        # 3. les deux phrases
        c = Image.new("RGBA", (W, H), (0, 0, 0, 0))
        a = fondu(t, 4.9, 0.8, 7.3, 0.6)
        if a > 0:
            texte_centre(c, 196, "This file travelled as light.", titre, ENCRE, a)
            texte_centre(c, 262, "Ce fichier a voyagé par la lumière.", sous, SOURDINE, a)
            texte_centre(c, 316, "No network · No cable · No pairing", petit, BLEU, a * 0.95, espacement=2)
        # 4. la signature
        a = fondu(t, 7.6, 0.7)
        if a > 0:
            texte_centre(c, 226, "VORQALUX", titre, ENCRE, a, espacement=10)
            texte_centre(c, 292, "vorqalux.com", sous, BLEU, a)
        img = Image.alpha_composite(img, c)
        # entrée et sortie en fondu depuis le fond
        g = fondu(t, 0.0, 0.5) * (1.0 - lisse((t - (DUREE - 0.5)) / 0.5))
        if g < 1.0:
            img = Image.blend(base.convert("RGBA"), img, g)
        img.convert("RGB").save(os.path.join(dossier, f"i{n:04d}.png"))


def musique(chemin):
    """Arpège lent en la mineur sur une nappe, synthétisé : aucun échantillon tiers."""
    sr = 44100
    t = np.arange(int(sr * DUREE)) / sr
    out = np.zeros((len(t), 2), np.float64)
    la = 220.0
    gamme = [0, 3, 7, 10, 12, 15, 19, 22, 24]  # la mineur pentatonique étendue, en demi-tons
    motif = [0, 2, 4, 2, 5, 4, 6, 4, 3, 2, 4, 5, 7, 6, 8, 6, 5, 4]
    pas = 0.5
    for k, deg in enumerate(motif):
        debut = k * pas
        if debut >= DUREE - 0.3:
            break
        f = la * 2 ** (gamme[deg] / 12)
        i0 = int(debut * sr)
        d = t[i0:] - debut
        env = (1 - np.exp(-d / 0.008)) * np.exp(-d / 0.55)
        ton = np.sin(2 * np.pi * f * d) + 0.28 * np.sin(2 * np.pi * 2 * f * d) + 0.10 * np.sin(2 * np.pi * 3 * f * d)
        pan = 0.5 + 0.35 * math.sin(k * 1.3)
        out[i0:, 0] += ton * env * 0.22 * (1 - pan)
        out[i0:, 1] += ton * env * 0.22 * pan
    # nappe : la, mi, puis fa, do
    for debut, duree, notes in ((0.0, 4.6, (-12, -5, 0)), (4.4, 4.6, (-16, -9, -4))):
        i0, i1 = int(debut * sr), min(len(t), int((debut + duree) * sr))
        d = t[i0:i1] - debut
        env = np.minimum(1, d / 1.2) * np.minimum(1, (duree - d) / 1.2)
        for j, n in enumerate(notes):
            f = la * 2 ** (n / 12)
            s = np.sin(2 * np.pi * f * d + 0.5 * np.sin(2 * np.pi * 0.2 * d + j))
            out[i0:i1, 0] += s * env * 0.07
            out[i0:i1, 1] += np.sin(2 * np.pi * f * 1.003 * d) * env * 0.07
    # écho léger, puis fondus
    r = int(0.33 * sr)
    echo = np.zeros_like(out)
    echo[r:] = out[:-r][:, ::-1] * 0.28
    out += echo
    out *= (np.minimum(1, t / 0.4) * np.minimum(1, (DUREE - t) / 1.2))[:, None]
    out = out / max(1e-9, np.abs(out).max()) * 0.7
    pcm = (out * 32767).astype("<i2")
    with wave.open(chemin, "wb") as w:
        w.setnchannels(2)
        w.setsampwidth(2)
        w.setframerate(sr)
        w.writeframes(pcm.tobytes())


def main():
    global GRAS, NORMAL
    ap = argparse.ArgumentParser(description="Fabrique site/static/demo-media/vorqalux-demo.mp4.")
    ap.add_argument("sortie", help="dossier de sortie")
    ap.add_argument("--gras", default=GRAS, help="police grasse (.ttf) ; Segoe UI gras par défaut")
    ap.add_argument("--normal", default=NORMAL, help="police normale (.ttf) ; Segoe UI par défaut")
    args = ap.parse_args()
    GRAS, NORMAL = args.gras, args.normal
    for police in (GRAS, NORMAL):
        if not os.path.isfile(police):
            sys.exit(f"police introuvable : {police} (options --gras et --normal)")
    sortie = os.path.abspath(args.sortie)
    tmp = os.path.join(sortie, "tmp")
    os.makedirs(tmp, exist_ok=True)
    images(tmp)
    musique(os.path.join(tmp, "musique.wav"))
    cible = os.path.join(sortie, "vorqalux-demo.mp4")
    for debit in (640, 560, 480, 400):
        subprocess.run([
            "ffmpeg", "-hide_banner", "-loglevel", "error", "-y",
            "-framerate", str(FPS), "-i", os.path.join(tmp, "i%04d.png"),
            "-i", os.path.join(tmp, "musique.wav"),
            "-c:v", "libx264", "-preset", "veryslow", "-profile:v", "main", "-pix_fmt", "yuv420p",
            "-b:v", f"{debit}k", "-maxrate", f"{int(debit * 1.4)}k", "-bufsize", f"{debit * 2}k",
            "-c:a", "aac", "-b:a", "64k", "-movflags", "+faststart", "-shortest",
            "-metadata", "title=VORQALUX demo file", "-metadata", "comment=This file travelled as light. vorqalux.com",
            cible,
        ], check=True)
        taille = os.path.getsize(cible)
        print(f"débit vidéo {debit} k : {taille} octets")
        if taille <= LIMITE:
            break
    else:
        sys.exit("impossible de tenir sous la limite")


if __name__ == "__main__":
    main()
