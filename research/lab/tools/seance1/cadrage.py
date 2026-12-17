#!/usr/bin/env python3
"""Consigne de cadrage tirée d'une courte capture analysée (lab-run.sh --cadrage).

Usage : python -I -X utf8 research/lab/tools/seance1/cadrage.py <dossier d'étape> [--target-size 3840x2160]
            [--distance-cm 32] [--cible MIN,MAX]

Lit ce qu'écrivent déjà `vqlab analyze` et check_run.py, sans rien recalculer de l'image :
  - <étape>/run.json : taille de capture (size), écran (screen_wh) ;
  - <étape>/analyse/report.json : images analysées, verrouillées ;
  - <étape>/analyse/frames.csv : par image, verrouillage, masque des marqueurs trouvés (colonne
    markers : bit 0 haut-gauche, 1 haut-droit, 2 bas-droit, 3 bas-gauche), échelle (pixels
    capteur par pixel d'écran au centre de la zone de données) et remarque (colonne note :
    « écran non localisé », « recalage rejeté … », « faux marqueur N écarté … ») ;
  - <étape>/check.json → facts : sensor_px_per_screen_px (médiane sur les images verrouillées),
    ramp_white_y, ramp_black_y, iso_median, exposure_ns_median, focus_distance_median_dpt.
Écrit <étape>/cadrage.json et imprime UNE consigne (dernière ligne, « CONSIGNE : … ») :
« bon », « rapprochez … d'environ N cm », « éloignez … d'environ N cm », « marqueur coupé … »,
ou « écran non localisé … » ; le blanc écrêté (ramp_white_y ≥ 250) ou une dynamique < 80 ajoute
une « ALERTE exposition » à la consigne (le cadrage peut être bon et l'exposition à revoir).
Code de sortie : 0 bon, 1 cadrage à corriger, 2 fichiers absents.

Marqueurs : comptés sur les seules images VERROUILLÉES. vqlab écrit aussi le masque des images au
recalage REJETÉ (faux recalage : un « marqueur » détecté hors de sa place, motif de données pris pour
lui par la détection permissive quand un vrai marqueur sort du champ, analyze.rs / frontend.rs) :
ces images-là ne sont pas des images localisées, mais l'indice d'un marqueur hors champ. Une image
verrouillée après « faux marqueur N écarté » a un masque sans N : le marqueur N est alors compté
absent (c'est le marqueur probablement hors champ).

Règle générale (PROCEDURE.md, « Cadrage ») : pour un écran de sw × sh pixels filmé en W × H, l'échelle
(pixels capteur par pixel d'écran) qui fait remplir à l'écran exactement l'image dans sa dimension
LIMITANTE vaut s_plein = min(W / sw, H / sh). La cible est 92,6 à 97,2 % de s_plein (1,00 à 1,05
pour 3200 × 2000 filmé en 3840 × 2160, où c'est la HAUTEUR qui limite : s_plein = 1,08). Les
marqueurs et leur anneau blanc s'étendent jusqu'à M pixels du bord de l'écran (M = module = 20 px
pour 3200 × 2000) : ils touchent les bords de l'image à s_max = min(W / (sw − 2M), H / (sh − 2M))
(1,102 en 3840 × 2160) si l'écran est centré et droit ; constat du 2026-12-03 : au-delà de ≈ 1,07
ils sortent (centrage et rotation imparfaits). En 4080 × 3060 (4:3), c'est la LARGEUR qui limite et
le champ est plus serré : à position égale, l'échelle y est 1,071 fois celle du 3840 × 2160
(MESURE du 2026-12-03, A-r0b / A-r0a = 0,908 / 0,848).

Manques (sorties actuelles de vqlab analyze, rien n'est inventé) : ni la position des marqueurs ni
l'homographie ne sont écrites. La marge aux bords est donc une ESTIMATION (écran supposé centré et
sans rotation, à partir de l'échelle) ; le côté coupé n'est connu que si l'écran est localisé sur 3
marqueurs (le quatrième manque au masque) : avec 2 marqueurs ou moins, frames.csv dit seulement
« écran non localisé » (markers = 0). La distance à parcourir est une ESTIMATION (sténopé : échelle
inversement proportionnelle à la distance, distance actuelle supposée = --distance-cm).
"""
import csv
import json
import math
import os
import statistics
import sys

# Rapport des échelles 4080 × 3060 / 3840 × 2160 à position égale (MESURE, 2026-12-03, séance A).
FIELD_43_OVER_169 = 1.071
# Cible : part de la dimension limitante occupée par l'écran (1,00 et 1,05 en 3840 × 2160).
FILL_MIN, FILL_MAX = 1.00 / 1.08, 1.05 / 1.08
# Sortie des marqueurs constatée le 2026-12-03 en 3840 × 2160 (≈ 1,07) : rapport à s_max (1,102).
OBSERVED_LIMIT_FRAC = 1.07 / (2160 / 1960)
MARKER_NAMES = {0: "haut-gauche", 1: "haut-droit", 2: "bas-droit", 3: "bas-gauche"}
# Remarques de frames.csv (vq-lab-core, analyze.rs : NOTE_FIT_REJECTED, NOTE_MARKER_DROPPED, NotFound).
NOTE_REJECTED, NOTE_DROPPED, NOTE_NOTFOUND = "recalage rejeté", "faux marqueur", "écran non localisé"
# Exposition (check_run.py) : blanc non écrêté, dynamique noir → blanc.
WHITE_CLIP_Y, MIN_DYNAMIC_Y = 250.0, 80.0
SIDES = (("haut", {0, 1}), ("bas", {2, 3}), ("gauche", {0, 3}), ("droite", {1, 2}))
# Déplacement à conseiller pour ramener le coin ou le côté manquant dans l'image.
MOVE = {"haut": "vers le haut", "bas": "vers le bas", "gauche": "vers la gauche", "droite": "vers la droite"}


def load_json(p):
    with open(p, encoding="utf-8") as fh:
        return json.load(fh)


def fnum(x):
    try:
        v = float(x)
        return v if math.isfinite(v) else None
    except (TypeError, ValueError):
        return None


def wh(s):
    w, h = (int(v) for v in str(s).lower().split("x"))
    return w, h


def is_43(w, h):
    return abs(w / h - 4 / 3) < 0.02


def k169(size):
    """Échelle équivalente en 3840 × 2160 pour une échelle de 1 mesurée à la taille `size`."""
    w, h = size
    if is_43(w, h):
        return (4080 / w) / FIELD_43_OVER_169
    if abs(w / h - 16 / 9) < 0.02:
        return 3840 / w
    raise ValueError(f"taille {w}×{h} : ni 16:9 ni 4:3 (rapport de champ inconnu)")


def module_px(sw, sh):
    """Module M de la mise en page du labo (vq-lab-core, layout.rs : max(min(w, h) / 100, 6))."""
    return max(min(sw, sh) // 100, 6)


def fmt(v, nd=3):
    return "-" if v is None else f"{v:.{nd}f}".replace(".", ",")


def cm(v):
    """Distance arrondie au demi-centimètre, au moins 0,5 cm, en écriture française."""
    r = max(0.5, round(v * 2) / 2)
    return (f"{r:.0f}" if r == int(r) else f"{r:.1f}").replace(".", ",")


def side_words(missing):
    """« en bas » (deux marqueurs d'un même côté), « en bas à droite » (un coin), sinon la liste."""
    for name, ids in SIDES:
        if missing == ids:
            return f"en {name}" if name in ("haut", "bas") else f"à {name}", [name]
    if len(missing) == 1:
        i = next(iter(missing))
        v, hz = MARKER_NAMES[i].split("-")
        hz = "gauche" if hz == "gauche" else "droite"
        return f"en {v} à {hz}", [v, hz]
    return "(" + ", ".join(MARKER_NAMES[i] for i in sorted(missing)) + ")", []


def analyse(run, target, distance_cm, cible=None):
    rj = load_json(os.path.join(run, "run.json"))
    cap = wh(rj["size"])
    sw, sh = wh(rj.get("screen_wh") or "3200x2000")
    rep_p = os.path.join(run, "analyse", "report.json")
    frames_p = os.path.join(run, "analyse", "frames.csv")
    if not (os.path.exists(rep_p) and os.path.exists(frames_p)):
        return None, "analyse absente (report.json ou frames.csv) : la capture n'a pas été analysée"
    rep = load_json(rep_p)
    with open(frames_p, encoding="utf-8", newline="") as fh:
        rows = list(csv.DictReader(fh))
    n = rep.get("frames_analyzed") or len(rows)
    locked = rep.get("frames_locked")
    if locked is None:
        locked = sum(1 for r in rows if str(r.get("locked")).strip() in ("1", "true", "True"))
    def is_locked(r):
        return str(r.get("locked")).strip() in ("1", "true", "True")

    def note(r):
        return str(r.get("note") or "").strip()

    # Marqueurs : images VERROUILLÉES seulement (le masque d'une image au recalage rejeté compte un
    # faux marqueur : il ne dit pas quels marqueurs sont dans l'image).
    lmasks = [int(fnum(r.get("markers")) or 0) for r in rows if is_locked(r)]
    nl = len(lmasks)
    seen = {i: sum(1 for m in lmasks if m >> i & 1) for i in range(4)}
    rejected = sum(1 for r in rows if not is_locked(r) and note(r).startswith(NOTE_REJECTED))
    notfound = sum(1 for r in rows if not is_locked(r) and note(r).startswith(NOTE_NOTFOUND))
    dropped = {i: 0 for i in range(4)}           # « faux marqueur N écarté » (image verrouillée sans N)
    for r in rows:
        nt = note(r)
        if is_locked(r) and nt.startswith(NOTE_DROPPED):
            try:
                i = int(nt[len(NOTE_DROPPED):].split()[0])
            except (IndexError, ValueError):
                continue
            if i in dropped:
                dropped[i] += 1
    # Échelle : celle de check_run.py (médiane des images verrouillées), sinon recalculée de même.
    scale = None
    facts = {}
    nature = "SIMULATION" if rj.get("mode") == "simulate" else "mesure physique"
    ck_p = os.path.join(run, "check.json")
    if os.path.exists(ck_p):
        try:
            facts = load_json(ck_p).get("facts") or {}
            scale = fnum(facts.get("sensor_px_per_screen_px"))
            nature = facts.get("nature") or nature   # « SIMULATION (jeu vq-sim, faux téléphone) » compris
        except (OSError, ValueError):
            scale, facts = None, {}
    if scale is None:
        sc = [fnum(r.get("scale")) for r in rows if is_locked(r) and fnum(r.get("scale"))]
        scale = round(statistics.median(sc), 4) if sc else None

    # Exposition (check_run.py → facts) : la séance courte n'a plus d'étape A-reglage dont on lirait
    # check.txt ; le cadrage est filmé à la pose et à l'ISO de séance, comme la rafale qui suit.
    wy, by = fnum(facts.get("ramp_white_y")), fnum(facts.get("ramp_black_y"))
    expo = {"ramp_white_y": wy, "ramp_black_y": by, "iso_median": facts.get("iso_median"),
            "exposure_ns_median": facts.get("exposure_ns_median"),
            "focus_distance_median_dpt": facts.get("focus_distance_median_dpt")}
    alerts = []
    if wy is not None and wy >= WHITE_CLIP_Y:
        alerts.append(f"blanc écrêté (Y(255) = {fmt(wy, 1)} ≥ {WHITE_CLIP_Y:.0f}) : baisser l'ISO (--set ISO=…) "
                      "avant la rafale, puis relancer --cadrage")
    if wy is not None and by is not None and wy - by < MIN_DYNAMIC_Y:
        alerts.append(f"dynamique noir → blanc {fmt(wy - by, 1)} < {MIN_DYNAMIC_Y:.0f} codes caméra : "
                      "exposition à revoir (ISO, reflets) avant la rafale")

    W, H = target
    m = module_px(sw, sh)
    ew, eh = sw - 2 * m, sh - 2 * m              # marqueurs et anneau blanc compris
    s_full = min(W / sw, H / sh)                 # écran remplissant la dimension limitante
    limiting = "hauteur" if H / sh <= W / sw else "largeur"
    s_geo = min(W / ew, H / eh)                  # marqueurs (anneau compris) aux bords, écran centré
    cmin, cmax = (cible if cible else (FILL_MIN * s_full, FILL_MAX * s_full))
    cmid = (cmin + cmax) / 2
    conv = k169(cap) / k169(target)
    st = None if scale is None else scale * conv
    out = {
        "format": "vqlab-cadrage-1", "nature": nature,
        "capture": f"{cap[0]}x{cap[1]}", "cible_taille": f"{W}x{H}", "ecran": f"{sw}x{sh}",
        "images_analysees": n, "images_verrouillees": locked,
        "images_recalage_rejete": rejected, "images_non_localisees": notfound,
        # Images verrouillées seulement (masque des images rejetées exclu : faux marqueur compris).
        "marqueurs_vus": {MARKER_NAMES[i]: seen[i] for i in range(4)},
        "faux_marqueurs_ecartes": {MARKER_NAMES[i]: dropped[i] for i in range(4) if dropped[i]},
        "exposition": expo, "alertes": alerts,
        "echelle_capture": scale, "echelle_cible_taille": None if st is None else round(st, 4),
        "conversion": round(conv, 4), "cible": [round(cmin, 4), round(cmax, 4)],
        "dimension_limitante": limiting, "echelle_plein_ecran": round(s_full, 4),
        "echelle_marqueurs_aux_bords": round(s_geo, 4),
        # Constat du 2026-12-03 en 3840 × 2160 (≈ 1,07) ; à une autre taille : même rapport à s_max, SUPPOSÉ.
        "echelle_sortie": round(OBSERVED_LIMIT_FRAC * s_geo, 3),
        "echelle_sortie_nature": "constat du 2026-12-03 en 3840×2160" if (W, H) == (3840, 2160)
                                 else "SUPPOSÉE : constat de 3840×2160 transposé au prorata",
        "distance_supposee_cm": distance_cm,
    }
    if st is not None:
        out["occupation_largeur_pct"] = round(100 * st * sw / W, 1)
        out["occupation_hauteur_pct"] = round(100 * st * sh / H, 1)
        # Marges par côté, ESTIMÉES (écran centré, sans rotation), en % de l'image de la taille cible
        # et de l'image de cadrage ; négatives : marqueurs hors de l'image.
        out["marge_marqueurs_estimee_pct"] = {
            "cible_horizontale": round(100 * (W - st * ew) / 2 / W, 2),
            "cible_verticale": round(100 * (H - st * eh) / 2 / H, 2),
            "capture_horizontale": round(100 * (cap[0] - scale * ew) / 2 / cap[0], 2),
            "capture_verticale": round(100 * (cap[1] - scale * eh) / 2 / cap[1], 2),
        }
    out["manques"] = [
        "position des marqueurs et homographie non écrites par vqlab analyze : marges ESTIMÉES (écran "
        "supposé centré, sans rotation)",
        "côté coupé connu seulement si l'écran est verrouillé sur 3 marqueurs (frames.csv : markers = 0 "
        "pour « écran non localisé » ; recalage rejeté : masque avec un faux marqueur, lequel inconnu)",
    ]
    if wy is None:
        out["manques"].append("exposition non mesurée (rampe absente de l'analyse : ramp_white_y inconnu)")
    if is_43(*cap) != is_43(W, H):
        out["manques"].append("capture et taille cible de champs différents : conversion par le rapport "
                              f"MESURÉ {FIELD_43_OVER_169} (4080×3060 / 3840×2160), à refaire en capture de la taille cible")

    # ---------------------------------------------------------------- consigne (une seule)
    def move_cm(s):
        return distance_cm * (1 - s / cmid)

    est = f"ESTIMATION : distance actuelle supposée {cm(distance_cm)} cm"
    # Marqueur absent de la moitié au moins des images verrouillées ; à défaut d'image verrouillée,
    # le faux marqueur écarté le plus souvent (aucun ici : images toutes rejetées ou non localisées).
    cut = {i for i in range(4) if nl and seen[i] < 0.5 * nl}
    unlocked = n - nl

    def shift_words(dirs):
        return (f"décalez le téléphone {' et '.join(MOVE[d] for d in dirs)} de l'écran (ou orientez-le ainsi)"
                if dirs else "recentrez l'écran dans l'aperçu")

    if n == 0 or (nl < 0.5 * n and rejected <= notfound):
        out["verdict"] = "non localisé"
        out["consigne"] = (f"écran non localisé sur {unlocked} image(s) sur {n} : au moins deux marqueurs "
                           "hors de l'image ou masqués (vqlab ne dit pas lesquels) - éloignez un peu le téléphone "
                           "et recentrez l'écran dans l'aperçu, puis relancez --cadrage")
    elif nl < 0.5 * n:
        # Surtout des recalages REJETÉS : un vrai marqueur hors champ, un motif de données pris pour lui.
        where, dirs = side_words(cut) if cut else ("", [])
        lequel = f" {where} ({', '.join(MARKER_NAMES[i] for i in sorted(cut))})" if cut else ", lequel : inconnu"
        out["verdict"] = "marqueur coupé"
        out["consigne"] = (f"marqueur coupé{lequel} - recalage rejeté sur {rejected} image(s) sur {n} (faux "
                           "marqueur : un vrai marqueur est probablement hors de l'image) : éloignez un peu le "
                           f"téléphone, puis {shift_words(dirs)}, et relancez --cadrage")
    elif cut:
        where, dirs = side_words(cut)
        names = ", ".join(MARKER_NAMES[i] for i in sorted(cut))
        msg = (f"marqueur coupé {where} ({names} absent de {nl - min(seen[i] for i in cut)} image(s) "
               f"verrouillée(s) sur {nl}")
        msg += f" ; {rejected} autre(s) au recalage rejeté)" if rejected else ")"
        shift = shift_words(dirs)
        if st is not None and st > cmax:
            msg += f" : éloignez le téléphone d'environ {cm(-move_cm(st))} cm, puis {shift} ({est})"
        else:
            msg += f" : {shift}, sans changer la distance"
        out["verdict"] = "marqueur coupé"
        out["consigne"] = msg
    elif st is None:
        out["verdict"] = "échelle inconnue"
        out["consigne"] = "aucune image verrouillée : échelle inconnue - vérifiez l'aperçu (reflets, flou), puis relancez --cadrage"
    elif st < cmin:
        out["verdict"] = "trop loin"
        out["consigne"] = (f"rapprochez le téléphone de l'écran d'environ {cm(move_cm(st))} cm "
                           f"(échelle {fmt(st)} < cible {fmt(cmin, 2)} à {fmt(cmax, 2)} en {W}×{H} ; {est})")
    elif st > cmax:
        out["verdict"] = "trop près"
        out["consigne"] = (f"éloignez le téléphone de l'écran d'environ {cm(-move_cm(st))} cm "
                           f"(échelle {fmt(st)} > cible {fmt(cmin, 2)} à {fmt(cmax, 2)} en {W}×{H} ; {est})")
    elif locked < 0.95 * n and rejected >= 0.5 * unlocked:
        # Images perdues surtout par recalage rejeté : un marqueur au bord du champ, pas un flou.
        out["verdict"] = "marqueur au bord"
        out["consigne"] = (f"distance bonne, mais recalage rejeté sur {rejected} image(s) sur {n} (faux marqueur : "
                           "un marqueur est probablement au bord de l'image, lequel : inconnu) - recentrez l'écran "
                           "dans l'aperçu, sans changer la distance, puis relancez --cadrage")
    elif locked < 0.95 * n:
        out["verdict"] = "verrouillage insuffisant"
        out["consigne"] = (f"distance bonne, mais {locked} image(s) verrouillée(s) sur {n} : reflets, flou ou "
                           "téléphone qui bouge - corrigez puis relancez --cadrage")
    else:
        out["verdict"] = "bon"
        out["consigne"] = (f"bon - échelle {fmt(st)} en {W}×{H} (cible {fmt(cmin, 2)} à {fmt(cmax, 2)}), "
                           f"{locked}/{n} images verrouillées : ne touchez plus le téléphone")
    if alerts:
        # Une seule ligne de consigne : l'alerte d'exposition y est ajoutée, le verdict de cadrage reste.
        out["consigne"] += " ; ALERTE exposition : " + " ; ".join(alerts)
    return out, None


def main():
    argv = sys.argv[1:]

    def opt(name, default):
        if name in argv:
            i = argv.index(name)
            v = argv[i + 1]
            del argv[i:i + 2]
            return v
        return default

    try:
        target = wh(opt("--target-size", "3840x2160"))
        distance = float(opt("--distance-cm", "32").replace(",", "."))
        cible = opt("--cible", None)
        cible = tuple(float(x) for x in cible.split(",")) if cible else None
        k169(target)
    except ValueError as e:
        print(f"cadrage : option invalide ({e})", file=sys.stderr)
        return 2
    args = [a for a in argv if not a.startswith("--")]
    if len(args) != 1 or distance <= 0:
        print(__doc__)
        return 2
    run = args[0]
    try:
        out, err = analyse(run, target, distance, cible)
    except (OSError, ValueError, KeyError) as e:
        out, err = None, f"lecture impossible : {e}"
    if out is None:
        print(f"CONSIGNE : cadrage non mesuré - {err}")
        return 2
    with open(os.path.join(run, "cadrage.json"), "w", encoding="utf-8", newline="\n") as fh:
        json.dump(out, fh, ensure_ascii=False, indent=1)
        fh.write("\n")
    W, H = target
    mg = out.get("marge_marqueurs_estimee_pct") or {}
    print(f"== cadrage ({out['nature']}) : capture {out['capture']}, cible en {W}×{H}")
    print(f"   verrouillage {out['images_verrouillees']}/{out['images_analysees']} images ; recalage rejeté "
          f"{out['images_recalage_rejete']}, écran non localisé {out['images_non_localisees']} ; marqueurs vus "
          "(images verrouillées) : " + ", ".join(f"{k} {v}" for k, v in out["marqueurs_vus"].items())
          + ("" if not out["faux_marqueurs_ecartes"] else " ; faux marqueur écarté : "
             + ", ".join(f"{k} {v}" for k, v in out["faux_marqueurs_ecartes"].items())))
    ex = out["exposition"]
    if ex["ramp_white_y"] is not None:
        print(f"   exposition : Y(255) = {fmt(ex['ramp_white_y'], 1)}, Y(0) = {fmt(ex['ramp_black_y'], 1)} (exigé : "
              f"Y(255) < {WHITE_CLIP_Y:.0f}, dynamique ≥ {MIN_DYNAMIC_Y:.0f}) ; ISO {'-' if fnum(ex['iso_median']) is None else format(fnum(ex['iso_median']), 'g')}, pose "
              f"{fmt(fnum(ex['exposure_ns_median']) and fnum(ex['exposure_ns_median']) / 1e6, 2)} ms, mise au point "
              f"{fmt(fnum(ex['focus_distance_median_dpt']), 3)} dpt"
              + (" - ALERTE" if out["alertes"] else " - bonne"))
    else:
        print("   exposition : non mesurée (rampe absente de l'analyse) - lire check.txt avant la rafale")
    if out["echelle_capture"] is not None:
        print(f"   échelle {fmt(out['echelle_capture'], 4)} pixel capteur par pixel d'écran en {out['capture']}"
              f" = {fmt(out['echelle_cible_taille'])} en {W}×{H} (cible {fmt(out['cible'][0], 2)} à "
              f"{fmt(out['cible'][1], 2)} ; la {out['dimension_limitante']} limite ; écran sur "
              f"{fmt(out['occupation_largeur_pct'], 1)} % de la largeur et {fmt(out['occupation_hauteur_pct'], 1)} % "
              f"de la hauteur)")
        print(f"   marge des marqueurs par côté, ESTIMÉE (écran centré, sans rotation) : "
              f"{fmt(mg.get('cible_horizontale'), 1)} % en largeur, {fmt(mg.get('cible_verticale'), 1)} % en hauteur "
              f"de l'image {W}×{H} ; marqueurs aux bords à {fmt(out['echelle_marqueurs_aux_bords'])}, sortie "
              f"vers {fmt(out['echelle_sortie'], 2)} ({out['echelle_sortie_nature']})")
    print(f"CONSIGNE : {out['consigne']}")
    return 0 if out["verdict"] == "bon" else 1


if __name__ == "__main__":
    sys.exit(main())
