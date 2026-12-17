#!/usr/bin/env python3
"""Génère les campagnes et le plan de la première séance de mesures physiques du labo.

Usage (depuis la racine du dépôt) :
    python -I -X utf8 research/lab/tools/seance1/gen_campaigns.py            # écrit research/lab/campaigns/seance1/
    python -I -X utf8 research/lab/tools/seance1/gen_campaigns.py --check    # vérifie que les fichiers sont à jour

Sorties (research/lab/campaigns/seance1/) :
  - photometrie_ecran{A,B}.json   question (a) : courbe de transfert, bruit, niveaux discernables
  - densite_ecran{A,B}.json       question (b) : erreurs et information selon la taille de cellule
  - temps_ecran{A,B}.json         question (c) : cadences d'états, pose, obturateur déroulant
  - modulations_ecran{A,B}.json   question (d) : P1 Haar récursif / binaire dense / PAM (+ _inverse)
  - multirecepteurs_ecran{A,B}.json  question (d), verdict multi-récepteurs : les seules émissions des
                                  paires de MODULATIONS.md §6.1 et leurs références, le plus d'états
                                  possible par condition (+ _inverse ; amendement 3, puissance)
  - repetitions/multirecepteurs_ecran{A,B}[_inverse]_rNN.json  variantes de la répétition N ≥ 2
                                  (amendement 5) : mêmes conditions, graine et nom distincts, pour que
                                  les répétitions ne montrent pas les mêmes données
  - profil_rapide_ecranA.json     séance A du profil rapide (ADR 0012) : R0 et R1 (binaire 2 px
                                  tenues 8 et 6, binaire 3 px, aplats ; PRBS non codé)
  - profil_rapide_ecranA_4080.json  variante de R2 (4080×3060) : aplats et binaire 2 px tenue 8
  - profil_rapide_ecranA_60.json  rafale R3 (1920×1080 à 60 i/s) : binaire 4 et 3 px, tenues 4 et 3
  - plan.tsv                      étapes de capture (lu par research/lab/tools/lab-run.sh) ; en fin de plan,
                                  les étapes F-r1 à F-r4 de la séance B (transfert de fichier FF1 par
                                  l'émetteur du produit, `lab-run.sh --ff1`, SANS campagne lab-frame)

Les durées sont choisies en nombre d'états : d = (n − 0,5) × tenue / f, de sorte que
⌈d × f / tenue⌉ = n à 120 Hz comme à 74,97 Hz (FORMAT.md §1). Tout est déterministe : relancer
le script réécrit les mêmes octets. Aucune donnée n'est inventée : les volumes du plan sont des
calculs (images × octets par image), pas des mesures.
"""
import json
import math
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
LAB = os.path.normpath(os.path.join(HERE, "..", ".."))
OUT = os.path.join(LAB, "campaigns", "seance1")

# Écrans : cadence d'ORDONNANCEMENT de lab-tx (fréquence exacte arrondie au centième de Hz,
# EMETTEUR.md §4) ; c'est elle qui est écrite dans les en-têtes. 74,973 Hz → 74,97 Hz.
SCREENS = {
    "A": {"width": 3200, "height": 2000, "refresh_hz": 120.0,
          "desc": "écran A (portable 3200×2000, 120 Hz, dalle large gamut)"},
    "B": {"width": 1920, "height": 1080, "refresh_hz": 74.97,
          "desc": "écran B (moniteur 1920×1080, 74,973 Hz ordonnancé à 74,97 Hz)"},
}
# Tenue « sûre » à 30 i/s : ≈ 15 états/s, deux images par état (RESONANCE.md §5.2).
HOLD_SAFE = {"A": 8, "B": 5}
# Tenue de la photométrie : ≈ 10 états/s, trois images par état à 30 i/s.
HOLD_PHOTO = {"A": 12, "B": 8}

SEEDS = {
    ("photometrie", "A"): 2026120511, ("photometrie", "B"): 2026120521,
    ("densite", "A"): 2026120512, ("densite", "B"): 2026120522,
    ("temps", "A"): 2026120513, ("temps", "B"): 2026120523,
    ("modulations", "A"): 2026120514, ("modulations", "B"): 2026120524,
    ("multirecepteurs", "A"): 2026120515, ("multirecepteurs", "B"): 2026120525,
    # Séance A du profil rapide (ADR 0012, « Prochaine séance physique ») : R1 et sa variante R2.
    ("profil_rapide", "A"): 2026120516, ("profil_rapide_4080", "A"): 2026120517,
    # Rafale R3 (1920 × 1080 à 60 i/s), prochaine séance.
    ("profil_rapide_60", "A"): 2026120518,
}

RS = {"mode": "coded", "rs_n": 255, "rs_k": 191}
HAAR = {"levels": 8, "level_space": "linear"}

# Témoins multirésolution NON ondelette (binary_mix, MODULATIONS.md §1.5 et §6.1) : cellules de
# 2, 4, 8 px ou 1, 2, 4, 8 px entrelacées, granule 8 px = celui de p1d2-c2 et p1d3-c1 (mêmes
# pilotes). Parts de surface FIXÉES AVANT tout résultat (règle d'équité §6.1) :
#  - « prop » : mêmes rapports de bits entre classes que la variante P1 appariée (1 : 3 : 12 [: 48]
#    bits par macro-cellule ⇒ surfaces 64 : 48 : 48 [: 48], de la plus grande à la plus petite) ;
#  - « equi » : chaque classe porte le même nombre de bits (surface ∝ aire de la cellule).
MIX248_PROP = {"cells": [2, 4, 8], "shares": [0.3, 0.3, 0.4]}
MIX248_EQUI = {"cells": [2, 4, 8], "shares": [0.047619, 0.190476, 0.761905]}
MIX1248_PROP = {"cells": [1, 2, 4, 8], "shares": [0.2307692, 0.2307692, 0.2307692, 0.3076924]}
# Amendement 2 de la règle §6.1 (2026-12-03, après relecture, AVANT toute simulation ou capture de
# cette condition) : témoin « prop » à l'excursion de la couche B de p1d2-c2 (luminances linéaires
# 0,30 / 0,70 ⇒ codes sRGB 149 / 218, soit 0,3005 / 0,7011), pilotes compris.
B_LEVEL_RANGE = [149, 218]


def dur(states, hold, f):
    """Durée donnant exactement `states` états (⌈d·f/h − 1e-9⌉ = states)."""
    d = round((states - 0.5) * hold / f, 4)
    assert max(1, math.ceil(d * f / hold - 1e-9)) == states, (states, hold, f, d)
    return d


def cond(label, modulation, cell, hold, states, f, **kw):
    c = {"label": label, "modulation": modulation, "cell_px": cell, "hold": hold,
         "duration_s": dur(states, hold, f)}
    c.update(kw)
    return c


def campaign(kind, screen, conditions, notes, suffix="", seed_kind=None):
    s = SCREENS[screen]
    name = f"s1-{kind}-ecran{screen}{suffix}"
    return {
        "format": "vqlab-campaign-1",
        "name": name,
        "seed": SEEDS[(seed_kind or kind, screen)],
        "notes": notes,
        "display": {"width": s["width"], "height": s["height"], "refresh_hz": s["refresh_hz"]},
        "conditions": conditions,
    }


# --------------------------------------------------------------------------- (a) photométrie

def photometrie(screen):
    f = SCREENS[screen]["refresh_hz"]
    h = HOLD_PHOTO[screen]
    cs = [
        cond("aplats-33-srgb", "flat", 16, h, 33, f, levels=33, level_space="srgb"),
        cond("aplats-17-lin", "flat", 16, h, 17, f, levels=17, level_space="linear"),
        cond("aplats-9-r", "flat", 16, h, 9, f, levels=9, level_space="linear", channels="r"),
        cond("aplats-9-v", "flat", 16, h, 9, f, levels=9, level_space="linear", channels="g"),
        cond("aplats-9-b", "flat", 16, h, 9, f, levels=9, level_space="linear", channels="b"),
        cond("pam4-c8", "pam", 8, h, 6, f, levels=4),
        cond("pam8-c8", "pam", 8, h, 6, f, levels=8),
        cond("pam16-c8", "pam", 8, h, 6, f, levels=16),
        cond("pam16-c16", "pam", 16, h, 6, f, levels=16),
    ]
    notes = (
        f"Séance 1, question (a) photométrie, {SCREENS[screen]['desc']}. Tenue {h} "
        f"({f / h:.2f} états/s, trois images par état à 30 i/s). Aplats de 33 codes sRGB "
        "équidistants (courbe de transfert fine) et de 17 luminances linéaires (bruit par niveau, "
        "niveaux discernables, METRIQUES.md §4.3 et §6), aplats R, V, B seuls (capture avec "
        "chroma), PAM-4/8/16 en cellules de 8 et 16 px (matrices de confusion : preuve directe des "
        "niveaux discernables sans interférence entre cellules). À filmer en 1920×1080 avec chroma, "
        "pose et ISO de séance ; sur l'écran A, HDR actif PUIS inactif, mêmes pose et ISO "
        "(PLAN_EXPERIENCES.md). Aucune mesure n'a encore été faite avec cette campagne."
    )
    return campaign("photometrie", screen, cs, notes)


# --------------------------------------------------------------------------- (b) densité

def densite(screen):
    f = SCREENS[screen]["refresh_hz"]
    h = HOLD_SAFE[screen]
    n = 6
    cs = [cond("aplats-9", "flat", 16, h, 9, f, levels=9, level_space="linear"),
          cond("echelon-h2", "temporal_step", 16, 2, 30, f)]
    cs += [cond(f"damier-c{c}", "checker", c, h, n, f) for c in (1, 2, 3, 4, 6, 8)]
    cs += [cond("mire-c1", "spatial_freq", 1, h, 12, f)]
    cs += [cond(f"bin-c{c}", "binary", c, h, n, f) for c in (1, 2, 3, 4, 6, 8)]
    cs += [cond(f"pam4-c{c}", "pam", c, h, n, f, levels=4) for c in (2, 3, 4, 6, 8)]
    cs += [cond(f"pam8-c{c}", "pam", c, h, n, f, levels=8) for c in (3, 4, 6, 8)]
    cs += [cond(f"pam16-c{c}", "pam", c, h, n, f, levels=16) for c in (4, 6, 8)]
    notes = (
        f"Séance 1, question (b) densité, {SCREENS[screen]['desc']}. Tenue {h} "
        f"({f / h:.2f} états/s, deux images par état à 30 i/s : jamais f_états ≥ f_caméra, "
        "RESONANCE.md §5.2), 6 états par condition de données. Damiers et mire (réponse en "
        "contraste selon la taille de cellule), binaire dense et PAM-4/8/16 non codés de 1 à 8 px "
        "(SER, BER, information par cellule, METRIQUES.md §2-5), aplats de référence dans la même "
        "rafale, échelon à tenue 2 (bandes de mélange : temps de lecture de l'obturateur dans le "
        "mode de capture filmé). À filmer en 3840×2160 PUIS en 1920×1080 sans bouger le téléphone. "
        "Aucune mesure n'a encore été faite avec cette campagne."
    )
    return campaign("densite", screen, cs, notes)


# --------------------------------------------------------------------------- (c) temps

def temps(screen):
    f = SCREENS[screen]["refresh_hz"]
    if screen == "A":
        steps = (1, 2, 4)
        holds = (2, 3, 4, 5, 6, 8, 12)
        cell = 6
    else:
        steps = (1, 2)
        holds = (2, 3, 4, 5, 6, 8)
        cell = 4
    cs = []
    for t in steps:
        cs.append(cond(f"echelon-h{t}", "temporal_step", 16, t, max(1, round(0.5 * f / t)), f))
    for t in holds:
        cs.append(cond(f"bin-c{cell}-h{t}", "binary", cell, t, max(2, round(1.2 * f / t)), f))
    notes = (
        f"Séance 1, question (c) temps, {SCREENS[screen]['desc']}. Échelons temporels de 16 px "
        f"(tenues {', '.join(map(str, steps))} : réponse de la dalle, bandes de mélange, temps de "
        f"lecture de l'obturateur mesuré par les règles, step_rows.csv) puis binaire {cell} px "
        f"(résolu sans erreur spatiale en 1080p) aux tenues {', '.join(map(str, holds))} : "
        "fraction d'états captés proprement et rangées propres selon la cadence d'états, à 30 et "
        "60 i/s et plusieurs poses, à confronter aux prédictions de RESONANCE.md "
        "(research/lab/tools/seance1/predict_temps.py). Sur l'écran A (120 Hz, rapport rationnel avec "
        "30/60 i/s), filmer avec une durée d'image désaccordée (frame_duration_ns) pour balayer la "
        "phase ; l'écran B (74,97 Hz) la balaye de lui-même. Les tenues diffèrent d'une condition "
        "à l'autre : cette campagne n'est PAS une comparaison de modulations. Aucune mesure n'a "
        "encore été faite avec cette campagne."
    )
    return campaign("temps", screen, cs, notes)


# --------------------------------------------------------------------------- (d) modulations

def modulations(screen, inverse=False):
    f = SCREENS[screen]["refresh_hz"]
    h = HOLD_SAFE[screen]
    n = 6

    def c(label, mod, cell, **kw):
        return cond(label, mod, cell, h, n, f, **kw)

    forts2 = {"depth": 2, "b_levels": [0.4, 0.6], "amplitudes": [0.07, 0.06]}
    fins3 = {"depth": 3, "b_levels": [0.45, 0.55], "amplitudes": [0.05, 0.05, 0.05]}
    # 28 conditions de données de 0,4 s + aplats 0,6 s = 11,8 s par tour : la rafale 4K (tour + 1 s,
    # 386 images) tient sous 3 Gio. Pour faire place aux témoins binary_mix, retirées le 2026-12-02
    # (les moins informatives d'après les simulations de MODULATIONS.md §8) : pam4-c2-rs (0 bloc
    # vérifié à toutes les résolutions simulées), p0-c1-rs (dominée partout sauf égalité en 4K ; P0
    # n'est qu'une référence), pam4-c3 (entre pam4-c2 et pam4-c4), bin-c3 et p0-c1 non codées
    # (l'information du binaire 3 px est mesurée par bin-c3-rs ; P0 reste à 2 px, codée et non codée).
    # Le 2026-12-03 (amendement 2 de §6.1), mix248-equi NON codée cède sa place à mix248-prop-b-rs
    # (témoin à l'excursion de B) : SER, information et gain par classe de 2, 4 et 8 px sont déjà
    # mesurés par mix248-prop non codée dans la même rafale ; seule la répartition des surfaces
    # diffère, et mix248-equi-rs (codée) reste pour le verdict.
    data = [
        c("bin-c1", "binary", 1), c("bin-c2", "binary", 2), c("bin-c4", "binary", 4),
        c("pam4-c2", "pam", 2, levels=4), c("pam4-c4", "pam", 4, levels=4),
        c("pam8-c4", "pam", 4, levels=8),
        c("p0-c2", "haar_p0", 2, **HAAR),
        c("p1d2-c1", "haar_p1", 1, **HAAR), c("p1d2-c1-forts", "haar_p1", 1, **HAAR, params=forts2),
        c("p1d2-c2", "haar_p1", 2, **HAAR),
        c("p1d3-c1", "haar_p1", 1, **HAAR, params={"depth": 3}),
        c("p1d3-c1-fins", "haar_p1", 1, **HAAR, params=fins3),
        c("mix248-prop", "binary_mix", 1, params=MIX248_PROP),
        c("mix1248-prop", "binary_mix", 1, params=MIX1248_PROP),
        c("bin-c2-rs", "binary", 2, coding=RS), c("bin-c3-rs", "binary", 3, coding=RS),
        c("bin-c4-rs", "binary", 4, coding=RS), c("bin-c8-rs", "binary", 8, coding=RS),
        c("pam4-c4-rs", "pam", 4, levels=4, coding=RS),
        c("p0-c2-rs", "haar_p0", 2, **HAAR, coding=RS),
        c("p1d2-c1-rs", "haar_p1", 1, **HAAR, coding=RS), c("p1d2-c2-rs", "haar_p1", 2, **HAAR, coding=RS),
        c("p1d3-c1-rs", "haar_p1", 1, **HAAR, params={"depth": 3}, coding=RS),
        c("p1d3-c1-fins-rs", "haar_p1", 1, **HAAR, params=fins3, coding=RS),
        c("mix248-prop-rs", "binary_mix", 1, params=MIX248_PROP, coding=RS),
        c("mix248-equi-rs", "binary_mix", 1, params=MIX248_EQUI, coding=RS),
        c("mix1248-prop-rs", "binary_mix", 1, params=MIX1248_PROP, coding=RS),
        c("mix248-prop-b-rs", "binary_mix", 1, params=MIX248_PROP, level_range=B_LEVEL_RANGE, coding=RS),
    ]
    if inverse:
        data = data[::-1]
    cs = [cond("aplats-9", "flat", 16, h, 9, f, levels=9, level_space="linear")] + data
    notes = (
        f"Séance 1, question (d) modulations, {SCREENS[screen]['desc']}, ordre "
        f"{'INVERSE' if inverse else 'direct'} des conditions de données. Règles d'équité de "
        "MODULATIONS.md §6 : même zone de données, même tenue "
        f"{h} ({f / h:.2f} états/s) pour toutes les conditions, même treillis de pilotes (pas 8 "
        "granules), même RS(255,191) + CRC32C en mode codé, 6 états par condition. Meilleurs "
        "points de chaque famille en simulation (MODULATIONS.md §8.6) : binaire 1-4 px (+3 et 8 px "
        "codés), PAM-4 2-4 px, PAM-8 4 px, P0 2 px, P1 D2 (défaut, forts), P1 D3 (défaut, fins) ; "
        "témoins multirésolution non ondelette binary_mix (cellules de 2-4-8 px et 1-2-4-8 px, "
        "granule 8 px comme p1d2-c2 et p1d3-c1, parts « prop » et « equi » fixées avant tout "
        "résultat, MODULATIONS.md §6.1 ; mix248-prop-b-rs aux niveaux de la couche B de P1, codes "
        "149 / 218, amendement 2). Version compacte (11,8 s par tour) de "
        "comparaison_p1_ecran*.json pour tenir dans le budget disque d'une capture 3840×2160. "
        "Filmer l'ordre direct ET l'ordre inverse, en 3840×2160, 2560×1440, 1920×1080 et "
        "1280×720 sans bouger le téléphone (test multirésolution). Aucune mesure n'a encore été "
        "faite avec cette campagne."
    )
    return campaign("modulations", screen, cs, notes, "-inverse" if inverse else "")


# --------------------------------------------------------------------------- (d) multi-récepteurs

# Émissions des paires de MODULATIONS.md §6.1 (variantes P1 codées, témoins appariés, binaires
# simples de référence), dans cet ordre. Paramètres IDENTIQUES à ceux de modulations_ecran*.json
# (copiés de cette campagne ; seule la durée change) : vérifié par test_multirecepteurs.py.
MR_LABELS = ["p1d2-c2-rs", "mix248-prop-rs", "mix248-equi-rs", "mix248-prop-b-rs",
             "p1d3-c1-rs", "p1d3-c1-fins-rs", "mix1248-prop-rs", "bin-c4-rs", "bin-c8-rs"]


def mr_states(screen):
    """Plus grand nombre d'états par condition tel que le tour reste ≤ 13 s et la rafale 4K d'un
    tour + 1 s ≤ 3 Gio (MODULATIONS.md §6.1, amendement 3 : la puissance vient du nombre d'états)."""
    f = SCREENS[screen]["refresh_hz"]
    h = HOLD_SAFE[screen]
    n = 1
    while True:
        m = n + 1
        tour = len(MR_LABELS) * m * h / f
        secs = round(tour + MARGIN_S, 1)
        gib = (math.ceil(secs * 30) + 2) * SIZES["3840x2160"] / 2 ** 30
        if tour > MAX_TOUR_S or gib > MAX_4K_GIB:
            return n
        n = m


def multirecepteurs(screen, inverse=False):
    f = SCREENS[screen]["refresh_hz"]
    h = HOLD_SAFE[screen]
    n = mr_states(screen)
    src = {c["label"]: c for c in modulations(screen)["conditions"]}
    data = []
    for lab in MR_LABELS:
        c = dict(src[lab])
        c["duration_s"] = dur(n, h, f)
        data.append(c)
    if inverse:
        data = data[::-1]
    notes = (
        f"Séance 1, question (d), verdict multi-récepteurs (MODULATIONS.md §6.1, amendements 3 et "
        f"4), {SCREENS[screen]['desc']}, ordre {'INVERSE' if inverse else 'direct'}. Seules les "
        "émissions des paires P1 / témoins binary_mix et leurs références binaires, paramètres "
        "identiques à modulations_ecran*.json (même tenue "
        f"{h}, {f / h:.2f} états/s, mêmes pilotes, même RS(255,191) + CRC32C), {n} états par "
        "condition (au lieu de 6) : le plus possible avec un tour ≤ 13 s et une rafale 4K ≤ 3 Gio. "
        "Sans aplats (les rampes des bandeaux suffisent au contrôle photométrique). À filmer en "
        "3840×2160, 2560×1440, 1920×1080, 1280×720 (et 960×540) sans bouger le téléphone, en "
        "répétant chaque étape (lab-run.sh --rep N) pour atteindre la puissance visée. Aucune "
        "mesure n'a encore été faite avec cette campagne."
    )
    return campaign("multirecepteurs", screen, data, notes, "-inverse" if inverse else "")


# --------------------------------------------------------------------------- séance A (profil rapide)

# Séance A de l'ADR 0012 (« Prochaine séance physique ») : mires du labo pour le profil rapide FF1.
# Données PRBS NON codées (mode par défaut), pilotes au pas 8 (défaut) : tous les codes s'évaluent
# ensuite en coset (`vqlab codes`). Les nombres d'états sont FIXÉS (ils ne dépendent plus de la
# cadence réelle que par la durée) : d = (n − 0,5) × tenue / f donne exactement n états à 120 Hz.
# (étiquette, modulation, cellule, tenue, états, paramètres) : durées à 120 Hz entre parenthèses.
PR_APLATS = ("aplats-9", "flat", 16, 8, 15, {"levels": 9, "level_space": "linear"})  # 1,0 s
PR_R1 = [
    PR_APLATS,
    ("bin-c2-h8", "binary", 2, 8, 255, {}),   # 17,0 s : réglage S, 1/2 et rendement intermédiaire
    ("bin-c2-h6", "binary", 2, 6, 160, {}),   # 8,0 s : tenue 6 (19,3 états/s à 115,8 Hz)
    ("bin-c3-h8", "binary", 3, 8, 45, {}),    # 3,0 s : repli 3 px
]
# R2 (4080 × 3060, cadré en largeur) : seulement aplats et binaire 2 px tenue 8, 18 s. Variante de
# campagne plutôt que sous-plage --from/--to de R1 : le plan porte seul la bonne émission (aucune
# option à retenir en séance), l'analyse et check_run voient un tour COMPLET, 270 états (≈ 261 à
# 115,8 Hz, valeur de l'ADR) au lieu de 255, et l'étiquette distincte rend « étrangère » une
# capture analysée avec la mauvaise campagne.
PR_R2 = [
    PR_APLATS,
    ("bin-c2-h8", "binary", 2, 8, 270, {}),   # 18,0 s
]
# R3 (prochaine séance, promise le 2026-12-03 et jamais créée) : binaire en 1920 × 1080 à 60 i/s.
# Tenues 4 et 3 trames à 120 Hz = 30 et 40 états/s (2 et 1,5 images par état à 60 i/s : la tenue 4
# respecte f_états ≤ f_caméra / 2, RESONANCE.md §5.2 ; la tenue 3 la dépasse, c'est la mesure
# demandée). Cellules de 4 et 3 px d'écran : au cadrage cible (1,00 à 1,05 pixel capteur par pixel
# d'écran en 3840 × 2160, soit 0,50 à 0,525 en 1920 × 1080), 4 px d'écran = 2,0 à 2,1 pixels
# capteur, autant que le binaire 2 px en 4K du soir du 2026-12-03 (1,047 : erreur symbole 2,75 %,
# MESURE) ; 3 px = 1,5 à 1,6 pixel capteur, entre ce cas et `A-r2` (2 px à 0,843 = 1,69 pixel
# capteur : 6,8 %, MESURE). 2 px d'écran (1,0 pixel capteur) : écarté, sous le pas d'échantillonnage.
PR_R3 = [
    PR_APLATS,
    ("bin-c4-h4", "binary", 4, 4, 300, {}),   # 9,98 s : 30 états/s, cellule de 2 pixels capteur
    ("bin-c4-h3", "binary", 4, 3, 300, {}),   # 7,49 s : 40 états/s
    ("bin-c3-h4", "binary", 3, 4, 150, {}),   # 4,98 s : 30 états/s, cellule de 1,5 pixel capteur
    ("bin-c3-h3", "binary", 3, 3, 150, {}),   # 3,74 s : 40 états/s
]


def profil_rapide(screen, r2=False):
    assert screen == "A", "séance A : écran A seulement"
    f = SCREENS[screen]["refresh_hz"]
    cs = [cond(lab, mod, cell, hold, n, f, **kw)
          for (lab, mod, cell, hold, n, kw) in (PR_R2 if r2 else PR_R1)]
    if r2:
        notes = (
            f"Séance A du profil rapide (ADR 0012, rafale R2), {SCREENS[screen]['desc']}. Capture "
            "4080×3060 (4:3, champ actif complet), téléphone rapproché, écran cadré en LARGEUR à "
            "92-93 % (≈ 1,2 pixel capteur par pixel d'écran, HYPOTHÈSE), les 4 marqueurs DANS "
            "l'image (à 95 %, le coin bas-droit sort du capteur dès 2° de rotation, SIMULATION) : "
            "levier « pixels capteur par cellule » du palier 1 Mio/s. Aplats de 9 luminances "
            "linéaires (15 états, 1 s) puis "
            "binaire 2 px non codé (PRBS), tenue 8, 270 états (18 s à 120 Hz). Pilotes au pas 8. "
            "Rafale de 20 s (tour + 1 s). Variante de profil_rapide_ecranA.json (autre graine). "
            "Aucune mesure n'a encore été faite avec cette campagne."
        )
        return campaign("profil-rapide", screen, cs, notes, "-4080", seed_kind="profil_rapide_4080")
    notes = (
        f"Séance A du profil rapide (ADR 0012, rafales R0 et R1), {SCREENS[screen]['desc']}. "
        "Capture 3840×2160 à 30 i/s, cadrage de A-d1 (32 cm). Données PRBS NON codées, pilotes au "
        "pas 8 : tous les codes (LDPC alignés FF1, rendements 1/3, 1/2, intermédiaires) s'évaluent "
        "ensuite en coset par vqlab codes. Aplats de 9 luminances linéaires (15 états, 1 s) ; "
        "binaire 2 px tenue 8, 255 états (17 s) : borne basse du réglage S et du rendement 1/2 "
        "sur des centaines d'états, validation de l'étalonnage gelé ; binaire 2 px tenue 6, 160 "
        "états (8 s, 20 états/s à 120 Hz) : couverture et pertes à la tenue 6 ; binaire 3 px "
        "tenue 8, 45 états (3 s) : repli robuste. Tour de 29,0 s à 120 Hz (30,05 s à 115,8 Hz), "
        "rafale de 31 s (tour à 115,8 Hz + ≈ 1 s). Aucune mesure n'a encore été faite avec cette "
        "campagne."
    )
    return campaign("profil-rapide", screen, cs, notes, seed_kind="profil_rapide")


def profil_rapide_60(screen):
    """Rafale R3 : binaire 4 et 3 px, tenues 4 et 3, filmé en 1920 × 1080 à 60 i/s (voir PR_R3)."""
    assert screen == "A", "écran A seulement"
    f = SCREENS[screen]["refresh_hz"]
    cs = [cond(lab, mod, cell, hold, n, f, **kw) for (lab, mod, cell, hold, n, kw) in PR_R3]
    notes = (
        f"Rafale R3 du profil rapide (prochaine séance), {SCREENS[screen]['desc']}. Capture "
        "1920×1080 à 60 i/s (étape A-r3 : 60,00 i/s nominal, phase figée, cas d'usage ; A-r3b : "
        "59,17 i/s, balayage de phase comme A-c3), pose 4 ms, HDR coupé, cadrage cible 0,50 à "
        "0,525 pixel capteur par pixel d'écran (1,00 à 1,05 en 3840×2160). Données PRBS NON codées, "
        "pilotes au pas 8. Aplats de 9 luminances linéaires (15 états, 1 s) ; binaire 4 px tenue 4 "
        "(300 états, 30 états/s, 2 images par état, cellule ≈ 2 pixels capteur comme le binaire "
        "2 px en 4K) ; binaire 4 px tenue 3 (300 états, 40 états/s, 1,5 image par état : au-delà "
        "de f_caméra / 2) ; binaire 3 px tenues 4 et 3 (150 états chacune, cellule ≈ 1,5 pixel "
        "capteur). Tour de 27,25 s à 120 Hz (28,24 s à 115,8 Hz), rafale de 30 s. Débit brut "
        "affiché (CALCUL, vqlab validate) : 1 009,5 / 1 345,9 / 1 792,4 / 2 389,9 Kio/s, soit 0,50 "
        "à 1,18 fois celui du binaire 2 px tenue 8 en 4K à 30 i/s (2 018,7 Kio/s), 0,89 fois celui "
        "de sa tenue 6 au mieux (2 691,7 Kio/s). Aucune mesure n'a encore été faite avec "
        "cette campagne."
    )
    return campaign("profil-rapide", screen, cs, notes, "-60", seed_kind="profil_rapide_60")


def rep_variant(camp, rep):
    """Variante de la répétition `rep` ≥ 2 d'une campagne multi-récepteurs (MODULATIONS.md §6.1,
    amendement 5) : conditions IDENTIQUES, graine `graine × 100 + rep` et nom suffixé `-rNN` :
    l'étiquette de campagne change (FORMAT.md §1), une capture de la mauvaise variante est donc
    comptée « étrangère »."""
    assert rep >= 2
    v = json.loads(json.dumps(camp))
    v["name"] = f"{camp['name']}-r{rep:02d}"
    v["seed"] = camp["seed"] * 100 + rep
    v["notes"] = (f"Répétition {rep} de {camp['name']} (MODULATIONS.md §6.1, amendement 5) : mêmes "
                  "conditions, même ordre, mêmes durées ; seule la graine change (données affichées "
                  "différentes). " + camp["notes"])
    return v


# --------------------------------------------------------------------------- plan

def tour_s(camp):
    f = camp["display"]["refresh_hz"]
    tot = 0
    for c in camp["conditions"]:
        n = max(1, math.ceil(c["duration_s"] * f / c["hold"] - 1e-9))
        tot += n * c["hold"]
    return tot / f


# Taille de capture → octets par image (luma ; ×1,5 avec chroma 4:2:0).
SIZES = {"640x360": 640 * 360, "960x540": 960 * 540, "1280x720": 1280 * 720, "1920x1080": 1920 * 1080,
         "2560x1440": 2560 * 1440, "3840x2160": 3840 * 2160, "4080x3060": 4080 * 3060}
# Bornes du budget (question (d), MODULATIONS.md §6.1) : un tour de campagne ≤ 13 s et une rafale
# 4K ≤ 3 Gio (une seule rafale sur le téléphone, réserve de tampons, disque du PC).
MAX_TOUR_S = 13.0
MAX_4K_GIB = 3.0

# Étapes. Colonnes : étape, priorité, campagne, écran, taille, fps, frame_duration_ns (- = aucune),
# pose (« S » = pose de séance ; sinon µs, ISO ajusté pour garder pose × ISO), chroma, description.
# Priorité 1 = cœur de la séance 1 (écran A) ; 2 = à faire si le temps et le disque le permettent ;
# 3 = écran B (séance 1 si l'écran B est branché, sinon séance 2).
STEPS = [
    # étape, prio, campagne, écran, taille, fps, frame_dur, pose, chroma, description
    ("A-reglage", 1, "photometrie_ecranA", "A", "1920x1080", 30, "-", "S", "false",
     "réglage : verrouillage, cadrage, ISO de séance (2 s)"),
    # Séance A du profil rapide (ADR 0012, « Prochaine séance physique ») : R0 (une seconde à
    # chaque taille, téléphone immobile : rapport des champs), R1 (3840×2160, rafale de 31 s),
    # R2 (4080×3060 cadré en largeur, rafale de 20 s, variante de campagne). Capture d'abord,
    # rapatriement ensuite (le stockage de l'application doit tenir les quatre rafales).
    ("A-r0a", 1, "profil_rapide_ecranA", "A", "3840x2160", 30, "-", "S", "false",
     "séance A, R0 : 1 s en 3840×2160, téléphone immobile (rapport des champs avec A-r0b)"),
    ("A-r0b", 1, "profil_rapide_ecranA", "A", "4080x3060", 30, "-", "S", "false",
     "séance A, R0 : 1 s en 4080×3060, même position que A-r0a"),
    ("A-r1", 1, "profil_rapide_ecranA", "A", "3840x2160", 30, "-", "S", "false",
     "séance A, R1 : profil rapide 3840×2160, écran à 93-97 % de la hauteur (1,00-1,05 ; --cadrage), binaire 2 px tenues 8 et 6, 3 px"),
    ("A-r2", 1, "profil_rapide_ecranA_4080", "A", "4080x3060", 30, "-", "S", "false",
     "séance A, R2 : 4080×3060, téléphone rapproché, écran à 93-97 % de la largeur (1,18-1,24 ; --cadrage --target-size 4080x3060), 4 marqueurs dans l'image (binaire 2 px tenue 8)"),
    # R3 (prochaine séance) : binaire en 1920 × 1080 à 60 i/s, pose 4 ms (comme A-c3) ; A-r3 à
    # 60,00 i/s nominal (phase écran / caméra figée : cas d'usage), A-r3b à 59,17 i/s (phase
    # balayée : moyenne sur les phases, la tenue 3 en dépend). Rafales de 3,48 et 3,43 Gio.
    ("A-r3", 1, "profil_rapide_ecranA_60", "A", "1920x1080", 60, "-", "4000", "false",
     "R3 : 1920×1080 à 60 i/s nominal, binaire 4 et 3 px, tenues 4 et 3 (30 et 40 états/s), pose 4 ms, cadrage 0,50-0,525"),
    ("A-r3b", 2, "profil_rapide_ecranA_60", "A", "1920x1080", 60, "16900000", "4000", "false",
     "R3 : comme A-r3 à 59,17 i/s (balayage de phase, comme A-c3), même position"),
    ("A-a1", 1, "photometrie_ecranA", "A", "1920x1080", 30, "-", "S", "true",
     "(a) photométrie, HDR tel qu'il est (actif)"),
    ("A-a2", 1, "photometrie_ecranA", "A", "1920x1080", 30, "-", "S", "true",
     "(a) photométrie, HDR inactif, mêmes pose et ISO"),
    ("A-b1", 1, "densite_ecranA", "A", "3840x2160", 30, "-", "S", "false",
     "(b) densité en 3840×2160"),
    ("A-b2", 1, "densite_ecranA", "A", "1920x1080", 30, "-", "S", "false",
     "(b) densité en 1920×1080, même position"),
    ("A-c1", 1, "temps_ecranA", "A", "1920x1080", 30, "34000000", "4000", "false",
     "(c) temps, 29,41 i/s (balayage de phase), pose 4 ms"),
    ("A-c2", 2, "temps_ecranA", "A", "1920x1080", 30, "34000000", "12000", "false",
     "(c) temps, 29,41 i/s, pose 12 ms"),
    ("A-c3", 1, "temps_ecranA", "A", "1920x1080", 60, "16900000", "4000", "false",
     "(c) temps, 59,17 i/s (balayage de phase), pose 4 ms"),
    ("A-c4", 2, "temps_ecranA", "A", "1920x1080", 60, "16900000", "8000", "false",
     "(c) temps, 59,17 i/s, pose 8 ms"),
    ("A-c5", 2, "temps_ecranA", "A", "1920x1080", 30, "-", "4000", "false",
     "(c) temps, 30,00 i/s nominal (phase figée, cas d'usage réel), pose 4 ms"),
    ("A-d1", 1, "modulations_ecranA", "A", "3840x2160", 30, "-", "S", "false",
     "(d) modulations, ordre direct, 3840×2160"),
    ("A-d2", 2, "modulations_ecranA_inverse", "A", "3840x2160", 30, "-", "S", "false",
     "(d) modulations, ordre inverse, 3840×2160"),
    ("A-d3", 1, "modulations_ecranA", "A", "1920x1080", 30, "-", "S", "false",
     "(d) modulations, ordre direct, 1920×1080, même position que A-d1"),
    ("A-d4", 2, "modulations_ecranA_inverse", "A", "1920x1080", 30, "-", "S", "false",
     "(d) modulations, ordre inverse, 1920×1080"),
    # A-d5, A-d6 (priorité 1 → 2) et A-d7 (2 → 3), reclassées le 2026-12-03 : elles n'existaient
    # que pour le verdict multi-récepteurs, que les étapes A-m* servent avec 19 états par
    # condition au lieu de 6 (amendement 3) ; elles gardent la lecture par famille (PAM, P0…).
    ("A-d5", 2, "modulations_ecranA", "A", "2560x1440", 30, "-", "S", "false",
     "(d) modulations, ordre direct, 2560×1440 (÷1,5), même position que A-d1 (verdict : A-m5)"),
    ("A-d6", 2, "modulations_ecranA", "A", "1280x720", 30, "-", "S", "false",
     "(d) modulations, ordre direct, 1280×720 (÷3), même position que A-d1 (verdict : A-m6)"),
    ("A-d7", 3, "modulations_ecranA", "A", "960x540", 30, "-", "S", "false",
     "(d) modulations, ordre direct, 960×540 (÷4, si PROBE l'annonce ; verdict : A-m7)"),
    # Verdict multi-récepteurs (amendements 3 et 4 de MODULATIONS.md §6.1) : campagne dédiée,
    # captures directes de la même émission sans bouger le téléphone, chaque étape RÉPÉTÉE
    # (lab-run.sh --rep N, colonne repetitions = puissance visée, PLAN_EXPERIENCES.md §(d)).
    ("A-m1", 1, "multirecepteurs_ecranA", "A", "3840x2160", 30, "-", "S", "false",
     "(d) multi-récepteurs, ordre direct, 3840×2160 (÷1)"),
    ("A-m5", 1, "multirecepteurs_ecranA", "A", "2560x1440", 30, "-", "S", "false",
     "(d) multi-récepteurs, ordre direct, 2560×1440 (÷1,5), même position que A-m1"),
    ("A-m3", 1, "multirecepteurs_ecranA", "A", "1920x1080", 30, "-", "S", "false",
     "(d) multi-récepteurs, ordre direct, 1920×1080 (÷2), même position que A-m1"),
    ("A-m6", 1, "multirecepteurs_ecranA", "A", "1280x720", 30, "-", "S", "false",
     "(d) multi-récepteurs, ordre direct, 1280×720 (÷3), même position que A-m1"),
    # A-m7 : priorité 2 → 1 le 2026-12-03 (amendement 5 : sans point direct à ÷4, les paires
    # sortent « incomplet », sauf si probe.json n'annonce pas 960×540).
    ("A-m7", 1, "multirecepteurs_ecranA", "A", "960x540", 30, "-", "S", "false",
     "(d) multi-récepteurs, ordre direct, 960×540 (÷4, si PROBE l'annonce), même position"),
    ("A-m2", 2, "multirecepteurs_ecranA_inverse", "A", "3840x2160", 30, "-", "S", "false",
     "(d) multi-récepteurs, ordre INVERSE, 3840×2160 (contrôle de dérive à ÷1)"),
    ("A-m4", 2, "multirecepteurs_ecranA_inverse", "A", "1920x1080", 30, "-", "S", "false",
     "(d) multi-récepteurs, ordre INVERSE, 1920×1080 (contrôle de dérive à ÷2)"),
    ("B-reglage", 3, "photometrie_ecranB", "B", "1920x1080", 30, "-", "S", "false",
     "réglage écran B (2 s)"),
    ("B-a1", 3, "photometrie_ecranB", "B", "1920x1080", 30, "-", "S", "true",
     "(a) photométrie écran B"),
    ("B-b1", 3, "densite_ecranB", "B", "3840x2160", 30, "-", "S", "false",
     "(b) densité écran B, 3840×2160"),
    ("B-b2", 3, "densite_ecranB", "B", "1920x1080", 30, "-", "S", "false",
     "(b) densité écran B, 1920×1080"),
    ("B-c1", 3, "temps_ecranB", "B", "1920x1080", 30, "-", "4000", "false",
     "(c) temps écran B, 30 i/s nominal (74,97 Hz balaye la phase), pose 4 ms"),
    ("B-c3", 3, "temps_ecranB", "B", "1920x1080", 60, "-", "4000", "false",
     "(c) temps écran B, 60 i/s nominal, pose 4 ms"),
    ("B-d1", 3, "modulations_ecranB", "B", "3840x2160", 30, "-", "S", "false",
     "(d) modulations écran B, ordre direct, 3840×2160"),
    ("B-d2", 3, "modulations_ecranB_inverse", "B", "3840x2160", 30, "-", "S", "false",
     "(d) modulations écran B, ordre inverse, 3840×2160"),
    ("B-d3", 3, "modulations_ecranB", "B", "1920x1080", 30, "-", "S", "false",
     "(d) modulations écran B, ordre direct, 1920×1080"),
    ("B-m1", 3, "multirecepteurs_ecranB", "B", "3840x2160", 30, "-", "S", "false",
     "(d) multi-récepteurs écran B, ordre direct, 3840×2160"),
    ("B-m5", 3, "multirecepteurs_ecranB", "B", "2560x1440", 30, "-", "S", "false",
     "(d) multi-récepteurs écran B, ordre direct, 2560×1440"),
    ("B-m3", 3, "multirecepteurs_ecranB", "B", "1920x1080", 30, "-", "S", "false",
     "(d) multi-récepteurs écran B, ordre direct, 1920×1080"),
    ("B-m6", 3, "multirecepteurs_ecranB", "B", "1280x720", 30, "-", "S", "false",
     "(d) multi-récepteurs écran B, ordre direct, 1280×720"),
    ("B-m7", 3, "multirecepteurs_ecranB", "B", "960x540", 30, "-", "S", "false",
     "(d) multi-récepteurs écran B, ordre direct, 960×540 (÷4, si PROBE l'annonce)"),
    ("B-m2", 3, "multirecepteurs_ecranB_inverse", "B", "3840x2160", 30, "-", "S", "false",
     "(d) multi-récepteurs écran B, ordre INVERSE, 3840×2160"),
    ("B-m4", 3, "multirecepteurs_ecranB_inverse", "B", "1920x1080", 30, "-", "S", "false",
     "(d) multi-récepteurs écran B, ordre INVERSE, 1920×1080"),
]
# Répétitions (rafales) de chaque étape multi-récepteurs (MODULATIONS.md §6.1, amendement 5,
# « Puissance » ; CALCUL à partir des fractions SIMULÉES des §8.7 et §8.8, paire
# p1d2-c2-rs / mix248-prop-rs). Toute autre étape : 1.
#  - REPETITIONS = cible : puissance ≥ 80 % à chaque résolution ÷1 … ÷3, dans le cas le moins
#    favorable (états en tout ou rien ou structurels, fractions du §8.7 ou du §8.8, rééchantillonnage
#    des états simulés), + 20 % de marge ; ÷4 : écart hors d'atteinte, 1 rafale (complétude) ;
#    ordre inverse : 3 (ne détecte qu'une dérive forte). Écran B : repris de A par analogie, sans
#    simulation de B. NE TIENT PAS DANS UNE SÉANCE (volumes et durées : PLAN_EXPERIENCES.md §0.2).
#  - REPETITIONS_S1 = palier « verdict » de la séance 1 : la cible à ÷1 et ÷3 (les deux résolutions
#    où, si le matériel se comportait comme la simulation, P1 puis le témoin seraient
#    significativement devant : compromis établi), 3 rafales à ÷1,5 et ÷2, 1 à ÷4.
REPETITIONS = {"A-m1": 8, "A-m5": 33, "A-m3": 32, "A-m6": 22, "A-m7": 1, "A-m2": 3, "A-m4": 3,
               "B-m1": 8, "B-m5": 33, "B-m3": 32, "B-m6": 22, "B-m7": 1, "B-m2": 3, "B-m4": 3}
REPETITIONS_S1 = {"A-m1": 8, "A-m5": 3, "A-m3": 3, "A-m6": 22, "A-m7": 1, "A-m2": 1, "A-m4": 3,
                  "B-m1": 8, "B-m5": 3, "B-m3": 3, "B-m6": 22, "B-m7": 1, "B-m2": 1, "B-m4": 3}
REP_DIR = "repetitions"
MARGIN_S = 1.0  # au-delà d'un tour : la rafale commence n'importe où dans la boucle
# Durées imposées (s) : R0 ne filme qu'une seconde (rapport des champs, ADR 0012). R1 : 31 s et non
# 30 s (relecture) : les nombres d'états sont fixés à 120 Hz, le tour dure 30,05 s à la cadence
# mesurée de la séance 1 (115,8 Hz) ; 30 s ne laissaient que 0,02 s de jointure (< un état de 69 ms).
# R2 garde les 20 s de l'ADR : tour de 19,7 s à 115,8 Hz, jointure de 0,3 s (> 4 états).
# R3 : 30 s pour un tour de 27,25 s à 120 Hz, 28,24 s à 115,8 Hz (jointure de 1,8 s).
SECONDS = {"A-r0a": 1.0, "A-r0b": 1.0, "A-r1": 31.0, "A-r2": 20.0, "A-r3": 30.0, "A-r3b": 30.0}
# Cadence la plus basse mesurée en séance 1 (états prolongés, EMETTEUR.md §7 bis) : une rafale
# d'un tour complet doit couvrir le tour à cette cadence plus au moins JOINT_S (un état et la pose).
SLOW_HZ = 115.8
JOINT_S = 0.2
# Plafond de stockage de l'application (CaptureFormat.kt, DEFAULT_CAP_MIB = 8 192 Mio) : chaque
# rafale doit tenir dessous à elle seule (le cumul des rafales gardées sur le téléphone se règle par
# la commande CONFIG cap_mib, PROCEDURE.md).
APP_CAP_GIB = 8.0


def plan_rows(camps):
    rows = []
    for (step, prio, cname, screen, size, fps, fdur, pose, chroma, desc) in STEPS:
        camp = camps[cname]
        tour = tour_s(camp)
        seconds = 2.0 if step.endswith("reglage") else SECONDS.get(step, round(tour + MARGIN_S, 1))
        rate = 1e9 / int(fdur) if fdur != "-" else float(fps)
        frames = math.ceil(seconds * rate) + 2  # règle du budget de l'application (CAPTURE_ANDROID §5)
        per = SIZES[size] * (1.5 if chroma == "true" else 1.0)
        gib = frames * per / 2 ** 30
        assert gib < APP_CAP_GIB, (step, gib)
        if cname.startswith("profil_rapide") and step not in ("A-r0a", "A-r0b"):
            slow = tour * camp["display"]["refresh_hz"] / SLOW_HZ
            assert seconds >= slow + JOINT_S, (step, seconds, slow)
        if cname.startswith(("modulations", "multirecepteurs")):
            assert tour <= MAX_TOUR_S, (step, tour)
            assert size != "3840x2160" or gib <= MAX_4K_GIB, (step, gib)
        reps, reps1 = REPETITIONS.get(step, 1), REPETITIONS_S1.get(step, 1)
        assert 1 <= reps1 <= reps, step
        rows.append((step, prio, f"seance1/{cname}.json", screen, size, fps, fdur, pose, chroma,
                     f"{seconds:.1f}", f"{tour:.2f}", frames, f"{gib:.2f}",
                     reps, reps1, desc))
    return rows


# Séance B (research/reports/FF1_seanceB_procedure.md, ADR 0012) : transfert de FICHIER par l'émetteur
# du PRODUIT (`vorqalux-tx send --profile fast`, lancé par `lab-run.sh --ff1 <fichier>`), filmé
# avec les réglages de capture de A-r1 (3840×2160, 30 i/s, 31 s, 932 images) ; AUCUNE campagne
# lab-frame (la trame FF1 ne se lit que par `vorqalux fast-decode`). Colonne « campaign » : la
# variante d'émission FIXÉE D'AVANCE, « ff1:code=N,hold=H[,experimental],file=NOM » (NOM : fichier
# attendu, contrôlé par lab-run.sh sur le nom seulement) ; colonne « tour_s » : « - » (le tour du
# carrousel dépend du fichier et du code). Préfixe « F- » : les étapes « B-… » désignent l'écran B.
# Lignes AJOUTÉES après les étapes existantes : les lignes précédentes de plan.tsv et toutes les
# campagnes restent identiques octet pour octet.
FF1_STEPS = [
    # étape, priorité, variante, description
    ("F-r1", 1, "ff1:code=1,hold=8,file=f24m.bin",
     "séance B, rafale 1 : FF1 réglage R (code 1, 1/2), tenue 8, f24m.bin, émetteur vorqalux-tx (--ff1)"),
    ("F-r2", 1, "ff1:code=3,hold=8,file=f30m.bin",
     "séance B, rafale 2 (CRITÈRE DE RÉUSSITE) : FF1 réglage T (code 3, 2/3), tenue 8, f30m.bin"),
    ("F-r3", 2, "ff1:code=3,hold=6,file=f30m.bin",
     "séance B, rafale 3 (facultative, EXPÉRIMENTALE) : FF1 code 3, tenue 6, f30m.bin"),
    ("F-r4", 2, "ff1:code=4,hold=8,experimental,file=f30m.bin",
     "séance B, rafale 4 (facultative, EXPÉRIMENTALE) : FF1 code 4 (3/4), tenue 8, f30m.bin"),
]
FF1_CAPTURE = ("A", "3840x2160", 30, "-", "S", "false", 31.0)  # écran, taille, fps, durée d'image, pose, chroma, s


def ff1_rows():
    screen, size, fps, fdur, pose, chroma, seconds = FF1_CAPTURE
    frames = math.ceil(seconds * fps) + 2  # même règle que plan_rows (932 images, comme A-r1)
    gib = frames * SIZES[size] / 2 ** 30
    assert gib < APP_CAP_GIB
    return [(step, prio, spec, screen, size, fps, fdur, pose, chroma, f"{seconds:.1f}", "-", frames, f"{gib:.2f}",
             1, 1, desc) for (step, prio, spec, desc) in FF1_STEPS]


def variant_counts():
    """{campagne multi-récepteurs: plus grand nombre de répétitions visé parmi ses étapes}."""
    out = {}
    for (step, _, cname, *_rest) in STEPS:
        if cname.startswith("multirecepteurs"):
            out[cname] = max(out.get(cname, 1), REPETITIONS.get(step, 1))
    return out


def build():
    camps = {}
    for s in ("A", "B"):
        camps[f"photometrie_ecran{s}"] = photometrie(s)
        camps[f"densite_ecran{s}"] = densite(s)
        camps[f"temps_ecran{s}"] = temps(s)
        camps[f"modulations_ecran{s}"] = modulations(s)
        camps[f"modulations_ecran{s}_inverse"] = modulations(s, inverse=True)
        camps[f"multirecepteurs_ecran{s}"] = multirecepteurs(s)
        camps[f"multirecepteurs_ecran{s}_inverse"] = multirecepteurs(s, inverse=True)
    camps["profil_rapide_ecranA"] = profil_rapide("A")
    camps["profil_rapide_ecranA_4080"] = profil_rapide("A", r2=True)
    camps["profil_rapide_ecranA_60"] = profil_rapide_60("A")
    files = {}
    for k, v in camps.items():
        files[f"{k}.json"] = json.dumps(v, ensure_ascii=False, indent=1) + "\n"
    for cname, nmax in variant_counts().items():
        for rep in range(2, nmax + 1):
            files[f"{REP_DIR}/{cname}_r{rep:02d}.json"] = json.dumps(
                rep_variant(camps[cname], rep), ensure_ascii=False, indent=1) + "\n"
    head = ("# Plan de la séance 1 - généré par research/lab/tools/seance1/gen_campaigns.py, NE PAS ÉDITER À LA MAIN.\n"
            "# Lu par research/lab/tools/lab-run.sh --step <étape>. Volumes CALCULÉS (images × octets), pas mesurés.\n"
            "# pose : S = pose de séance (session.env) ; sinon µs, ISO ajusté pour conserver pose × ISO.\n"
            "# frames = ⌈secondes × cadence⌉ + 2 ; cadence = 1e9 / frame_duration_ns si imposée.\n"
            "# repetitions = rafales de l'étape (lab-run.sh --rep N) pour la cible de puissance (80 %) ;\n"
            "# repetitions_s1 = palier de la séance 1 (MODULATIONS.md §6.1, amendement 5) ;\n"
            "# répétition N ≥ 2 d'une étape multi-récepteurs : variante repetitions/<campagne>_rNN.json ;\n"
            "# gib = volume d'UNE rafale.\n")
    cols = ("step", "priority", "campaign", "screen", "size", "fps", "frame_duration_ns", "exposure",
            "chroma", "seconds", "tour_s", "frames", "gib", "repetitions", "repetitions_s1", "description")
    lines = [head, "\t".join(cols) + "\n"]
    for r in plan_rows(camps):
        lines.append("\t".join(str(x) for x in r) + "\n")
    lines.append("# Séance B (FF1, émetteur du produit, AUCUNE campagne lab-frame) : lab-run.sh --step F-rN --ff1 "
                 "<fichier> ; campaign = variante ff1:code=…,hold=…[,experimental],file=… ; tour_s sans objet.\n")
    for r in ff1_rows():
        lines.append("\t".join(str(x) for x in r) + "\n")
    files["plan.tsv"] = "".join(lines)
    return files


def main():
    check = "--check" in sys.argv[1:]
    files = build()
    if not check:
        os.makedirs(os.path.join(OUT, REP_DIR), exist_ok=True)
    stale = []
    for name, text in files.items():
        p = os.path.join(OUT, name)
        old = open(p, encoding="utf-8", newline="").read() if os.path.exists(p) else None
        if old != text:
            stale.append(name)
            if not check:
                with open(p, "w", encoding="utf-8", newline="\n") as fh:
                    fh.write(text)
    # Variantes de répétition en trop (nombre visé réduit) : périmées, supprimées à la génération.
    rdir = os.path.join(OUT, REP_DIR)
    for name in sorted(os.listdir(rdir)) if os.path.isdir(rdir) else []:
        rel = f"{REP_DIR}/{name}"
        if name.endswith(".json") and rel not in files:
            stale.append(rel + " (en trop)")
            if not check:
                os.remove(os.path.join(OUT, REP_DIR, name))
    if check:
        print("à jour" if not stale else "PÉRIMÉS : " + ", ".join(stale))
        return 1 if stale else 0
    print(f"{len(files)} fichiers dans {OUT} ({len(stale)} modifiés)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
