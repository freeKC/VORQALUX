"""Copie annotée des sorties de la lecture manuelle (`lab/tools/seance1/multirecepteurs.py
--point … --nature … --resolutions …`) dans les pièces du rapport.

Motif (relecture) : l'outil applique la même étiquette `--nature` et la même source « direct » à
TOUS les points, alors que le point ÷1 est la capture réelle (MESURE) et que ÷1,5, ÷2, ÷3 sont
des rejeux dégradés. Les colonnes d'origine sont gardées telles quelles ; deux colonnes sont
ajoutées en fin de ligne : `nature_point` (MESURE à ÷1, REJEU NON VALIDÉ ailleurs) et
`sigma_ajoute_px` (flou ajouté au rejeu ; 0 à ÷1, jamais flouté). Le rapport Markdown reçoit une
note en tête.

Usage : python -I -X utf8 annoter_lecture.py <dossier de sortie de l'outil> <sigma> <suffixe>
  écrit lecture_rejeu<suffixe>.md, lecture_rejeu<suffixe>.csv, lecture_rejeu_codes<suffixe>.csv
"""

import csv
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))


def nature(res, sigma):
    if res == "÷1":
        return "MESURE (capture directe 3840×2160)", "0"
    return f"REJEU NON VALIDÉ (réduction de la capture ÷1, flou ajouté {sigma} px)", sigma


def annotate_csv(src, dst, sigma):
    rows = list(csv.DictReader(open(src, encoding="utf-8")))
    for r in rows:
        r["nature_point"], r["sigma_ajoute_px"] = nature(r["resolution"], sigma)
    with open(dst, "w", encoding="utf-8", newline="\n") as f:
        w = csv.DictWriter(f, fieldnames=list(rows[0].keys()), lineterminator="\n")
        w.writeheader()
        w.writerows(rows)


def main():
    src, sigma, suffix = sys.argv[1], sys.argv[2], sys.argv[3] if len(sys.argv) > 3 else ""
    annotate_csv(os.path.join(src, "multirecepteurs.csv"),
                 os.path.join(HERE, f"lecture_rejeu{suffix}.csv"), sigma)
    annotate_csv(os.path.join(src, "multirecepteurs_codes.csv"),
                 os.path.join(HERE, f"lecture_rejeu_codes{suffix}.csv"), sigma)
    md = open(os.path.join(src, "multirecepteurs.md"), encoding="utf-8").read().replace("\r\n", "\n")
    note = (
        "> **Note de lecture (ajoutée après relecture, `annoter_lecture.py`)** : l'outil étiquette "
        "tous les points « direct » et « REJEU NON VALIDÉ » (option `--nature`). En réalité, ÷1 "
        "est la capture réelle (MESURE, aucun flou ajouté) ; ÷1,5, ÷2 et ÷3 sont des réductions "
        f"de cette capture avec un flou AJOUTÉ de {sigma} px de sortie et un bruit de 1 code "
        "(REJEU NON VALIDÉ, MODULATIONS.md §5). Lecture manuelle, pas un verdict de séance.\n\n")
    with open(os.path.join(HERE, f"lecture_rejeu{suffix}.md"), "w", encoding="utf-8",
              newline="\n") as f:
        f.write(note + md)


if __name__ == "__main__":
    main()
