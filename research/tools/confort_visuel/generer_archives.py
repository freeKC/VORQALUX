#!/usr/bin/env python3
"""Exécute l'outil sur les séquences de synthèse et archive les sorties (REC-CONF-02).

    python -E -P -B -X utf8 research/tools/confort_visuel/generer_archives.py \
        --sortie research/reports/data/confort_visuel/sorties

Chaque cas est écrit en .npy dans un dossier temporaire (effacé à la fin), puis analysé par la
ligne de commande de `caracteriser.py` (fonction `main`, mêmes arguments). Les sorties (JSON et
texte par cas, `commandes.txt`, `resume.txt`) ne contiennent ni date ni chemin de la machine :
deux exécutions doivent donner des octets identiques.

Cas t.. : séquences d'essai (résultat attendu connu d'avance, voir test_caracteriser.py).
Cas s.. : SIMULATION « représentative par construction, pas un rendu du profil réel » : fenêtre
de 1280 × 720 pixels, cellules binaires pseudo-aléatoires de 2, 4 ou 8 px (s09 : types mêlés dans
le temps, cycle c2, c8, c8, c8, c8, forme d'un programme FF1-H) ; géométrie d'écran et
distance de vision HYPOTHÉTIQUES (pas de 0,17987 mm, celui d'un écran de 15,6 pouces en
1920 × 1080, CALCUL : 15,6 × 25,4 / √(1920² + 1080²) ; distances de 300 et 500 mm).
"""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import shutil
import sys
import tempfile

import numpy as np

ICI = os.path.dirname(os.path.abspath(__file__))
if ICI not in sys.path:
    sys.path.insert(0, ICI)

import caracteriser as C  # noqa: E402
import synthese as S  # noqa: E402

PAS_15_6 = round(15.6 * 25.4 / float(np.hypot(1920, 1080)), 5)  # 0,17987 mm


def cas():
    """(nom, nature, séquence, arguments de l'outil hors entrée et sorties)."""
    h, w = 384, 512
    css = ["--geometrie", "css"]
    g = S.GRIS_MEME_LUMINANCE_QUE_ROUGE
    yield ("t01_aplat", "TEST", lambda: S.aplat(h, w, 120), ["--hz", "60"] + css)
    yield ("t02_alternance_5hz_plein_ecran", "TEST",
           lambda: S.alternance(h, w, 120, 60, 5), ["--hz", "60"] + css)
    yield ("t03_alternance_3hz_plein_ecran", "TEST",
           lambda: S.alternance(h, w, 180, 60, 3), ["--hz", "60"] + css)
    yield ("t04_alternance_5hz_surface_150x120", "TEST",
           lambda: S.alternance(h, w, 120, 60, 5, rect=(100, 100, 250, 220)), ["--hz", "60"] + css)
    yield ("t05_rouge_sature_noir_5hz", "TEST",
           lambda: S.alternance(h, w, 120, 60, 5, a=(255, 0, 0), b=(0, 0, 0)), ["--hz", "60"] + css)
    yield ("t06_rouge_sature_gris_meme_luminance_5hz", "TEST",
           lambda: S.alternance(h, w, 120, 60, 5, a=(255, 0, 0), b=(g, g, g)), ["--hz", "60"] + css)
    yield ("t07_damier_32px_inverse_15hz", "TEST",
           lambda: S.damier_inverse(h, w, 120, 32, 4), ["--hz", "60"] + css)
    yield ("t08_damier_2px_inverse_15hz", "TEST",
           lambda: S.damier_inverse(h, w, 120, 2, 4), ["--hz", "60"] + css)
    yield ("t09_damier_4px_inverse_15hz", "TEST",
           lambda: S.damier_inverse(h, w, 120, 4, 4), ["--hz", "60"] + css)
    yield ("t10_mixte_damier_32px_et_2px_15hz", "TEST",
           lambda: S.mixte_spatial(h, 1024, 120, 512, 32, 2, 4), ["--hz", "60"] + css)
    yield ("t11_deux_blocs_decales_5hz", "TEST",
           lambda: S.deux_blocs(h, 1024, 120, 60, 5, 42), ["--hz", "60"] + css)
    yield ("t12_rouge_code20_noir_5hz", "TEST",
           lambda: S.alternance(h, w, 120, 60, 5, a=(20, 0, 0), b=(0, 0, 0)), ["--hz", "60"] + css)
    H, W = 720, 1280
    geo50 = ["--pas-mm", str(PAS_15_6), "--distance-mm", "500"]
    geo30 = ["--pas-mm", str(PAS_15_6), "--distance-mm", "300"]
    n = 45  # 3 s à 15 états par seconde
    yield ("s01_dense_c2_120hz_tenue8_500mm", "SIMULATION",
           lambda: S.binaire_dense(H, W, n, 2, graine=11), ["--hz", "120", "--tenue", "8"] + geo50)
    yield ("s02_dense_c4_120hz_tenue8_500mm", "SIMULATION",
           lambda: S.binaire_dense(H, W, n, 4, graine=12), ["--hz", "120", "--tenue", "8"] + geo50)
    yield ("s03_dense_c8_120hz_tenue8_500mm", "SIMULATION",
           lambda: S.binaire_dense(H, W, n, 8, graine=13), ["--hz", "120", "--tenue", "8"] + geo50)
    yield ("s04_dense_c4_120hz_tenue8_300mm", "SIMULATION",
           lambda: S.binaire_dense(H, W, n, 4, graine=12), ["--hz", "120", "--tenue", "8"] + geo30)
    yield ("s05_dense_c2_60hz_tenue4_500mm", "SIMULATION",
           lambda: S.binaire_dense(H, W, n, 2, graine=11), ["--hz", "60", "--tenue", "4"] + geo50)
    yield ("s06_dense_c2_50hz_20etats_500mm", "SIMULATION",
           lambda: S.binaire_dense(H, W, 60, 2, graine=14),
           ["--hz", "50", "--etats-par-seconde", "20"] + geo50)
    yield ("s07_dense_c2_120hz_tenue8_500mm_persistance8ms", "SIMULATION",
           lambda: S.binaire_dense(H, W, n, 2, graine=11),
           ["--hz", "120", "--tenue", "8", "--reponse-ms", "8"] + geo50)
    yield ("s08_dense_c8_60hz_tenue8_reference", "SIMULATION",
           lambda: S.binaire_dense(H, W, 23, 8, graine=13), ["--hz", "60", "--tenue", "8"])
    yield ("s09_programme_mele_c2_c8_60hz_tenue3_500mm", "SIMULATION",
           lambda: S.programme_mele(H, W, 60, (2, 8, 8, 8, 8), graine=15),
           ["--hz", "60", "--tenue", "3"] + geo50)


def main(argv=None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--sortie", required=True)
    ap.add_argument("--seulement", help="préfixe de nom de cas (facultatif)")
    a = ap.parse_args(argv)
    os.makedirs(a.sortie, exist_ok=True)
    travail = tempfile.mkdtemp(prefix="confort_visuel_archives_")
    commandes = []
    resume = ["cas\tnature\tgeneral_sans_exception\texception\tgeneral\trouge\taaa_2_3_2\t"
              "globale_seule\tsurface_max\ttransitions_champ_max_1s\tapres_exception_surface_max\t"
              "apres_exception_transitions_champ_max_1s\tpart_exemptee\tgrain_px\t0_1deg_px"]
    try:
        for nom, nature, fabrique, args in cas():
            if a.seulement and not nom.startswith(a.seulement):
                continue
            seq = fabrique()
            npy = os.path.join(travail, nom + ".npy")
            np.save(npy, seq)
            empreinte = hashlib.sha256(np.ascontiguousarray(seq).tobytes()).hexdigest()
            js = os.path.join(a.sortie, nom + ".json")
            tx = os.path.join(a.sortie, nom + ".txt")
            code = C.main([npy] + args + ["--json", js, "--texte", tx])
            if code != 0:
                print(f"{nom} : code {code}", file=sys.stderr)
                return code
            commandes.append(
                f"{nom} ({nature}) : python -E -P -B -X utf8 research/tools/confort_visuel/caracteriser.py "
                f"TRAVAIL/{nom}.npy {' '.join(args)} --json {nom}.json --texte {nom}.txt\n"
                f"  entrée : forme {list(seq.shape)}, uint8, SHA-256 des octets {empreinte}\n")
            with open(js, encoding="utf-8") as f:
                r = json.load(f)
            v = r["verdicts"]
            resume.append("\t".join(str(x) for x in [
                nom, nature, v["seuil_general_depasse_sans_exception"],
                v["exception_motif_fin_applicable"], v["seuil_general_depasse"],
                v["seuil_rouge_depasse"], v["plus_de_trois_flashs_par_seconde_quelque_part_2_3_2"],
                v["luminance_globale_seule_depasse"], r["flashs_generaux"]["part_max_simultanee"],
                r["flashs_generaux"]["transitions_de_champ_max_sur_1s"],
                r["flashs_generaux"]["apres_exception_motif_fin"]["part_max_simultanee"],
                r["flashs_generaux"]["apres_exception_motif_fin"]["transitions_de_champ_max_sur_1s"],
                r["exception_motif_fin"]["part_des_transitions_exemptees"],
                r["exception_motif_fin"]["grain_px"], r["geometrie"]["grain_0_1deg_px"]]))
            print(f"{nom} : fait")
    finally:
        shutil.rmtree(travail, ignore_errors=True)
    if not a.seulement:
        with open(os.path.join(a.sortie, "commandes.txt"), "w", encoding="utf-8", newline="\n") as f:
            f.write("TRAVAIL = dossier temporaire effacé après l'exécution "
                    "(séquences régénérées à l'identique par synthese.py, graines fixes)\n\n")
            f.writelines(commandes)
        with open(os.path.join(a.sortie, "resume.txt"), "w", encoding="utf-8", newline="\n") as f:
            f.write("\n".join(resume) + "\n")
    return 0


if __name__ == "__main__":
    sys.exit(main())
