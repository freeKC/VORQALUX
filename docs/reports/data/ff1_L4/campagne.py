"""Campagne de SIMULATION du transport du profil rapide FF1 (lot L4 de l'ADR 0012).

Lance `vorqalux fast-logical` (sortie `--json`) en parallèle et écrit des CSV dans `--out`.
Aucun chiffre produit ici n'est une mesure physique : pertes TIRÉES (SIMULATION) ou motifs
réels de pertes REJOUÉS (motifs mesurés en REJEU coset, répétés cycliquement, décalage de
départ tiré). Durées murales : machine partagée (machine chargée).

Sous-commandes :
  epsilon  ε minimal donnant 30 réussites sur 30 en UN SEUL passage (`--max-tours 1`), par code,
           taille, condition de pertes et fenêtre (modèle de comptage, K + 2 symboles) ;
  valider  recoupement par le récepteur vq-rx au ε minimal relu dans `epsilon_balayage.csv`
           (`--validate-draws` tirages à 30 Mio, `--validate-draws-100` à 100 Mio, W = 64) ;
  debit    débit UTILE de fichier (émission sans borne de tours, vq-rx) sur motif réel ;
  queue    queue 95 % → fin et blocs ouverts pour ρ = 0, 5, 10 % (pertes non couvertes) ;
  criteres critères de l'ADR pour L4 (SHA-256 1 Mio / 100 Mio / 1 Gio, reprises, débit
           d'ingestion) ;
  d5       table de la règle D5 (3 σ) utilisée pour la comparaison.

Usage : PYTHONIOENCODING=utf-8 python -I -X utf8 campagne.py <cmd> --bin VORQALUX.EXE
        --motifs DIR --work DIR --out DIR [--jobs N]
"""

import argparse
import concurrent.futures as cf
import csv
import json
import math
import os
import shutil
import subprocess
import sys
import time

MIB = 1 << 20
SIZES = {"30Mio": 30 * MIB, "100Mio": 100 * MIB}
# Symboles par bloc des codes décidés (et 4, expérimental).
M = {0: 3, 1: 4, 2: 5, 3: 6, 4: 6}
GRID = [0.0, 0.005, 0.01, 0.015, 0.02, 0.025, 0.03, 0.035, 0.04, 0.05, 0.06, 0.07, 0.08,
        0.09, 0.10, 0.11, 0.12, 0.14, 0.16, 0.18, 0.20, 0.22, 0.25, 0.28, 0.30, 0.35, 0.40]
INDEP = [0.0, 0.0001, 0.01, 0.02, 0.03]
PATTERNS = ["soir_t8", "soir_t6", "r2_t8", "main2_t8"]
DRAWS = 30


def eps_d5(p, m, k=1026):
    """ε de l'ADR 0012 D5 (copie de `ff1_hauts_rendements/net_rates.py`) : 3 σ, K + 2."""
    if p >= 1:
        return float("inf")
    need = math.ceil((k + 2) / m)
    n = need
    while n * (1 - p) - 3 * math.sqrt(n * p * (1 - p)) < need:
        n += 1
        if n > 100 * need:
            return float("inf")
    return n * m / k - 1


def pattern_len(motifs, name, code):
    with open(os.path.join(motifs, f"{name}_c{code}.csv"), encoding="utf-8") as f:
        return sum(1 for _ in f) - 1


def pattern_rate(motifs, name, code):
    lost = tot = 0
    with open(os.path.join(motifs, f"{name}_c{code}.csv"), encoding="utf-8") as f:
        for r in csv.DictReader(f):
            lost += int(r["perdus"])
            tot += int(r["blocs"])
    return lost / tot


class Runner:
    def __init__(self, a):
        self.a = a
        self.n = 0

    def run(self, args, tag):
        work = os.path.join(self.a.work, f"w{tag}")
        cmd = [self.a.bin, "fast-logical", "--json", "--work", work] + [str(x) for x in args]
        t = time.time()
        p = subprocess.run(cmd, capture_output=True, text=True, encoding="utf-8")
        shutil.rmtree(work, ignore_errors=True)
        if p.returncode not in (0, 2, 3):
            raise RuntimeError(f"échec {cmd} : {p.returncode} {p.stderr[-500:]}")
        d = json.loads(p.stdout)
        d["_wall"] = time.time() - t
        return d

    def many(self, jobs):
        """jobs : liste de (clé, args) ; rend {clé: rapport}."""
        out = {}
        with cf.ThreadPoolExecutor(self.a.jobs) as ex:
            futs = {ex.submit(self.run, args, i): key for i, (key, args) in enumerate(jobs)}
            for f in cf.as_completed(futs):
                out[futs[f]] = f.result()
        return out


def cond_args(motifs, cond, code, draw):
    """Arguments de pertes du tirage `draw` (0..29) d'une condition."""
    if cond.startswith("p="):
        p = float(cond[2:])
        return ["--block-loss", p, "--seed", 1000 + draw]
    n = pattern_len(motifs, cond, code)
    return ["--loss-pattern", os.path.join(motifs, f"{cond}_c{code}.csv"),
            "--pattern-offset", draw * n // DRAWS, "--seed", 1000 + draw]


def conditions():
    return [f"p={p}" for p in INDEP] + PATTERNS


def cmd_epsilon(a):
    r = Runner(a)
    rows = []
    found = {}
    windows = {"30Mio": [64, 128], "100Mio": [64]}
    for size, nbytes in SIZES.items():
        for w in windows[size]:
            for code in a.codes:
                for cond in conditions():
                    key = (size, w, code, cond)
                    ok_streak = 0
                    for eps in GRID:
                        jobs = [((d,), ["--receiver", "count", "--size", nbytes, "--code", code,
                                        "--epsilon", eps, "--window", w, "--max-tours", 1]
                                 + cond_args(a.motifs, cond, code, d)) for d in range(DRAWS)]
                        res = r.many(jobs)
                        succ = sum(1 for v in res.values() if v["status"] == "PASS")
                        st = sorted(v["states_to_complete"] for v in res.values()
                                    if v["states_to_complete"] is not None)
                        loss = sum(v["observed_block_loss"] for v in res.values()) / DRAWS
                        rows.append([size, w, code, M[code], cond, eps, DRAWS, succ,
                                     f"{loss:.6f}", st[0] if st else "",
                                     st[len(st) // 2] if st else "", st[-1] if st else "",
                                     next(iter(res.values()))["quota_blocks_per_chunk_pass"]])
                        if succ == DRAWS:
                            ok_streak += 1
                            if key not in found:
                                found[key] = eps
                            if ok_streak >= 2:
                                break
                        else:
                            ok_streak = 0
                            found.pop(key, None)
                    print(size, w, code, cond, "ε_min", found.get(key), flush=True)
    with open(os.path.join(a.out, "epsilon_balayage.csv"), "w", encoding="utf-8", newline="\n") as f:
        wr = csv.writer(f, lineterminator="\n")
        wr.writerow(["taille", "fenetre", "code", "m", "condition", "epsilon", "tirages",
                     "reussites_un_passage", "pertes_observees", "etats_min", "etats_median",
                     "etats_max", "blocs_par_chunk_passage"])
        wr.writerows(rows)
    # Recoupement par vq-rx au ε minimal trouvé (30 tirages, un seul passage).
    summary = []
    for (size, w, code, cond), eps in sorted(found.items(), key=lambda x: str(x[0])):
        if w != 64 and not a.validate_w128:
            vr = None
        else:
            jobs = [((d,), ["--receiver", "vq-rx", "--size", SIZES[size], "--gen-seed", 7 + d,
                            "--code", code, "--epsilon", eps, "--window", w, "--max-tours", 1]
                     + cond_args(a.motifs, cond, code, d)) for d in range(a.validate_draws)]
            res = r.many(jobs)
            vr = (sum(1 for v in res.values() if v["status"] == "PASS"),
                  sum(1 for v in res.values() if v.get("sha_match") is True),
                  max(v["max_open_blocks"] for v in res.values()),
                  min(v["rx_symbols_per_s"] for v in res.values()))
        p = float(cond[2:]) if cond.startswith("p=") else pattern_rate(a.motifs, cond, code)
        d5 = eps_d5(p, M[code])
        summary.append([size, w, code, M[code], cond, f"{p:.6f}", eps, f"{d5:.4f}",
                        f"{eps - d5:+.4f}",
                        vr[0] if vr else "", vr[1] if vr else "", a.validate_draws if vr else "",
                        vr[2] if vr else "", f"{vr[3]:.0f}" if vr else ""])
        print("validation", size, w, code, cond, eps, vr, flush=True)
    # Points sans ε trouvé dans la grille.
    for size in SIZES:
        for w in windows[size]:
            for code in a.codes:
                for cond in conditions():
                    if (size, w, code, cond) not in found:
                        p = float(cond[2:]) if cond.startswith("p=") else pattern_rate(a.motifs, cond, code)
                        summary.append([size, w, code, M[code], cond, f"{p:.6f}", "> 0,40",
                                        f"{eps_d5(p, M[code]):.4f}", "", "", "", "", "", ""])
    with open(os.path.join(a.out, "epsilon_minimal.csv"), "w", encoding="utf-8", newline="\n") as f:
        wr = csv.writer(f, lineterminator="\n")
        wr.writerow(["taille", "fenetre", "code", "m", "condition", "pertes_p", "epsilon_min_30_sur_30",
                     "epsilon_d5_3sigma", "ecart", "vqrx_reussites", "vqrx_sha_identique",
                     "vqrx_tirages", "vqrx_blocs_ouverts_max", "vqrx_symboles_s_min"])
        wr.writerows(summary)


def found_from_sweep(path):
    """ε minimal (même règle que `epsilon`) relu dans `epsilon_balayage.csv`."""
    by = {}
    with open(path, encoding="utf-8") as f:
        for r in csv.DictReader(f):
            key = (r["taille"], int(r["fenetre"]), int(r["code"]), r["condition"])
            by.setdefault(key, []).append((float(r["epsilon"]), int(r["reussites_un_passage"]) == int(r["tirages"])))
    found = {}
    for key, rows in by.items():
        rows.sort()
        for i, (eps, ok) in enumerate(rows):
            if ok and (i + 1 < len(rows) and rows[i + 1][1]):
                found[key] = eps
                break
    return found, by


def cmd_valider(a):
    """Recoupement par vq-rx, au ε minimal du balayage, en UN passage (`--max-tours 1`)."""
    r = Runner(a)
    found, by = found_from_sweep(os.path.join(a.out, "epsilon_balayage.csv"))
    summary = []
    for key in sorted(by, key=lambda k: (k[0], k[1], k[2], conditions().index(k[3]))):
        size, w, code, cond = key
        eps = found.get(key)
        p = float(cond[2:]) if cond.startswith("p=") else pattern_rate(a.motifs, cond, code)
        d5 = eps_d5(p, M[code])
        draws = a.validate_draws if size == "30Mio" else a.validate_draws_100
        if size == "100Mio" and (code not in a.codes_100 or cond not in a.conds_100):
            draws = 0
        vr = None
        if eps is not None and w == 64 and draws > 0:
            jobs = [((d,), ["--receiver", "vq-rx", "--size", SIZES[size], "--gen-seed", 7 + d,
                            "--code", code, "--epsilon", eps, "--window", w, "--max-tours", 1]
                     + cond_args(a.motifs, cond, code, d)) for d in range(draws)]
            res = r.many(jobs)
            vr = (sum(1 for v in res.values() if v["status"] == "PASS"),
                  sum(1 for v in res.values() if v.get("sha_match") is True), draws,
                  max(v["max_open_blocks"] for v in res.values()),
                  min(v["rx_symbols_per_s"] for v in res.values()))
            print("validation", key, eps, vr, flush=True)
        summary.append([size, w, code, M[code], cond, f"{p:.6f}",
                        eps if eps is not None else "> 0,40", f"{d5:.4f}",
                        f"{eps - d5:+.4f}" if eps is not None else "",
                        vr[0] if vr else "", vr[1] if vr else "", vr[2] if vr else "",
                        vr[3] if vr else "", f"{vr[4]:.0f}" if vr else ""])
    with open(os.path.join(a.out, "epsilon_minimal.csv"), "w", encoding="utf-8", newline="\n") as f:
        wr = csv.writer(f, lineterminator="\n")
        wr.writerow(["taille", "fenetre", "code", "m", "condition", "pertes_p", "epsilon_min_30_sur_30",
                     "epsilon_d5_3sigma", "ecart", "vqrx_reussites", "vqrx_sha_identique",
                     "vqrx_tirages", "vqrx_blocs_ouverts_max", "vqrx_symboles_s_min"])
        wr.writerows(summary)


def cmd_debit(a):
    r = Runner(a)
    jobs = []
    rate_of = {"soir_t8": 14.946, "soir_t6": 19.958, "r2_t8": 14.83, "main2_t8": 14.946}
    for size, nbytes in SIZES.items():
        for w in ([64, 128] if size == "30Mio" else [64]):
            for code in a.codes:
                for cond in a.patterns:
                    for eps in sorted(set(a.eps_list)):
                        for d in range(a.draws):
                            key = (size, w, code, cond, eps, d)
                            jobs.append((key, ["--receiver", "vq-rx", "--size", nbytes,
                                               "--gen-seed", 11 + d, "--code", code,
                                               "--epsilon", eps, "--window", w,
                                               "--states-per-s", rate_of[cond]]
                                         + cond_args(a.motifs, cond, code, d)))
    res = r.many(jobs)
    with open(os.path.join(a.out, a.name), "w", encoding="utf-8", newline="\n") as f:
        wr = csv.writer(f, lineterminator="\n")
        wr.writerow(["taille", "fenetre", "code", "condition", "epsilon", "tirage", "statut",
                     "sha_identique", "etats_jusqu_au_decodage", "etats_95pct", "queue",
                     "etats_par_s", "duree_s", "debit_utile_kio_s", "net_kio_s_calcul",
                     "surcout_ck", "pertes_observees", "blocs_ouverts_max",
                     "memoire_rx_octets", "symboles_s_rx", "mur_s"])
        for key in sorted(res, key=lambda k: (k[0], k[1], k[2], k[3], k[4], k[5])):
            v = res[key]
            rl = v["rates"][0]
            wr.writerow(list(key[:5]) + [key[5], v["status"], v["sha_match"],
                        v["states_to_complete"], v["states_to_95pct"], v["tail_states"],
                        rl["states_per_s"], f"{rl['seconds']:.3f}", f"{rl['useful_kib_s']:.1f}",
                        f"{rl['net_kib_s']:.1f}", f"{v['overhead_vs_ck']:.5f}" if v["overhead_vs_ck"] is not None else "",
                        f"{v['observed_block_loss']:.6f}", v["max_open_blocks"],
                        v["rx_peak_memory_bytes"], f"{v['rx_symbols_per_s']:.0f}",
                        f"{v['_wall']:.2f}"])


def cmd_queue(a):
    r = Runner(a)
    jobs = []
    for code in a.codes:
        for cond in a.conds:
            for rho in [0.0, 0.05, 0.10]:
                for d in range(a.draws):
                    jobs.append(((code, cond, rho, d), ["--receiver", a.receiver, "--size",
                                 SIZES["100Mio"], "--gen-seed", 3 + d, "--code", code,
                                 "--epsilon", a.eps, "--rho", rho]
                                 + cond_args(a.motifs, cond, code, d)))
    res = r.many(jobs)
    with open(os.path.join(a.out, a.name), "w", encoding="utf-8", newline="\n") as f:
        wr = csv.writer(f, lineterminator="\n")
        wr.writerow(["recepteur", "code", "condition", "epsilon", "rho", "tirage", "statut",
                     "etats_jusqu_au_decodage", "etats_95pct", "queue", "blocs_ouverts_max",
                     "pertes_observees", "duree_s_14_946", "debit_utile_kio_s_14_946"])
        for key in sorted(res):
            v = res[key]
            rl = v["rates"][0]
            wr.writerow([a.receiver, key[0], key[1], a.eps, key[2], key[3], v["status"],
                         v["states_to_complete"], v["states_to_95pct"], v["tail_states"],
                         v["max_open_blocks"], f"{v['observed_block_loss']:.6f}",
                         f"{rl['seconds']:.3f}", f"{rl['useful_kib_s']:.1f}"])


def cmd_criteres(a):
    r = Runner(a)
    jobs = []
    for size in ["1Mio", "100Mio"]:
        for code in [0, 1, 2, 3]:
            for name, extra in [("sans_perte", []),
                                ("blocs_1pct", ["--block-loss", 0.01]),
                                ("blocs_3pct", ["--block-loss", 0.03]),
                                ("blocs_15pct", ["--block-loss", 0.15]),
                                ("etats_5pct", ["--state-loss", 0.05]),
                                ("arrivee_etat_777", ["--start-state", 777]),
                                ("doublons_hostiles", ["--duplicate", 0.2, "--hostile", 0.05]),
                                ("reprise_rx_15_60_95", ["--rx-restart-at", "15,60,95"]),
                                ("reprise_tx_15_60_95", ["--tx-restart-at", "15,60,95"])]:
                if size == "100Mio" and code != 3 and name not in ("sans_perte", "blocs_3pct"):
                    continue
                jobs.append(((size, code, name), ["--receiver", "vq-rx", "--size", size,
                             "--code", code, "--seed", 5] + extra))
    res = r.many(jobs)
    rows = [[k[0], k[1], k[2], v["status"], v["sha_match"], v["states_to_complete"],
             v["tail_states"], v["max_open_blocks"], v["rx_peak_memory_bytes"],
             v["rx_peak_temp_disk_bytes"], f"{v['rx_symbols_per_s']:.0f}",
             f"{v['tx_symbols_per_s']:.0f}", v["rx_restarts"], v["tx_restarts"],
             v["ingest"]["symbols_duplicate"], v["hostile_sent"], f"{v['_wall']:.2f}"]
            for k, v in sorted(res.items())]
    free = shutil.disk_usage(a.work).free
    if free >= 10 * 1024 ** 3:
        v = r.run(["--receiver", "vq-rx", "--size", "1Gio", "--code", 3, "--block-loss", 0.01,
                   "--seed", 5], "giga")
        rows.append(["1Gio", 3, "blocs_1pct", v["status"], v["sha_match"],
                     v["states_to_complete"], v["tail_states"], v["max_open_blocks"],
                     v["rx_peak_memory_bytes"], v["rx_peak_temp_disk_bytes"],
                     f"{v['rx_symbols_per_s']:.0f}", f"{v['tx_symbols_per_s']:.0f}", 0, 0,
                     v["ingest"]["symbols_duplicate"], 0, f"{v['_wall']:.2f}"])
    else:
        rows.append(["1Gio", 3, "blocs_1pct", f"NOT RUN ({free / 1024 ** 3:.1f} Go libres < 10)"]
                    + [""] * 13)
    with open(os.path.join(a.out, "criteres_L4.csv"), "w", encoding="utf-8", newline="\n") as f:
        wr = csv.writer(f, lineterminator="\n")
        wr.writerow(["taille", "code", "cas", "statut", "sha_identique", "etats_jusqu_au_decodage",
                     "queue", "blocs_ouverts_max", "memoire_rx_octets", "disque_temporaire_rx",
                     "symboles_s_rx", "symboles_s_tx", "reprises_rx", "reprises_tx",
                     "symboles_doublons", "blocs_hostiles", "mur_s"])
        wr.writerows(rows)


def cmd_d5(a):
    with open(os.path.join(a.out, "d5_regle.csv"), "w", encoding="utf-8", newline="\n") as f:
        wr = csv.writer(f, lineterminator="\n")
        wr.writerow(["p"] + [f"m={m}" for m in (3, 4, 5, 6)])
        for p in [0.0, 0.0001, 0.01, 0.02, 0.03, 0.05, 0.10, 0.122, 0.15]:
            wr.writerow([p] + [f"{eps_d5(p, m):.4f}" for m in (3, 4, 5, 6)])


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("cmd", choices=["epsilon", "valider", "debit", "queue", "criteres", "d5"])
    ap.add_argument("--bin")
    ap.add_argument("--motifs")
    ap.add_argument("--work")
    ap.add_argument("--out", required=True)
    ap.add_argument("--jobs", type=int, default=6)
    ap.add_argument("--codes", type=lambda s: [int(x) for x in s.split(",")], default=[0, 1, 2, 3])
    ap.add_argument("--patterns", type=lambda s: s.split(","), default=["soir_t8", "soir_t6"])
    ap.add_argument("--conds", type=lambda s: s.split(","), default=["p=0.03", "main2_t8"])
    ap.add_argument("--eps-list", type=lambda s: [float(x) for x in s.split(",")], default=[0.10])
    ap.add_argument("--eps", type=float, default=0.10)
    ap.add_argument("--draws", type=int, default=30)
    ap.add_argument("--validate-draws", type=int, default=30)
    ap.add_argument("--validate-w128", action="store_true")
    ap.add_argument("--validate-draws-100", type=int, default=10)
    ap.add_argument("--codes-100", type=lambda s: [int(x) for x in s.split(",")], default=[0, 1, 2, 3])
    ap.add_argument("--conds-100", type=lambda s: s.split(","), default=None)
    ap.add_argument("--receiver", default="count")
    ap.add_argument("--name", default="debit_utile.csv")
    a = ap.parse_args()
    os.makedirs(a.out, exist_ok=True)
    if a.conds_100 is None:
        a.conds_100 = conditions()
    if a.work:
        os.makedirs(a.work, exist_ok=True)
    {"epsilon": cmd_epsilon, "valider": cmd_valider, "debit": cmd_debit, "queue": cmd_queue, "criteres": cmd_criteres,
     "d5": cmd_d5}[a.cmd](a)


if __name__ == "__main__":
    sys.exit(main())
