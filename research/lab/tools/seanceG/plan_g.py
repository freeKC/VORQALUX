#!/usr/bin/env python3
"""Plan de la séance G (démonstration physique d'un signal FF1-H pour une échelle de récepteurs).

Usage : python -I -X utf8 research/lab/tools/seanceG/plan_g.py [--write | --check | --groupes | --couts]

  --write    écrit research/lab/campaigns/seanceG/plan_G.tsv (format de plan_C0.tsv, lu par lab-run.sh)
  --check    vérifie que plan_G.tsv est à jour, que images et volumes suivent la règle
             (images = ⌈s × 30⌉ + 2, Gio = L × H × images / 2³⁰, luminance 8 bits) et qu'ils
             concordent avec le tableau R-5 du plan (research/reports/ARCHITECTURES_plan.md ; GC-E1 : ligne
             révisée de R-9, décision D4), et que
             chaque groupe tient sous 7,90 Gio (garde-fou de 8 Gio non rapatriés de lab-run.sh)
  --groupes  groupes de R-2, dans l'ordre de la séance : étapes, priorités, volumes (CALCUL)
  --couts    coût d'un cadrage sur le signal FF1-H par mode (images, volume, rapatriement aux
             débits de C0 : 9,0 et 20,6 Mio/s, mesurés ; durée totale ESTIMÉE)

Source : ARCHITECTURES_plan.md, « Révision après C0 : séance G à la main », R-2 (groupes,
priorités, durées) et R-5 (lignes du plan), avec la révision datée R-9 (2026-12-06, décision D4 :
GC-E1, et sa copie GC-E1b, à 19 s, 572 images, 4,42 Gio, au lieu de 17 s). Noms de fichiers provisoires : gC_512k.bin et
gA_12m.bin (SHA-256 au registre_G.json, figé avant la séance). Rien ici n'est une mesure.
"""
import math
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
LAB = os.path.dirname(os.path.dirname(HERE))
PLAN = os.path.join(LAB, "campaigns", "seanceG", "plan_G.tsv")

GC = "ff1h:program=c2:3x4+c2:2x3+c4:3x4+c8:0x5,hold=6,file=gC_512k.bin"
GA = "ff1h:program=c2:3x10+c2:0x6,hold=6,file=gA_12m.bin"
SIZES = {"3840x2160": "3840×2160", "2560x1440": "2560×1440", "1920x1080": "1920×1080",
         "1280x720": "1280×720", "640x360": "640×360"}
# Fenêtre d'échelle visée (D-k4), en éq. 4K : de près, et à k fois la distance (divisée par k).
FENETRE_PRES = (0.93, 0.97)

# (étape, priorité, campagne, taille, secondes, Gio du tableau R-5, distance, description) ; GC-E1 : ligne
# révisée de R-9 (décision D4 du 2026-12-06, 19 s au lieu de 17 : 300 blocs de c8:0 avec 18,75 % de marge).
# distance : 1 = de près, 2 = double distance (D-k4 : fenêtre divisée par 2).
LIGNES = [
    ("GC-E4", 1, GC, "1280x720", 58.0, 1.50, 1, "séance G, G-C, E4 : 1280×720 à 30 i/s, de près, 0,93 à 0,97 éq. 4K (porte d'interprétation)"),
    ("GC-E1", 1, GC, "3840x2160", 19.0, 4.42, 1, "séance G, G-C, E1 : 3840×2160 à 30 i/s, de près, 0,93 à 0,97 éq. 4K"),
    ("GC-E3", 1, GC, "1920x1080", 58.0, 3.36, 1, "séance G, G-C, E3 : 1920×1080 à 30 i/s, de près, 0,93 à 0,97 éq. 4K"),
    ("GC-E5p", 2, GC, "640x360", 58.0, 0.37, 1, "séance G, G-C, E5' : 640×360 à 30 i/s, de près, 0,93 à 0,97 éq. 4K"),
    ("GC-E5", 2, GC, "1280x720", 58.0, 1.50, 2, "séance G, G-C, E5 : 1280×720 à 30 i/s, double distance, 0,465 à 0,485 éq. 4K"),
    ("GC-E2", 2, GC, "2560x1440", 20.0, 2.07, 1, "séance G, G-C, E2 : 2560×1440 à 30 i/s, de près, 0,93 à 0,97 éq. 4K"),
    ("GC-E6", 3, GC, "640x360", 20.0, 0.13, 2, "séance G, G-C, E6 : 640×360 à 30 i/s, double distance (point négatif prédit)"),
    ("GA-E1", 1, GA, "3840x2160", 13.0, 3.03, 1, "séance G, G-A, E1 : 3840×2160 à 30 i/s, de près, 0,93 à 0,97 éq. 4K"),
    ("GA-E3", 1, GA, "1920x1080", 54.0, 3.13, 1, "séance G, G-A, E3 : 1920×1080 à 30 i/s, de près, 0,93 à 0,97 éq. 4K"),
    ("GA-E4", 3, GA, "1280x720", 20.0, 0.52, 1, "séance G, G-A, E4 : 1280×720 à 30 i/s, de près (point négatif prédit)"),
    ("GT-r3", 3, "ff1:code=3,hold=6,file=gA_12m.bin", "3840x2160", 13.0, 3.03, 1,
     "séance G, témoin de contrôle : FF1 code 3, tenue 6, 3840×2160 à 30 i/s, de près"),
    ("GT-t0", 3, "ff1:code=0,hold=6,file=gA_12m.bin", "1920x1080", 20.0, 1.16, 1,
     "séance G, témoin de contrôle : FF1 code 0, tenue 6, 1920×1080 à 30 i/s, de près"),
]
# Secondes émissions (groupes 5, 7, 8 de R-2) : mêmes lignes, suffixe « b », priorité 3, émission
# relancée et déclarée (réplication : « G répliqué »).
SECONDES = ["GA-E1", "GA-E3", "GC-E1", "GC-E3", "GC-E4"]
# Groupes de R-2, dans l'ordre de la séance (une émission par groupe ; ≤ 7,90 Gio chacun).
GROUPES = [
    (1, "émission G-C", ["GC-E4", "GC-E1"]),
    (2, "émission G-C", ["GC-E3", "GC-E5p", "GC-E5"]),
    (3, "émission G-C", ["GC-E2", "GC-E6"]),
    (4, "émission G-A", ["GA-E1", "GA-E3", "GA-E4"]),
    (5, "seconde émission G-A (réplication)", ["GA-E1b", "GA-E3b"]),
    (6, "témoin FF1 à un code (émetteur relancé à chaque prise, --ff1)", ["GT-r3", "GT-t0"]),
    (7, "seconde émission G-C (réplication)", ["GC-E1b", "GC-E3b"]),
    (8, "seconde émission G-C (réplication)", ["GC-E4b"]),
]
GARDE_FOU_GIB = 7.90
# Réglage de l'ISO de séance sur la mire lab-frame (AVANT toute émission continue : la mire ne
# peut pas être affichée pendant une émission), repris tel quel du plan de la séance 1.
REGLAGE = ("A-reglage\t1\tseance1/photometrie_ecranA.json\tA\t1920x1080\t30\t-\tS\tfalse\t2.0\t10.10\t62\t0.12\t1\t1\t"
           "réglage : verrouillage, ISO de séance (2 s) ; séance G : AVANT toute émission continue, facultatif "
           "(sinon pose de C0 : --set EXPOSURE_US=8000 --set ISO=110)")

ENTETE = """# Plan de la séance G \u2014 généré par lab/tools/seanceG/plan_g.py --write, NE PAS ÉDITER À LA MAIN.
# Source : docs/reports/ARCHITECTURES_plan.md, révision après C0, R-2 (groupes, priorités), R-5 (lignes) et R-9 (D4 : GC-E1 à 19 s).
# Lu par lab/tools/lab-run.sh --step <étape> (VQ_PLAN). Volumes CALCULÉS (luminance 8 bits), pas mesurés :
# frames = ⌈secondes × 30⌉ + 2 ; gib = largeur × hauteur × frames / 2³⁰ (volume d'UNE prise).
# Colonne campaign « ff1h:program=…,hold=…,file=… » : prise filmée sur l'ÉMISSION CONTINUE en cours (le « + »
# devient la virgule de --program) ; lab-run.sh refuse (code 29) sans émission vivante dont le programme, la
# tenue et le fichier concordent ; l'émetteur n'est jamais relancé par une prise. « ff1:code=… » : témoin FF1
# à un code, émetteur relancé à chaque prise (--ff1, après l'arrêt de l'émission continue).
# Toutes les prises : 30 i/s, plage AE (30, 30), cadence de capture ≥ cadence d'états (20 états/s à la tenue 6),
# --distance-cm consignée, à la main. Fichiers gC_512k.bin et gA_12m.bin (noms provisoires) dans le dossier de
# séance ; SHA-256 au registre_G.json.
"""


def frames_of(secs):
    return math.ceil(secs * 30) + 2


def gib_of(size, frames):
    w, h = (int(v) for v in size.split("x"))
    return w * h * frames / 2 ** 30


def rows():
    """Lignes du plan (étape → dict), secondes émissions comprises, dans l'ordre d'écriture."""
    out = []
    for step, prio, camp, size, secs, gib_r5, dist, desc in LIGNES:
        out.append(dict(step=step, prio=prio, camp=camp, size=size, secs=secs, gib_r5=gib_r5, dist=dist, desc=desc))
    for step, prio, camp, size, secs, gib_r5, dist, desc in LIGNES:
        if step in SECONDES:
            out.append(dict(step=step + "b", prio=3, camp=camp, size=size, secs=secs, gib_r5=gib_r5, dist=dist,
                            desc=desc.replace("séance G, ", "séance G, seconde émission (réplication), ", 1)))
    for r in out:
        r["frames"] = frames_of(r["secs"])
        r["gib"] = gib_of(r["size"], r["frames"])
    return out


def render():
    lines = [ENTETE.rstrip("\n")]
    lines.append("step\tpriority\tcampaign\tscreen\tsize\tfps\tframe_duration_ns\texposure\tchroma\tseconds\ttour_s\t"
                 "frames\tgib\trepetitions\trepetitions_s1\tdescription")
    lines.append(REGLAGE)
    by = {r["step"]: r for r in rows()}
    for n, what, steps in GROUPES:
        tot = sum(by[s]["gib"] for s in steps)
        lines.append(f"# groupe {n} ({what}) : {' '.join(steps)} ; {tot:.2f} Gio (≤ {GARDE_FOU_GIB:.2f})")
        for s in steps:
            r = by[s]
            lines.append("\t".join([r["step"], str(r["prio"]), r["camp"], "A", r["size"], "30", "-", "S", "false",
                                    f"{r['secs']:.1f}", "-", str(r["frames"]), f"{r['gib']:.2f}", "1", "1", r["desc"]]))
    return "\n".join(lines) + "\n"


def check():
    errs = []
    rs = rows()
    by = {r["step"]: r for r in rs}
    for r in rs:
        if f"{r['gib']:.2f}" != f"{r['gib_r5']:.2f}":
            errs.append(f"{r['step']} : {r['gib']:.4f} Gio calculés ≠ {r['gib_r5']:.2f} du tableau R-5 (R-9)")
    grouped = [s for _, _, steps in GROUPES for s in steps]
    if sorted(grouped) != sorted(by):
        errs.append(f"groupes et lignes ne concordent pas : {sorted(set(grouped) ^ set(by))}")
    for n, _, steps in GROUPES:
        tot = sum(by[s]["gib"] for s in steps)
        if tot > GARDE_FOU_GIB:
            errs.append(f"groupe {n} : {tot:.2f} Gio > {GARDE_FOU_GIB} Gio")
    try:
        with open(PLAN, encoding="utf-8", newline="") as fh:
            cur = fh.read()
    except OSError as e:
        errs.append(f"{PLAN} illisible : {e}")
        cur = None
    if cur is not None and cur != render():
        errs.append(f"{PLAN} n'est pas à jour (plan_g.py --write)")
    for e in errs:
        print("ERREUR : " + e)
    if not errs:
        print(f"plan_G.tsv à jour : {len(rs)} prises, {len(GROUPES)} groupes, chacun ≤ {GARDE_FOU_GIB} Gio ; "
              "volumes = tableau R-5 (GC-E1 : R-9, D4)")
    return 1 if errs else 0


def groupes():
    by = {r["step"]: r for r in rows()}
    for n, what, steps in GROUPES:
        tot = sum(by[s]["gib"] for s in steps)
        print(f"groupe {n} ({what}) : {tot:.2f} Gio")
        for s in steps:
            r = by[s]
            print(f"  {s:7s} priorité {r['prio']}  {SIZES[r['size']]:>9s}  {'de près' if r['dist'] == 1 else 'double distance'}"
                  f"  {r['secs']:4.0f} s  {r['frames']:4d} images  {r['gib']:.2f} Gio")
    return 0


# Cadrage sur le signal FF1-H (lab-run.sh --cadrage --step <étape ff1h>) : images par mode. La
# capture est rapatriée puis supprimée aussitôt ; en 4K, bornée pour rester sous 30 s au total au
# débit de rapatriement le plus bas mesuré en C0.
CADRAGE_IMAGES = {"640x360": 62, "1280x720": 62, "1920x1080": 46, "2560x1440": 30, "3840x2160": 12}
# Débits de rapatriement de C0 (MESURE, plan R-2 « Durée de présence » ; C0 § 1.2) : 9,0 à 20,6 Mio/s.
DEBITS_C0 = (9.0, 20.6)
# Surcoût fixe d'une capture courte, ESTIMÉ sur le cadrage de C0 (A-reglage-cadrage-180110 : 33 s de
# bout en bout pour 32 images en 1920 × 1080, dont 9 s d'émetteur lab-tx et 7,1 s de rapatriement à
# 9,0 Mio/s) : contrôles du téléphone, commande, chauffe de 1,5 s, suppression contrôlée, contrôle.
SURCOUT_S = 12.0
# Lecture du front sur la capture courte (fast-decode, --types robust --threads 2) : NON MESURÉE
# sur ce PC pendant une émission ; borne ESTIMÉE (front ≈ 50 ms par image 1080p au lot L8, × 4 en 4K).
FRONT_S_PAR_IMAGE = {"640x360": 0.02, "1280x720": 0.03, "1920x1080": 0.06, "2560x1440": 0.12, "3840x2160": 0.25}


def couts():
    print("Cadrage sur le signal FF1-H, par mode (CALCUL ; débits de rapatriement MESURÉS en C0 ; surcoût ESTIMÉ) :")
    print("mode       images  capture  volume Mio  rapatriement (s, 20,6 / 9,0 Mio/s)  front (s, ESTIM.)  total (s)")
    for size, n in CADRAGE_IMAGES.items():
        w, h = (int(v) for v in size.split("x"))
        mib = w * h * n / 2 ** 20
        t_hi, t_lo = mib / DEBITS_C0[1], mib / DEBITS_C0[0]
        cap = n / 30
        fr = FRONT_S_PAR_IMAGE[size] * n + 2.0
        tot_lo, tot_hi = SURCOUT_S + cap + t_hi + fr, SURCOUT_S + cap + t_lo + fr
        print(f"{SIZES[size]:>9s}  {n:6d}  {cap:5.2f} s  {mib:10.1f}  {t_hi:5.1f} à {t_lo:5.1f}"
              f"                     {fr:5.1f}            {tot_lo:4.0f} à {tot_hi:4.0f}")
    return 0


def main():
    a = sys.argv[1:]
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(encoding="utf-8", newline="\n")
    if a == ["--write"]:
        os.makedirs(os.path.dirname(PLAN), exist_ok=True)
        with open(PLAN, "w", encoding="utf-8", newline="\n") as fh:
            fh.write(render())
        print(f"écrit : {PLAN}")
        return check()
    if a == ["--check"]:
        return check()
    if a == ["--groupes"]:
        return groupes()
    if a == ["--couts"]:
        return couts()
    print(__doc__)
    return 2


if __name__ == "__main__":
    sys.exit(main())
