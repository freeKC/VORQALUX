#!/usr/bin/env python3
"""Tests du lot « étude fragments » (research/tools/study). Lancement, depuis la racine du dépôt :

    python -m unittest discover -s research/tools/study -p "test_*.py" -v

Ils vérifient les corrections de la relecture : décalage de la trace 2 déduit de l'événement
`complete`, décalage applicable au profil (étude de sensibilité), variante « petits blocs » du kit
(T = 32, blocs de 32 Kio), contre-factuel « pertes indépendantes » calculé sur le temps verrouillé,
et résumé de la queue en plage sur une grille (t0, décalage) au lieu d'une p95 sur les graines.
"""
import os
import sys
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

import fragments_sim as fs  # noqa: E402
import trace_losses as tl  # noqa: E402


class Trace2Offset(unittest.TestCase):
    def test_offset_from_complete_event(self):
        # 17:27:39 − 17:21:36 = 363 s ; événement complete à 261,606 s dans la trace 2.
        self.assertAlmostEqual(tl.complete_time_s(), 261.606, places=2)
        self.assertAlmostEqual(tl.trace2_offset_s(), 101.39, places=1)
        self.assertEqual(tl.TRACE2_OFFSET_S, 101.4)

    def test_shift_profile_moves_only_trace2(self):
        prof = {"trace2_offset_s": 101.4, "force_stop_s": 91.9,
                "per_second": [{"t": 10.0, "trace": 1}, {"t": 105.4, "trace": 2}]}
        out = fs.shift_profile(prof, 99.0)
        self.assertEqual(out["trace2_offset_s"], 99.0)
        self.assertAlmostEqual(out["per_second"][0]["t"], 10.0)
        self.assertAlmostEqual(out["per_second"][1]["t"], 103.0)
        # L'original n'est pas modifié.
        self.assertAlmostEqual(prof["per_second"][1]["t"], 105.4)
        self.assertEqual(fs.loop_from_for(out), 101)
        self.assertEqual(fs.loop_from_for(prof), 103)


class SmallBlocks(unittest.TestCase):
    def test_geometry(self):
        es = fs.OPTIONS["es"]
        self.assertEqual((es.T, es.P, es.need, es.chunk), (32, 1, 1, 32768))
        self.assertEqual(fs.n_blocks(16, es), 128)
        self.assertEqual(fs.n_blocks(16, fs.OPTIONS["e"]), 16)
        g = fs.Geom(fs.n_blocks(16, es), es)
        # F = 32 768 + 32·ceil(log2 128) = 32 992 ; K = 32 992 / 32 = 1 031.
        self.assertEqual((g.C, g.F, g.K, g.R), (128, 32992, 1031, 258))

    def test_run_without_loss_completes(self):
        r = fs.run_one({"opt": "es", "C": 16, "loss": "iid:0", "seed": 3, "t0": 0.0,
                        "horizon": 400.0, "max_horizon": 400.0})
        self.assertFalse(r["censored"])
        self.assertEqual((r["C"], r["blocks"], r["K"]), (16, 128, 1031))
        # Même débit de symboles que e : sans perte, le fichier finit à peu près au même instant.
        e = fs.run_one({"opt": "e", "C": 16, "loss": "iid:0", "seed": 3, "t0": 0.0,
                        "horizon": 400.0, "max_horizon": 400.0})
        self.assertLess(abs(r["complete"] - e["complete"]), 0.15 * e["complete"])


class Counterfactual(unittest.TestCase):
    def test_locked_time_counterfactual(self):
        cf = fs.independent_counterfactual(emitted_locked=108_200, received=99_927, frags=8)
        self.assertAlmostEqual(cf["packet_rate"], 99_927 / 108_200)
        self.assertAlmostEqual(cf["symbol_rate"], (99_927 / 108_200) ** 8)
        self.assertTrue(0.52 < cf["symbol_rate"] < 0.54)


class TailGrid(unittest.TestCase):
    def test_ranges_over_grid_not_seed_percentiles(self):
        runs = []
        # Deux points de grille ; dans chacun, les graines sont presque égales (fausse précision).
        for off, t0, base in ((99.0, 0.0, 60.0), (101.4, -4.0, 180.0)):
            for s, d in enumerate((0.0, 1.0, 2.0)):
                runs.append({"opt": "c", "offset": off, "t0": t0, "seed": s,
                             "complete": 400.0 + d, "t93": 400.0 + d - (base + d)})
        rows = fs.summarize_grid(runs)
        self.assertEqual(len(rows), 1)
        r = rows[0]
        self.assertEqual(r["opt"], "c")
        self.assertEqual(r["points"], 2)
        self.assertAlmostEqual(r["tail_min"], 61.0)
        self.assertAlmostEqual(r["tail_max"], 181.0)
        self.assertAlmostEqual(r["complete_min"], 401.0)
        self.assertAlmostEqual(r["complete_max"], 401.0)


if __name__ == "__main__":
    unittest.main()
