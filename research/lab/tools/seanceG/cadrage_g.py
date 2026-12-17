#!/usr/bin/env python3
"""Cadrage À LA MAIN sur le signal FF1-H lui-même, dans le mode de la prise (séance G, R-1.2 (b)).

Usage : python -I -B -X utf8 research/lab/tools/seanceG/cadrage_g.py <dossier de cadrage>
            [--fenetre 0.93:0.97] [--distance-cm 32] [--min-verrouillees 0.90] [--min-quatre 0.80]

Pendant une émission continue, la mire lab-frame ne peut pas être affichée : `lab-run.sh --cadrage
--step <étape ff1h>` filme 0,4 à 2 s du signal FF1-H dans le mode de la prise, rapatrie et supprime
aussitôt la capture du téléphone, fait lire l'échelle par le FRONT DU PRODUIT (`vorqalux fast-decode
--types robust --threads 2` → <dossier>/decode/rapport/images.csv : colonnes verrouillee, marqueurs,
echelle), puis appelle ce script. Échelle en « éq. 4K » (research/reports/C0_calage.md § 5 ;
research/reports/data/c0_calage/geometrie/geometrie.py) : px capteur par px écran × 3840 / largeur de la
capture (modes 16:9). Fenêtre visée (ADR 0013, D-k4) : 0,93 à 0,97 de près, 0,465 à 0,485 à double
distance (run.json → cadrage.fenetre_eq4k, sinon --fenetre).

Écrit <dossier>/cadrage.json ; la DERNIÈRE ligne de la sortie est la consigne pour la main :
« CONSIGNE : bon … », « CONSIGNE : rapprochez-vous … d'environ N cm », « CONSIGNE : reculez … »,
« CONSIGNE : un coin de l'écran sort de l'image … », « CONSIGNE : écran non localisé … ».
Code : 0 bon, 1 à corriger, 2 non mesuré (images.csv absent ou aucune image verrouillée).
Distance : ESTIMATION sténopé (échelle ∝ 1 / distance) : --distance-cm est la distance VISÉE de la
prise (celle où l'échelle vaut le centre de la fenêtre), la distance actuelle en est déduite ; seuils
de verrouillage et de 4 marqueurs : critères de séance (HYPOTHÈSE), pas des mesures.
"""
import csv
import json
import os
import statistics
import sys

NOMS = {0: "haut-gauche", 1: "haut-droit", 2: "bas-droit", 3: "bas-gauche"}
SENS = {0: ("vers le haut", "vers la gauche"), 1: ("vers le haut", "vers la droite"),
        2: ("vers le bas", "vers la droite"), 3: ("vers le bas", "vers la gauche")}


def fr(v, nd=3):
    return f"{v:.{nd}f}".replace(".", ",")


def opt(argv, name, default):
    if name in argv:
        i = argv.index(name)
        v = argv[i + 1]
        del argv[i:i + 2]
        return v
    return default


def analyse(run, fen, dist_cm, min_lock, min_four):
    rj = json.load(open(os.path.join(run, "run.json"), encoding="utf-8"))
    w, h = (int(v) for v in str(rj["size"]).split("x"))
    k4 = 3840 / w
    res = {"format": "vqlab-g-cadrage-1", "etape": rj.get("step"), "capture": rj["size"], "fenetre_eq4k": list(fen),
           "distance_supposee_cm": dist_cm, "source": "decode/rapport/images.csv (front de vorqalux fast-decode)",
           "nature": "capture physique courte lue par le front du produit" if rj.get("mode") != "simulate" else "SIMULATION"}
    p = os.path.join(run, "decode", "rapport", "images.csv")
    if not os.path.isfile(p):
        res.update(verdict="non mesuré", consigne="écran non localisé : images.csv absent (fast-decode en échec ou "
                   "absent, voir cadrage_decode.log) ; refaire le cadrage")
        return res, 2
    with open(p, encoding="utf-8", newline="") as fh:
        rows = list(csv.DictReader(fh))
    n = len(rows)
    locked = [r for r in rows if str(r.get("verrouillee")).strip() == "1"]
    four = [r for r in rows if str(r.get("marqueurs")).strip() == "15"]
    scales = []
    for r in locked:
        try:
            s = float(r.get("echelle") or "nan")
        except ValueError:
            continue
        if s > 0:
            scales.append(s * k4)
    # Marqueurs manquants sur les images (masque : bit 0 haut-gauche, 1 haut-droit, 2 bas-droit, 3 bas-gauche).
    miss = {i: 0 for i in range(4)}
    for r in rows:
        try:
            m = int(r.get("marqueurs") or 0)
        except ValueError:
            m = 0
        for i in range(4):
            if not m >> i & 1:
                miss[i] += 1
    res.update({"images": n, "verrouillees": len(locked), "a_4_marqueurs": len(four),
                "taux_verrouillees": round(len(locked) / n, 4) if n else 0.0,
                "taux_4_marqueurs": round(len(four) / n, 4) if n else 0.0,
                "marqueurs_absents": {NOMS[i]: miss[i] for i in range(4)},
                "seuils": {"verrouillees": min_lock, "quatre_marqueurs": min_four}})
    if not scales:
        res.update(verdict="non mesuré", consigne=f"écran non localisé : aucune image verrouillée sur {n} : tenez le "
                   "téléphone face à l'écran, l'écran ENTIER dans l'image (4 carrés noirs visibles), puis refaire")
        return res, 2
    med = statistics.median(scales)
    q = sorted(scales)
    res.update({"echelle_eq4k_mediane": round(med, 4), "echelle_eq4k_min": round(q[0], 4),
                "echelle_eq4k_max": round(q[-1], 4), "echelle_capture_mediane": round(med / k4, 4)})
    lo, hi = fen
    centre = (lo + hi) / 2
    head = (f"échelle {fr(med)} éq. 4K (fenêtre {fr(lo)} à {fr(hi)}), {len(locked)} / {n} images verrouillées, "
            f"{len(four)} à 4 marqueurs")
    if res["taux_verrouillees"] < min_lock or res["taux_4_marqueurs"] < min_four:
        worst = max(range(4), key=lambda i: miss[i])
        if miss[worst] > 0 and med <= hi:
            v, hz = SENS[worst]
            res.update(verdict="marqueur coupé", consigne=f"un coin de l'écran sort de l'image (marqueur {NOMS[worst]} "
                       f"absent sur {miss[worst]} / {n} images) : décalez le téléphone {v} et {hz}, sans changer la "
                       f"distance ; {head}")
            return res, 1
        if med > hi:
            pass   # trop près : traité ci-dessous (reculez)
        else:
            res.update(verdict="verrouillage insuffisant", consigne=f"verrouillage insuffisant : tenez le téléphone plus "
                       f"immobile, face à l'écran ; {head}")
            return res, 1
    if lo <= med <= hi:
        res.update(verdict="bon", consigne=f"bon - {head} : ne bougez plus, on filme")
        return res, 0
    # Sténopé (échelle ∝ 1 / distance) : la distance de la prise (--distance-cm) est celle où l'échelle
    # vaut le centre de la fenêtre ; distance actuelle ≈ distance visée × centre / échelle mesurée.
    d_cur = dist_cm * centre / med
    delta = abs(d_cur - dist_cm)
    cm = max(0.5, round(delta * 2) / 2)
    est = f"ESTIMATION : distance visée {fr(dist_cm, 0)} cm, actuelle ≈ {fr(d_cur, 0)} cm"
    if med < lo:
        res.update(verdict="trop loin", deplacement_cm=-cm,
                   consigne=f"rapprochez-vous de l'écran d'environ {fr(cm, 1)} cm ({head} ; {est})")
    else:
        res.update(verdict="trop près", deplacement_cm=cm,
                   consigne=f"reculez d'environ {fr(cm, 1)} cm ({head} ; {est})")
    return res, 1


def main():
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(encoding="utf-8", newline="\n")
    argv = sys.argv[1:]
    try:
        fen_s = opt(argv, "--fenetre", None)
        dist = opt(argv, "--distance-cm", None)
        min_lock = float(opt(argv, "--min-verrouillees", "0.90"))
        min_four = float(opt(argv, "--min-quatre", "0.80"))
    except (IndexError, ValueError):
        print(__doc__)
        return 2
    if len(argv) != 1:
        print(__doc__)
        return 2
    run = argv[0]
    try:
        rj = json.load(open(os.path.join(run, "run.json"), encoding="utf-8"))
    except (OSError, ValueError) as e:
        print(f"CONSIGNE : cadrage non mesuré : run.json illisible ({e})")
        return 2
    cad = rj.get("cadrage") or {}
    try:
        fen = tuple(float(v) for v in fen_s.replace(",", ".").split(":")) if fen_s else tuple(cad.get("fenetre_eq4k") or (0.93, 0.97))
        dist_cm = float(dist.replace(",", ".")) if dist else float(cad.get("distance_cm") or 32)
        assert len(fen) == 2 and 0 < fen[0] < fen[1]
    except (ValueError, AssertionError, AttributeError):
        print("CONSIGNE : cadrage non mesuré : --fenetre LO:HI (éq. 4K) ou --distance-cm invalide")
        return 2
    res, code = analyse(run, fen, dist_cm, min_lock, min_four)
    with open(os.path.join(run, "cadrage.json"), "w", encoding="utf-8", newline="\n") as fh:
        json.dump(res, fh, ensure_ascii=False, indent=1)
        fh.write("\n")
    if "echelle_eq4k_mediane" in res:
        print(f"   cadrage {res['etape']} en {res['capture']} : échelle médiane {fr(res['echelle_eq4k_mediane'])} éq. 4K "
              f"({fr(res['echelle_eq4k_min'])} à {fr(res['echelle_eq4k_max'])}) ; verrouillées {res['verrouillees']} / "
              f"{res['images']} ; 4 marqueurs {res['a_4_marqueurs']} / {res['images']}")
    print("CONSIGNE : " + res["consigne"])
    return code


if __name__ == "__main__":
    sys.exit(main())
