"""Essais automatiques de l'outil de caractérisation (REC-CONF-02), sur séquences de synthèse.

Les résultats attendus sont écrits ici AVANT l'exécution et se déduisent des définitions lues
(WCAG 2.2, glossaire ; techniques G19 et G176) ou de la construction des séquences. Lancer depuis
la racine du dépôt :

    python -E -P -B -X utf8 -m unittest discover -s research/tools/confort_visuel -p "test_*.py" -v

(-B : aucun dossier __pycache__ ; -E -P : ni variables PYTHON*, ni dossier courant dans le chemin
d'import ; voir research/reports/data/confort_visuel/README.md pour la raison de ne pas employer -I.)
"""

from __future__ import annotations

import json
import os
import shutil
import sys
import tempfile
import unittest

import numpy as np

ICI = os.path.dirname(os.path.abspath(__file__))
if ICI not in sys.path:
    sys.path.insert(0, ICI)

import caracteriser as C  # noqa: E402
import synthese as S  # noqa: E402

H, W = 384, 512  # géométrie « css » : champ de 10° = 341 × 256 px, 0,1° = 3,41 px (Note 1)
HZ = 60.0


def analyse(seq, **kw):
    kw.setdefault("geo_mode", "css")
    return C.analyser(seq, kw.pop("hz", HZ), **kw)


class LuminanceRelative(unittest.TestCase):
    def test_valeurs_connues(self):
        # Formule WCAG 2.2 : 255 -> 1 ; 0 -> 0 ; 128 -> 0,2158605 ; rouge pur -> 0,2126.
        lin = C.vers_lineaire(np.array([[0, 128, 255]], dtype=np.uint8))
        self.assertAlmostEqual(float(lin[0, 0]), 0.0, places=7)
        self.assertAlmostEqual(float(lin[0, 1]), 0.2158605, places=6)
        self.assertAlmostEqual(float(lin[0, 2]), 1.0, places=6)
        rouge = C.vers_lineaire(np.array([[[255, 0, 0]]], dtype=np.uint8))
        self.assertAlmostEqual(float(C.luminance_relative(rouge)[0, 0]), 0.2126, places=6)
        gris = C.vers_lineaire(np.array([[S.GRIS_MEME_LUMINANCE_QUE_ROUGE]], dtype=np.uint8))
        self.assertLess(abs(float(gris[0, 0]) - 0.2126), 0.001)


class Seuils(unittest.TestCase):
    def test_aplat_constant_aucun_flash(self):
        r = analyse(S.aplat(H, W, 120))
        v = r["verdicts"]
        self.assertFalse(v["seuil_general_depasse"])
        self.assertFalse(v["seuil_general_depasse_sans_exception"])
        self.assertFalse(v["plus_de_trois_flashs_par_seconde_quelque_part_2_3_2"])
        self.assertEqual(r["transitions"]["part_des_pixels_avec_transition"], 0.0)
        self.assertEqual(r["luminance_globale"]["crete_a_crete"], 0.0)
        self.assertEqual(r["cu12_a"]["changements_d_image"], 0)

    def test_alternance_plein_ecran_5hz_depasse(self):
        # 5 cycles par seconde = 10 transitions par seconde > 6 : dépassement.
        r = analyse(S.alternance(H, W, 120, HZ, 5))
        self.assertTrue(r["verdicts"]["seuil_general_depasse"])
        self.assertEqual(r["flashs_generaux"]["transitions_de_champ_max_sur_1s"], 10)
        self.assertEqual(r["flashs_generaux"]["part_max_simultanee"], 1.0)
        self.assertFalse(r["exception_motif_fin"]["applicable"])
        self.assertEqual(r["cadence"]["tenues_observees"], {"6": 20})

    def test_alternance_3hz_ne_depasse_pas(self):
        # Trois flashs par seconde exactement (six transitions) : admis (G19).
        r = analyse(S.alternance(H, W, 180, HZ, 3))
        self.assertFalse(r["verdicts"]["seuil_general_depasse"])
        self.assertFalse(r["verdicts"]["plus_de_trois_flashs_par_seconde_quelque_part_2_3_2"])
        self.assertEqual(r["flashs_generaux"]["transitions_de_champ_max_sur_1s"], 6)

    def test_alternance_3_33hz_depasse(self):
        # Demi-période de 9 rafraîchissements : sept transitions en 0,9 s = 3,5 flashs (G19).
        r = analyse(S.alternance(H, W, 180, HZ, 60.0 / 18.0))
        self.assertTrue(r["verdicts"]["seuil_general_depasse"])
        self.assertEqual(r["flashs_generaux"]["transitions_de_champ_max_sur_1s"], 7)

    def test_petite_surface_sous_le_seuil(self):
        # 150 × 120 = 18 000 px < 25 % de 341 × 256 (21 824 px, G176) : pas de dépassement,
        # mais 2.3.2 (AAA, toute surface) l'est.
        r = analyse(S.alternance(H, W, 120, HZ, 5, rect=(100, 100, 250, 220)))
        self.assertFalse(r["verdicts"]["seuil_general_depasse"])
        self.assertLess(r["flashs_generaux"]["part_max_simultanee"], 0.25)
        self.assertTrue(r["verdicts"]["plus_de_trois_flashs_par_seconde_quelque_part_2_3_2"])

    def test_surface_juste_au_dessus_du_seuil(self):
        # 160 × 140 = 22 400 px > 21 824 px : dépassement.
        r = analyse(S.alternance(H, W, 120, HZ, 5, rect=(100, 100, 260, 240)))
        self.assertTrue(r["verdicts"]["seuil_general_depasse"])
        self.assertGreater(r["flashs_generaux"]["part_max_simultanee"], 0.25)

    def test_faible_amplitude_et_sombre_trop_clair(self):
        # 128 / 140 : écart de luminance relative 0,046 < 0,10 : aucune transition.
        r = analyse(S.alternance(H, W, 120, HZ, 5, a=128, b=140))
        self.assertEqual(r["transitions"]["part_des_pixels_avec_transition"], 0.0)
        self.assertFalse(r["verdicts"]["seuil_general_depasse"])
        # 235 / 255 : écart 0,17 mais image sombre à 0,83 >= 0,80 : pas un flash.
        r = analyse(S.alternance(H, W, 120, HZ, 5, a=235, b=255))
        self.assertEqual(r["transitions"]["part_des_pixels_avec_transition"], 0.0)
        self.assertFalse(r["verdicts"]["seuil_general_depasse"])

    def test_rouge_sature_et_noir(self):
        r = analyse(S.alternance(H, W, 120, HZ, 5, a=(255, 0, 0), b=(0, 0, 0)))
        self.assertTrue(r["verdicts"]["seuil_rouge_depasse"])
        self.assertTrue(r["verdicts"]["seuil_general_depasse"])  # écart 0,2126 >= 0,10

    def test_rouge_sature_et_gris_de_meme_luminance(self):
        g = S.GRIS_MEME_LUMINANCE_QUE_ROUGE
        r = analyse(S.alternance(H, W, 120, HZ, 5, a=(255, 0, 0), b=(g, g, g)))
        self.assertTrue(r["verdicts"]["seuil_rouge_depasse"])
        self.assertFalse(r["verdicts"]["seuil_general_depasse_sans_exception"])
        self.assertLess(r["luminance_globale"]["crete_a_crete"], 0.001)

    def test_rouge_lent_ne_depasse_pas(self):
        r = analyse(S.alternance(H, W, 180, HZ, 2, a=(255, 0, 0), b=(0, 0, 0)))
        self.assertFalse(r["verdicts"]["seuil_rouge_depasse"])

    def test_damier_grossier_moyenne_constante_mais_depassement(self):
        # Luminance globale exactement constante ; chaque pixel s'inverse 15 fois par seconde ;
        # cases de 32 px > 0,1° : l'exception ne s'applique pas. C'est le point de l'arbitrage § 5.
        r = analyse(S.damier_inverse(H, W, 120, 32, 4))
        self.assertEqual(r["luminance_globale"]["crete_a_crete"], 0.0)
        self.assertFalse(r["verdicts"]["luminance_globale_seule_depasse"])
        self.assertEqual(r["luminance_locale"]["crete_a_crete_max"], 0.0)
        self.assertEqual(r["transitions"]["part_des_pixels_par_rafraichissement_max"], 1.0)
        self.assertEqual(r["exception_motif_fin"]["grain_px"], 32)
        self.assertEqual(r["exception_motif_fin"]["part_des_transitions_fines"], 0.0)
        self.assertFalse(r["verdicts"]["exception_motif_fin_applicable"])
        self.assertEqual(r["flashs_generaux"]["apres_exception_motif_fin"]
                         ["transitions_de_champ_max_sur_1s"], 15)
        self.assertTrue(r["verdicts"]["seuil_general_depasse"])

    def test_damier_fin_exception(self):
        # Cases de 2 px < 0,1° (3,41 px à l'échelle de la Note 1), équilibré à l'échelle de la
        # fenêtre locale d'environ 1° : toutes les transitions sont exemptées (interprétation D8).
        r = analyse(S.damier_inverse(H, W, 120, 2, 4))
        self.assertEqual(r["exception_motif_fin"]["grain_px"], 2)
        self.assertTrue(r["verdicts"]["seuil_general_depasse_sans_exception"])
        self.assertTrue(r["verdicts"]["exception_motif_fin_applicable"])
        self.assertFalse(r["verdicts"]["seuil_general_depasse"])
        self.assertTrue(r["verdicts"]["plus_de_trois_flashs_par_seconde_quelque_part_2_3_2"])
        self.assertEqual(r["exception_motif_fin"]["part_des_transitions_exemptees"], 1.0)
        self.assertEqual(r["flashs_generaux"]["apres_exception_motif_fin"]["part_max_simultanee"], 0.0)
        # Résidu D16 (non normatif) : blocs de floor(3,41) = 3 px sur des cases de 2 px ; un bloc
        # de 3 × 3 compte 4 ou 5 pixels blancs, et passe de 4/9 à 5/9 à l'inversion : 1/9.
        # (Attente réécrite après la première exécution en version 1.1.0, qui a donné 0,111111 ;
        # la valeur s'explique par ce calcul ; en version 1.0.0, le bloc mesurait 4 px et le
        # résidu était nul.)
        self.assertAlmostEqual(r["residu_0_1deg"]["variation_max_de_bloc"], 1.0 / 9.0, places=5)

    def test_damier_fin_en_geometrie_rapprochee(self):
        # Mêmes cases de 2 px, mais vues de si près que 0,1° < 2 px : plus d'exception.
        r = analyse(S.damier_inverse(H, W, 120, 2, 4), geo_mode="physique", pas_mm=0.25,
                    distance_mm=200.0)
        self.assertLess(r["geometrie"]["grain_0_1deg_px"], 2.0)
        self.assertFalse(r["verdicts"]["exception_motif_fin_applicable"])
        self.assertTrue(r["verdicts"]["seuil_general_depasse"])


class Correctifs(unittest.TestCase):
    """Essais ajoutés après la relecture adverse de la version 1.0.0 (faux négatifs constatés).
    Attentes écrites avant l'exécution de la version 1.1.0, déduites des définitions D4, D5, D8."""

    def test_damier_4px_en_css_pas_d_exception(self):
        # Mode « css » à l'échelle de la Note 1 : 0,1° = 3,41 px ; des cases de 4 px ne sont pas
        # fines (4 >= 3,41) : dépassement. (En 1.0.0, 0,1° valait 4,69 px : exception accordée.)
        r = analyse(S.damier_inverse(H, W, 120, 4, 4))
        self.assertAlmostEqual(r["geometrie"]["grain_0_1deg_px"], 3.41, places=6)
        self.assertEqual(r["geometrie"]["champ_10deg_px"], [341, 256])
        self.assertFalse(r["verdicts"]["exception_motif_fin_applicable"])
        self.assertTrue(r["verdicts"]["seuil_general_depasse"])

    def test_zone_grossiere_a_cote_d_un_motif_fin(self):
        # Moitié gauche : damier de 32 px ; moitié droite : damier de 2 px ; inversion à 15 Hz.
        # Un champ placé dans la zone grossière ne contient que des cases de 32 px : dépassement,
        # quelle que soit la part des plages fines dans le reste de l'image.
        for coupe in (512, 400):
            seq = S.mixte_spatial(384, 1024, 120, coupe, 32, 2, 4)
            r = analyse(seq)
            self.assertTrue(r["verdicts"]["seuil_general_depasse"], coupe)
            apres = r["flashs_generaux"]["apres_exception_motif_fin"]
            self.assertEqual(apres["transitions_de_champ_max_sur_1s"], 15)
            # le dépassement vient de la zone grossière
            self.assertLess(apres["champ_le_plus_defavorable_xy"][0], coupe)

    def test_programme_mele_dans_le_temps(self):
        # Cycle d'états c2, c8, c8, c8, c8 à 20 états/s (tenue 3 à 60 Hz) : 12 transitions
        # c8 vers c8 par seconde, chacune sur environ la moitié de tout champ placé dans la zone
        # de données ; les cellules de 8 px ne sont pas fines (8 >= 3,41) : dépassement, même si
        # les transitions qui touchent un état c2 étaient toutes exemptées.
        seq = S.programme_mele(H, W, 40, (2, 8, 8, 8, 8), graine=21, marge=24)
        r = analyse(seq, tenue=3)
        self.assertTrue(r["verdicts"]["seuil_general_depasse"])
        self.assertGreaterEqual(r["flashs_generaux"]["apres_exception_motif_fin"]
                                ["transitions_de_champ_max_sur_1s"], 12)

    def test_position_de_champ_defavorable(self):
        # Deux blocs de 90 × 128 px, bords gauches distants de 251 px (bords extérieurs distants
        # de 341 px), à 5 Hz : un
        # champ de 341 × 256 aligné sur eux en contient 2 × 90 × 128 = 23 040 px, soit 0,2639
        # > 0,25. Décalés de 42 px, ils étaient manqués par le balayage au quart du champ (1.0.0).
        for dx in (0, 42):
            seq = S.deux_blocs(384, 1024, 120, 60, 5, dx)
            r = analyse(seq)
            self.assertAlmostEqual(r["flashs_generaux"]["part_max_simultanee"],
                                   23040 / 87296, places=5)
            self.assertTrue(r["verdicts"]["seuil_general_depasse"], dx)
        # Pas de 85 px : la part trouvée peut baisser, jamais de plus que la borne publiée.
        r = analyse(S.deux_blocs(384, 1024, 120, 60, 5, 42), pas_champ=85)
        fg = r["flashs_generaux"]
        self.assertGreater(fg["sous_estimation_max_de_la_part_due_au_pas"], 0.0)
        self.assertGreaterEqual(fg["part_max_simultanee"]
                                + fg["sous_estimation_max_de_la_part_due_au_pas"],
                                23040 / 87296 - 1e-6)

    def test_rouge_tres_sombre_faux_positif_documente(self):
        # Convention D7 (noir = chromaticité du blanc D65) : une alternance à 5 Hz entre le noir et
        # un rouge de code 20 (luminance relative 0,0015) compte comme flash rouge. Comportement
        # documenté, pas souhaité. Le critère de WCAG 2.0 ((R - G - B) × 320 > 20, R linéaire)
        # l'exclurait : il y faut un code rouge de 71 ou plus.
        r = analyse(S.alternance(H, W, 120, HZ, 5, a=(20, 0, 0), b=(0, 0, 0)))
        self.assertTrue(r["verdicts"]["seuil_rouge_depasse"])
        self.assertFalse(r["verdicts"]["seuil_general_depasse_sans_exception"])
        lin = C.vers_lineaire(np.array([20, 70, 71], dtype=np.uint8))
        self.assertLess(float(lin[0]) * 320, 20)
        self.assertLess(float(lin[1]) * 320, 20)
        self.assertGreater(float(lin[2]) * 320, 20)
        self.assertAlmostEqual(0.2126 * float(lin[0]), 0.0015, places=4)

    def test_frontiere_d3_six_etats_par_seconde(self):
        # Convention D3 (fenêtre semi-ouverte) : un motif grossier tenu 10 rafraîchissements à
        # 60 Hz (6 états/s) donne au plus 6 transitions de champ en moins d'une seconde (la
        # septième tombe à 1,000 s exactement) : pas de dépassement ; tenu 9 rafraîchissements
        # (6,67 états/s) : 7 transitions en 0,9 s, dépassement. Frontière sensible à la cadence
        # réelle de l'écran (MESURE NOT RUN).
        etats = S.binaire_dense(H, W, 14, cellule=8, graine=31, marge=24)
        r10 = analyse(etats, tenue=10)
        self.assertEqual(r10["flashs_generaux"]["transitions_de_champ_max_sur_1s"], 6)
        self.assertFalse(r10["verdicts"]["seuil_general_depasse"])
        r9 = analyse(etats, tenue=9)
        self.assertTrue(r9["verdicts"]["seuil_general_depasse"])


class BinaireDense(unittest.TestCase):
    """SIMULATION : représentative par construction, pas un rendu du profil réel."""

    def test_cellules_de_2px_tenue_4(self):
        etats = S.binaire_dense(H, W, 30, cellule=2, graine=7, marge=24)
        r = analyse(etats, tenue=4)
        self.assertEqual(r["cadence"]["tenues_observees"], {"4": 30})
        # Moyenne globale presque constante (loi des grands nombres), surface changée proche de
        # la moitié de la zone de données à chaque état.
        self.assertLess(r["luminance_globale"]["crete_a_crete"], 0.02)
        self.assertFalse(r["verdicts"]["luminance_globale_seule_depasse"])
        self.assertTrue(r["verdicts"]["seuil_general_depasse_sans_exception"])
        self.assertEqual(r["exception_motif_fin"]["grain_px"], 2)
        self.assertTrue(r["verdicts"]["exception_motif_fin_applicable"])
        zone = (H - 48) * (W - 48) / (H * W)
        self.assertAlmostEqual(r["cu12_a"]["part_de_surface_changee_moyenne"], zone / 2, delta=0.02)

    def test_cellules_de_8px(self):
        etats = S.binaire_dense(H, W, 30, cellule=8, graine=7, marge=24)
        r = analyse(etats, tenue=4)
        self.assertEqual(r["exception_motif_fin"]["grain_px"], 8)
        self.assertFalse(r["verdicts"]["exception_motif_fin_applicable"])
        self.assertTrue(r["verdicts"]["seuil_general_depasse"])


class Cadence(unittest.TestCase):
    def test_cadence_non_entiere(self):
        # 20 états par seconde sur un écran à 50 Hz : tenues alternées de 3 et 2 rafraîchissements.
        etats = S.binaire_dense(96, 128, 40, cellule=4, graine=3, marge=8)
        r = C.analyser(etats, 50.0, eps=20.0, geo_mode="css")
        self.assertEqual(set(r["cadence"]["tenues_observees"]), {"2", "3"})
        self.assertAlmostEqual(r["cu12_a"]["changements_par_seconde"], 19.5, delta=0.6)

    def test_tenue_constante(self):
        etats = S.binaire_dense(96, 128, 20, cellule=4, graine=3, marge=8)
        r = C.analyser(etats, 120.0, tenue=8, geo_mode="css")
        self.assertEqual(r["cadence"]["tenues_observees"], {"8": 20})
        self.assertEqual(r["cadence"]["rafraichissements_analyses"], 160)

    def test_presentation_repetee_egale_tenue(self):
        # Une image par rafraîchissement, états répétés (comme un export par présentation) :
        # mêmes résultats que les états avec --tenue.
        etats = S.binaire_dense(96, 128, 10, cellule=4, graine=9, marge=8)
        a = C.analyser(np.repeat(etats, 6, axis=0), HZ, geo_mode="css")
        b = C.analyser(etats, HZ, tenue=6, geo_mode="css")
        for cle in ("entree", "cadence"):
            a.pop(cle)
            b.pop(cle)
        self.assertEqual(a, b)

    def test_persistance_reduit_les_amplitudes(self):
        # Alternance à chaque rafraîchissement ; le modèle du premier ordre (SIMULATION) réduit
        # l'écart crête à crête sans le supprimer avec une constante de 20 ms à 60 Hz.
        seq = S.alternance(64, 64, 60, HZ, 30)
        sans = C.analyser(seq, HZ, geo_mode="css")
        avec = C.analyser(seq, HZ, geo_mode="css", reponse_ms=20.0)
        self.assertLess(avec["luminance_globale"]["crete_a_crete"],
                        sans["luminance_globale"]["crete_a_crete"])
        self.assertGreater(avec["luminance_globale"]["crete_a_crete"], 0.3)
        self.assertIn("SIMULATION", avec["nature"])
        # Les tenues et CU-12 (a) se lisent sur les images d'entrée, pas sur le modèle.
        etats = S.binaire_dense(96, 128, 12, cellule=4, graine=5, marge=8)
        sans = C.analyser(etats, 120.0, tenue=8, geo_mode="css")
        avec = C.analyser(etats, 120.0, tenue=8, geo_mode="css", reponse_ms=8.0)
        self.assertEqual(avec["cadence"]["tenues_observees"], {"8": 12})
        self.assertEqual(avec["cu12_a"], sans["cu12_a"])


class Formats(unittest.TestCase):
    def setUp(self):
        self.dossier = tempfile.mkdtemp(prefix="confort_visuel_essai_")

    def tearDown(self):
        shutil.rmtree(self.dossier, ignore_errors=True)

    def test_png_npy_brut_identiques_et_sortie_stable(self):
        import cv2

        seq = S.damier_inverse(48, 64, 24, 8, 3)
        npy = os.path.join(self.dossier, "seq.npy")
        np.save(npy, seq)
        brut = os.path.join(self.dossier, "seq.raw")
        seq.tofile(brut)
        png = os.path.join(self.dossier, "png")
        os.mkdir(png)
        for i in range(seq.shape[0]):
            # numéros sans zéros de tête : l'ordre doit être numérique, pas alphabétique
            cv2.imwrite(os.path.join(png, f"frame_{i}.png"), seq[i])
        sorties = []
        for args in ([npy], [brut, "--dims", "64x48"], [png]):
            j = os.path.join(self.dossier, f"r{len(sorties)}.json")
            t = os.path.join(self.dossier, f"r{len(sorties)}.txt")
            self.assertEqual(C.main(args + ["--hz", "60", "--geometrie", "css", "--json", j,
                                            "--texte", t]), 0)
            with open(j, encoding="utf-8") as f:
                d = json.load(f)
            d.pop("entree")
            sorties.append(d)
        self.assertEqual(sorties[0], sorties[1])
        self.assertEqual(sorties[0], sorties[2])
        # deux exécutions : octets identiques
        a = os.path.join(self.dossier, "a.json")
        b = os.path.join(self.dossier, "b.json")
        for f in (a, b):
            C.main([npy, "--hz", "60", "--json", f, "--texte", f + ".txt"])
        with open(a, "rb") as fa, open(b, "rb") as fb:
            self.assertEqual(fa.read(), fb.read())

    def test_erreurs_d_usage(self):
        npy = os.path.join(self.dossier, "s.npy")
        np.save(npy, S.aplat(8, 8, 4))
        self.assertEqual(C.main([npy]), 2)  # --hz manquant
        self.assertEqual(C.main([npy, "--hz", "60", "--tenue", "2", "--etats-par-seconde", "10"]), 2)


if __name__ == "__main__":
    unittest.main()
