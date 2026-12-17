#!/usr/bin/env python3
"""Caractérisation photométrique d'une séquence d'images affichées (arbitrage § 5, REC-CONF-02).

Entrée : une séquence d'images (dossier de PNG numérotés, fichier .npy, ou fichier .raw d'images
de luminance concaténées, comme `states.raw` du chemin hors écran de FF1) avec sa cadence
d'affichage et, en option, la géométrie de vision. Sortie : JSON stable et texte.

Nature de tout ce qui sort de cet outil : CALCUL sur les valeurs de pixels de la séquence
(luminance relative au sens des WCAG 2.2, sRGB supposé). Rien ici n'est une mesure de l'écran
physique : luminance réelle en cd/m², modulation du rétroéclairage, temps de réponse des pixels et
cadence réellement tenue ne se calculent pas sur des images. L'option `--reponse-ms` applique un
modèle du premier ordre de la persistance de l'écran : c'est une SIMULATION, pas une mesure.

Chaque grandeur renvoie à une définition de la table DEFINITIONS (clé entre crochets dans le
texte, champ `definition` dans le JSON). Ce qui est une approximation ou une interprétation est
dit tel dans cette table. Cet outil n'est ni une certification ni un avis médical.

Dépendances : NumPy ; OpenCV pour la seule lecture des PNG.
"""

from __future__ import annotations

import argparse
import json
import math
import os
import re
import sys

import numpy as np

VERSION = "1.1.0"

# ---------------------------------------------------------------------------------------------
# Constantes tirées des textes lus le 2026-12-06 (notes : research/reports/data/confort_visuel/notes/)
# ---------------------------------------------------------------------------------------------

#: WCAG 2.2, glossaire, « general flash and red flash thresholds » : « 10% or more of the maximum
#: relative luminance (1.0) ».
SEUIL_FLASH = 0.10
#: Même définition : « where the relative luminance of the darker image is below 0.80 ».
SEUIL_SOMBRE = 0.80
#: Même définition : « 25% of any 10 degree visual field on the screen ».
PART_CHAMP = 0.25
#: Même définition : « no more than three general flashes [...] within any one-second period » ;
#: un flash = deux transitions opposées (Note 2) ; G19 : sept transitions = 3,5 flashs, refusé.
TRANSITIONS_REFUSEES = 7
#: WCAG 2.2, glossaire, « flash », Note 3 et Understanding 2.3.1 : R/(R + G + B) >= 0,8.
PART_ROUGE = 0.8
#: Même source : différence de chromaticité « more than 0.2 » dans le diagramme CIE 1976 UCS.
ECART_UV_ROUGE = 0.2
#: Technique G176, formule 2 : rectangle 4:3 de 10° × 7,5° ; facteurs 0,1745 et 0,1309.
CHAMP_LARGEUR_RAD = 0.1745
CHAMP_HAUTEUR_RAD = 0.1309
#: Exception du glossaire : « "squares" smaller than 0.1 degree ».
GRAIN_DEG = 0.1
#: Note 1 du glossaire : 341 × 256 pixels quand le contenu est vu en 1024 × 768 (75 à 85 ppi,
#: « more conservative than the nominal CSS pixel resolution of 96 ppi »). À cette échelle,
#: 0,1° vaut 341 / 100 = 3,41 px : c'est l'échelle des modes « reference » et « css ».
REF_ECRAN = (1024, 768)
REF_CHAMP = (341, 256)
#: Understanding 2.3.1, glossaire « CSS pixel » : angle visuel d'environ 0,0213 degré (96 ppi).
#: Non employé par le mode « css » (voir D4) ; accessible en géométrie physique.
PX_CSS_DEG = 0.0213
#: Demi-côté de la fenêtre locale de l'exception (D8), en multiples du côté de 0,1° : la fenêtre
#: mesure environ 1° (2 × 5 + 1 côtés de 0,1°, arrondi). Choix précisé par délégation.
FENETRE_LOCALE_DEMI = 5.0
#: Tolérance numérique des comparaisons de seuils (float32).
TOL = 1e-6
#: Blanc D65 en u'v' (chromaticité attribuée au noir, convention de cet outil).
UV_BLANC_D65 = (0.19783, 0.46832)

DEFINITIONS = {
    "D1_luminance_relative": (
        "Luminance relative WCAG 2.2 (glossaire, « relative luminance », Note 1) : "
        "L = 0,2126 R + 0,7152 G + 0,0722 B, chaque composante linéarisée depuis sRGB "
        "(c <= 0,04045 : c / 12,92 ; sinon ((c + 0,055) / 1,055)^2,4), c = code 8 bits / 255. "
        "Calculée sur les valeurs de pixels, pas sur l'écran physique (CALCUL)."
    ),
    "D2_transition": (
        "Transition significative d'un pixel (ou d'une moyenne de zone) : WCAG 2.2, Note 2 des "
        "seuils, « the change in relative luminance [...] between adjacent peaks and valleys ». "
        "APPROXIMATION : détection par hystérésis ; une transition est comptée quand la valeur "
        "s'écarte d'au moins 0,10 du dernier extrême dans le sens opposé, l'image la plus sombre "
        "de la paire étant sous 0,80 ; elle est datée de l'image où elle est confirmée ; deux "
        "transitions successives d'un même pixel sont toujours opposées."
    ),
    "D3_fenetre_1s": (
        "Plus de trois flashs en une seconde : au moins sept transitions dont la première et la "
        "septième sont séparées de moins d'une seconde (WCAG 2.2, « within any one-second "
        "period » ; G19 : sept transitions = 3,5 flashs). Fenêtre glissante, temps = indice "
        "de rafraîchissement / fréquence."
    ),
    "D4_champ_10deg": (
        "Champ visuel de 10° : rectangle 4:3 de 10° × 7,5° (G176, formule 2) ; géométrie "
        "« reference » : 341 × 256 px quand l'image est vue en 1024 × 768 (Note 1), soit le tiers "
        "de la largeur et de la hauteur de l'image, et 0,1° = 3,41 px à cette échelle ; « css » : "
        "un pixel d'image = un pixel de la Note 1 (341 × 256 px pour 10°, repris en pixels CSS par "
        "l'Understanding 2.3.1) et 0,1° = 3,41 px, À LA MÊME ÉCHELLE que le champ (la Note 1 la "
        "dit plus prudente que le pixel CSS de 96 ppi ; l'échelle de 0,0213° par pixel CSS "
        "donnerait un champ de 469 × 352 px et 0,1° = 4,69 px, moins prudente pour la surface : "
        "elle s'obtient en géométrie physique avec un pas de 0,264583 mm et une distance de "
        "711,7 mm) ; « physique » : distance × 0,1745 et × 0,1309 divisés par le pas du pixel, "
        "0,1° = distance × tan(0,1°) / pas. Dimensions du champ arrondies au pixel "
        "(APPROXIMATION). Positions : toutes, au pas de 1 px (défaut), ou au pas s "
        "(--pas-champ) ; avec s > 1, la part simultanée maximale peut être sous-estimée d'au plus "
        "(s − 1) × (largeur + hauteur) / (largeur × hauteur), borne publiée dans le JSON."
    ),
    "D5_surface_concurrente": (
        "Surface des flashs simultanés : part du champ de 10° occupée par les pixels qui font une "
        "transition significative au même rafraîchissement, quel qu'en soit le sens "
        "(WCAG 2.2 : « combined area of flashes occurring concurrently » ; le sens est ignoré, "
        "lecture appuyée sur l'exception du damier, qui n'aurait pas d'objet sinon). Une "
        "transition du champ est comptée quand cette part dépasse 25 %. Calculée pour chaque "
        "position de champ (D4). Deux sources possibles de sous-estimation, et elles seules : "
        "l'arrondi des dimensions du champ au pixel, et le pas de balayage s'il dépasse 1 px "
        "(borne publiée). Source de surestimation : l'opposition des transitions successives "
        "d'un champ n'est pas vérifiée (APPROXIMATION conservatrice sur ce point)."
    ),
    "D6_flash_general": (
        "Seuil du flash général dépassé : un champ de 10° au moins compte sept transitions de "
        "champ (D5) en moins d'une seconde (D3)."
    ),
    "D7_flash_rouge": (
        "Transition de rouge saturé : WCAG 2.2, Note 3 des seuils et Understanding 2.3.1 : un des "
        "deux états a R/(R + G + B) >= 0,8 et la différence de chromaticité u'v' (CIE 1976 UCS, "
        "matrice sRGB vers XYZ de l'Understanding) dépasse 0,2. INTERPRÉTATIONS de cet outil : "
        "R, G, B linéarisés ; le noir reçoit la chromaticité du blanc D65 ; l'état de référence "
        "d'un pixel est celui de sa dernière transition rouge. Seuil du flash rouge : comme D6 "
        "avec ces transitions ; l'exception du motif fin n'est pas appliquée au rouge (choix "
        "conservateur). Conséquence connue de la convention du noir : une alternance entre le "
        "noir et un rouge très sombre (code 20, luminance relative 0,0015) compte comme flash "
        "rouge ; la définition de travail de WCAG 2.0 (Note 3 des seuils : variation de "
        "(R − G − B) × 320 supérieure à 20) l'exclurait, car il y faut R linéaire > 0,0625, soit "
        "un code rouge de 71 ou plus quand G = B = 0. Faux positif possible sur un rendu réel "
        "(anticrénelage, bruit de faible niveau) ; choix gardé, car conservateur."
    ),
    "D8_exception_motif_fin": (
        "Exception du glossaire : « Flashing that is a fine, balanced, pattern such as white noise "
        "or an alternating checkerboard pattern with \"squares\" smaller than 0.1 degree [...] "
        "does not violate the thresholds. » INTERPRÉTATION outillée (précisée par délégation, "
        "révisable par le propriétaire), évaluée LOCALEMENT, rafraîchissement par "
        "rafraîchissement, et jamais pour toute la séquence ou toute l'image : un pixel qui fait "
        "une transition (D2) est exempté si, dans la fenêtre carrée de côté 2r + 1 centrée sur lui "
        "(r = arrondi de 5 fois le côté de 0,1° en pixels, soit une fenêtre d'environ 1°), "
        "(a) « fin » : moins de la moitié des plages de transitions de même sens mesurent 0,1° ou "
        "plus, en lignes et, séparément, en colonnes (chaque plage comptée une fois : médiane "
        "locale des longueurs de plages inférieure à 0,1°) ; (b) « équilibré » : la luminance "
        "moyenne de cette fenêtre ne fait pas elle-même de transition significative (D2) à ce "
        "rafraîchissement. La surface simultanée après exception (D5) ne compte que les pixels "
        "non exemptés, dans chaque champ ; le seuil est dépassé après exception si un champ, au "
        "moins, compte ainsi sept transitions de champ en moins d'une seconde (D3, D6). Une zone "
        "grossière voisine d'un motif fin, ou des états grossiers mêlés dans le temps à des états "
        "fins, sont donc jugés pour ce qu'ils sont. Limite connue : du côté grossier d'une "
        "frontière avec un motif fin, une bande d'au plus r pixels peut être exemptée (les plages "
        "fines voisines y dominent le décompte). Le grain médian global (grain_px) n'est publié "
        "que pour information et ne décide rien. Aucun texte lu ne chiffre « fine » ni "
        "« balanced »."
    ),
    "D9_aaa_2_3_2": (
        "WCAG 2.2, 2.3.2 (AAA) : rien ne flashe plus de trois fois par seconde, quelle que soit la "
        "surface (Understanding 2.3.2 : « even a single flashing pixel would violate »). Mesuré "
        "par pixel avec D2 et D3 ; sur une grille décimée si l'image est très grande (champ "
        "`decimation_pixel`)."
    ),
    "D10_luminance_globale": (
        "Moyenne de la luminance relative sur toute l'image, par rafraîchissement ; ses "
        "transitions suivent D2. Profondeur de modulation : (max − min) / (max + min) de cette "
        "moyenne (forme de l'équation 1 de la CIE TN 006, qui vise la lumière d'une source : "
        "comparaison d'ordre de grandeur seulement). Lecture insuffisante à elle seule "
        "(arbitrage § 5)."
    ),
    "D11_luminance_locale": (
        "Moyenne de la luminance relative par zone d'une grille régulière (option --zones) ; "
        "transitions selon D2 et D3 sur chaque moyenne de zone."
    ),
    "D12_stabilite": (
        "Stabilité photométrique des valeurs émises : pente (par seconde, moindres carrés) et "
        "écart type de la moyenne et de l'écart type spatial de la luminance relative. La "
        "stabilité de l'écran physique (dérive thermique, rétroéclairage) n'est pas calculable "
        "ici (MESURE NOT RUN)."
    ),
    "D13_spectre": (
        "Spectre temporel moyen de la luminance relative de pixels tirés au hasard (graine fixe), "
        "moyenne retirée ; part de la puissance par bande. Bornes 3 Hz (WCAG : trois flashs par "
        "seconde) et 30 Hz (Rec. UIT-R BT.1702-3, annexe 4 : filtrage dans la région de 10 à "
        "30 Hz) ; repères de lecture, pas des seuils. Pour une séquence d'états tirés au "
        "hasard, la fréquence dominante n'a pas de sens physique (raie la plus haute d'un "
        "spectre de bruit) ; seules les parts par bande se lisent."
    ),
    "D14_cadence": (
        "Cadence réelle : chaque image d'entrée est un rafraîchissement (mode presentation), un "
        "état tenu H rafraîchissements (--tenue) ou un état à R états par seconde sur un écran à F "
        "Hz (--etats-par-seconde : le rafraîchissement i montre l'état floor(i R / F), tenues "
        "inégales si F / R n'est pas entier). Tenues observées : longueurs des suites d'images "
        "identiques. --reponse-ms : persistance modélisée par un filtre du premier ordre par "
        "rafraîchissement (SIMULATION, constante non mesurée)."
    ),
    "D15_cu12_a": (
        "Grandeurs d'origine de CU-12 (a), ADR 0015 : variation de la luminance moyenne de l'image "
        "entre images distinctes successives (en part de la plage 0 à 1), part de la surface qui "
        "change, nombre de changements d'image par seconde."
    ),
    "D16_residu_0_1deg": (
        "Aide à l'interprétation, non normative : la luminance est moyennée par blocs carrés du "
        "côté de 0,1° (en lumière linéaire), puis D2 et D3 sont appliqués aux blocs. Mesure ce "
        "qui reste du scintillement à l'échelle de 0,1° ; ne décide rien."
    ),
}

LIMITES = [
    "CALCUL sur valeurs de pixels supposées sRGB ; aucune mesure de l'écran physique "
    "(luminance en cd/m², rétroéclairage, temps de réponse, cadence réellement tenue).",
    "Les seuils de la Rec. UIT-R BT.1702-3 (20 cd/m² sous 160 cd/m², puis contraste de "
    "Michelson 1/17) demandent la luminance de l'écran : non évalués ici.",
    "Motifs réguliers (UIT-R BT.1702-3, ligne directrice 2) : non évalués par cet outil.",
    "Interprétations D5, D7 et D8 précisées par délégation, révisables par le propriétaire ; "
    "aucune n'est un texte des sources.",
    "Le mode « css » prend l'échelle de la Note 1 (0,1° = 3,41 px) ; l'échelle du pixel CSS de "
    "0,0213° se demande en géométrie physique (D4).",
    "Ce résultat n'est ni un avis médical ni une certification ; il ne qualifie aucun profil.",
]


# ---------------------------------------------------------------------------------------------
# Luminance relative
# ---------------------------------------------------------------------------------------------


def srgb_vers_lineaire(c: np.ndarray) -> np.ndarray:
    """Linéarisation sRGB de valeurs normalisées dans [0, 1] (WCAG 2.2, Note 1)."""
    c = np.asarray(c, dtype=np.float64)
    return np.where(c <= 0.04045, c / 12.92, ((c + 0.055) / 1.055) ** 2.4)


_LUT8 = srgb_vers_lineaire(np.arange(256) / 255.0).astype(np.float32)


def vers_lineaire(img: np.ndarray, deja_lineaire: bool = False) -> np.ndarray:
    """Image d'entrée (uint8, uint16 ou flottant dans [0, 1]) vers composantes linéaires float32."""
    if img.dtype == np.uint8:
        if deja_lineaire:
            return img.astype(np.float32) / 255.0
        return _LUT8[img]
    if img.dtype == np.uint16:
        x = img.astype(np.float64) / 65535.0
    else:
        x = np.clip(img.astype(np.float64), 0.0, 1.0)
    if deja_lineaire:
        return x.astype(np.float32)
    return srgb_vers_lineaire(x).astype(np.float32)


def luminance_relative(lin: np.ndarray) -> np.ndarray:
    """Luminance relative d'une image linéaire (H, W) ou (H, W, 3) en RGB."""
    if lin.ndim == 2:
        return lin
    return (0.2126 * lin[..., 0] + 0.7152 * lin[..., 1] + 0.0722 * lin[..., 2]).astype(np.float32)


def chromaticite_uv(lin: np.ndarray) -> tuple[np.ndarray, np.ndarray]:
    """u', v' (CIE 1976 UCS) d'une image linéaire RGB ; noir : blanc D65 (convention D7)."""
    r, g, b = lin[..., 0], lin[..., 1], lin[..., 2]
    x = 0.4124564 * r + 0.3575761 * g + 0.1804375 * b
    y = 0.2126729 * r + 0.7151522 * g + 0.0721750 * b
    z = 0.0193339 * r + 0.1191920 * g + 0.9503041 * b
    den = x + 15.0 * y + 3.0 * z
    noir = den <= 1e-9
    den = np.where(noir, 1.0, den)
    u = np.where(noir, UV_BLANC_D65[0], 4.0 * x / den).astype(np.float32)
    v = np.where(noir, UV_BLANC_D65[1], 9.0 * y / den).astype(np.float32)
    return u, v


def rouge_sature(lin: np.ndarray) -> np.ndarray:
    """R / (R + G + B) >= 0,8 sur composantes linéaires (interprétation D7)."""
    s = lin[..., 0] + lin[..., 1] + lin[..., 2]
    return (s > 1e-9) & (lin[..., 0] >= PART_ROUGE * s - TOL)


# ---------------------------------------------------------------------------------------------
# Lecture des séquences
# ---------------------------------------------------------------------------------------------


def _cle_numerique(nom: str):
    nombres = re.findall(r"\d+", nom)
    return (int(nombres[-1]) if nombres else -1, nom)


class Source:
    """Séquence d'images d'entrée, lue à la demande."""

    def __init__(self, chemin: str, dims: tuple[int, int] | None = None):
        self.chemin = chemin
        self.nom = os.path.basename(os.path.normpath(chemin))
        self.hz_meta = None
        if os.path.isdir(chemin):
            noms = [n for n in os.listdir(chemin) if n.lower().endswith(".png")]
            if not noms:
                raise ValueError(f"{self.nom} : aucun fichier PNG")
            self.fichiers = [os.path.join(chemin, n) for n in sorted(noms, key=_cle_numerique)]
            self.format = "dossier PNG"
            self.n = len(self.fichiers)
            meta = os.path.join(chemin, "frames.json")
            if os.path.isfile(meta):
                with open(meta, encoding="utf-8") as f:
                    hz = json.load(f).get("refresh_hz")
                if isinstance(hz, (int, float)) and hz > 0:
                    self.hz_meta = float(hz)
            self._mode = "png"
        elif chemin.lower().endswith(".npy"):
            self.tableau = np.load(chemin, mmap_mode="r", allow_pickle=False)
            if self.tableau.ndim not in (3, 4):
                raise ValueError("tableau .npy attendu de forme (T, H, W) ou (T, H, W, 3|4)")
            if self.tableau.ndim == 4 and self.tableau.shape[3] not in (3, 4):
                raise ValueError("dernière dimension attendue : 3 (RGB) ou 4 (RGBA)")
            self.format = "npy"
            self.n = int(self.tableau.shape[0])
            self._mode = "npy"
        else:
            if dims is None:
                raise ValueError("fichier brut : --dims LxH obligatoire")
            l, h = dims
            taille = os.path.getsize(chemin)
            if taille % (l * h) != 0:
                raise ValueError(f"taille {taille} non multiple de {l} × {h}")
            self.tableau = np.memmap(chemin, dtype=np.uint8, mode="r").reshape(-1, h, l)
            self.format = "brut luminance 8 bits (R = V = B)"
            self.n = int(self.tableau.shape[0])
            self._mode = "brut"

    def image(self, k: int) -> np.ndarray:
        if self._mode == "png":
            import cv2  # lecture d'images seulement

            img = cv2.imread(self.fichiers[k], cv2.IMREAD_UNCHANGED)
            if img is None:
                raise ValueError(f"lecture impossible : {os.path.basename(self.fichiers[k])}")
            if img.ndim == 3:
                img = img[..., :3][..., ::-1]  # BGR(A) vers RGB
            return np.ascontiguousarray(img)
        img = np.asarray(self.tableau[k])
        if img.ndim == 3 and img.shape[2] == 4:
            img = img[..., :3]
        return np.ascontiguousarray(img)


def plan_de_presentation(n_etats: int, hz: float, tenue: int | None, eps: float | None,
                         max_images: int | None):
    """Liste des indices d'état montrés à chaque rafraîchissement (D14)."""
    if tenue is not None:
        plan = np.repeat(np.arange(n_etats), tenue)
    elif eps is not None:
        n_raf = int(math.ceil(n_etats * hz / eps - 1e-9))
        plan = np.floor(np.arange(n_raf) * eps / hz + 1e-9).astype(np.int64)
        plan = plan[plan < n_etats]
    else:
        plan = np.arange(n_etats)
    if max_images is not None:
        plan = plan[:max_images]
    return plan


# ---------------------------------------------------------------------------------------------
# Briques de calcul
# ---------------------------------------------------------------------------------------------


class Hysteresis:
    """Détecteur de transitions significatives (D2), vectorisé sur un tableau de valeurs."""

    def __init__(self, v0: np.ndarray):
        v0 = np.asarray(v0, dtype=np.float32)
        self.sens = np.zeros(v0.shape, dtype=np.int8)
        self.ext = v0.copy()
        self.haut = v0.copy()
        self.bas = v0.copy()

    def pas(self, v: np.ndarray):
        v = np.asarray(v, dtype=np.float32)
        s = self.sens
        z, p, n = s == 0, s == 1, s == -1
        bas0 = z & (self.haut - v >= SEUIL_FLASH - TOL) & (v < SEUIL_SOMBRE)
        haut0 = z & (v - self.bas >= SEUIL_FLASH - TOL) & (self.bas < SEUIL_SOMBRE) & ~bas0
        amp = np.where(bas0, self.haut - v, np.where(haut0, v - self.bas, 0.0))
        self.haut = np.maximum(self.haut, v)
        self.bas = np.minimum(self.bas, v)
        ext = np.where(p, np.maximum(self.ext, v), np.where(n, np.minimum(self.ext, v), self.ext))
        bas1 = p & (ext - v >= SEUIL_FLASH - TOL) & (v < SEUIL_SOMBRE)
        haut1 = n & (v - ext >= SEUIL_FLASH - TOL) & (ext < SEUIL_SOMBRE)
        amp = np.where(bas1, ext - v, np.where(haut1, v - ext, amp)).astype(np.float32)
        montee = haut0 | haut1
        descente = bas0 | bas1
        ev = montee | descente
        s[montee] = 1
        s[descente] = -1
        ext[ev] = v[ev]
        self.ext = ext.astype(np.float32)
        return ev, amp


class FenetreSept:
    """Indique les éléments qui comptent sept transitions en moins d'une seconde (D3)."""

    def __init__(self, n: int, hz: float):
        self.hz = hz
        self.anneau = np.full((TRANSITIONS_REFUSEES, n), -(2**30), dtype=np.int32)
        self.compte = np.zeros(n, dtype=np.int64)
        self.drapeau = np.zeros(n, dtype=bool)

    def evenements(self, i: int, idx: np.ndarray):
        if idx.size == 0:
            return
        k = self.compte[idx] % TRANSITIONS_REFUSEES
        ancien = self.anneau[k, idx]
        self.drapeau[idx] |= (i - ancien.astype(np.int64)) < self.hz
        self.anneau[k, idx] = i
        self.compte[idx] += 1


def max_transitions_par_seconde(instants: np.ndarray, hz: float) -> int:
    """Plus grand nombre d'instants (indices) contenus dans une fenêtre de moins d'une seconde."""
    if instants.size == 0:
        return 0
    fin = np.searchsorted(instants, instants + hz - 1e-9, side="right")
    return int((fin - np.arange(instants.size)).max())


def integrale(a: np.ndarray) -> np.ndarray:
    """Image intégrale (H + 1, W + 1) en float64 (NumPy seul)."""
    out = np.zeros((a.shape[0] + 1, a.shape[1] + 1), dtype=np.float64)
    np.cumsum(np.cumsum(a, axis=0, dtype=np.float64), axis=1, out=out[1:, 1:])
    return out


class Fenetres:
    """Rectangles (y0, y1, x0, x1) balayés et somme d'une image sur chacun."""

    def __init__(self, h: int, w: int, fh: int, fw: int, pas_y: int, pas_x: int):
        def positions(taille, f, pas):
            if f >= taille:
                return [0]
            pos = list(range(0, taille - f + 1, max(1, pas)))
            if pos[-1] != taille - f:
                pos.append(taille - f)
            return pos

        ys = positions(h, fh, pas_y)
        xs = positions(w, fw, pas_x)
        yy, xx = np.meshgrid(ys, xs, indexing="ij")
        self.y0 = yy.ravel()
        self.x0 = xx.ravel()
        self.y1 = np.minimum(self.y0 + fh, h)
        self.x1 = np.minimum(self.x0 + fw, w)
        self.n = self.y0.size

    def sommes(self, integ: np.ndarray) -> np.ndarray:
        return (integ[self.y1, self.x1] - integ[self.y0, self.x1]
                - integ[self.y1, self.x0] + integ[self.y0, self.x0])


def longueurs_de_plages(signes: np.ndarray, histo: np.ndarray):
    """Ajoute à `histo` les longueurs des plages non nulles de même valeur, ligne par ligne."""
    if signes.size == 0:
        return
    nl, nc = signes.shape
    pad = np.zeros((nl, nc + 2), dtype=np.int8)
    pad[:, 1:-1] = signes
    plat = pad.ravel()
    bords = np.flatnonzero(np.diff(plat) != 0) + 1
    if bords.size < 2:
        return
    debuts = bords[:-1]
    longueurs = np.diff(bords)
    valeurs = plat[debuts]
    garde = valeurs != 0
    lg = np.minimum(longueurs[garde], histo.size - 1)
    np.add.at(histo, lg, 1)


def longueurs_par_pixel(signes: np.ndarray) -> np.ndarray:
    """Pour chaque pixel, longueur de la plage (suite de valeurs non nulles égales, ligne par
    ligne) à laquelle il appartient ; 0 hors plage."""
    nl, nc = signes.shape
    pad = np.zeros((nl, nc + 1), dtype=np.int8)
    pad[:, :nc] = signes
    plat = pad.ravel()
    change = np.empty(plat.size, dtype=bool)
    change[0] = True
    np.not_equal(plat[1:], plat[:-1], out=change[1:])
    debuts = np.flatnonzero(change)
    longueurs = np.diff(np.append(debuts, plat.size)).astype(np.int32)
    par_pixel = np.repeat(longueurs, longueurs)
    par_pixel[plat == 0] = 0
    return par_pixel.reshape(nl, nc + 1)[:, :nc]


def somme_boite(integ: np.ndarray, r: int) -> np.ndarray:
    """Somme sur la fenêtre carrée [y − r, y + r] × [x − r, x + r] (coupée aux bords) en chaque
    pixel, depuis une image intégrale (H + 1, W + 1)."""
    h, w = integ.shape[0] - 1, integ.shape[1] - 1
    y, x = np.arange(h), np.arange(w)
    y0, y1 = np.clip(y - r, 0, h), np.clip(y + r + 1, 0, h)
    x0, x1 = np.clip(x - r, 0, w), np.clip(x + r + 1, 0, w)
    return (integ[np.ix_(y1, x1)] - integ[np.ix_(y0, x1)]
            - integ[np.ix_(y1, x0)] + integ[np.ix_(y0, x0)])


def aire_boite(h: int, w: int, r: int) -> np.ndarray:
    y, x = np.arange(h), np.arange(w)
    ly = np.clip(y + r + 1, 0, h) - np.clip(y - r, 0, h)
    lx = np.clip(x + r + 1, 0, w) - np.clip(x - r, 0, w)
    return (ly[:, None] * lx[None, :]).astype(np.float64)


class Champs:
    """Toutes les positions (au pas donné) d'un champ de 10° de fw × fh px (D4)."""

    def __init__(self, h: int, w: int, fh: int, fw: int, pas: int = 1):
        def positions(taille, f):
            if f >= taille:
                return np.array([0])
            pos = list(range(0, taille - f + 1, max(1, pas)))
            if pos[-1] != taille - f:
                pos.append(taille - f)
            return np.array(pos)

        self.fh, self.fw, self.pas = fh, fw, max(1, pas)
        self.ys = positions(h, fh)
        self.xs = positions(w, fw)
        self.y1 = np.minimum(self.ys + fh, h)
        self.x1 = np.minimum(self.xs + fw, w)
        self.n = int(self.ys.size * self.xs.size)
        self.aire = float(fw * fh)
        self.sous_estimation_max = (self.pas - 1) * (fw + fh) / (fw * fh)

    def parts(self, integ: np.ndarray) -> np.ndarray:
        """Part du champ couverte par l'image sommée, pour chaque position (forme (ny, nx))."""
        y0, y1, x0, x1 = self.ys, self.y1, self.xs, self.x1
        s = (integ[np.ix_(y1, x1)] - integ[np.ix_(y0, x1)]
             - integ[np.ix_(y1, x0)] + integ[np.ix_(y0, x0)])
        return s / self.aire

    def coin(self, k: int) -> list:
        return [int(self.xs[k % self.xs.size]), int(self.ys[k // self.xs.size])]


class Historique:
    """Transitions de champ (part simultanée > 25 %, D5) de chaque position, rafraîchissement par
    rafraîchissement, en bits compactés ; bilan exact sur fenêtre glissante d'une seconde (D3)."""

    def __init__(self, champs: Champs):
        self.champs = champs
        self.instants = []
        self.bits = []
        self.part_max = 0.0
        self.pos_part_max = None

    def ajouter(self, i: int, parts: np.ndarray):
        plat = parts.ravel()
        k = int(np.argmax(plat))
        if plat[k] > self.part_max:
            self.part_max = float(plat[k])
            self.pos_part_max = self.champs.coin(k)
        drap = plat > PART_CHAMP + TOL
        if drap.any():
            self.instants.append(i)
            self.bits.append(np.packbits(drap))

    def bilan(self, hz: float) -> dict:
        n = self.champs.n
        f = len(self.instants)
        maxi = np.zeros(n, dtype=np.int64)
        if f:
            t = np.array(self.instants, dtype=np.int64)
            fin = np.searchsorted(t, t + hz - 1e-9, side="right")
            pile = np.stack(self.bits)
            nb = pile.shape[1]
            pas = max(1, int(4_000_000 // max(1, 8 * f)))
            for b0 in range(0, nb, pas):
                u = np.unpackbits(pile[:, b0:b0 + pas], axis=1)
                cum = np.zeros((f + 1, u.shape[1]), dtype=np.int32)
                np.cumsum(u, axis=0, out=cum[1:])
                comptes = cum[fin] - cum[:-1]
                m = comptes.max(axis=0)
                lo = 8 * b0
                hi = min(n, lo + m.size)
                if hi > lo:
                    maxi[lo:hi] = m[: hi - lo]
        k = int(np.argmax(maxi))
        return {
            "part_max_simultanee": self.part_max,
            "champ_de_la_part_max_xy": self.pos_part_max,
            "transitions_de_champ_max_sur_1s": int(maxi[k]),
            "flashs_de_champ_max_sur_1s": int(maxi[k]) / 2.0,
            "champ_le_plus_defavorable_xy": self.champs.coin(k) if maxi[k] > 0 else None,
            "champs_en_depassement": int((maxi >= TRANSITIONS_REFUSEES).sum()),
            "champs_examines": n,
            "depasse": bool(maxi[k] >= TRANSITIONS_REFUSEES),
        }


def mediane_histo(histo: np.ndarray):
    total = int(histo.sum())
    if total == 0:
        return None
    cum = np.cumsum(histo)
    return int(np.searchsorted(cum, (total + 1) / 2.0))


def quantile_histo(histo: np.ndarray, q: float):
    total = int(histo.sum())
    if total == 0:
        return None
    cum = np.cumsum(histo)
    return int(np.searchsorted(cum, q * total))


def pente_par_seconde(serie: np.ndarray, hz: float) -> float:
    if serie.size < 2:
        return 0.0
    t = np.arange(serie.size) / hz
    t = t - t.mean()
    d = float((t * t).sum())
    return float((t * (serie - serie.mean())).sum() / d) if d > 0 else 0.0


# ---------------------------------------------------------------------------------------------
# Géométrie
# ---------------------------------------------------------------------------------------------


def geometrie(w: int, h: int, mode: str, pas_mm: float | None, distance_mm: float | None) -> dict:
    """Taille du champ de 10° et du grain de 0,1° en pixels d'image (D4, D8)."""
    if mode == "physique":
        if not (pas_mm and distance_mm and pas_mm > 0 and distance_mm > 0):
            raise ValueError("géométrie physique : pas du pixel et distance obligatoires")
        fw = distance_mm * CHAMP_LARGEUR_RAD / pas_mm
        fh = distance_mm * CHAMP_HAUTEUR_RAD / pas_mm
        grain = distance_mm * math.tan(math.radians(GRAIN_DEG)) / pas_mm
        texte = (f"pas du pixel {pas_mm:g} mm, distance {distance_mm:g} mm (HYPOTHÈSE de "
                 "géométrie fournie par l'appelant, non mesurée par l'outil)")
    elif mode == "css":
        fw, fh = float(REF_CHAMP[0]), float(REF_CHAMP[1])
        grain = (REF_CHAMP[0] / 10.0) * GRAIN_DEG
        texte = ("un pixel d'image = un pixel de la Note 1 (341 × 256 px pour 10°, environ "
                 "0,0293° par pixel) ; 0,1° = 3,41 px à la même échelle")
    elif mode == "reference":
        fw = REF_CHAMP[0] * w / REF_ECRAN[0]
        fh = REF_CHAMP[1] * h / REF_ECRAN[1]
        grain = (REF_CHAMP[0] / 10.0) * GRAIN_DEG * w / REF_ECRAN[0]
        texte = "image vue en 1024 × 768 (Note 1 des seuils) ; le champ est le tiers de l'image"
    else:
        raise ValueError(f"géométrie inconnue : {mode}")
    return {
        "mode": mode,
        "description": texte,
        "champ_10deg_px": [max(1, int(round(fw))), max(1, int(round(fh)))],
        "champ_10deg_px_exact": [fw, fh],
        "grain_0_1deg_px": grain,
        "pas_mm": pas_mm,
        "distance_mm": distance_mm,
    }


# ---------------------------------------------------------------------------------------------
# Analyse
# ---------------------------------------------------------------------------------------------


class Analyseur:
    def __init__(self, h: int, w: int, couleur: bool, hz: float, geo: dict,
                 zones: tuple[int, int] = (8, 8), reponse_ms: float | None = None,
                 decimation: int | None = None, echantillons: int = 1024,
                 pas_champ: int = 1):
        self.h, self.w, self.couleur, self.hz = h, w, couleur, hz
        self.geo = geo
        fw, fh = geo["champ_10deg_px"]
        self.champs = Champs(h, w, fh, fw, pas_champ)
        self.hist_sans = Historique(self.champs)
        self.hist_avec = Historique(self.champs)
        self.hist_rouge = Historique(self.champs) if couleur else None
        nzx, nzy = zones
        self.zones_dim = (nzx, nzy)
        zh, zw = max(1, h // nzy), max(1, w // nzx)
        self.zones = Fenetres(h, w, zh, zw, zh, zw)
        self.aire_zone = (self.zones.y1 - self.zones.y0) * (self.zones.x1 - self.zones.x0)
        self.reponse_ms = reponse_ms
        self.alpha = None
        if reponse_ms is not None and reponse_ms > 0:
            self.alpha = 1.0 - math.exp(-(1000.0 / hz) / reponse_ms)
        if decimation is None:
            decimation = 1
            while (h // decimation) * (w // decimation) > 4_000_000:
                decimation += 1
        self.decimation = decimation
        self.grain_px = geo["grain_0_1deg_px"]
        self.bloc = max(1, int(math.floor(self.grain_px)))
        self.r_local = max(1, int(round(FENETRE_LOCALE_DEMI * self.grain_px)))
        self.aire_locale = aire_boite(h, w, self.r_local)
        self.ech_idx = None
        self.n_ech = echantillons
        self.i = 0
        self.prec = None
        self.prec_lin = None
        self.prec_src = None
        # séries
        self.moy, self.ecart = [], []
        self.zone_moy = []
        self.ech = []
        self.part_sig = []
        self.changements = []  # (i, part de surface changée, |delta moyenne|)
        self.hist_amp = np.zeros(10, dtype=np.int64)
        self.hist_grain_l = np.zeros(max(h, w) + 2, dtype=np.int64)
        self.hist_grain_c = np.zeros(max(h, w) + 2, dtype=np.int64)
        self.n_transitions = 0
        self.n_fines = 0
        self.n_equilibrees = 0
        self.n_exemptees = 0
        self.n_rouge_sature = 0
        self.transitions_rouges = 0

    # -- initialisation sur la première image -----------------------------------------------
    def _init(self, lum, lin, integ):
        self.hyst = Hysteresis(lum)
        self.hyst_local = Hysteresis(self._moyenne_locale(integ))
        d = self.decimation
        self.sous = lum[::d, ::d].shape
        self.fen_pix = FenetreSept(self.sous[0] * self.sous[1], self.hz)
        self.compte_pix = np.zeros(lum.shape, dtype=np.int32)
        bh, bw = self.h // self.bloc, self.w // self.bloc
        self.blocs_ok = bh >= 1 and bw >= 1
        if self.blocs_ok:
            self.hyst_bloc = Hysteresis(self._blocs(lum))
            self.fen_bloc = FenetreSept(bh * bw, self.hz)
            self.max_delta_bloc = 0.0
        rng = np.random.default_rng(0)
        n = self.h * self.w
        k = min(self.n_ech, n)
        self.ech_idx = np.sort(rng.choice(n, size=k, replace=False))
        if self.couleur:
            self.ref_u, self.ref_v = chromaticite_uv(lin)
            self.ref_rouge = rouge_sature(lin)
            self.fen_rouge = FenetreSept(self.sous[0] * self.sous[1], self.hz)

    def _blocs(self, lum):
        b = self.bloc
        bh, bw = self.h // b, self.w // b
        return lum[: bh * b, : bw * b].reshape(bh, b, bw, b).mean(axis=(1, 3))

    def _moyenne_locale(self, integ):
        return (somme_boite(integ, self.r_local) / self.aire_locale).astype(np.float32)

    def _exemptes(self, ev, sens, integ):
        """Pixels en transition exemptés par l'exception du motif fin (D8), et leurs
        composantes « fin » et « équilibré » ; met à jour l'hystérésis des moyennes locales."""
        ev_local, _ = self.hyst_local.pas(self._moyenne_locale(integ))
        if not ev.any():
            vide = np.zeros(ev.shape, dtype=bool)
            return vide, vide, ~ev_local
        sig = np.where(ev, sens, 0).astype(np.int8)
        # grain médian global, pour information (lignes et colonnes échantillonnées)
        lignes = np.unique(np.linspace(0, self.h - 1, min(self.h, 64)).astype(int))
        colonnes = np.unique(np.linspace(0, self.w - 1, min(self.w, 64)).astype(int))
        longueurs_de_plages(sig[lignes, :], self.hist_grain_l)
        longueurs_de_plages(sig[:, colonnes].T.copy(), self.hist_grain_c)
        # médiane locale des longueurs de plages : chaque plage pèse 1 (poids 1 / longueur)
        fin = None
        for lg in (longueurs_par_pixel(sig), longueurs_par_pixel(sig.T.copy()).T):
            poids = np.where(ev, 1.0 / np.maximum(lg, 1), 0.0)
            gros = np.where(lg >= self.grain_px - TOL, poids, 0.0)
            tot = somme_boite(integrale(poids), self.r_local)
            grossieres = somme_boite(integrale(gros), self.r_local)
            f = 2.0 * grossieres < tot - 1e-9
            fin = f if fin is None else (fin & f)
        return fin, ev & fin & ~ev_local, ~ev_local

    # -- une image par rafraîchissement ------------------------------------------------------
    def ajouter(self, lin: np.ndarray, nouvelle: bool = True):
        """Ajoute le rafraîchissement suivant ; `nouvelle` : l'image d'entrée diffère de la
        précédente. Les grandeurs de CU-12 (a) et les tenues se calculent sur les images
        d'entrée, avant le modèle de persistance éventuel."""
        if nouvelle or self.prec_src is None:
            lum_src = luminance_relative(lin)
            if self.prec_src is not None:
                diff_src = np.abs(lum_src - self.prec_src)
                change = diff_src > TOL
                if change.any():
                    self.changements.append((self.i, float(change.mean()),
                                             abs(float(lum_src.mean(dtype=np.float64))
                                                 - float(self.prec_src.mean(dtype=np.float64)))))
            self.prec_src = lum_src
        if self.alpha is not None:
            if self.prec_lin is None:
                y = lin.astype(np.float32)
            else:
                y = (self.prec_lin + self.alpha * (lin - self.prec_lin)).astype(np.float32)
            nouvelle = self.prec_lin is None or not np.array_equal(y, self.prec_lin)
            lin = y
        self.prec_lin = lin
        lum = luminance_relative(lin)
        i = self.i
        if i > 0 and not nouvelle:
            # Image identique à la précédente : aucune transition possible ; séries prolongées.
            self.moy.append(self.moy[-1])
            self.ecart.append(self.ecart[-1])
            self.zone_moy.append(self.zone_moy[-1])
            if self.couleur:
                self.n_rouge_sature += int(self._rouge_courant.sum())
            self.ech.append(self.ech[-1])
            self.part_sig.append(0.0)
            self.i += 1
            return
        integ = integrale(lum)
        if i == 0:
            self._init(lum, lin, integ)
        moy = float(lum.mean(dtype=np.float64))
        self.moy.append(moy)
        self.ecart.append(float(lum.std(dtype=np.float64)))
        self.zone_moy.append((self.zones.sommes(integ) / self.aire_zone).astype(np.float32))
        self.ech.append(lum.ravel()[self.ech_idx].copy())
        if i == 0:
            self.part_sig.append(0.0)
            if self.couleur:
                self._rouge_courant = self.ref_rouge.copy()
                self.n_rouge_sature += int(self._rouge_courant.sum())
            self.prec = lum
            self.i += 1
            return
        # transitions significatives par pixel (D2)
        ev, amp = self.hyst.pas(lum)
        self.compte_pix += ev
        if ev.any():
            a = amp[ev]
            idx = np.minimum((a * 10).astype(np.int64), 9)
            np.add.at(self.hist_amp, idx, 1)
        d = self.decimation
        self.fen_pix.evenements(i, np.flatnonzero(ev[::d, ::d].ravel()))
        self.part_sig.append(float(ev.mean()))
        # exception locale du motif fin (D8) et surfaces simultanées par champ (D5, D6)
        fin, exempt, equilibre = self._exemptes(ev, self.hyst.sens, integ)
        n_ev = int(ev.sum())
        self.n_transitions += n_ev
        if n_ev:
            self.n_fines += int((ev & fin).sum())
            self.n_equilibrees += int((ev & equilibre).sum())
            self.n_exemptees += int(exempt.sum())
            self.hist_sans.ajouter(i, self.champs.parts(integrale(ev)))
            self.hist_avec.ajouter(i, self.champs.parts(integrale(ev & ~exempt)))
        # blocs de 0,1° (D16)
        if self.blocs_ok:
            b = self._blocs(lum)
            evb, _ = self.hyst_bloc.pas(b)
            self.fen_bloc.evenements(i, np.flatnonzero(evb.ravel()))
            self.max_delta_bloc = max(self.max_delta_bloc,
                                      float(np.abs(b - self._blocs(self.prec)).max()))
        # rouge (D7)
        if self.couleur:
            u, v = chromaticite_uv(lin)
            rouge = rouge_sature(lin)
            self._rouge_courant = rouge
            self.n_rouge_sature += int(rouge.sum())
            duv = np.hypot(u - self.ref_u, v - self.ref_v)
            evr = (duv > ECART_UV_ROUGE + TOL) & (rouge | self.ref_rouge)
            self.transitions_rouges += int(evr.sum())
            self.ref_u = np.where(evr, u, self.ref_u)
            self.ref_v = np.where(evr, v, self.ref_v)
            self.ref_rouge = np.where(evr, rouge, self.ref_rouge)
            self.fen_rouge.evenements(i, np.flatnonzero(evr[::d, ::d].ravel()))
            if evr.any():
                self.hist_rouge.ajouter(i, self.champs.parts(integrale(evr)))
        self.prec = lum
        self.i += 1

    # -- bilan ----------------------------------------------------------------------------------
    def _transitions_serie(self, series: np.ndarray) -> dict:
        """Transitions (D2) et maximum sur une seconde (D3) de séries 1-D en colonnes."""
        h = Hysteresis(series[0])
        instants = [[] for _ in range(series.shape[1])]
        for i in range(1, series.shape[0]):
            ev, _ = h.pas(series[i])
            for j in np.flatnonzero(ev):
                instants[j].append(i)
        maxs = [max_transitions_par_seconde(np.array(t, dtype=np.int64), self.hz)
                for t in instants]
        totaux = [len(t) for t in instants]
        return {"max_sur_1s": maxs, "totaux": totaux}

    def resultat(self) -> dict:
        n = self.i
        hz = self.hz
        duree = n / hz
        moy = np.array(self.moy)
        ecart = np.array(self.ecart)
        r = {}
        # luminance globale
        tg = self._transitions_serie(moy.reshape(-1, 1).astype(np.float32))
        r["luminance_globale"] = {
            "definition": "D10_luminance_globale",
            "moyenne": float(moy.mean()),
            "minimum": float(moy.min()),
            "maximum": float(moy.max()),
            "crete_a_crete": float(moy.max() - moy.min()),
            "profondeur_de_modulation": (float((moy.max() - moy.min()) / (moy.max() + moy.min()))
                                         if moy.max() + moy.min() > 0 else 0.0),
            "variation_max_entre_rafraichissements": float(np.abs(np.diff(moy)).max()) if n > 1 else 0.0,
            "transitions_significatives": tg["totaux"][0],
            "transitions_max_sur_1s": tg["max_sur_1s"][0],
            "depasse_si_lue_seule": tg["max_sur_1s"][0] >= TRANSITIONS_REFUSEES,
        }
        # luminance locale par zones
        zm = np.array(self.zone_moy)
        tz = self._transitions_serie(zm)
        r["luminance_locale"] = {
            "definition": "D11_luminance_locale",
            "grille_zones": list(self.zones_dim),
            "zones": int(zm.shape[1]),
            "crete_a_crete_max": float((zm.max(axis=0) - zm.min(axis=0)).max()),
            "variation_max_entre_rafraichissements": float(np.abs(np.diff(zm, axis=0)).max()) if n > 1 else 0.0,
            "transitions_max_sur_1s": int(max(tz["max_sur_1s"])),
            "zones_a_sept_transitions_ou_plus_sur_1s": int(sum(m >= TRANSITIONS_REFUSEES for m in tz["max_sur_1s"])),
        }
        # transitions par pixel
        cp = self.compte_pix if n > 0 else np.zeros(1)
        total_amp = int(self.hist_amp.sum())
        r["transitions"] = {
            "definition": "D2_transition",
            "frequence_moyenne_par_pixel_hz": float(cp.mean() / duree) if duree > 0 else 0.0,
            "frequence_max_par_pixel_hz": float(cp.max() / duree) if duree > 0 else 0.0,
            "part_des_pixels_avec_transition": float((cp > 0).mean()),
            "part_des_pixels_par_rafraichissement_moyenne": float(np.mean(self.part_sig)) if self.part_sig else 0.0,
            "part_des_pixels_par_rafraichissement_max": float(np.max(self.part_sig)) if self.part_sig else 0.0,
            "amplitude_a_la_confirmation": {
                "note": "borne basse de l'écart entre crête et creux (D2) ; classes de 0,1",
                "histogramme_0_1_a_1_0": [int(x) for x in self.hist_amp],
                "part_amplitude_0_9_ou_plus": float(self.hist_amp[9] / total_amp) if total_amp else 0.0,
            },
        }
        # flashs généraux, sans puis avec l'exception locale du motif fin
        sans = self.hist_sans.bilan(hz)
        avec = self.hist_avec.bilan(hz)
        r["flashs_generaux"] = dict(
            sans,
            definition="D4_champ_10deg ; D5_surface_concurrente ; D6_flash_general ; D3_fenetre_1s",
            pas_de_balayage_px=self.champs.pas,
            sous_estimation_max_de_la_part_due_au_pas=self.champs.sous_estimation_max,
            apres_exception_motif_fin=dict(avec, definition="D8_exception_motif_fin"),
        )
        # exception du motif fin
        gl = mediane_histo(self.hist_grain_l)
        gc = mediane_histo(self.hist_grain_c)
        grains = [g for g in (gl, gc) if g is not None]
        nt = self.n_transitions
        exception = bool(sans["depasse"] and not avec["depasse"])
        r["exception_motif_fin"] = {
            "definition": "D8_exception_motif_fin",
            "evaluation": "locale (fenêtre d'environ 1° autour de chaque pixel, à chaque rafraîchissement)",
            "fenetre_locale_px": 2 * self.r_local + 1,
            "seuil_0_1deg_px": self.grain_px,
            "grain_px": max(grains) if grains else None,
            "grain_px_lignes": gl,
            "grain_px_colonnes": gc,
            "grain_px_p90": max([q for q in (quantile_histo(self.hist_grain_l, 0.9),
                                              quantile_histo(self.hist_grain_c, 0.9)) if q is not None],
                                default=None),
            "grain_global_note": "médiane globale, pour information ; ne décide rien",
            "part_des_transitions_fines": float(self.n_fines / nt) if nt else 0.0,
            "part_des_transitions_equilibrees": float(self.n_equilibrees / nt) if nt else 0.0,
            "part_des_transitions_exemptees": float(self.n_exemptees / nt) if nt else 0.0,
            "applicable": exception,
            "statut": "INTERPRÉTATION précisée par délégation, révisable par le propriétaire",
        }
        # 2.3.2
        r["aaa_2_3_2"] = {
            "definition": "D9_aaa_2_3_2",
            "decimation_pixel": self.decimation,
            "part_des_pixels_a_plus_de_trois_flashs_sur_1s": float(self.fen_pix.drapeau.mean()),
            "au_moins_un_pixel": bool(self.fen_pix.drapeau.any()),
        }
        # rouge
        if self.couleur:
            cr = self.hist_rouge.bilan(hz)
            r["flashs_rouges"] = dict(
                cr,
                definition="D7_flash_rouge ; D3_fenetre_1s",
                part_moyenne_de_pixels_rouge_sature=float(self.n_rouge_sature / (n * self.h * self.w)),
                transitions_rouges_par_pixel=int(self.transitions_rouges),
                part_des_pixels_a_plus_de_trois_flashs_rouges_sur_1s=float(self.fen_rouge.drapeau.mean()),
            )
        else:
            r["flashs_rouges"] = {
                "definition": "D7_flash_rouge",
                "note": "entrée en luminance seule (R = V = B) : aucun rouge saturé possible",
                "depasse": False,
            }
        # résidu à 0,1°
        if self.blocs_ok:
            r["residu_0_1deg"] = {
                "definition": "D16_residu_0_1deg",
                "bloc_px": self.bloc,
                "variation_max_de_bloc": float(self.max_delta_bloc),
                "part_des_blocs_a_plus_de_trois_flashs_sur_1s": float(self.fen_bloc.drapeau.mean()),
            }
        # stabilité
        sec = max(1, int(round(hz)))
        r["stabilite_photometrique"] = {
            "definition": "D12_stabilite",
            "moyenne_pente_par_s": pente_par_seconde(moy, hz),
            "moyenne_ecart_type": float(moy.std()),
            "moyenne_premiere_seconde": float(moy[:sec].mean()),
            "moyenne_derniere_seconde": float(moy[-sec:].mean()),
            "ecart_type_spatial_moyen": float(ecart.mean()),
            "ecart_type_spatial_pente_par_s": pente_par_seconde(ecart, hz),
            "ecart_type_spatial_ecart_type": float(ecart.std()),
            "ecran_physique": "NOT RUN",
        }
        # spectre
        ech = np.array(self.ech, dtype=np.float64)
        if n >= 4:
            x = ech - ech.mean(axis=0)
            p = (np.abs(np.fft.rfft(x, axis=0)) ** 2).mean(axis=1)
            f = np.fft.rfftfreq(n, d=1.0 / hz)
            p[0] = 0.0
            tot = float(p.sum())
            def bande(a, b):
                m = (f >= a) & (f < b)
                return float(p[m].sum() / tot) if tot > 0 else 0.0
            pg = np.abs(np.fft.rfft(moy - moy.mean())) ** 2
            pg[0] = 0.0
            r["spectre_temporel"] = {
                "definition": "D13_spectre",
                "pixels_echantillonnes": int(ech.shape[1]),
                "resolution_hz": float(hz / n),
                "frequence_dominante_hz": float(f[int(np.argmax(p))]) if tot > 0 else None,
                "part_puissance_sous_3hz": bande(1e-12, 3.0),
                "part_puissance_3_a_30hz": bande(3.0, 30.0 + 1e-9),
                "part_puissance_au_dessus_de_30hz": bande(30.0 + 1e-9, hz),
                "frequence_dominante_moyenne_globale_hz": float(f[int(np.argmax(pg))]) if float(pg.sum()) > 0 else None,
            }
        # CU-12 (a)
        ch = self.changements
        r["cu12_a"] = {
            "definition": "D15_cu12_a",
            "changements_d_image": len(ch),
            "changements_par_seconde": float(len(ch) / duree) if duree > 0 else 0.0,
            "part_de_surface_changee_moyenne": float(np.mean([c[1] for c in ch])) if ch else 0.0,
            "part_de_surface_changee_max": float(np.max([c[1] for c in ch])) if ch else 0.0,
            "variation_de_moyenne_max": float(np.max([c[2] for c in ch])) if ch else 0.0,
        }
        # tenues observées
        debuts = [0] + [c[0] for c in ch]
        tenues = np.diff(debuts + [n])
        valeurs, comptes = np.unique(tenues, return_counts=True)
        r["tenues_observees"] = {str(int(v)): int(c) for v, c in zip(valeurs, comptes)}
        r["verdicts"] = {
            "lecture": ("lecture outillée des définitions de WCAG 2.2 (D1 à D9) sur les valeurs de "
                        "pixels ; ni certification, ni avis médical, ni qualification d'un profil"),
            "seuil_general_depasse_sans_exception": bool(sans["depasse"]),
            "exception_motif_fin_applicable": exception,
            "seuil_general_depasse": bool(avec["depasse"]),
            "seuil_rouge_depasse": bool(r["flashs_rouges"]["depasse"]),
            "plus_de_trois_flashs_par_seconde_quelque_part_2_3_2": r["aaa_2_3_2"]["au_moins_un_pixel"],
            "luminance_globale_seule_depasse": r["luminance_globale"]["depasse_si_lue_seule"],
        }
        return r


# ---------------------------------------------------------------------------------------------
# Pilote
# ---------------------------------------------------------------------------------------------


def _arrondi(x):
    if isinstance(x, dict):
        return {k: _arrondi(v) for k, v in x.items()}
    if isinstance(x, (list, tuple)):
        return [_arrondi(v) for v in x]
    if isinstance(x, (bool, np.bool_)):
        return bool(x)
    if isinstance(x, (int, np.integer)):
        return int(x)
    if isinstance(x, (float, np.floating)):
        v = float(x)
        if not math.isfinite(v):
            return None
        v = round(v, 6)
        return 0.0 if v == 0 else v
    return x


def analyser(source, hz: float, tenue=None, eps=None, geo_mode="reference", pas_mm=None,
             distance_mm=None, zones=(8, 8), reponse_ms=None, decimation=None,
             max_images=None, lineaire=False, pas_champ=1) -> dict:
    """Analyse une `Source` (ou un tableau NumPy (T, H, W[, 3])) ; rend le dictionnaire complet."""
    if isinstance(source, np.ndarray):
        tableau = source

        class _S:
            nom = "tableau en mémoire"
            format = "tableau NumPy"
            n = int(tableau.shape[0])
            hz_meta = None

            @staticmethod
            def image(k):
                img = np.asarray(tableau[k])
                return img[..., :3] if img.ndim == 3 and img.shape[2] == 4 else img

        source = _S()
    if not (hz and hz > 0):
        raise ValueError("fréquence de rafraîchissement --hz obligatoire et > 0")
    if tenue is not None and eps is not None:
        raise ValueError("--tenue et --etats-par-seconde s'excluent")
    if tenue is not None and tenue < 1:
        raise ValueError("--tenue >= 1")
    if eps is not None and not (0 < eps <= hz):
        raise ValueError("--etats-par-seconde dans ]0, hz]")
    if pas_champ is None or pas_champ < 1:
        raise ValueError("--pas-champ >= 1")
    plan = plan_de_presentation(source.n, hz, tenue, eps, max_images)
    if plan.size < 2:
        raise ValueError("au moins deux rafraîchissements sont nécessaires")
    premiere = source.image(int(plan[0]))
    h, w = premiere.shape[:2]
    couleur = premiere.ndim == 3 and premiere.shape[2] >= 3
    geo = geometrie(w, h, geo_mode, pas_mm, distance_mm)
    an = Analyseur(h, w, couleur, hz, geo, zones=zones, reponse_ms=reponse_ms,
                   decimation=decimation, pas_champ=pas_champ)
    dernier = None
    img_lin = None
    img_prec = None
    for i, k in enumerate(plan):
        k = int(k)
        nouvelle = k != dernier
        if nouvelle:
            img = source.image(k)
            if img.shape[:2] != (h, w):
                raise ValueError(f"image {k} : dimensions {img.shape[:2]} différentes de {(h, w)}")
            if img_prec is not None and np.array_equal(img, img_prec):
                nouvelle = False  # même contenu (image tenue, par exemple export par présentation)
            else:
                img_lin = vers_lineaire(img, lineaire)
                if couleur and img_lin.ndim == 2:
                    img_lin = np.repeat(img_lin[..., None], 3, axis=2)
            img_prec = img
        an.ajouter(img_lin, nouvelle=nouvelle)
        dernier = k
    res = an.resultat()
    mode = "tenue" if tenue is not None else ("etats_par_seconde" if eps is not None else "presentation")
    out = {
        "outil": {"nom": "research/tools/confort_visuel/caracteriser.py", "version": VERSION},
        "nature": ("CALCUL sur les valeurs de pixels de la séquence (sRGB supposé) ; aucune mesure "
                   "de l'écran physique" + (" ; persistance de l'écran : SIMULATION (modèle du "
                                             "premier ordre)" if reponse_ms else "")),
        "entree": {
            "nom": source.nom,
            "format": source.format,
            "images_source": int(source.n),
            "dimensions_lxh": [w, h],
            "couleur": bool(couleur),
            "valeurs": "linéaires" if lineaire else "codes sRGB",
        },
        "cadence": {
            "definition": "D14_cadence",
            "hz": hz,
            "mode": mode,
            "tenue": tenue,
            "etats_par_seconde": eps,
            "rafraichissements_analyses": int(plan.size),
            "duree_s": plan.size / hz,
            "reponse_ecran_ms": reponse_ms,
            "tenues_observees": res.pop("tenues_observees"),
        },
        "geometrie": dict(geo, definition="D4_champ_10deg", positions_de_champ=int(an.champs.n)),
        "definitions": DEFINITIONS,
        "limites": LIMITES,
    }
    out.update(res)
    return _arrondi(out)


def texte(res: dict) -> str:
    e, c, g = res["entree"], res["cadence"], res["geometrie"]
    lg, ll, tr = res["luminance_globale"], res["luminance_locale"], res["transitions"]
    fg, fr, ex = res["flashs_generaux"], res["flashs_rouges"], res["exception_motif_fin"]
    st, cu, v = res["stabilite_photometrique"], res["cu12_a"], res["verdicts"]
    lignes = [
        f"Caractérisation photométrique ({res['outil']['nom']} {res['outil']['version']})",
        f"Nature : {res['nature']}",
        f"Entrée : {e['nom']} ({e['format']}), {e['dimensions_lxh'][0]} × {e['dimensions_lxh'][1]}, "
        f"{e['images_source']} images, couleur : {'oui' if e['couleur'] else 'non'}",
        f"Cadence : {c['hz']} Hz, mode {c['mode']}, {c['rafraichissements_analyses']} "
        f"rafraîchissements ({c['duree_s']} s), tenues observées {c['tenues_observees']}",
        f"Géométrie [D4] : {g['description']} ; champ de 10° = {g['champ_10deg_px'][0]} × "
        f"{g['champ_10deg_px'][1]} px ; 0,1° = {g['grain_0_1deg_px']} px",
        "",
        f"[D10] Luminance globale : moyenne {lg['moyenne']}, crête à crête {lg['crete_a_crete']}, "
        f"profondeur de modulation {lg['profondeur_de_modulation']}, transitions max sur 1 s "
        f"{lg['transitions_max_sur_1s']}",
        f"[D11] Luminance locale ({ll['grille_zones'][0]} × {ll['grille_zones'][1]} zones) : crête à "
        f"crête max {ll['crete_a_crete_max']}, transitions max sur 1 s {ll['transitions_max_sur_1s']}",
        f"[D2] Transitions par pixel : {tr['frequence_moyenne_par_pixel_hz']} Hz en moyenne, "
        f"{tr['frequence_max_par_pixel_hz']} Hz au plus ; part des pixels par rafraîchissement "
        f"(max) {tr['part_des_pixels_par_rafraichissement_max']}",
        f"[D4, D5, D6] Surface simultanée max dans un champ : {fg['part_max_simultanee']} ; transitions "
        f"de champ max sur 1 s : {fg['transitions_de_champ_max_sur_1s']} ; champs en dépassement "
        f"{fg['champs_en_depassement']} / {fg['champs_examines']} (pas de balayage "
        f"{fg['pas_de_balayage_px']} px, sous-estimation max due au pas "
        f"{fg['sous_estimation_max_de_la_part_due_au_pas']})",
        f"[D8] Après exception locale : surface simultanée max "
        f"{fg['apres_exception_motif_fin']['part_max_simultanee']} ; transitions de champ max sur 1 s "
        f"{fg['apres_exception_motif_fin']['transitions_de_champ_max_sur_1s']} ; champs en dépassement "
        f"{fg['apres_exception_motif_fin']['champs_en_depassement']}",
        f"[D8] Fenêtre locale {ex['fenetre_locale_px']} px, 0,1° = {ex['seuil_0_1deg_px']} px ; part des "
        f"transitions fines {ex['part_des_transitions_fines']}, équilibrées "
        f"{ex['part_des_transitions_equilibrees']}, exemptées {ex['part_des_transitions_exemptees']} ; "
        f"grain médian global (information) {ex['grain_px']} px ; exception applicable : "
        f"{ex['applicable']}",
        f"[D7] Rouge : {fr.get('note', 'transitions de champ max sur 1 s ' + str(fr.get('transitions_de_champ_max_sur_1s')))}",
        f"[D9] 2.3.2 : part des pixels à plus de trois flashs sur 1 s "
        f"{res['aaa_2_3_2']['part_des_pixels_a_plus_de_trois_flashs_sur_1s']}",
        f"[D12] Stabilité : pente de la moyenne {st['moyenne_pente_par_s']} /s, écart type "
        f"{st['moyenne_ecart_type']} ; écran physique {st['ecran_physique']}",
        f"[D15] CU-12 (a) : {cu['changements_par_seconde']} changements d'image par seconde, surface "
        f"changée moyenne {cu['part_de_surface_changee_moyenne']}, variation de moyenne max "
        f"{cu['variation_de_moyenne_max']}",
    ]
    if "spectre_temporel" in res:
        sp = res["spectre_temporel"]
        lignes.append(
            f"[D13] Spectre : dominante {sp['frequence_dominante_hz']} Hz ; puissance < 3 Hz "
            f"{sp['part_puissance_sous_3hz']}, 3 à 30 Hz {sp['part_puissance_3_a_30hz']}, > 30 Hz "
            f"{sp['part_puissance_au_dessus_de_30hz']}")
    if "residu_0_1deg" in res:
        rr = res["residu_0_1deg"]
        lignes.append(
            f"[D16] Résidu à 0,1° (bloc {rr['bloc_px']} px) : variation max {rr['variation_max_de_bloc']}, "
            f"part des blocs à plus de trois flashs sur 1 s {rr['part_des_blocs_a_plus_de_trois_flashs_sur_1s']}")
    lignes += [
        "",
        "Verdicts (lecture outillée, ni certification ni avis médical) :",
        f"  seuil général dépassé sans l'exception : {v['seuil_general_depasse_sans_exception']}",
        f"  exception du motif fin applicable (interprétation) : {v['exception_motif_fin_applicable']}",
        f"  seuil général dépassé : {v['seuil_general_depasse']}",
        f"  seuil rouge dépassé : {v['seuil_rouge_depasse']}",
        f"  plus de trois flashs par seconde quelque part (2.3.2) : "
        f"{v['plus_de_trois_flashs_par_seconde_quelque_part_2_3_2']}",
        f"  luminance globale lue seule : {v['luminance_globale_seule_depasse']}",
    ]
    return "\n".join(lignes) + "\n"


def json_stable(res: dict) -> str:
    return json.dumps(res, ensure_ascii=False, sort_keys=True, indent=1) + "\n"


def _dims(s: str):
    m = re.fullmatch(r"\s*(\d+)\s*[xX×]\s*(\d+)\s*", s)
    if not m:
        raise argparse.ArgumentTypeError("format attendu : LxH")
    return int(m.group(1)), int(m.group(2))


def main(argv=None) -> int:
    ap = argparse.ArgumentParser(
        description="Caractérisation photométrique d'une séquence affichée (CALCUL, WCAG 2.2).")
    ap.add_argument("entree", help="dossier de PNG numérotés, fichier .npy ou fichier brut")
    ap.add_argument("--hz", type=float, help="fréquence de rafraîchissement de l'écran (Hz)")
    ap.add_argument("--tenue", type=int, help="chaque image est un état tenu H rafraîchissements")
    ap.add_argument("--etats-par-seconde", type=float, dest="eps",
                    help="chaque image est un état, à R états par seconde")
    ap.add_argument("--dims", type=_dims, help="LxH d'un fichier brut (luminance 8 bits)")
    ap.add_argument("--lineaire", action="store_true", help="valeurs déjà linéaires (pas sRGB)")
    ap.add_argument("--geometrie", choices=["reference", "css", "physique"], default=None)
    ap.add_argument("--pas-mm", type=float, help="pas du pixel de l'écran (mm)")
    ap.add_argument("--largeur-mm", type=float, help="largeur physique de l'image affichée (mm)")
    ap.add_argument("--distance-mm", type=float, help="distance de vision (mm)")
    ap.add_argument("--zones", type=_dims, default=(8, 8), help="grille de zones CxL (défaut 8x8)")
    ap.add_argument("--reponse-ms", type=float, help="persistance modélisée (SIMULATION)")
    ap.add_argument("--decimation", type=int, help="pas de la grille de pixels du critère 2.3.2")
    ap.add_argument("--max-images", type=int, help="nombre maximal de rafraîchissements analysés")
    ap.add_argument("--pas-champ", type=int, default=1,
                    help="pas de balayage des positions du champ de 10° en px (défaut 1 : toutes)")
    ap.add_argument("--json", help="fichier JSON de sortie")
    ap.add_argument("--texte", help="fichier texte de sortie (sinon sortie standard)")
    a = ap.parse_args(argv)
    try:
        src = Source(a.entree, a.dims)
        hz = a.hz if a.hz else src.hz_meta
        if not hz:
            raise ValueError("--hz obligatoire (aucun frames.json avec refresh_hz)")
        pas = a.pas_mm
        if a.largeur_mm:
            if pas:
                raise ValueError("--pas-mm et --largeur-mm s'excluent")
            w = src.image(0).shape[1]
            pas = a.largeur_mm / w
        geo = a.geometrie or ("physique" if (pas and a.distance_mm) else "reference")
        res = analyser(src, hz, tenue=a.tenue, eps=a.eps, geo_mode=geo, pas_mm=pas,
                       distance_mm=a.distance_mm, zones=a.zones, reponse_ms=a.reponse_ms,
                       decimation=a.decimation, max_images=a.max_images, lineaire=a.lineaire,
                       pas_champ=a.pas_champ)
    except (ValueError, OSError) as err:
        print(f"erreur : {err}", file=sys.stderr)
        return 2
    t = texte(res)
    if a.json:
        with open(a.json, "w", encoding="utf-8", newline="\n") as f:
            f.write(json_stable(res))
    if a.texte:
        with open(a.texte, "w", encoding="utf-8", newline="\n") as f:
            f.write(t)
    else:
        sys.stdout.write(t)
    return 0


if __name__ == "__main__":
    sys.exit(main())
