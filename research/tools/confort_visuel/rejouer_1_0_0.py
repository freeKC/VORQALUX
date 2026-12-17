#!/usr/bin/env python3
"""Rejoue la version 1.0.0 de l'outil (archivée, remplacée) sur les cas ajoutés après la relecture
adverse, pour conserver ses faux négatifs comme résultat négatif (REC-CONF-02).

    python -E -P -B -X utf8 research/tools/confort_visuel/rejouer_1_0_0.py \
        > research/reports/data/confort_visuel/outil_1_0_0/faux_negatifs.txt

La version 1.0.0 est lue dans research/reports/data/confort_visuel/outil_1_0_0/caracteriser_1_0_0.py ;
les séquences sont celles de generer_archives.py (mêmes graines, mêmes arguments).
"""

from __future__ import annotations

import importlib.util
import json
import os
import shutil
import sys
import tempfile

import numpy as np

ICI = os.path.dirname(os.path.abspath(__file__))
if ICI not in sys.path:
    sys.path.insert(0, ICI)

import generer_archives as G  # noqa: E402

RACINE = os.path.dirname(os.path.dirname(os.path.dirname(ICI)))
ANCIEN = os.path.join(RACINE, "research", "reports", "data", "confort_visuel", "outil_1_0_0",
                      "caracteriser_1_0_0.py")
CAS = ("t09", "t10", "t11", "t12", "s09")


def main() -> int:
    spec = importlib.util.spec_from_file_location("caracteriser_1_0_0", ANCIEN)
    ancien = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(ancien)
    print(f"outil {ancien.VERSION} (archivé, remplacé par la version 1.1.0)")
    travail = tempfile.mkdtemp(prefix="confort_visuel_1_0_0_")
    try:
        for nom, nature, fabrique, args in G.cas():
            if not nom.startswith(CAS):
                continue
            npy = os.path.join(travail, nom + ".npy")
            js = os.path.join(travail, nom + ".json")
            np.save(npy, fabrique())
            if ancien.main([npy] + args + ["--json", js, "--texte", js + ".txt"]) != 0:
                return 1
            with open(js, encoding="utf-8") as f:
                r = json.load(f)
            v = r["verdicts"]
            print(f"{nom} ({nature}) : seuil général dépassé {v['seuil_general_depasse']} ; "
                  f"exception applicable {v['exception_motif_fin_applicable']} ; seuil rouge "
                  f"{v['seuil_rouge_depasse']} ; grain {r['exception_motif_fin']['grain_px']} px "
                  f"pour 0,1° = {r['geometrie']['grain_0_1deg_px']} px ; surface simultanée max "
                  f"{r['flashs_generaux']['part_max_simultanee']}")
    finally:
        shutil.rmtree(travail, ignore_errors=True)
    return 0


if __name__ == "__main__":
    sys.exit(main())
