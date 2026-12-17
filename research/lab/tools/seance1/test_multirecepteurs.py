#!/usr/bin/env python3
"""Tests de non-régression de multirecepteurs.py (relectures adverses du 2026-12-03 ; amendements
3, 4 et 5 de MODULATIONS.md §6.1) et de la campagne dédiée de gen_campaigns.py.

Usage (depuis la racine du dépôt) :
    python -I -X utf8 research/lab/tools/seance1/test_multirecepteurs.py
La variable MULTIRECEPTEURS désigne un autre fichier à tester (par exemple la version d'avant
correction, pour vérifier que ces tests échouent sur elle). Données SYNTHÉTIQUES : aucun chiffre
de ces tests n'est une mesure ni une simulation.
"""
import csv
import importlib.util
import json
import math
import os
import re
import shutil
import sys
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
TARGET = os.environ.get("MULTIRECEPTEURS", os.path.join(HERE, "multirecepteurs.py"))
sys.dont_write_bytecode = True  # pas de __pycache__ dans le dépôt


def load(path, name):
    spec = importlib.util.spec_from_file_location(name, path)
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


MR = load(TARGET, "multirecepteurs_sous_test")
DUR = 0.4  # s ; débit à fraction 1 = blocs × 187 / 0,4 / 1024 Kio/s
COLS = ["label", "modulation", "duration_s", "information_bit_s", "utile_final_octet_s",
        "blocks_displayed", "blocks_unique_verified", "verified_fraction_ci95_lo",
        "verified_fraction_ci95_hi", "state_clusters", "n_eff", "verified_fraction_cluster_ci95_lo",
        "verified_fraction_cluster_ci95_hi", "m_eff", "verified_fraction_states_ci95_lo",
        "verified_fraction_states_ci95_hi"]
MODS = {"p1d2-c2-rs": "haar_p1", "mix248-prop-rs": "binary_mix", "mix248-equi-rs": "binary_mix",
        "mix248-prop-b-rs": "binary_mix", "bin-c8-rs": "binary", "bin-c4-rs": "binary"}


def wilson(p, n):
    z = 1.959963984540054
    d = 1 + z * z / n
    c = (p + z * z / (2 * n)) / d
    h = z * math.sqrt(p * (1 - p) / n + z * z / (4 * n * n)) / d
    return max(0.0, c - h), min(1.0, c + h)


def row(label, k, disp=1000, m=60, kish=None):
    """Ligne conditions.csv : k blocs uniques vérifiés sur disp, répartis sur m états de même
    taille ; intervalle conservateur par états (Wilson sur m) ; intervalle de Kish = `kish`, sinon
    celui des blocs (aucune dispersion observée, amendement 1)."""
    blo, bhi = wilson(k / disp, disp)
    slo, shi = wilson(k / disp, m)
    klo, khi = kish if kish else (blo, bhi)
    return {"label": label, "modulation": MODS[label], "duration_s": DUR,
            "information_bit_s": 1000.0, "utile_final_octet_s": k * 187 / DUR,
            "blocks_displayed": disp, "blocks_unique_verified": k,
            "verified_fraction_ci95_lo": blo, "verified_fraction_ci95_hi": bhi,
            "state_clusters": m, "n_eff": disp if not kish else m,
            "verified_fraction_cluster_ci95_lo": klo, "verified_fraction_cluster_ci95_hi": khi,
            "m_eff": m, "verified_fraction_states_ci95_lo": slo, "verified_fraction_states_ci95_hi": shi}


def write_analysis(d, rows, mode=None, run=None, report=None, check=None):
    os.makedirs(d, exist_ok=True)
    with open(os.path.join(d, "conditions.csv"), "w", encoding="utf-8", newline="") as fh:
        w = csv.DictWriter(fh, fieldnames=COLS)
        w.writeheader()
        for r in rows:
            w.writerow(r)
    if report:
        with open(os.path.join(d, "report.json"), "w", encoding="utf-8") as fh:
            json.dump(report, fh)
    step_dir = os.path.dirname(d)
    if mode or run:
        rj = dict(run or {})
        if mode:
            rj["mode"] = mode
        with open(os.path.join(step_dir, "run.json"), "w", encoding="utf-8") as fh:
            json.dump(rj, fh)
    if check:
        with open(os.path.join(step_dir, "check.json"), "w", encoding="utf-8") as fh:
            json.dump({"verdict": check}, fh)


def write_replay(step_dir, factor, rows):
    d = os.path.join(step_dir, "multires")
    os.makedirs(d, exist_ok=True)
    with open(os.path.join(d, "multires.csv"), "w", encoding="utf-8", newline="") as fh:
        w = csv.DictWriter(fh, fieldnames=["factor", "stage"] + COLS)
        w.writeheader()
        for r in rows:
            w.writerow(dict(r, factor=factor, stage="*"))


def verdicts(out):
    with open(os.path.join(out, "multirecepteurs.md"), encoding="utf-8") as fh:
        text = fh.read()
    rs = text.split("## Verdict à codes souples")[0]
    return text, re.findall(r"Verdict : \*\*(.*?)\*\*", rs)


# Scénario de base (synthétique) : P1 meilleure à ÷1, ÷1,5, ÷2 ; témoins meilleurs à ÷3.
BASE = {
    "÷1": {"p1d2-c2-rs": 800, "mix248-prop-rs": 300, "mix248-equi-rs": 300},
    "÷1,5": {"p1d2-c2-rs": 600, "mix248-prop-rs": 200, "mix248-equi-rs": 200},
    "÷2": {"p1d2-c2-rs": 500, "mix248-prop-rs": 150, "mix248-equi-rs": 150},
    "÷3": {"p1d2-c2-rs": 0, "mix248-prop-rs": 400, "mix248-equi-rs": 400},
}


class MultirecepteursTest(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.mkdtemp(prefix="vq-multirec-")

    def tearDown(self):
        shutil.rmtree(self.tmp, ignore_errors=True)

    def run_points(self, table, drop=(), extra=(), m=60, kish=None, disp=1000):
        args = []
        for r, vals in table.items():
            d = os.path.join(self.tmp, r.replace("÷", "r").replace(",", "_"), "analyse")
            rows = [row(lab, k, disp=disp, m=m, kish=(kish or {}).get((r, lab)))
                    for lab, k in vals.items() if (r, lab) not in drop]
            write_analysis(d, rows)
            args += ["--point", f"{r}={d}"]
        # Amendement 5 : R réduit DÉCLARÉ (lecture manuelle) aux résolutions du scénario.
        args += ["--resolutions", ",".join(table)]
        out = os.path.join(self.tmp, "out")
        shutil.rmtree(out, ignore_errors=True)
        self.assertEqual(MR.main(args + list(extra) + ["--out", out, "--nature", "TEST"]), 0)
        return verdicts(out)

    def test_base_scenario_is_a_compromise(self):
        _, v = self.run_points(BASE)
        self.assertEqual(v[0], "non tranché")

    def test_missing_point_suspends_the_pair(self):
        # Relecture 1 : P1 sans point à ÷3 (identification ratée) ne doit pas gagner par forfait.
        text, v = self.run_points(BASE, drop={("÷3", "p1d2-c2-rs")})
        self.assertNotIn("P1 sert mieux", v[0])
        self.assertTrue(v[0].startswith("incomplet"), v[0])
        self.assertIn("÷3", v[0])
        self.assertNotIn("intervalles qui se chevauchent en ÷3", text)

    def test_all_or_nothing_six_states_is_not_significant(self):
        # Amendement 3 : 6 états en tout ou rien (5/6 contre 1/6, même débit brut) : intervalles
        # par états qui se chevauchent → aucune signification, même si l'intervalle de Kish
        # (amendement 1) ou celui des blocs les séparerait.
        table = {"÷1": {"p1d2-c2-rs": 500, "mix248-prop-rs": 100, "mix248-equi-rs": 100}}
        text, v = self.run_points(table, m=6, disp=600)
        self.assertEqual(v[0], "non tranché")
        self.assertIn("P1 significativement meilleure en aucune", text)
        self.assertIn("NON CONSERVATEUR", text)

    def test_twenty_four_states_are_significant(self):
        # Mêmes fractions (20/24 contre 4/24) sur 24 états : intervalles par états disjoints.
        table = {"÷1": {"p1d2-c2-rs": 2000, "mix248-prop-rs": 400, "mix248-equi-rs": 400}}
        _, v = self.run_points(table, m=24, disp=2400)
        self.assertEqual(v[0], "P1 sert mieux plusieurs résolutions que le multiplexage")

    def test_structural_zero_is_not_significant_with_six_states(self):
        # Défaut de la relecture : 0/3240 sur 6 états (« 0,0 [0,0 ; 1,8] »), l'intervalle de Kish
        # retombait sur les blocs ; par états, la borne haute de P1 à 0 bloc est 0,39 × débit brut.
        table = {"÷1": {"p1d2-c2-rs": 800, "mix248-prop-rs": 300, "mix248-equi-rs": 300},
                 "÷3": {"p1d2-c2-rs": 0, "mix248-prop-rs": 500, "mix248-equi-rs": 500}}
        _, v6 = self.run_points(table, m=6)
        self.assertEqual(v6[0], "non tranché")
        text, v24 = self.run_points(table, m=24)
        # À 24 états : P1 meilleure à ÷1, témoins meilleurs à ÷3 (0,5 contre 0) : compromis établi.
        self.assertEqual(v24[0], "non tranché")
        self.assertIn("témoin significativement meilleur en ÷3", text)
        self.assertIn("P1 significativement meilleure en ÷1 ;", text)

    def test_power_hint_is_published(self):
        text, _ = self.run_points({"÷1": {"p1d2-c2-rs": 500, "mix248-prop-rs": 100,
                                          "mix248-equi-rs": 100}}, m=6, disp=600)
        m = re.search(r"÷1 : P1 devant, (\d+)", text)
        self.assertIsNotNone(m, text)
        self.assertGreater(int(m.group(1)), 6)
        self.assertLess(int(m.group(1)), 40)

    def test_repetitions_are_cumulated_state_by_state(self):
        # Deux répétitions de 12 états chacune à la même résolution : 24 grappes → significatif ;
        # une seule : non significatif. Grappes lues dans report.json (cumul exact).
        def rep_dir(name):
            d = os.path.join(self.tmp, name, "analyse")
            k = {"p1d2-c2-rs": 900, "mix248-prop-rs": 300, "mix248-equi-rs": 300}
            rows = [row(lab, kk, disp=1200, m=12) for lab, kk in k.items()]
            per = {lab: [(s, 100 if s < kk // 100 else 0, 100) for s in range(12)] for lab, kk in k.items()}
            rep = {"conditions": [{"label": lab, "coded": {"payload_per_block": 187, "state_blocks": per[lab]}}
                                  for lab in k]}
            write_analysis(d, rows, report=rep)
            return d
        a, b = rep_dir("r1"), rep_dir("r2")
        out = os.path.join(self.tmp, "out")
        self.assertEqual(MR.main(["--point", f"÷1={a}", "--out", out, "--nature", "TEST",
                                  "--resolutions", "÷1"]), 0)
        _, v1 = verdicts(out)
        self.assertEqual(v1[0], "non tranché")
        self.assertEqual(MR.main(["--point", f"÷1={a}", "--point", f"÷1={b}", "--out", out,
                                  "--nature", "TEST", "--resolutions", "÷1"]), 0)
        text, v2 = verdicts(out)
        self.assertEqual(v2[0], "P1 sert mieux plusieurs résolutions que le multiplexage")
        self.assertIn("m_eff 24,0 ; 2 rép.", text)
        with open(os.path.join(out, "multirecepteurs.csv"), encoding="utf-8") as fh:
            r = [x for x in csv.DictReader(fh) if x["label"] == "p1d2-c2-rs"][0]
        self.assertEqual(r["repetitions"], "2")
        self.assertAlmostEqual(float(r["m_eff"]), 24.0)
        full = 2400 * 187 / (2 * DUR) / 1024
        lo, hi = wilson(1800 / 2400, 24)
        self.assertAlmostEqual(float(r["ic95_etats_bas_kio_s"]), lo * full, places=2)
        self.assertAlmostEqual(float(r["ic95_etats_haut_kio_s"]), hi * full, places=2)

    def test_session_repetitions_skip_failures_and_redos(self):
        s = os.path.join(self.tmp, "seance")
        k = {"p1d2-c2-rs": 900, "mix248-prop-rs": 300, "mix248-equi-rs": 300}
        for name, rep, t, chk in (("A-m1", 1, 10, "ALERTE"), ("A-m1-r2", 2, 20, "ÉCHEC"),
                                  ("A-m1-r2-bis", 2, 30, "OK")):
            write_analysis(os.path.join(s, name, "analyse"),
                           [row(lab, kk, disp=1200, m=12) for lab, kk in k.items()], mode="simulate",
                           run={"step": "A-m1", "repetition": rep, "captured_unix": t}, check=chk)
        # Les quatre autres tailles de R (amendement 5), une répétition chacune.
        for step in ("A-m5", "A-m3", "A-m6", "A-m7"):
            write_analysis(os.path.join(s, step, "analyse"),
                           [row(lab, kk, disp=1200, m=12) for lab, kk in k.items()], mode="simulate",
                           run={"step": step, "repetition": 1, "captured_unix": 40}, check="OK")
        # Étape de la campagne générale présente aussi : ignorée par défaut (famille « m »).
        write_analysis(os.path.join(s, "A-d1", "analyse"),
                       [row(lab, 0) for lab in k], mode="simulate", run={"step": "A-d1"})
        out = os.path.join(self.tmp, "out")
        self.assertEqual(MR.main([s, "--out", out]), 0)
        text, v = verdicts(out)
        self.assertIn("direct (A-m1, A-m1 r2)", text)
        self.assertIn("2 rép.", text)
        self.assertIn("A-m1-r2 (ÉCHEC)", text)
        self.assertEqual(v[0], "P1 sert mieux plusieurs résolutions que le multiplexage")

    def test_replays_are_published_but_excluded(self):
        # Relecture 2 : ÷1,5 de A-d1 et ÷1,5 de A-d3 (pour ÷3) ne sont pas validés sur utile_final.
        s = os.path.join(self.tmp, "seance")
        write_analysis(os.path.join(s, "A-d1", "analyse"),
                       [row(lab, k) for lab, k in BASE["÷1"].items()], mode="simulate",
                       run={"step": "A-d1"})
        write_analysis(os.path.join(s, "A-d3", "analyse"),
                       [row(lab, k) for lab, k in BASE["÷2"].items()], mode="simulate",
                       run={"step": "A-d3"})
        write_replay(os.path.join(s, "A-d3"), 1.5, [row(lab, k) for lab, k in BASE["÷3"].items()])
        write_replay(os.path.join(s, "A-d1"), 1.5, [row(lab, k) for lab, k in BASE["÷1,5"].items()])
        out = os.path.join(self.tmp, "out")
        self.assertEqual(MR.main([s, "--out", out]), 0)
        text, v = verdicts(out)
        # Relecture 3 (amendement 5) : sans point direct valide à ÷1,5, ÷3 et ÷4, la version
        # précédente rendait « P1 sert mieux » sur ÷1 et ÷2 seulement ; c'est « incomplet ».
        self.assertTrue(v[0].startswith("incomplet (pas de capture directe valide en ÷1,5, ÷3, ÷4"), v[0])
        self.assertNotIn("P1 sert mieux", v[0])
        head = text.splitlines()[2]
        self.assertRegex(head, r"÷1,5 \(2560×1440\) : rejeu[^;]*NON VALIDÉ")
        self.assertRegex(head, r"÷3 \(1280×720\) : rejeu[^;]*NON VALIDÉ")
        self.assertIn("(sur ÷1, ÷2 ; SANS ÷1,5, ÷3, ÷4", text)

    def test_inverse_order_drift_suspends_the_verdict(self):
        inv = os.path.join(self.tmp, "inv", "analyse")
        write_analysis(inv, [row("p1d2-c2-rs", 200), row("mix248-prop-rs", 300),
                             row("mix248-equi-rs", 300)])
        _, v = self.run_points(BASE, extra=["--inverse", f"÷1={inv}"])
        self.assertTrue(v[0].startswith("suspendu"), v[0])
        self.assertIn("p1d2-c2-rs", v[0])

    def test_inverse_steps_are_read_from_the_session(self):
        s = os.path.join(self.tmp, "seance")
        for step, r in (("A-d1", "÷1"), ("A-d3", "÷2")):
            write_analysis(os.path.join(s, step, "analyse"),
                           [row(lab, k) for lab, k in BASE[r].items()], mode="simulate", run={"step": step})
        write_analysis(os.path.join(s, "A-d4", "analyse"),
                       [row("p1d2-c2-rs", 100), row("mix248-prop-rs", 150),
                        row("mix248-equi-rs", 150)], mode="simulate", run={"step": "A-d4"})
        out = os.path.join(self.tmp, "out")
        self.assertEqual(MR.main([s, "--out", out]), 0)
        text, v = verdicts(out)
        self.assertTrue(v[0].startswith("suspendu"), v[0])
        self.assertIn("÷2", v[0])

    def test_nature_is_read_per_point(self):
        s = os.path.join(self.tmp, "seance")
        write_analysis(os.path.join(s, "A-d1", "analyse"),
                       [row(lab, k) for lab, k in BASE["÷1"].items()], mode="simulate", run={"step": "A-d1"})
        write_analysis(os.path.join(s, "A-d3", "analyse"),
                       [row(lab, k) for lab, k in BASE["÷2"].items()], mode="capture", run={"step": "A-d3"})
        out = os.path.join(self.tmp, "out")
        self.assertEqual(MR.main([s, "--out", out]), 0)
        text, _ = verdicts(out)
        first = text.splitlines()[0]
        self.assertTrue(first.endswith("- MIXTE"), first)
        self.assertIn("÷1 (3840×2160) : direct (A-d1), SIMULATION", text)
        self.assertIn("÷2 (1920×1080) : direct (A-d3), mesure physique", text)

    def test_matched_excursion_pair_is_reported(self):
        table = {r: dict(v, **{"mix248-prop-b-rs": v["mix248-prop-rs"] // 2}) for r, v in BASE.items()}
        _, v = self.run_points(table)
        self.assertEqual(len(v), 2, v)

    def test_analysis_without_states_interval_is_excluded(self):
        # Analyse antérieure à l'amendement 3 (pas de m_eff) : publiée, exclue du verdict.
        d = os.path.join(self.tmp, "old", "analyse")
        rows = [{k: v for k, v in row(lab, kk).items() if not k.startswith(("m_eff", "verified_fraction_states"))}
                for lab, kk in BASE["÷1"].items()]
        os.makedirs(d)
        with open(os.path.join(d, "conditions.csv"), "w", encoding="utf-8", newline="") as fh:
            w = csv.DictWriter(fh, fieldnames=[c for c in COLS if c in rows[0]])
            w.writeheader()
            for r in rows:
                w.writerow(r)
        out = os.path.join(self.tmp, "out")
        self.assertEqual(MR.main(["--point", f"÷1={d}", "--out", out, "--nature", "TEST"]), 0)
        text, v = verdicts(out)
        self.assertTrue(v[0].startswith("incomplet (aucune résolution"), v[0])
        self.assertIn("sans intervalle par états", text)

    # ----------------------------------------------------------------- amendement 5 (relecture 3)

    def session_all_sizes(self, name, k, skip=(), probe=None, **kw):
        """Séance synthétique : les cinq étapes directes A-m*, mêmes blocs `k` partout."""
        s = os.path.join(self.tmp, name)
        for step in ("A-m1", "A-m5", "A-m3", "A-m6", "A-m7"):
            if step in skip:
                continue
            write_analysis(os.path.join(s, step, "analyse"),
                           [row(lab, kk, **kw) for lab, kk in k.items()], mode="simulate",
                           run={"step": step})
        if probe is not None:
            with open(os.path.join(s, "probe.json"), "w", encoding="utf-8") as fh:
                json.dump({"cameras": [
                    {"id": "2", "facing": "back", "yuv_420_888_sizes": [{"width": 640, "height": 480}]},
                    {"id": "0", "facing": "back", "yuv_420_888_sizes": [
                        {"width": int(x.split("x")[0]), "height": int(x.split("x")[1])} for x in probe]},
                    {"id": "1", "facing": "front", "yuv_420_888_sizes": [{"width": 960, "height": 540}]}]}, fh)
        return s

    def test_skipped_size_makes_every_pair_incomplete(self):
        # Relecture 3, défaut 2 : ÷1,5, ÷3, ÷4 sautées → l'outil tranchait sur ÷1 et ÷2.
        k = {"p1d2-c2-rs": 900, "mix248-prop-rs": 300, "mix248-equi-rs": 300}
        s = self.session_all_sizes("seance", k, skip=("A-m5", "A-m6", "A-m7"), disp=1200, m=24)
        out = os.path.join(self.tmp, "out")
        self.assertEqual(MR.main([s, "--out", out]), 0)
        text, v = verdicts(out)
        self.assertEqual(v[0], "incomplet (pas de capture directe valide en ÷1,5, ÷3, ÷4 : amendement 5)")
        # Mêmes données aux cinq tailles : verdict rendu.
        s2 = self.session_all_sizes("seance2", k, disp=1200, m=24)
        self.assertEqual(MR.main([s2, "--out", out]), 0)
        _, v2 = verdicts(out)
        self.assertEqual(v2[0], "P1 sert mieux plusieurs résolutions que le multiplexage")
        # --resolutions refusé en mode séance (le verdict de séance exige R).
        self.assertEqual(MR.main([s, "--out", out, "--resolutions", "÷1,÷2"]), 2)

    def test_failed_size_makes_every_pair_incomplete(self):
        k = {"p1d2-c2-rs": 900, "mix248-prop-rs": 300, "mix248-equi-rs": 300}
        s = self.session_all_sizes("seance", k, disp=1200, m=24)
        with open(os.path.join(s, "A-m6", "check.json"), "w", encoding="utf-8") as fh:
            json.dump({"verdict": "ÉCHEC"}, fh)
        out = os.path.join(self.tmp, "out")
        self.assertEqual(MR.main([s, "--out", out]), 0)
        _, v = verdicts(out)
        self.assertEqual(v[0], "incomplet (pas de capture directe valide en ÷3 : amendement 5)")

    def test_probe_removes_an_unannounced_size_from_r(self):
        k = {"p1d2-c2-rs": 900, "mix248-prop-rs": 300, "mix248-equi-rs": 300}
        sizes = ["3840x2160", "2560x1440", "1920x1080", "1280x720"]
        s = self.session_all_sizes("seance", k, skip=("A-m7",), probe=sizes, disp=1200, m=24)
        out = os.path.join(self.tmp, "out")
        self.assertEqual(MR.main([s, "--out", out]), 0)
        text, v = verdicts(out)
        self.assertEqual(v[0], "P1 sert mieux plusieurs résolutions que le multiplexage")
        self.assertIn("hors de R : ÷4 (taille(s) non annoncée(s) par probe.json : 960×540)", text)
        # 960×540 annoncée (caméra 0) : A-m7 exigée → incomplet.
        s2 = self.session_all_sizes("seance2", k, skip=("A-m7",), probe=sizes + ["960x540"], disp=1200, m=24)
        self.assertEqual(MR.main([s2, "--out", out]), 0)
        _, v2 = verdicts(out)
        self.assertTrue(v2[0].startswith("incomplet (pas de capture directe valide en ÷4"), v2[0])

    def test_value_lead_without_significance_blocks_domination(self):
        # Relecture 3, défaut 4 : P1 significativement meilleure à ÷1, témoin devant EN VALEUR à
        # ÷4 sans écart significatif. Avant l'amendement 5 : « P1 sert mieux » ; après : non tranché.
        table = {"÷1": {"p1d2-c2-rs": 2000, "mix248-prop-rs": 400, "mix248-equi-rs": 400},
                 "÷4": {"p1d2-c2-rs": 0, "mix248-prop-rs": 30, "mix248-equi-rs": 0}}
        text, v = self.run_points(table, m=24, disp=2400)
        self.assertEqual(v[0], "non tranché")
        self.assertIn("Verdict : **non tranché** - contre `mix248-prop-rs` : P1 significativement devant en ÷1, "
                      "puissance insuffisante en ÷4", text)
        self.assertIn("domination de `mix248-prop-rs` par `p1d2-c2-rs` NON ÉTABLIE", text)
        prudent = [ln for ln in text.splitlines() if ln.startswith("**Frontière prudente**")][0]
        self.assertIn("`mix248-prop-rs`", prudent)

    def test_simple_binary_domination_is_named_as_such(self):
        # Un binaire simple qui domine P1 n'est pas « le multiplexage ».
        table = {"÷1": {"p1d2-c2-rs": 300, "mix248-prop-rs": 300, "mix248-equi-rs": 300, "bin-c4-rs": 900}}
        _, v = self.run_points(table, m=60)
        self.assertEqual(v[0], "dominée par un binaire simple (`bin-c4-rs`) : ni P1 ni le multiplexage")

    def test_saturation_alone_does_not_dominate(self):
        # Règle 6 : à ÷1 les deux émissions décodent ≥ 99 % de leurs blocs ; l'écart ne vient que du
        # débit brut (2 000 blocs contre 1 000) : pas de domination. Avant : « le multiplexage suffit ».
        d = os.path.join(self.tmp, "r1", "analyse")
        write_analysis(d, [row("p1d2-c2-rs", 995, disp=1000), row("mix248-prop-rs", 995, disp=1000),
                           row("mix248-equi-rs", 995, disp=1000), row("bin-c4-rs", 2000, disp=2000)])
        out = os.path.join(self.tmp, "out")
        self.assertEqual(MR.main(["--point", f"÷1={d}", "--resolutions", "÷1", "--out", out,
                                  "--nature", "TEST"]), 0)
        text, v = verdicts(out)
        self.assertEqual(v[0], "non tranché")
        self.assertNotIn("dominée par `bin-c4-rs`", text)

    def test_same_folder_twice_counts_once(self):
        # Relecture 3, défaut 8a : `--point ÷1=a --point ÷1=a` doublait m_eff.
        d = os.path.join(self.tmp, "r1", "analyse")
        write_analysis(d, [row(lab, kk, disp=1200, m=12) for lab, kk in
                           {"p1d2-c2-rs": 900, "mix248-prop-rs": 300, "mix248-equi-rs": 300}.items()])
        out = os.path.join(self.tmp, "out")
        self.assertEqual(MR.main(["--point", f"÷1={d}", "--point", f"÷1={d}", "--resolutions", "÷1",
                                  "--out", out, "--nature", "TEST"]), 0)
        text, v = verdicts(out)
        self.assertEqual(v[0], "non tranché")
        with open(os.path.join(out, "multirecepteurs.csv"), encoding="utf-8") as fh:
            r = [x for x in csv.DictReader(fh) if x["label"] == "p1d2-c2-rs"][0]
        self.assertEqual(r["repetitions"], "1")
        self.assertAlmostEqual(float(r["m_eff"]), 12.0)
        self.assertIn("fourni deux fois, compté une fois", text)

    def test_emission_missing_from_one_repetition_has_no_point(self):
        # Relecture 3, défaut 8c : l'émission absente d'une répétition était cumulée sur moins de
        # répétitions, sans avertissement.
        labs = {"p1d2-c2-rs": 900, "mix248-prop-rs": 300, "mix248-equi-rs": 300}
        a = os.path.join(self.tmp, "r1", "analyse")
        b = os.path.join(self.tmp, "r2", "analyse")
        write_analysis(a, [row(lab, kk, disp=1200, m=12) for lab, kk in labs.items()])
        write_analysis(b, [row(lab, kk, disp=1200, m=12) for lab, kk in labs.items() if lab != "mix248-prop-rs"])
        out = os.path.join(self.tmp, "out")
        self.assertEqual(MR.main(["--point", f"÷1={a}", "--point", f"÷1={b}", "--resolutions", "÷1",
                                  "--out", out, "--nature", "TEST"]), 0)
        text, v = verdicts(out)
        self.assertEqual(v[0], "incomplet (pas de point pour `mix248-prop-rs` en ÷1)")
        self.assertIn("ABSENT de la répétition 2 sur 2", text)

    def test_redo_of_a_valid_capture_adds_a_repetition(self):
        # Relecture 3, défaut 8b : `--suffix bis` sur une capture ALERTE la remplaçait (l'opérateur
        # pouvait refaire jusqu'à un résultat qui lui convienne). Désormais les deux comptent.
        s = os.path.join(self.tmp, "seance")
        k = {"p1d2-c2-rs": 900, "mix248-prop-rs": 300, "mix248-equi-rs": 300}
        for name, t, chk in (("A-m1", 10, "ALERTE"), ("A-m1-bis", 20, "OK")):
            write_analysis(os.path.join(s, name, "analyse"),
                           [row(lab, kk, disp=1200, m=12) for lab, kk in k.items()], mode="simulate",
                           run={"step": "A-m1", "repetition": 1, "captured_unix": t}, check=chk)
        out = os.path.join(self.tmp, "out")
        self.assertEqual(MR.main([s, "--out", out]), 0)
        text, _ = verdicts(out)
        self.assertIn("direct (A-m1 [A-m1], A-m1 [A-m1-bis])", text)
        self.assertIn("m_eff 24,0 ; 2 rép.", text)
        self.assertNotIn("refaite plus tard", text)

    def test_repetition_number_falls_back_on_the_folder_name(self):
        s = os.path.join(self.tmp, "seance")
        k = {"p1d2-c2-rs": 900, "mix248-prop-rs": 300, "mix248-equi-rs": 300}
        for name, t in (("A-m1", 10), ("A-m1-r2", 20)):
            write_analysis(os.path.join(s, name, "analyse"),
                           [row(lab, kk, disp=1200, m=12) for lab, kk in k.items()], mode="simulate",
                           run={"step": "A-m1", "captured_unix": t})
        out = os.path.join(self.tmp, "out")
        self.assertEqual(MR.main([s, "--out", out]), 0)
        text, _ = verdicts(out)
        self.assertIn("direct (A-m1, A-m1 r2)", text)


def write_codes(step_dir, rows, durations, calib=None):
    """codes_states.csv, analyse/conditions.csv et, si `calib` ({étiquette: calib_split}), gmi.csv."""
    d = os.path.join(step_dir, "codes")
    os.makedirs(os.path.join(d, "analyse"), exist_ok=True)
    if calib:
        with open(os.path.join(d, "gmi.csv"), "w", encoding="utf-8", newline="") as fh:
            w = csv.DictWriter(fh, fieldnames=["label", "class", "calib_split"])
            w.writeheader()
            for lab, split in calib.items():
                w.writerow({"label": lab, "class": "*", "calib_split": split})
    cols = ["label", "class", "interleave", "code", "family", "n_bits", "k_bits", "observed", "visit",
            "state_first", "state_last", "blocks", "blocks_decoded", "ok_decoded"]
    with open(os.path.join(d, "codes_states.csv"), "w", encoding="utf-8", newline="") as fh:
        w = csv.DictWriter(fh, fieldnames=cols)
        w.writeheader()
        for r in rows:
            w.writerow(r)
    with open(os.path.join(d, "analyse", "conditions.csv"), "w", encoding="utf-8", newline="") as fh:
        w = csv.DictWriter(fh, fieldnames=["label", "duration_s"])
        w.writeheader()
        for lab, t in durations.items():
            w.writerow({"label": lab, "duration_s": t})


def crow(label, cls, code, k, n, state, blocks, ok, il="aucun", observed=True):
    return {"label": label, "class": cls, "interleave": il, "code": code, "family": "ldpc",
            "n_bits": n, "k_bits": k, "observed": "1" if observed else "0",
            "visit": "0" if observed else "", "state_first": str(state) if observed else "",
            "state_last": str(state) if observed else "", "blocks": blocks, "blocks_decoded": blocks,
            "ok_decoded": ok}


class CodesSouplesTest(unittest.TestCase):
    """Amendement 4 : meilleur code PAR CLASSE choisi sur une moitié des états, évalué sur l'autre."""

    def setUp(self):
        self.tmp = tempfile.mkdtemp(prefix="vq-multirec-codes-")

    def tearDown(self):
        shutil.rmtree(self.tmp, ignore_errors=True)

    def test_cross_validation_has_no_selection_bias(self):
        # Code « A » (k = 1 000) décode les états PAIRS seulement ; code « B » (k = 500) tous.
        # Sur toute la condition, A paraît meilleur (6 × 10 × 1 000 > 12 × 10 × 500 ? égalité
        # évitée : 6 états pairs × 10 blocs × 1 000 = 60 000 contre 120 × 500 = 60 000 + 1 bloc).
        rows = []
        for s in range(12):
            rows.append(crow("bin-c4-rs", "*", "A", 1000, 2000, s, 10, 10 if s % 2 == 0 else 0))
            rows.append(crow("bin-c4-rs", "*", "B", 500, 2000, s, 10, 10))
        step = os.path.join(self.tmp, "A-m1")
        os.makedirs(os.path.join(step, "analyse"))
        write_codes(step, rows, {"bin-c4-rs": 0.8})
        pts = MR.soft_points([os.path.join(step, "analyse")])
        p = pts["bin-c4-rs"]
        # États pairs évalués avec le code choisi sur les impairs (B : A n'y décode rien) ;
        # états impairs évalués avec le code choisi sur les pairs (A) : 0.
        self.assertEqual(p["choice"][("*", 0)][0], ("aucun", "B"))
        self.assertEqual(p["choice"][("*", 1)][0], ("aucun", "A"))
        expect = 6 * 10 * 500 / 8 / 0.8 / 1024
        self.assertAlmostEqual(p["u"], expect, places=6)
        self.assertEqual(p["clusters"], 12)
        # Poids inégaux (états pairs évalués avec k = 500, impairs avec k = 1 000) :
        # m_eff = (6a + 6b)² / (6a² + 6b²) = 10,8 < 12.
        self.assertAlmostEqual(p["m_eff"], 10.8)
        self.assertLess(p["lo"], p["u"])
        self.assertGreater(p["hi"], p["u"])

    def test_classes_are_summed_and_star_is_ignored(self):
        rows = []
        for s in range(4):
            rows.append(crow("mix248-prop-rs", "8px", "A", 1000, 2000, s, 2, 2))
            rows.append(crow("mix248-prop-rs", "4px", "A", 1000, 2000, s, 4, 4))
            rows.append(crow("mix248-prop-rs", "*", "A", 1000, 2000, s, 7, 7))
        # Un état affiché jamais observé : grappe à 0 octet utile.
        rows.append(crow("mix248-prop-rs", "8px", "A", 1000, 2000, 0, 2, 0, observed=False))
        rows.append(crow("mix248-prop-rs", "4px", "A", 1000, 2000, 0, 4, 0, observed=False))
        rows.append(crow("mix248-prop-rs", "*", "A", 1000, 2000, 0, 7, 0, observed=False))
        step = os.path.join(self.tmp, "A-m3")
        os.makedirs(os.path.join(step, "analyse"))
        write_codes(step, rows, {"mix248-prop-rs": 0.4})
        p = MR.soft_points([os.path.join(step, "analyse")])["mix248-prop-rs"]
        self.assertEqual(p["classes"], ["8px", "4px"])
        self.assertAlmostEqual(p["u"], 4 * 6 * 1000 / 8 / 0.4 / 1024, places=6)
        self.assertEqual(p["clusters"], 5)
        self.assertAlmostEqual(p["frac"], 24 / 30)

    SOFT_LABS = {"p1d2-c2-rs": "haar_p1", "mix248-prop-rs": "binary_mix", "mix248-equi-rs": "binary_mix"}
    STEPS5 = ("A-m1", "A-m5", "A-m3", "A-m6", "A-m7")

    def soft_session(self, codes_on=STEPS5, extra=(), calib=None):
        """Cinq étapes directes (RS dur : P1 devant partout) ; codes sur `codes_on` : B de P1
        décode 10 blocs sur 10, E1 rien ; classe 8 px des témoins, 2 sur 2. `extra` : dossiers
        « <étape>-rN » de répétitions supplémentaires."""
        s = os.path.join(self.tmp, "seance")
        for step in self.STEPS5 + tuple(extra):
            base, rep_ = (step.rsplit("-r", 1)[0], int(step.rsplit("-r", 1)[1])) if "-r" in step else (step, 1)
            adir = os.path.join(s, step, "analyse")
            write_analysis(adir, [row(lab, 800 if lab.startswith("p1") else 300) for lab in self.SOFT_LABS],
                           mode="simulate", run={"step": base, "repetition": rep_, "captured_unix": rep_})
            if step not in codes_on:
                continue
            rows = []
            for st in range(30):
                rows.append(crow("p1d2-c2-rs", "B", "L", 1000, 2000, st, 10, 10))
                rows.append(crow("p1d2-c2-rs", "E1", "L", 1000, 2000, st, 10, 0))
                for w in ("mix248-prop-rs", "mix248-equi-rs"):
                    rows.append(crow(w, "8px", "L", 1000, 2000, st, 2, 2))
            write_codes(os.path.join(s, step), rows, {lab: 2.0 for lab in self.SOFT_LABS},
                        calib=(calib or {}).get(step))
        return s

    def soft_verdicts(self, s):
        out = os.path.join(self.tmp, "out")
        self.assertEqual(MR.main([s, "--out", out]), 0)
        with open(os.path.join(out, "multirecepteurs.md"), encoding="utf-8") as fh:
            text = fh.read()
        soft = text.split("## Verdict à codes souples")[1]
        return soft, re.findall(r"Verdict : \*\*(.*?)\*\*", soft), out

    def test_soft_verdict_is_written_next_to_the_rs_verdict(self):
        soft, v, out = self.soft_verdicts(self.soft_session())
        self.assertEqual(v[0], "P1 sert mieux plusieurs résolutions que le multiplexage")
        self.assertIn("B : L aucun | L aucun ; E1 : L aucun (défaut) | L aucun (défaut)", soft)
        with open(os.path.join(out, "multirecepteurs_codes.csv"), encoding="utf-8") as fh:
            r = list(csv.DictReader(fh))
        self.assertEqual(len(r), 15)

    def test_soft_verdict_needs_codes_at_every_resolution(self):
        # Relecture 3, défaut 1 : codes absents à ÷2 (A-m3) ; la version précédente tranchait sur
        # les résolutions restantes (« P1 sert mieux… » sur ÷1 seul dans l'essai de la relecture).
        soft, v, _ = self.soft_verdicts(self.soft_session(codes_on=("A-m1", "A-m5", "A-m6", "A-m7")))
        self.assertTrue(v[0].startswith("incomplet (pas de point pour `p1d2-c2-rs` en ÷2"), v[0])
        self.assertIn("÷2 : aucune évaluation de codes", soft)

    def test_soft_codes_outside_the_prefix_are_incomplete(self):
        # Codes sur la 2e répétition de ÷1 mais pas sur la 1re : hors préfixe → incomplet.
        s = self.soft_session(codes_on=("A-m1-r2", "A-m5", "A-m3", "A-m6", "A-m7"), extra=("A-m1-r2",))
        soft, v, _ = self.soft_verdicts(s)
        self.assertTrue(v[0].startswith("incomplet (pas de point pour `p1d2-c2-rs` en ÷1"), v[0])
        self.assertIn("HORS PRÉFIXE", soft)
        # Codes sur la 1re seulement : préfixe de longueur 1, verdict rendu et signalé.
        shutil.rmtree(s)
        s = self.soft_session(extra=("A-m1-r2",))
        soft, v, _ = self.soft_verdicts(s)
        self.assertEqual(v[0], "P1 sert mieux plusieurs résolutions que le multiplexage")
        self.assertIn("÷1 : codes sur les 1 premières répétitions sur 2", soft)

    def test_symbol_calibration_removes_the_emission(self):
        # Relecture 3, défaut 7 : LLR calibrés sur les symboles (une seule parité d'états observée).
        s = self.soft_session(calib={"A-m6": {"p1d2-c2-rs": "symboles", "mix248-prop-rs": "etats"}})
        soft, v, _ = self.soft_verdicts(s)
        self.assertTrue(v[0].startswith("incomplet (pas de point pour `p1d2-c2-rs` en ÷3"), v[0])
        self.assertIn("÷3 `p1d2-c2-rs` retirée : LLR calibrés sur les symboles", soft)


class CampagneDedieeTest(unittest.TestCase):
    """La campagne multi-récepteurs ne contient que les émissions des paires de §6.1, avec les
    paramètres EXACTS de modulations_ecran*.json ; seule la durée (nombre d'états) change."""

    @classmethod
    def setUpClass(cls):
        cls.gen = load(os.path.join(HERE, "gen_campaigns.py"), "gen_campaigns_sous_test")
        cls.files = cls.gen.build()

    def test_same_parameters_as_the_general_campaign(self):
        need = {"p1d2-c2-rs", "p1d3-c1-rs", "p1d3-c1-fins-rs", "mix248-prop-rs", "mix248-equi-rs",
                "mix248-prop-b-rs", "mix1248-prop-rs", "bin-c4-rs", "bin-c8-rs"}
        for scr in ("A", "B"):
            gen = json.loads(self.files[f"modulations_ecran{scr}.json"])
            ref = {c["label"]: c for c in gen["conditions"]}
            for inv in ("", "_inverse"):
                mr = json.loads(self.files[f"multirecepteurs_ecran{scr}{inv}.json"])
                labels = [c["label"] for c in mr["conditions"]]
                self.assertEqual(set(labels), need, labels)
                self.assertEqual(mr["display"], gen["display"])
                for c in mr["conditions"]:
                    a = {k: v for k, v in c.items() if k != "duration_s"}
                    b = {k: v for k, v in ref[c["label"]].items() if k != "duration_s"}
                    self.assertEqual(a, b, c["label"])
                    f, h = mr["display"]["refresh_hz"], c["hold"]
                    states = math.ceil(c["duration_s"] * f / h - 1e-9)
                    self.assertEqual(states, 19, c["label"])
                    self.assertGreater(states, 6)
            inv = json.loads(self.files[f"multirecepteurs_ecran{scr}_inverse.json"])
            self.assertEqual([c["label"] for c in inv["conditions"]],
                             [c["label"] for c in json.loads(
                                 self.files[f"multirecepteurs_ecran{scr}.json"])["conditions"]][::-1])

    def test_budget_and_plan_steps(self):
        lines = [ln.split("\t") for ln in self.files["plan.tsv"].splitlines() if not ln.startswith("#")]
        head, body = lines[0], [dict(zip(lines[0], x)) for x in lines[1:]]
        steps = {r["step"]: r for r in body}
        # A-m7 en priorité 1 depuis l'amendement 5 (sans ÷4, les paires sortent « incomplet ») ;
        # B-m7 ajoutée (relecture 3).
        want = {"A-m1": ("3840x2160", "1"), "A-m5": ("2560x1440", "1"), "A-m3": ("1920x1080", "1"),
                "A-m6": ("1280x720", "1"), "A-m7": ("960x540", "1"), "A-m2": ("3840x2160", "2"),
                "A-m4": ("1920x1080", "2"), "B-m7": ("960x540", "3")}
        for st, (size, prio) in want.items():
            self.assertEqual((steps[st]["size"], steps[st]["priority"]), (size, prio), st)
            self.assertLessEqual(float(steps[st]["tour_s"]), 13.0)
            self.assertGreaterEqual(int(steps[st]["repetitions"]), 1)
            self.assertGreaterEqual(int(steps[st]["repetitions_s1"]), 1)
            self.assertLessEqual(int(steps[st]["repetitions_s1"]), int(steps[st]["repetitions"]))
        self.assertLessEqual(float(steps["A-m1"]["gib"]), 3.0)
        self.assertIn("multirecepteurs_ecranA_inverse", steps["A-m2"]["campaign"])
        self.assertIn("repetitions", head)
        self.assertIn("repetitions_s1", head)

    def test_repetition_variants_show_other_data(self):
        # Relecture 3, défaut 10 (amendement 5) : chaque répétition N ≥ 2 a sa variante, mêmes
        # conditions, graine et nom distincts ; autant de variantes que de répétitions visées.
        lines = [ln.split("\t") for ln in self.files["plan.tsv"].splitlines() if not ln.startswith("#")]
        body = [dict(zip(lines[0], x)) for x in lines[1:]]
        for scr in ("A", "B"):
            for inv in ("", "_inverse"):
                name = f"multirecepteurs_ecran{scr}{inv}"
                base = json.loads(self.files[f"{name}.json"])
                nmax = max(int(r["repetitions"]) for r in body if r["campaign"] == f"seance1/{name}.json")
                seeds, names = {base["seed"]}, {base["name"]}
                for rep in range(2, nmax + 1):
                    v = json.loads(self.files[f"repetitions/{name}_r{rep:02d}.json"])
                    self.assertEqual(v["conditions"], base["conditions"])
                    self.assertEqual(v["display"], base["display"])
                    seeds.add(v["seed"])
                    names.add(v["name"])
                self.assertEqual(len(seeds), nmax)
                self.assertEqual(len(names), nmax)
                self.assertNotIn(f"repetitions/{name}_r{nmax + 1:02d}.json", self.files)

    def test_rafale_r3_1080p_60_ips(self):
        """R3 (promise le 2026-12-03) : binaire 4 et 3 px, tenues 4 et 3 à 120 Hz (30 et 40 états/s),
        filmé en 1920 × 1080 à 60 i/s ; la rafale couvre le tour à la cadence lente de la séance 1."""
        r3 = json.loads(self.files["profil_rapide_ecranA_60.json"])
        f = r3["display"]["refresh_hz"]
        got = {c["label"]: (c["modulation"], c["cell_px"], c["hold"], math.ceil(c["duration_s"] * f / c["hold"] - 1e-9))
               for c in r3["conditions"]}
        self.assertEqual(got, {"aplats-9": ("flat", 16, 8, 15), "bin-c4-h4": ("binary", 4, 4, 300),
                               "bin-c4-h3": ("binary", 4, 3, 300), "bin-c3-h4": ("binary", 3, 4, 150),
                               "bin-c3-h3": ("binary", 3, 3, 150)})
        self.assertEqual({round(f / c["hold"]) for c in r3["conditions"] if c["modulation"] == "binary"}, {30, 40})
        others = {json.loads(v)["seed"] for k, v in self.files.items()
                  if k.endswith(".json") and "/" not in k and k != "profil_rapide_ecranA_60.json"}
        self.assertNotIn(r3["seed"], others)  # données propres à R3 (graine distincte)
        lines = [ln.split("\t") for ln in self.files["plan.tsv"].splitlines() if not ln.startswith("#")]
        steps = {r[0]: dict(zip(lines[0], r)) for r in lines[1:]}
        for st, fdur, frames in (("A-r3", "-", "1802"), ("A-r3b", "16900000", "1778")):
            r = steps[st]
            self.assertEqual((r["campaign"], r["size"], r["fps"], r["frame_duration_ns"], r["exposure"], r["frames"]),
                             ("seance1/profil_rapide_ecranA_60.json", "1920x1080", "60", fdur, "4000", frames))
            tour_slow = float(r["tour_s"]) * f / self.gen.SLOW_HZ
            self.assertGreaterEqual(float(r["seconds"]), tour_slow + self.gen.JOINT_S)
            self.assertLess(float(r["gib"]), 8.0)


if __name__ == "__main__":
    unittest.main(argv=[sys.argv[0], "-v"])
