#!/usr/bin/env python3
"""Plan de la SÉANCE H (préenregistrée) : volet A (comparaison monocaméra / multicapteur en réception
TEMPS RÉEL sur le téléphone, étape MS4) et volet B (double distance, REC-G-20).

Usage : python -I -B -X utf8 lab/tools/seanceH/plan_h.py [--write | --check | --durees]

  --write   écrit docs/reports/data/h_seance/plan_H.tsv (déroulé : étapes, ordre, durées, phrases,
            émission, capture, variante) et plan_H_lab.tsv (lignes des prises du volet B au format des
            plans de lab-run.sh, 16 colonnes, comme plan_G.tsv)
  --check   vérifie que les deux fichiers sont à jour (code 1 sinon) et les volumes des prises
  --durees  durées CALCULÉES de chaque variante (nominale et défavorable), volumes et place exigée

Durées : CALCUL à partir des hypothèses de DUREES ci-dessous, chacune étiquetée (MESURE antérieure,
paramètre d'outil, HYPOTHÈSE). Rien ici n'est une mesure. Le « pire borné » (toutes les attentes à
leur maximum) est donné à part : il ne sert qu'à dimensionner l'arrêt, pas à prévoir.
"""
import math
import os
import sys

ICI = os.path.dirname(os.path.abspath(__file__))
DEPOT = os.path.normpath(os.path.join(ICI, "..", "..", ".."))
DOSSIER = os.path.join(DEPOT, "docs", "reports", "data", "h_seance")
PLAN = os.path.join(DOSSIER, "plan_H.tsv")
PLAN_LAB = os.path.join(DOSSIER, "plan_H_lab.tsv")

PROGRAMME = "c2:3x4,c2:2x3,c4:3x4,c8:0x5"          # programme G-C (séance G, premières mesures MC)
CAMP_B = "ff1h:program=" + PROGRAMME.replace(",", "+") + ",hold=6,file=gC_512k.bin"
CONFIGS_A = ["natif-4k", "s1", "s0s1"]               # ordre A B C, puis C B A (mc_rx_phone.sh)
REPETITIONS = {"courte": 2, "complete": 4}

# Hypothèses de durée, en secondes : (nominale, défavorable, étiquette et source).
DUREES = {
    "accueil": (180, 300, "HYPOTHÈSE : questions, avertissement, contrôles écran et téléphone"),
    "install_apk": (20, 40, "HYPOTHÈSE : adb install -r -g d'un APK de 22 Mo"),
    "emission_demarrer": (45, 90, "G_seance_mode_emploi § 3 : 5 à 60 s, plus phrase et « go »"),
    "emission_arreter": (10, 20, "G_seance_mode_emploi § 3 : 1 à 20 s"),
    "transition_AB": (90, 150, "HYPOTHÈSE : application de capture du labo ouverte, lab-run.sh --status"),
    "cloture": (60, 120, "HYPOTHÈSE : arrêt de l'émission, « posez le téléphone, branché »"),
    # Volet A, par essai.
    "A_thermique": (5, 20, "HYPOTHÈSE : statut thermique ≤ 2 atteint d'emblée ; borné par --attente-max 90"),
    "A_pause": (20, 20, "paramètre --pause-entre 20 de tools/mc_rx_phone.sh"),
    "A_lancement": (5, 10, "MESURE antérieure : ouverture 1,4 s, configuration 0,2 s (dec-natif4k-12m) ; marge HYPOTHÈSE"),
    "A_visee": (6, 20, "HYPOTHÈSE : 2 s de bandeau stable exigées ; borné par --visee-max 60"),
    "A_fin": (8, 15, "HYPOTHÈSE : finalisation, rapport, rapatriement des sorties texte"),
    # Volet B, par prise (58 s, comme les prises GC-E5 et GC-E5p de la séance G).
    "B_phrase": (8, 8, "HYPOTHÈSE : phrase dite par le PC avant la prise"),
    "B_cadrer": (35, 70, "G_seance_mode_emploi § 3 : 20 à 35 s par cadrage ; défavorable : deux cadrages"),
    "B_cap": (88, 95, "G_seance_mode_emploi § 3 : s + 25 à 35 s, s = 58"),
}
# Temps de mesure prédit par configuration (s) : médiane prédite de Q (registre, P-A1 à P-A3), plafonnée
# à la durée de mesure ; défavorable : durée entière de 40 s.
MESURE_A = {"natif-4k": 21, "s1": 32, "s0s1": 18}
SECONDES_A = 40
# Pire borné d'un essai du volet A : attente thermique 90, pause 20, délai d'attente du script 190
# (rapport.json attendu au plus vq_secondes + vq_visee_max + 90 s), CALCUL.
PIRE_ESSAI_A = 90 + 20 + 190
DEBITS_RAPATRIEMENT = (9.0, 20.6)       # Mio/s, MESURE de C0 (plan_g.py --couts)

# Prises du volet B : (étape, taille, distance relative, module, répétition, variantes, priorité).
PRISES_B = [
    ("HB-E5-1", "1280x720", 2, 20, 1, ("courte", "complete"), 1),
    ("HB-E5p-1", "640x360", 1, 20, 1, ("complete",), 2),
    ("HB-E5p-2", "640x360", 1, 20, 2, ("complete",), 2),
    ("HB-E5-2", "1280x720", 2, 20, 2, ("courte", "complete"), 1),
    ("HB-E5-app", "1280x720", 2, 20, 3, ("complete",), 3),
    ("HB32-E5", "1280x720", 2, 32, 1, ("complete",), 2),
    ("HB32-E5p", "640x360", 1, 32, 1, ("complete",), 2),
]
SECONDES_B = 58.0


def images(s):
    return math.ceil(s * 30) + 2


def gio(taille, n):
    w, h = (int(v) for v in taille.split("x"))
    return w * h * n / 2 ** 30


def fr(v, nd=1):
    return f"{v:.{nd}f}".replace(".", ",")


def ligne_lab(etape, taille, dist, module, rep, prio):
    n = images(SECONDES_B)
    rec = "E5" if taille == "1280x720" else "E5'"
    taille_txt = taille.replace("x", "×")
    if dist == 2:
        dist_txt = "double distance, 0,465 à 0,485 éq. 4K"
    else:
        dist_txt = "de près, 0,93 à 0,97 éq. 4K"
    extra = " (téléphone appuyé, accord du propriétaire)" if etape.endswith("-app") else f" (répétition {rep})"
    desc = f"séance H, volet B, M = {module}, {rec} : {taille_txt} à 30 i/s, {dist_txt}{extra}"
    return [etape, str(prio), CAMP_B, "A", taille, "30", "-", "S", "false", f"{SECONDES_B:.1f}", "-", str(n),
            f"{gio(taille, n):.2f}", "1", "1", desc]


def sequence(variante):
    """Étapes de la séance pour une variante : (volet, étape, quoi, émission, commande, nominale, défavorable,
    phrase). Commandes : préfixe « . $S/env_H.sh && » omis."""
    d = DUREES
    reps = REPETITIONS[variante]
    nA = len(CONFIGS_A) * reps
    out = []

    def add(volet, etape, quoi, emission, commande, nom, defav, phrase="-"):
        out.append((volet, etape, quoi, emission, commande, nom, defav, phrase))

    add("-", "accueil", "questions, avertissement, contrôles", "aucune", "etat_seance_H",
        d["accueil"][0], d["accueil"][1],
        "De combien de minutes disposez-vous ? Pendant chaque émission, l'écran sera entièrement couvert et le "
        "clavier pris : je vous parlerai par les haut-parleurs du PC ; n'appuyez sur aucune touche.")
    add("A", "A-emission", "émission continue H-A (12 Mio, M = 20)", "H-A", "emission_H A, puis « go », puis emission_H A go",
        d["emission_demarrer"][0], d["emission_demarrer"][1],
        "Je vais lancer l'émission EN PLEIN ÉCRAN. Avertissement : motifs qui scintillent à 5 à 20 Hz ; "
        "déconseillé aux personnes photosensibles ; ne fixez pas l'écran. Répondez « go » pour lancer.")
    ordre = []
    for r in range(1, reps + 1):
        cfgs = CONFIGS_A if r % 2 == 1 else list(reversed(CONFIGS_A))
        ordre += [(c, r) for c in cfgs]
    # Installation de l'APK : première action de la comparaison (do_install), comptée avec le premier essai.
    for i, (c, r) in enumerate(ordre, 1):
        nom = d["A_thermique"][0] + d["A_pause"][0] + d["A_lancement"][0] + d["A_visee"][0] + MESURE_A[c] + d["A_fin"][0]
        dfv = d["A_thermique"][1] + d["A_pause"][1] + d["A_lancement"][1] + d["A_visee"][1] + SECONDES_A + d["A_fin"][1]
        if i == 1:
            nom += d["install_apk"][0]
            dfv += d["install_apk"][1]
        add("A", f"A-{i:02d}", f"essai {i}/{nA} : {c}, répétition {r}/{reps}", "H-A",
            f"comparaison_A {variante} (une seule commande pour les {nA} essais, en arrière-plan)" if i == 1 else "(suite)",
            nom, dfv, f"Essai {i} sur {nA} : {c}. Replacez-vous, puis visez l'écran ; le téléphone bipe au départ et à la fin.")
    add("A", "A-arret", "contrôle et arrêt de l'émission H-A", "H-A", "emission_etat ; emission_arreter",
        d["emission_arreter"][0], d["emission_arreter"][1], "-")
    add("B", "B-transition", "application de capture du labo, statut du téléphone", "aucune", "bash \"$R\" --status",
        d["transition_AB"][0], d["transition_AB"][1],
        "Ouvrez l'application VORQALUX Lab Capture, téléphone toujours branché.")
    emis = None
    for etape, taille, dist, module, rep, variantes, prio in PRISES_B:
        if variante not in variantes:
            continue
        em = f"H-B{module}"
        if em != emis:
            if emis is not None:
                add("B", f"B-arret-{emis}", f"arrêt de l'émission {emis}", emis, "emission_arreter",
                    d["emission_arreter"][0], d["emission_arreter"][1], "-")
            add("B", f"B-emission-{module}", f"émission continue {em} (512 Kio, M = {module})", em,
                f"emission_H B{module}, puis « go », puis emission_H B{module} go",
                d["emission_demarrer"][0], d["emission_demarrer"][1],
                "Je vais lancer l'émission EN PLEIN ÉCRAN. Avertissement : motifs qui scintillent à 5 à 20 Hz ; "
                "déconseillé aux personnes photosensibles ; ne fixez pas l'écran. Répondez « go » pour lancer.")
            emis = em
        cm = "64" if dist == 2 else "32"
        nom = d["B_phrase"][0] + d["B_cadrer"][0] + d["B_cap"][0]
        dfv = d["B_phrase"][1] + d["B_cadrer"][1] + d["B_cap"][1]
        quoi = f"prise {etape} : {taille}, {'double distance' if dist == 2 else 'de près'}, M = {module}, 58 s"
        if etape.endswith("-app"):
            quoi += " (priorité 3 : seulement avec l'accord du propriétaire et s'il reste 8 min)"
        add("B", etape, quoi, em, f"dire … ; cadrer_H {etape} ; cap_H {etape}", nom, dfv,
            f"Prise {etape} : téléphone en paysage, à environ {cm} centimètres de l'écran, l'écran entier dans "
            "l'image, ses quatre coins visibles. Je cadre d'abord, tenez la position.")
    add("B", "B-arret", f"arrêt de l'émission {emis}", emis, "emission_arreter",
        d["emission_arreter"][0], d["emission_arreter"][1], "-")
    add("-", "cloture", "fin de présence du propriétaire", "aucune", "-", d["cloture"][0], d["cloture"][1],
        "Posez le téléphone, toujours branché. C'est fini pour vous ; je rapatrie les images.")
    return out


def volumes(variante):
    ps = [p for p in PRISES_B if variante in p[5]]
    return [(p[0], gio(p[1], images(SECONDES_B))) for p in ps]


def render():
    lignes = [
        "# Plan de la séance H : généré par lab/tools/seanceH/plan_h.py --write, NE PAS ÉDITER À LA MAIN.",
        "# Déroulé des deux variantes (colonnes : variante, ordre, volet, étape, quoi, émission, commande, durée nominale s,",
        "# durée défavorable s, phrase à dire). Commandes : préfixe « . $S/env_H.sh && » omis. Durées : CALCUL à partir des",
        "# hypothèses de plan_h.py (DUREES), aucune mesure. Volet B : lignes des prises dans plan_H_lab.tsv (lab-run.sh).",
    ]
    for v in ("courte", "complete"):
        seq = sequence(v)
        nom = sum(x[5] for x in seq)
        dfv = sum(x[6] for x in seq)
        vol = sum(g for _, g in volumes(v))
        lignes.append(f"# VARIANTE {v.upper()} : {len(seq)} étapes ; durée de présence du propriétaire CALCULÉE "
                      f"{fr(nom / 60)} min (nominale), {fr(dfv / 60)} min (défavorable) ; volet B : {fr(vol, 2)} Gio de bruts, "
                      f"place exigée {fr(vol + 2, 2)} Gio ; rapatriement après le départ du propriétaire "
                      f"{fr(vol * 1024 / DEBITS_RAPATRIEMENT[1] / 60)} à {fr(vol * 1024 / DEBITS_RAPATRIEMENT[0] / 60)} min")
    lignes.append("variante\tordre\tvolet\tetape\tquoi\temission\tcommande\tnominale_s\tdefavorable_s\tphrase")
    for v in ("courte", "complete"):
        for i, x in enumerate(sequence(v), 1):
            lignes.append("\t".join([v, str(i), x[0], x[1], x[2], x[3], x[4], str(x[5]), str(x[6]), x[7]]))
    plan = "\n".join(lignes) + "\n"
    lab = [
        "# Prises du volet B de la séance H : généré par lab/tools/seanceH/plan_h.py --write, NE PAS ÉDITER À LA MAIN.",
        "# Format de plan_G.tsv (lu par lab-run.sh, VQ_PLAN) : images = ⌈s × 30⌉ + 2 ; Gio = L × H × images / 2³⁰.",
        "# Campagne « ff1h:… » : prise filmée sur l'émission continue en cours (emission_H B20 ou B32) ; le module (M = 20",
        "# ou 32) est contrôlé par cap_H et cadrer_H (conduite_H.sh), pas par lab-run.sh. Pose 8 ms, ISO 110 (session.env).",
        "step\tpriority\tcampaign\tscreen\tsize\tfps\tframe_duration_ns\texposure\tchroma\tseconds\ttour_s\tframes\tgib"
        "\trepetitions\trepetitions_s1\tdescription",
    ]
    for etape, taille, dist, module, rep, _, prio in PRISES_B:
        lab.append("\t".join(ligne_lab(etape, taille, dist, module, rep, prio)))
    return plan, "\n".join(lab) + "\n"


def lire(chemin):
    with open(chemin, encoding="utf-8", newline="") as f:
        return f.read()


def ecrire(chemin, texte):
    with open(chemin, "w", encoding="utf-8", newline="\n") as f:
        f.write(texte)


def check():
    plan, lab = render()
    err = []
    for chemin, attendu in ((PLAN, plan), (PLAN_LAB, lab)):
        if not os.path.isfile(chemin):
            err.append(f"{os.path.relpath(chemin, DEPOT)} absent (--write)")
        elif lire(chemin) != attendu:
            err.append(f"{os.path.relpath(chemin, DEPOT)} pas à jour (--write)")
    for etape, taille, *_ in PRISES_B:
        if not 0 < gio(taille, images(SECONDES_B)) < 7.90:
            err.append(f"{etape} : volume hors garde-fou")
    for v in ("courte", "complete"):
        if sum(g for _, g in volumes(v)) > 7.90:
            err.append(f"variante {v} : volet B au-delà du garde-fou de 7,90 Gio non rapatriés (un seul rapatriement)")
    for t in (plan, lab):
        if "\u2014" in t:
            err.append("tiret cadratin présent")
    for e in err:
        print("ÉCART : " + e)
    print(f"plan_h --check : {'à jour' if not err else str(len(err)) + ' écart(s)'} ; code {1 if err else 0}")
    return 1 if err else 0


def durees():
    for v in ("courte", "complete"):
        seq = sequence(v)
        par = {}
        for x in seq:
            k = x[0]
            n, dv = par.get(k, (0, 0))
            par[k] = (n + x[5], dv + x[6])
        nom = sum(x[5] for x in seq)
        dfv = sum(x[6] for x in seq)
        nA = len(CONFIGS_A) * REPETITIONS[v]
        vol = volumes(v)
        tv = sum(g for _, g in vol)
        print(f"VARIANTE {v.upper()} : présence du propriétaire {fr(nom / 60)} min nominale, {fr(dfv / 60)} min défavorable (CALCUL)")
        for k, lib in (("-", "accueil et clôture"), ("A", "volet A"), ("B", "volet B")):
            n, dv = par.get(k, (0, 0))
            print(f"   {lib} : {fr(n / 60)} / {fr(dv / 60)} min")
        print(f"   volet A : {nA} essais ({len(CONFIGS_A)} configurations × {REPETITIONS[v]} répétitions) ; pire borné "
              f"{fr(nA * PIRE_ESSAI_A / 60)} min (attentes thermique et de visée à leur maximum, délai du script)")
        print(f"   volet B : {len(vol)} prises de 58 s, {fr(tv, 2)} Gio ; place exigée {fr(tv + 2, 2)} Gio (réserve 2 Gio) ; "
              f"rapatriement {fr(tv * 1024 / DEBITS_RAPATRIEMENT[1] / 60)} à {fr(tv * 1024 / DEBITS_RAPATRIEMENT[0] / 60)} min "
              "(sans le propriétaire)")
    print("Hypothèses (DUREES) :")
    for k, (n, dv, src) in DUREES.items():
        print(f"   {k} : {n} / {dv} s : {src}")
    print(f"   mesure du volet A : médianes prédites {MESURE_A} s (nominale), {SECONDES_A} s (défavorable)")
    return 0


def main():
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(encoding="utf-8", newline="\n")
    a = sys.argv[1:]
    if a == ["--write"]:
        plan, lab = render()
        os.makedirs(DOSSIER, exist_ok=True)
        ecrire(PLAN, plan)
        ecrire(PLAN_LAB, lab)
        print(f"plan_h --write : {os.path.relpath(PLAN, DEPOT)} et {os.path.relpath(PLAN_LAB, DEPOT)} écrits ; code 0")
        return check()
    if a == ["--check"]:
        return check()
    if a == ["--durees"]:
        return durees()
    print(__doc__)
    return 2


if __name__ == "__main__":
    sys.exit(main())
