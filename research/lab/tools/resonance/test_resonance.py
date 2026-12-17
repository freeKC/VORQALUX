#!/usr/bin/env python3
"""Tests de non-régression du lot « résonance » (bibliothèque standard, unittest).

Usage : python -I -m unittest discover -s research/lab/tools/resonance -p "test_*.py" -v
"""
import os
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import timing_model as tm  # noqa: E402
from sched_model import Geometry, Policy, spec_p0_stream  # noqa: E402
from sched_resonance import p0_cycle_shift_mod  # noqa: E402

MS = 1e-3


class TimingModel(unittest.TestCase):
    def test_weights_sum_to_one(self):
        for tau in (0.0, 2 * MS, 7 * MS):
            for s in (0.0, 0.013, 0.0449, 0.0499, 0.071):
                w = tm.state_weights(s, 20 * MS, 50 * MS, 0.0, tau)
                self.assertAlmostEqual(sum(w.values()), 1.0, places=9)

    def test_straddle_fraction(self):
        # Pose [40, 60] ms sur des états de 50 ms : moitié / moitié.
        w = tm.state_weights(0.040, 0.020, 0.050, 0.0, 0.0)
        self.assertAlmostEqual(w[0], 0.5)
        self.assertAlmostEqual(w[1], 0.5)

    def test_essai2_strict_fraction_is_20_percent(self):
        # 30 i/s, états de 50 ms, pose 20 ms, transition instantanée : un état sur deux n'a
        # qu'une image, propre si φ' ≤ 13,33 ms sur 16,67 → 20 % des phases défavorables.
        sw = tm.phase_sweep(0.05, 1 / 30, 0.020, 0.0, 0.0, steps=1500)
        self.assertAlmostEqual(sw["lost_phase_frac"], 0.2, delta=0.003)
        self.assertAlmostEqual(sw["phase_period_s"], 1 / 60, places=9)

    def test_tolerance_one_sixth_never_loses_state(self):
        sw = tm.phase_sweep(0.05, 1 / 30, 0.020, 0.0, 1 / 6 + 1e-6, steps=1500)
        self.assertEqual(sw["lost_phase_frac"], 0.0)

    def test_alpha_threshold_matches_sweep(self):
        # Relecture : le seuil n'est pas 1/6 mais (T_c + τ + E − T_s) / (2E) ≈ 0,083 à τ = 0.
        e = 0.01999
        for tau in (0.0, 1 * MS, 2 * MS):
            a = tm.alpha_threshold(0.05, 1 / 30, e, tau)
            self.assertAlmostEqual(a, (1 / 30 + tau + e - 0.05) / (2 * e), places=12)
            above = tm.phase_sweep(0.05, 1 / 30, e, tau, a + 2e-3, steps=3000)
            below = tm.phase_sweep(0.05, 1 / 30, e, tau, a - 2e-3, steps=3000)
            self.assertEqual(above["lost_phase_frac"], 0.0, tau)
            if tau == 0.0:
                # Exact à τ = 0 ; avec une rampe de réponse, la formule reste suffisante (la
                # rampe ne contamine qu'à moitié) mais le seuil vrai est plus bas.
                self.assertGreater(below["lost_phase_frac"], 0.0, tau)
        self.assertAlmostEqual(tm.alpha_threshold(0.05, 1 / 30, e, 0.0), 0.0831, delta=5e-4)
        self.assertEqual(tm.alpha_threshold(0.1, 1 / 30, 0.005, 0.0), 0.0)

    def test_frame_loss_is_quantized(self):
        # Pertes par capture d'une rangée : multiples de 1/3 (3 images par motif).
        for i in range(200):
            phi = (i + 0.5) / 200 / 30
            st = tm.capture_stats(phi, 0.05, 1 / 30, 0.020, 0.0, 0.3)
            x = 3 * (1 - st["frame_ok"])
            self.assertAlmostEqual(x, round(x), places=9)

    def test_guaranteed_condition_matches_sweep(self):
        # Marge positive ⇒ aucune phase ne perd d'état ; marge négative ⇒ au moins une.
        for hold in (2, 3, 4, 5, 6, 8):
            for fps in (30.0, 60.0):
                for e in (2 * MS, 5 * MS, 10 * MS, 20 * MS):
                    t_s, t_c = hold / 120, 1 / fps
                    margin = tm.guaranteed_condition(t_s, t_c, e, 1 * MS)
                    sw = tm.phase_sweep(t_s, t_c, e, 1 * MS, 0.0, steps=300)
                    if margin > 1e-4:
                        self.assertEqual(sw["lost_phase_frac"], 0.0, (hold, fps, e))
                    elif margin < -1e-4:
                        self.assertGreater(sw["lost_phase_frac"], 0.0, (hold, fps, e))


class SchedPort(unittest.TestCase):
    def test_p0_port_matches_literal_spec(self):
        for c, k, limit in [(3, 9, 0xFFFFFF), (5, 8, 60), (1, 4, 0xFFFFFF), (7, 13, 0xFFFFFF)]:
            g = Geometry(c, k, limit)
            for lane in range(4):
                pol = Policy(g, "p0")
                n = 3 * c * (k + g.r) * 8 + 100
                got = [pol.next(lane) for _ in range(n)]
                exp = spec_p0_stream(c, k, lane, n, limit)
                # l'énumération littérale ne suit pas le compteur de cycles : comparer sans lui
                strip = [x[:5] if x[0] == "D" else x for x in got]
                strip_e = [x[:5] if x[0] == "D" else x for x in exp]
                self.assertEqual(strip, strip_e, (c, k, limit, lane))

    def test_essai2_current_blocks(self):
        # m3_essai2_tx.json (MESURÉ) : slots 66 924 (B) et 133 848 (H, V, D) ; current_block
        # B 6, H 0, V 4, D 8 ; politique P0, C = 16, K = 1 025.
        g = Geometry(16, 1025)
        expected = {0: (66924, 6), 1: (133848, 0), 2: (133848, 4), 3: (133848, 8)}
        for lane, (slots, block) in expected.items():
            pol = Policy(g, "p0")
            for _ in range(slots):
                pol.next(lane)
            st = pol.lanes[lane]
            self.assertEqual(pol.block_of(lane, st.block_pos), block)
            self.assertEqual(st.cycle, 0)

    def test_interleaved_window_one_is_p0(self):
        g = Geometry(4, 10)
        for lane in range(4):
            a, b = Policy(g, "p0"), Policy(g, "interleaved", 1)
            for _ in range(4000):
                self.assertEqual(a.next(lane), b.next(lane))

    def test_joint_partition_per_round(self):
        # À chaque tour, les tranches des quatre voies couvrent tous les rangs d'un bloc.
        g = Geometry(2, 20)
        pol = Policy(g, "joint", 64)
        ranks = {lane: set() for lane in range(4)}
        for lane in range(4):
            per_cycle = g.c * pol.slice[lane] * 8
            n = per_cycle + per_cycle // 15 + 2
            for _ in range(n):
                p = pol.next(lane)
                if p[0] == "D" and p[5] == 0 and p[1] == 0:
                    ranks[lane].add(p[4])
        union = set().union(*ranks.values())
        self.assertEqual(union, set(range(g.visit)))

    def test_cycle_shift_formula(self):
        # Formule fermée de Δ comparée à l'énumération du portage (petite géométrie).
        g = Geometry(3, 9)
        d_cycle, dist = p0_cycle_shift_mod(3, 9)
        pol = Policy(g, "p0")
        first = {}
        seen = set()
        n = 4 * (d_cycle + d_cycle // 15) + 40
        for s in range(n):
            p = pol.next(1)
            if p[0] != "D" or p[2] >= g.k:
                continue
            key = p[1:4]
            if key in first:
                seen.add((s - first[key]) % 36)
            first[key] = s
        self.assertEqual(seen, set(dist))


if __name__ == "__main__":
    unittest.main()
