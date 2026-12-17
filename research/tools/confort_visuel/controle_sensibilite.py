#!/usr/bin/env python3
"""Contrôle de sensibilité des essais (REC-CONF-02) : chaque constante de seuil de l'outil est
changée à son tour, et les essais automatiques doivent échouer au moins une fois.

    python -E -P -B -X utf8 research/tools/confort_visuel/controle_sensibilite.py \
        > research/reports/data/confort_visuel/sensibilite.txt

Un essai qui passe encore avec un seuil faux ne contrôle pas ce seuil. Les essais attendus en
échec pour chaque mutation sont écrits ci-dessous AVANT l'exécution (au moins un par mutation) ;
le journal donne la liste complète des échecs observés. Code de sortie 0 si chaque mutation fait
échouer au moins un essai, et si la suite passe sans mutation.
"""

from __future__ import annotations

import io
import os
import sys
import unittest

ICI = os.path.dirname(os.path.abspath(__file__))
if ICI not in sys.path:
    sys.path.insert(0, ICI)

import caracteriser as C  # noqa: E402

#: (constante, valeur fausse, essai dont l'échec est attendu)
MUTATIONS = [
    ("PART_CHAMP", 0.50, "test_surface_juste_au_dessus_du_seuil"),
    ("TRANSITIONS_REFUSEES", 8, "test_alternance_3_33hz_depasse"),
    ("SEUIL_SOMBRE", 0.90, "test_faible_amplitude_et_sombre_trop_clair"),
    ("SEUIL_FLASH", 0.25, "test_rouge_sature_et_noir"),
    ("ECART_UV_ROUGE", 0.30, "test_rouge_sature_et_gris_de_meme_luminance"),
    ("FENETRE_LOCALE_DEMI", 0.0, "test_damier_fin_exception"),
]


def executer() -> tuple[int, list[str]]:
    suite = unittest.defaultTestLoader.discover(ICI, pattern="test_*.py")
    flux = io.StringIO()
    res = unittest.TextTestRunner(stream=flux, verbosity=0).run(suite)
    echecs = sorted({t.id().rsplit(".", 1)[-1] for t, _ in res.failures + res.errors})
    return res.testsRun, echecs


def main() -> int:
    ok = True
    n, echecs = executer()
    print(f"sans mutation : {n} essais, échecs : {echecs if echecs else 'aucun'}")
    ok &= not echecs
    for nom, valeur, attendu in MUTATIONS:
        origine = getattr(C, nom)
        setattr(C, nom, valeur)
        try:
            n, echecs = executer()
        finally:
            setattr(C, nom, origine)
        trouve = attendu in echecs
        print(f"{nom} : {origine} -> {valeur} : {len(echecs)} échec(s) sur {n} ; essai attendu "
              f"en échec ({attendu}) : {'oui' if trouve else 'NON'}")
        for e in echecs:
            print(f"  {e}")
        ok &= bool(echecs) and trouve
    print(f"bilan : {'chaque mutation est détectée' if ok else 'ÉCHEC DU CONTRÔLE'}")
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
