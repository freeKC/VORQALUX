#!/usr/bin/env python3
"""Plan de la SÉANCE H (préenregistrée) : volet A (apport d'un capteur SUPPLÉMENTAIRE au meilleur
monocaméra connu, réception TEMPS RÉEL sur le téléphone, étape MS4) et volet B (double distance, REC-G-20).

Usage : python -I -B -X utf8 lab/tools/seanceH/plan_h.py [--write | --check | --durees]

  --write   écrit docs/reports/data/h_seance/plan_H.tsv (déroulé : étapes, ordre, durées, phrases,
            émission, commande, variante) et plan_H_lab.tsv (prises du volet B au format des plans de
            lab-run.sh, 16 colonnes, comme plan_G.tsv)
  --check   vérifie que les deux fichiers sont à jour (code 1 sinon) et les volumes des prises
  --durees  durées CALCULÉES de chaque variante (nominale et défavorable), volumes et place exigée

Déroulé (révisé après relecture adverse, 2026-12-09) : accueil ; MISE EN ROUTE du volet A hors registre
(émission déclarée, un essai de capture seule de la combinaison de tailles, un essai de décodage par
configuration ; ne compte pas) ; GEL du registre le jour même (le propriétaire attend) ; volet A compté ;
volet B ; clôture. Durées : CALCUL à partir des hypothèses de DUREES, chacune étiquetée. Rien ici n'est une
mesure. Le « pire borné » (toutes les attentes à leur maximum) sert à dimensionner l'arrêt, pas à prévoir.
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
# Volet A : blocs équilibrés (ordre A B B A A B B A), 4 répétitions par configuration ; doivent concorder avec
# registre_H_projet.json → volet_A.blocs (contrôlé par geler_registre_H.py --controler).
BLOCS = {
    "principal": ["R", "M", "M", "R", "R", "M", "M", "R"],
    "secondaire": ["S", "P", "P", "S", "S", "P", "P", "S"],
}
BLOCS_PAR_VARIANTE = {"courte": ["principal"], "complete": ["principal", "secondaire"]}
MISE_EN_ROUTE = {"courte": ["R", "M"], "complete": ["R", "M", "S", "P"]}
# Médiane prédite de Q par configuration (s) : registre, P-A1 et P-A5 (HYPOTHÈSES) ; défavorable : durée entière.
MESURE_A = {"R": 21, "M": 21, "S": 32, "P": 21}
SECONDES_A = 40
M32 = True     # émission H-B32 dans la variante complète (décision M32 et simulation préalable)

# Hypothèses de durée, en secondes : (nominale, défavorable, étiquette et source).
DUREES = {
    "accueil": (180, 300, "HYPOTHÈSE : questions, avertissement, contrôles écran, téléphone et place"),
    "install_apk": (20, 40, "HYPOTHÈSE : adb install -r -g d'un APK de 22 Mo"),
    "capture_seule": (35, 60, "HYPOTHÈSE : essai de 20 s sans décodage de la combinaison de tailles, plus ouverture et rapatriement"),
    "gel": (300, 600, "HYPOTHÈSE : choix de la durée d'essai par la règle écrite, commit du projet, --figer, commit du registre, publication du SHA-256, finaliser"),
    "emission_demarrer": (45, 90, "G_seance_mode_emploi § 3 : 5 à 60 s, plus phrase et « go »"),
    "emission_arreter": (10, 20, "G_seance_mode_emploi § 3 : 1 à 20 s"),
    "transition_AB": (90, 150, "HYPOTHÈSE : application de capture du labo ouverte, lab-run.sh --status"),
    "cloture": (60, 120, "HYPOTHÈSE : arrêt de l'émission, « posez le téléphone, branché »"),
    # Volet A, par essai.
    "A_thermique": (5, 45, "HYPOTHÈSE : statut thermique ≤ 2 ; borné par --attente-max 90 (relecture M3 : 45 en défavorable)"),
    "A_pause": (20, 20, "paramètre pause_entre_s du registre"),
    "A_lancement": (5, 10, "MESURE antérieure : ouverture 1,4 s, configuration 0,2 s (dec-natif4k-12m) ; marge HYPOTHÈSE"),
    "A_visee": (6, 20, "HYPOTHÈSE : 2 s de bandeau stable exigées ; borné par visee_max_s 60"),
    "A_fin": (8, 15, "HYPOTHÈSE : finalisation, rapport, rapatriement des sorties texte, classement"),
    # Volet B, par prise (58 s, comme les prises GC-E5 et GC-E5p de la séance G).
    "B_phrase": (8, 8, "HYPOTHÈSE : phrase dite par le PC avant la prise"),
    "B_cadrer": (35, 70, "G_seance_mode_emploi § 3 : 20 à 35 s par cadrage ; défavorable : deux cadrages"),
    "B_cap": (88, 95, "G_seance_mode_emploi § 3 : s + 25 à 35 s, s = 58"),
}
# Pire borné d'un essai du volet A : attente thermique 90, pause 20, délai du script mc_rx_phone.sh (rapport
# attendu au plus secondes + visée max + 90 s) ; d'une prise du volet B : 4 cadrages, prise, une reprise.
PIRE_ESSAI_A = 90 + 20 + (SECONDES_A + 60 + 90)
PIRE_PRISE_B = 8 + 4 * 35 + 95 + (35 + 95)
DEBITS_RAPATRIEMENT = (9.0, 20.6)       # Mio/s, MESURE de C0 (plan_g.py --couts)

# Prises du volet B : (étape, taille, distance relative, module, répétition, variantes, priorité).
# HB-E5-app (« téléphone appuyé ») retirée le 2026-12-09 (décision 7).
PRISES_B = [
    ("HB-E5-1", "1280x720", 2, 20, 1, ("courte", "complete"), 1),
    ("HB-E5p-1", "640x360", 1, 20, 1, ("complete",), 2),
    ("HB-E5p-2", "640x360", 1, 20, 2, ("complete",), 2),
    ("HB-E5-2", "1280x720", 2, 20, 2, ("courte", "complete"), 1),
] + ([
    ("HB32-E5", "1280x720", 2, 32, 1, ("complete",), 2),
    ("HB32-E5p", "640x360", 1, 32, 1, ("complete",), 2),
] if M32 else [])
SECONDES_B = 58.0
LIBELLES = {"R": "principal 4 K seul", "M": "principal 4 K et grand-angle", "S": "principal 1080 seul",
            "P": "deux capteurs en 1080"}
PHRASE_EMISSION = ("Je vais lancer l'émission EN PLEIN ÉCRAN. Avertissement : motifs qui scintillent à 5 à 20 Hz ; "
                   "déconseillé aux personnes photosensibles ; ne fixez pas l'écran. Répondez « go » pour lancer.")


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
    dist_txt = "double distance, 0,465 à 0,485 éq. 4K" if dist == 2 else "de près, 0,93 à 0,97 éq. 4K"
    desc = f"séance H, volet B, M = {module}, {rec} : {taille_txt} à 30 i/s, {dist_txt} (répétition {rep})"
    return [etape, str(prio), CAMP_B, "A", taille, "30", "-", "S", "false", f"{SECONDES_B:.1f}", "-", str(n),
            f"{gio(taille, n):.2f}", "1", "1", desc]


def essai(cfg):
    d = DUREES
    nom = d["A_thermique"][0] + d["A_pause"][0] + d["A_lancement"][0] + d["A_visee"][0] + MESURE_A[cfg] + d["A_fin"][0]
    dfv = d["A_thermique"][1] + d["A_pause"][1] + d["A_lancement"][1] + d["A_visee"][1] + SECONDES_A + d["A_fin"][1]
    return nom, dfv


def sequence(variante):
    """Étapes : (volet, étape, quoi, émission, commande, nominale, défavorable, phrase). Commandes : préfixe
    « . $S/env_H.sh && » omis."""
    d = DUREES
    out = []

    def add(volet, etape, quoi, emission, commande, nom, defav, phrase="-"):
        out.append((volet, etape, quoi, emission, commande, nom, defav, phrase))

    add("-", "accueil", "questions, avertissement, contrôles, place libre", "aucune", "etat_seance_H ; place_H",
        d["accueil"][0], d["accueil"][1],
        "De combien de minutes disposez-vous ? Pendant chaque émission, l'écran sera entièrement couvert et le "
        "clavier pris : je vous parlerai par les haut-parleurs du PC ; n'appuyez sur aucune touche.")
    # Mise en route, hors registre (ne compte pas).
    add("MR", "MR-emission", "émission de MISE EN ROUTE H-A (12 Mio, M = 20), déclarée", "H-A-MR",
        "emission_H A, puis « go », puis emission_H A go", d["emission_demarrer"][0], d["emission_demarrer"][1],
        PHRASE_EMISSION)
    add("MR", "MR-capture", "installation, essai de capture seule de la combinaison 3840 × 2160 + 1920 × 1080",
        "H-A-MR", f"mise_en_route_A {variante} (une commande pour toute la mise en route)",
        d["install_apk"][0] + d["capture_seule"][0], d["install_apk"][1] + d["capture_seule"][1],
        "Mise en route : tenez le téléphone vers l'écran, rien ne compte encore.")
    for c in MISE_EN_ROUTE[variante]:
        n, dv = essai(c)
        add("MR", f"MR-{c}", f"essai de décodage de mise en route : {c} ({LIBELLES[c]}), ne compte pas", "H-A-MR",
            "(suite)", n, dv, f"Essai de mise en route : {LIBELLES[c]}. Visez l'écran.")
    add("MR", "MR-arret", "arrêt de l'émission de mise en route", "H-A-MR", "emission_arreter",
        d["emission_arreter"][0], d["emission_arreter"][1], "-")
    add("-", "gel", "GEL du registre (durée d'essai par la règle écrite, repli éventuel), commit, publication",
        "aucune", "geler_registre_H.py --figer ; commit ; finaliser", d["gel"][0], d["gel"][1],
        "Je fige le registre : quelques minutes de pause pour vous.")
    add("A", "A-emission", "émission continue H-A (12 Mio, M = 20), comptée", "H-A",
        "emission_H A, puis « go », puis emission_H A go", d["emission_demarrer"][0], d["emission_demarrer"][1],
        PHRASE_EMISSION)
    k = 0
    for bloc in BLOCS_PAR_VARIANTE[variante]:
        ordre = BLOCS[bloc]
        for i, c in enumerate(ordre, 1):
            k += 1
            n, dv = essai(c)
            if k == 1:
                n += d["install_apk"][0]
                dv += d["install_apk"][1]
            cmd = f"comparaison_A {bloc} (une commande pour les {len(ordre)} essais du bloc, en arrière-plan)" if i == 1 else "(suite)"
            if bloc == "secondaire" and i == 1:
                cmd += " ; seulement si 30 min au plus se sont écoulées depuis l'accueil"
            add("A", f"A-{bloc[:3]}-{i:02d}", f"bloc {bloc}, essai {i}/{len(ordre)} : {c} ({LIBELLES[c]})", "H-A",
                cmd, n, dv, f"Essai {i} sur {len(ordre)} : {LIBELLES[c]}. Replacez-vous, puis visez l'écran.")
    add("A", "A-arret", "contrôle et arrêt de l'émission H-A", "H-A", "emission_etat ; emission_arreter",
        d["emission_arreter"][0], d["emission_arreter"][1], "-")
    add("B", "B-transition", "application de capture du labo, statut du téléphone", "aucune", "bash \"$R\" --status",
        d["transition_AB"][0], d["transition_AB"][1], "Ouvrez l'application VORQALUX Lab Capture, téléphone toujours branché.")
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
                d["emission_demarrer"][0], d["emission_demarrer"][1], PHRASE_EMISSION)
            emis = em
        cm = "64" if dist == 2 else "32"
        quoi = f"prise {etape} : {taille}, {'double distance' if dist == 2 else 'de près'}, M = {module}, 58 s"
        if module == 32:
            quoi += " (omise si 45 min sont écoulées au début de l'émission H-B32)"
        add("B", etape, quoi, em, f"dire … ; cadrer_H {etape} ; cap_H {etape}",
            d["B_phrase"][0] + d["B_cadrer"][0] + d["B_cap"][0], d["B_phrase"][1] + d["B_cadrer"][1] + d["B_cap"][1],
            f"Prise {etape} : téléphone en paysage, à environ {cm} centimètres de l'écran, l'écran entier dans "
            "l'image, ses quatre coins visibles. Je cadre d'abord, tenez la position.")
    add("B", "B-arret", f"arrêt de l'émission {emis}", emis, "emission_arreter",
        d["emission_arreter"][0], d["emission_arreter"][1], "-")
    add("-", "cloture", "fin de présence du propriétaire", "aucune", "-", d["cloture"][0], d["cloture"][1],
        "Posez le téléphone, toujours branché. C'est fini pour vous ; je rapatrie les images.")
    return out


def volumes(variante):
    return [(p[0], gio(p[1], images(SECONDES_B))) for p in PRISES_B if variante in p[5]]


def totaux(variante):
    seq = sequence(variante)
    par = {}
    for x in seq:
        n, dv = par.get(x[0], (0, 0))
        par[x[0]] = (n + x[5], dv + x[6])
    return sum(x[5] for x in seq), sum(x[6] for x in seq), par


def render():
    lignes = [
        "# Plan de la séance H : généré par lab/tools/seanceH/plan_h.py --write, NE PAS ÉDITER À LA MAIN.",
        "# Déroulé des deux variantes (colonnes : variante, ordre, volet, étape, quoi, émission, commande, durée nominale s,",
        "# durée défavorable s, phrase à dire). Volet « MR » : mise en route hors registre, ne compte pas. Commandes : préfixe",
        "# « . $S/env_H.sh && » omis. Durées : CALCUL à partir des hypothèses de plan_h.py (DUREES), aucune mesure.",
    ]
    for v in ("courte", "complete"):
        nom, dfv, _ = totaux(v)
        vol = sum(g for _, g in volumes(v))
        lignes.append(f"# VARIANTE {v.upper()} : {len(sequence(v))} étapes ; présence du propriétaire CALCULÉE {fr(nom / 60)} min "
                      f"(nominale), {fr(dfv / 60)} min (défavorable, avant les omissions écrites) ; volet B : {fr(vol, 2)} Gio de "
                      f"bruts, place exigée {fr(vol + 2, 2)} Gio ; rapatriement après le départ du propriétaire "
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
    for v in ("courte", "complete"):
        if sum(g for _, g in volumes(v)) > 7.90:
            err.append(f"variante {v} : volet B au-delà du garde-fou de 7,90 Gio non rapatriés")
    for b in BLOCS.values():
        cfgs = sorted(set(b))
        if len(cfgs) != 2 or any(b.count(c) != 4 for c in cfgs) or b[:4] != b[4:] or b[:2] != list(reversed(b[2:4])):
            err.append(f"bloc {b} : ordre A B B A A B B A et 4 répétitions attendus")
    for t in (plan, lab):
        if "\u2014" in t:
            err.append("tiret cadratin présent")
    for e in err:
        print("ÉCART : " + e)
    print(f"plan_h --check : {'à jour' if not err else str(len(err)) + ' écart(s)'} ; code {1 if err else 0}")
    return 1 if err else 0


def durees():
    for v in ("courte", "complete"):
        nom, dfv, par = totaux(v)
        vol = volumes(v)
        tv = sum(g for _, g in vol)
        nA = sum(len(BLOCS[b]) for b in BLOCS_PAR_VARIANTE[v])
        print(f"VARIANTE {v.upper()} : présence du propriétaire {fr(nom / 60)} min nominale, {fr(dfv / 60)} min défavorable "
              "(CALCUL, avant les omissions écrites)")
        for k, lib in (("-", "accueil, gel, clôture"), ("MR", "mise en route"), ("A", "volet A compté"), ("B", "volet B")):
            n, dv = par.get(k, (0, 0))
            print(f"   {lib} : {fr(n / 60)} / {fr(dv / 60)} min")
        print(f"   volet A : {nA} essais comptés ({', '.join(BLOCS_PAR_VARIANTE[v])}) ; pire borné {fr(nA * PIRE_ESSAI_A / 60)} min")
        print(f"   volet B : {len(vol)} prises de 58 s, {fr(tv, 2)} Gio ; pire borné {fr(len(vol) * PIRE_PRISE_B / 60)} min ; "
              f"place exigée {fr(tv + 2, 2)} Gio ; rapatriement {fr(tv * 1024 / DEBITS_RAPATRIEMENT[1] / 60)} à "
              f"{fr(tv * 1024 / DEBITS_RAPATRIEMENT[0] / 60)} min (sans le propriétaire)")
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
