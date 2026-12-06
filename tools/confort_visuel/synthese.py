"""Séquences de synthèse dont le résultat attendu est connu d'avance (REC-CONF-02).

Chaque fonction rend un tableau uint8 de codes sRGB : (T, H, W) en luminance seule ou
(T, H, W, 3) en RGB. Les séquences « par rafraîchissement » ont une image par rafraîchissement ;
`binaire_dense` rend des ÉTATS, à faire tenir par l'outil (`--tenue` ou `--etats-par-seconde`).

`binaire_dense` est une SIMULATION « représentative par construction, pas un rendu du profil
réel » : cellules binaires noires et blanches tirées au hasard (graine fixe), entourées d'un cadre
fixe ; elle ne reproduit ni la géométrie, ni les marqueurs, ni les bandeaux, ni les pilotes, ni le
brouillage d'un profil du dépôt.
"""

from __future__ import annotations

import numpy as np

#: Code sRGB 8 bits dont la luminance relative est la plus proche de celle du rouge saturé
#: (0,2126) : 127 donne 0,2122 (CALCUL, formule WCAG).
GRIS_MEME_LUMINANCE_QUE_ROUGE = 127


def aplat(h: int, w: int, n: int, code: int = 128) -> np.ndarray:
    """Aplat constant : aucune transition attendue."""
    return np.full((n, h, w), code, dtype=np.uint8)


def alternance(h: int, w: int, n: int, hz: float, frequence: float, a=0, b=255,
               rect=None, fond=0) -> np.ndarray:
    """Alternance a / b à `frequence` cycles par seconde (deux transitions par cycle).

    `a` et `b` : codes de gris (entiers) ou triplets RGB. `rect` = (x0, y0, x1, y1) limite
    l'alternance à un rectangle sur un fond fixe `fond`. La demi-période est arrondie à un nombre
    entier de rafraîchissements (vérifié par l'appelant)."""
    demi = hz / (2.0 * frequence)
    tenue = int(round(demi))
    if abs(demi - tenue) > 1e-9:
        raise ValueError(f"demi-période {demi} rafraîchissements non entière")
    couleur = not np.isscalar(a) or not np.isscalar(b) or not np.isscalar(fond)
    forme = (n, h, w, 3) if couleur else (n, h, w)
    seq = np.empty(forme, dtype=np.uint8)
    seq[...] = np.array(fond, dtype=np.uint8)
    x0, y0, x1, y1 = rect if rect is not None else (0, 0, w, h)
    for i in range(n):
        seq[i, y0:y1, x0:x1] = np.array(a if (i // tenue) % 2 == 0 else b, dtype=np.uint8)
    return seq


def damier_inverse(h: int, w: int, n: int, cote: int, tenue: int) -> np.ndarray:
    """Damier noir et blanc de cases de `cote` px, inversé tous les `tenue` rafraîchissements.

    Si `w` et `h` sont des multiples pairs de `cote`, la luminance moyenne est exactement
    constante (moitié blanche, moitié noire) alors que chaque pixel change à chaque inversion."""
    yy, xx = np.mgrid[0:h, 0:w]
    base = (((yy // cote) + (xx // cote)) % 2).astype(np.uint8)
    seq = np.empty((n, h, w), dtype=np.uint8)
    for i in range(n):
        phase = (i // tenue) % 2
        seq[i] = np.where(base ^ phase, 255, 0)
    return seq


def binaire_dense(h: int, w: int, n_etats: int, cellule: int, graine: int = 1,
                  marge: int = 84) -> np.ndarray:
    """ÉTATS d'une séquence binaire dense pseudo-aléatoire (SIMULATION, voir l'en-tête).

    Fond gris (code 128), quatre carrés fixes noirs cerclés de blanc dans les coins, zone de
    données `[marge, w - marge) × [marge, h - marge)` en cellules carrées de `cellule` px, noires
    (0) ou blanches (255) avec probabilité 1/2, indépendantes d'un état à l'autre."""
    rng = np.random.default_rng(graine)
    seq = np.full((n_etats, h, w), 128, dtype=np.uint8)
    c = 7 * max(1, marge // 12)
    for (x, y) in [(c // 7, c // 7), (w - c - c // 7, c // 7), (w - c - c // 7, h - c - c // 7),
                   (c // 7, h - c - c // 7)]:
        seq[:, y:y + c, x:x + c] = 255
        seq[:, y + c // 7:y + c - c // 7, x + c // 7:x + c - c // 7] = 0
    x0, y0, x1, y1 = marge, marge, w - marge, h - marge
    nx, ny = (x1 - x0) // cellule, (y1 - y0) // cellule
    for k in range(n_etats):
        bits = rng.integers(0, 2, size=(ny, nx), dtype=np.uint8)
        bloc = np.kron(bits, np.ones((cellule, cellule), dtype=np.uint8)) * 255
        seq[k, y0:y0 + ny * cellule, x0:x0 + nx * cellule] = bloc
    return seq


def mixte_spatial(h: int, w: int, n: int, coupe: int, cote_gauche: int, cote_droite: int,
                  tenue: int) -> np.ndarray:
    """Damier de cases de `cote_gauche` px sur les colonnes [0, coupe) et de `cote_droite` px sur
    [coupe, w), les deux inversés ensemble tous les `tenue` rafraîchissements (zone grossière à
    côté d'un motif fin, forme d'une allocation spatiale entre voies)."""
    g = damier_inverse(h, coupe, n, cote_gauche, tenue)
    d = damier_inverse(h, w - coupe, n, cote_droite, tenue)
    return np.concatenate([g, d], axis=2)


def programme_mele(h: int, w: int, n_etats: int, cellules, graine: int = 1,
                   marge: int = 84) -> np.ndarray:
    """ÉTATS d'un programme à types mêlés dans le temps (SIMULATION) : l'état k a des cellules de
    `cellules[k % len(cellules)]` px, bits tirés au hasard comme dans `binaire_dense`."""
    tailles = sorted(set(cellules))
    pistes = {c: binaire_dense(h, w, n_etats, c, graine=graine + c, marge=marge) for c in tailles}
    return np.stack([pistes[cellules[k % len(cellules)]][k] for k in range(n_etats)])


def deux_blocs(h: int, w: int, n: int, hz: float, frequence: float, dx: int,
               bloc=(90, 128), ecart: int = 251, y0: int = 100) -> np.ndarray:
    """Deux blocs blancs de `bloc` = (largeur, hauteur) px, le premier à la colonne `dx`, le
    second `ecart` px plus à droite (bords gauches séparés de `ecart` px), alternant avec le
    noir à `frequence` cycles par seconde sur fond noir."""
    bw, bh = bloc
    tenue = int(round(hz / (2.0 * frequence)))
    seq = np.zeros((n, h, w), dtype=np.uint8)
    for i in range(n):
        if (i // tenue) % 2 == 0:
            seq[i, y0:y0 + bh, dx:dx + bw] = 255
            x2 = dx + ecart
            seq[i, y0:y0 + bh, x2:x2 + bw] = 255
    return seq
