#!/usr/bin/env python3
"""Lot « résonance » - l'ordonnanceur replace-t-il un fragment au même endroit d'un tour à
l'autre, et qu'est-ce que cela coûte au temps de fin de transfert ? (CALCULÉ puis SIMULÉ)

Classe d'une émission (motif 3 images / 2 états de l'essai 2) :
  - voies H, V, D : (rangée de tuiles, parité de l'état) - la parité dit si l'état est vu par
    deux images ou par une seule (timing_model.py §1) ; position = slot mod 36 ;
  - voie B : rangée seule (un état B = exactement un motif de 100 ms) ; position = slot mod 18.
Le slot d'une voie donne l'état (slot // 18) et la tuile (slot mod 18) : broadcast.rs affecte
18 paquets consécutifs par mise à jour, depuis le slot 0 de la session, sans jamais en sauter.

Partie A (CALCULÉ, énumération exacte du portage) : décalage de position d'un fragment source
entre deux passages sur la même voie, part des passages qui retombent dans la même classe.
Partie B (SIMULÉ) : temps jusqu'au fichier complet pour un récepteur présent dès le début,
canal à pertes de classes FIXES (phase défavorable figée) ou indépendantes au même taux, avec
l'ordre réel, un ordre « résonant » (chaque fragment toujours dans la même classe, pire cas de
l'hypothèse) et un ordre « décorrélé » (décalage aléatoire par visite de bloc).

Usage : python -I research/lab/tools/resonance/sched_resonance.py [--quick]
"""
import os
import random
import sys
from collections import Counter

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from common import ensure_out  # noqa: E402
from sched_model import B, FRAGMENTS, Geometry, LANES, MANIFEST_PERIOD, Policy  # noqa: E402

TILES = 18
DETAIL_SLOTS_PER_S = 360.0   # 18 tuiles × 20 états/s (120 Hz, tenue 6)
B_SLOTS_PER_S = 180.0        # 18 tuiles × 10 états/s (tenue 12)


def detail_class(v):
    return ((v % TILES) // 6, (v // TILES) % 2)


def b_class(v):
    return (v % TILES) // 6


# --------------------------------------------------------------------------- partie A

def p0_cycle_shift_mod(c, k, mod=36):
    """Décalage de slot d'un même paquet source d'un cycle au suivant sur une voie P0 (CALCULÉ) :
    D = C·(K+R)·8 slots de données par cycle ; le slot du d-ième paquet de données est
    d + floor(d/15) + 1 ; Δ = D + floor(D/15) + [d mod 15 + D mod 15 ≥ 15]. Renvoie
    (D, {Δ mod `mod`: part des d})."""
    r = -(-k // 4)
    d_cycle = c * (k + r) * FRAGMENTS
    base = d_cycle + d_cycle // 15
    rem = d_cycle % 15
    out = Counter()
    for dm in range(15):
        delta = base + (1 if dm + rem >= 15 else 0)
        out[delta % mod] += 1
    return d_cycle, {kk: v / 15 for kk, v in out.items()}


def repetition_stats(policy_factory, horizon_s, lanes=range(LANES)):
    """Énumère le flux de chaque voie sur `horizon_s` secondes et mesure, pour les fragments
    sources ré-émis sur la même voie, le décalage de position et la conservation de la classe."""
    res = {}
    for lane in lanes:
        pol = policy_factory()
        rate = B_SLOTS_PER_S if lane == B else DETAIL_SLOTS_PER_S
        n_slots = int(horizon_s * rate)
        last = {}
        same_pos = same_cls = total = 0
        deltas = Counter()
        gaps = []
        k = pol.g.k
        mod = TILES if lane == B else 2 * TILES
        cls = b_class if lane == B else detail_class
        for s in range(n_slots):
            p = pol.next(lane)
            if p[0] != "D" or p[2] >= k:
                continue
            key = (p[1], p[2], p[3])
            prev = last.get(key)
            if prev is not None:
                total += 1
                d = s - prev
                deltas[d % mod] += 1
                gaps.append(d)
                same_pos += (d % mod == 0)
                same_cls += cls(s) == cls(prev)
            last[key] = s
        res[lane] = {
            "reemissions": total,
            "same_position": same_pos / total if total else None,
            "same_class": same_cls / total if total else None,
            "delta_mod": deltas.most_common(4),
            "gap_slots_min": min(gaps) if gaps else None,
            "gap_s_median": (sorted(gaps)[len(gaps) // 2] / rate) if gaps else None,
        }
    return res


# --------------------------------------------------------------------------- partie B

class Channel:
    """Pertes par (voie, état, rangée). `kind` :
       parfait ; classe1 = rangée 0 des états de détail de parité 1 perdue en permanence (1/6
       des captures de détail) ; iid1 = chaque (état, rangée) de détail perdu indépendamment avec
       p = 1/6 ; classe3 = états de détail de parité 1 entièrement perdus (1/2) ; iid3 = chaque
       état de détail perdu indépendamment avec p = 1/2. La voie B n'est jamais touchée (un état
       B est vu par trois images dans le motif de l'essai 2)."""

    def __init__(self, kind, rng, mean_dwell_s=30.0):
        self.kind = kind
        self.rng = rng
        self.rows_lost = (False, False, False)
        self.mean_dwell_s = mean_dwell_s
        self.next_switch = 0.0
        self.cls = (0, 1)

    def tick(self, t):
        """saut1 : la classe perdue (rangée, parité) est retirée au hasard à des instants
        exponentiels (durée moyenne `mean_dwell_s`) - phase qui saute comme dans l'essai 2."""
        if self.kind == "saut1" and t >= self.next_switch:
            self.cls = (self.rng.randrange(3), self.rng.randrange(2))
            self.next_switch = t + self.rng.expovariate(1 / self.mean_dwell_s)

    def new_state(self, lane):
        """Tirages d'un nouvel état (canaux indépendants seulement)."""
        if lane == B:
            self.rows_lost = (False, False, False)
        elif self.kind == "iid1":
            self.rows_lost = tuple(self.rng.random() < 1 / 6 for _ in range(3))
        elif self.kind == "iid3":
            x = self.rng.random() < 0.5
            self.rows_lost = (x, x, x)

    def lost(self, lane, row, parity):
        k = self.kind
        if lane == B or k == "parfait":
            return False
        if k == "classe1":
            return parity == 1 and row == 0
        if k == "classe3":
            return parity == 1
        if k == "saut1":
            return (row, parity) == self.cls
        return self.rows_lost[row]


def simulate(geom, kind, window, variant, chan_kind, seed, horizon_s=3000.0):
    """Temps (s) de décodage de chaque bloc pour un récepteur présent dès le slot 0."""
    rng = random.Random(seed)
    pol = Policy(geom, kind, window)
    chan = Channel(chan_kind, rng)
    k = geom.k
    masks = {}
    count = [0] * geom.c
    decoded = [None] * geom.c
    remaining = geom.c
    offsets = {}
    tick = 0
    dt = 0.05
    while tick * dt < horizon_s and remaining:
        t = tick * dt
        chan.tick(t)
        for lane in range(LANES):
            if lane == B and tick % 2:
                continue
            chan.new_state(lane)
            for tile in range(TILES):
                s = pol.lanes[lane].slot
                p = pol.next(lane)
                if p[0] != "D":
                    continue
                _, block, esi, frag, rank, cycle = p
                if decoded[block] is not None:
                    continue
                if variant == "reel":
                    v = s
                elif variant == "resonant":
                    v = rank * FRAGMENTS + frag
                else:  # décorrélé : décalage aléatoire par (voie, cycle, bloc)
                    key = (lane, cycle, block)
                    off = offsets.get(key)
                    if off is None:
                        off = offsets[key] = rng.randrange(2 * TILES)
                    v = s + off
                row = (v % TILES) // 6
                parity = (v // TILES) % 2
                if chan.kind.startswith("iid"):
                    row = tile // 6   # tirages indépendants : seule la rangée réelle compte
                if chan.lost(lane, row, parity):
                    continue
                kk = (block, esi)
                m = masks.get(kk, 0)
                bit = 1 << frag
                if m & bit:
                    continue
                m |= bit
                masks[kk] = m
                if m == 0xFF:
                    count[block] += 1
                    if count[block] >= k:
                        decoded[block] = t
                        remaining -= 1
        tick += 1
    return decoded


def summarize(decoded):
    if any(d is None for d in decoded):
        done = sum(1 for d in decoded if d is not None)
        return None, None, done
    ts = sorted(decoded)
    return ts[-1], ts[-1] - ts[-2] if len(ts) > 1 else 0.0, len(ts)


def main():
    quick = "--quick" in sys.argv
    out_dir = ensure_out()
    lines = []

    def say(s=""):
        lines.append(s)
        print(s, flush=True)

    say("# Ordonnanceur et résonance (CALCULÉ / SIMULÉ)")
    say()
    say("## A.1 P0 : décalage d'un fragment source d'un cycle au suivant (même voie), CALCULÉ")
    say()
    for c, k, label in [(16, 1025, "essai 2 : 4 Mio"), (128, 1025, "32 Mio"), (400, 1025, "100 Mio"),
                        (135, 1025, "34,6 Mio (C·(K+R) ≡ 0 mod 135)"), (1, 108, "C=1, K=108 (K+R = 135)")]:
        d_cycle, dist = p0_cycle_shift_mod(c, k)
        cyc_det = d_cycle * 16 / 15 / DETAIL_SLOTS_PER_S
        cyc_b = d_cycle * 16 / 15 / B_SLOTS_PER_S
        say(f"  C = {c:4d}, K = {k:5d} ({label}) : {d_cycle} slots de données par cycle ; cycle "
            f"{cyc_det:8.1f} s (H/V/D), {cyc_b:8.1f} s (B) ; Δ mod 36 : "
            + ", ".join(f"{kk} ({100 * v:.0f} %)" for kk, v in sorted(dist.items())))
    say("  Lecture : Δ ≡ 0 (mod 36) exige C·(K+R) ≡ 0 (mod 135) ; pour K = 1025 (K+R = 1282 = 2·641), "
        "il faut C multiple de 135. Dans l'essai (C = 16), un fragment avance de 3 ou 4 tuiles par "
        "cycle, et un cycle de voie de détail dure 486 s : aucune voie n'a bouclé pendant l'essai "
        "(cycles = 0 dans m3_essai2_tx.json, MESURÉ).")
    say()

    say("## A.3 Alignement entre voies : visites successives d'un même bloc par des voies différentes (P0)")
    say()
    say("Pour chaque bloc, début de la visite de chaque voie au premier cycle : instant (s) et slot "
        "mod 36 (H, V, D) ou mod 18 (B). Deux visites de détail dont les débuts diffèrent de δ "
        "(mod 36) placent un même rang dans la même classe si δ est petit devant 6 (même rangée) et "
        "si la parité de l'état ne change pas.")
    for c, k in [(16, 1025)]:
        g = Geometry(c, k)
        visit_data = g.visit * FRAGMENTS
        near = 0
        pairs = 0
        for b in range(c):
            cells = []
            starts = {}
            for lane in range(LANES):
                pos = (b - g.lane_offset(lane)) % c
                d0 = pos * visit_data
                slot = d0 + d0 // 15 + 1
                rate = B_SLOTS_PER_S if lane == B else DETAIL_SLOTS_PER_S
                starts[lane] = slot
                cells.append(f"{'BHVD'[lane]} {slot / rate:6.1f} s [{slot % (TILES if lane == B else 2 * TILES):2d}]")
            dets = sorted((starts[l] / DETAIL_SLOTS_PER_S, l) for l in (1, 2, 3))
            deltas = []
            for (ta, la), (tb, lb) in zip(dets, dets[1:]):
                dd = (starts[lb] - starts[la]) % 36
                dd = min(dd, 36 - dd)
                deltas.append(f"{'BHVD'[la]}→{'BHVD'[lb]} δ={dd}")
                pairs += 1
                near += dd <= 2
            say(f"  bloc {b:2d} : " + " ; ".join(cells) + " ; " + ", ".join(deltas))
        say(f"  Paires de visites de détail consécutives presque alignées (|δ| ≤ 2 slots) : {near} / {pairs}")
    say()

    say("## A.2 Ré-émissions d'un même fragment source sur la même voie (énumération exacte)")
    say()
    geom = Geometry(16, 1025)
    horizon = 600.0 if quick else 1500.0
    for name, kind, window in [("P0", "p0", 1), ("Staggered W=32", "staggered", 32), ("Joint W=64", "joint", 64)]:
        st = repetition_stats(lambda: Policy(geom, kind, window), horizon)
        for lane, r in st.items():
            if not r["reemissions"]:
                say(f"  {name:15s} voie {'BHVD'[lane]} : aucune ré-émission en {horizon:.0f} s")
                continue
            say(f"  {name:15s} voie {'BHVD'[lane]} : {r['reemissions']:7d} ré-émissions, écart médian "
                f"{r['gap_s_median']:7.1f} s, même position {100 * r['same_position']:5.1f} %, même classe "
                f"{100 * r['same_class']:5.1f} %, Δ mod {'18' if lane == B else '36'} le plus fréquent "
                + ", ".join(f"{d}:{n}" for d, n in r["delta_mod"]))
    say()

    say("## B. Temps jusqu'au fichier complet (SIMULÉ), C = 16, K = 1 025, récepteur présent à t = 0")
    say()
    say("Canaux : parfait ; classe1 = rangée 0 des états de détail impairs perdue en permanence "
        "(1/6 des captures de détail) ; iid1 = même taux, tirages indépendants par (état, rangée) ; "
        "classe3 = tous les états de détail impairs perdus (1/2) ; iid3 = chaque état de détail "
        "perdu avec p = 1/2. B jamais touchée. Ordres : réel (slots exacts), résonant (chaque "
        "fragment toujours dans la même classe), décorrélé (décalage aléatoire par visite). "
        "Décodage d'un bloc au K-ième symbole complet ; tous les fragments sont conservés.")
    say("Format : fin (s) / queue entre l'avant-dernier et le dernier bloc (s) ; médiane sur les graines.")
    say()
    seeds = [1, 2, 3] if not quick else [1]
    csv = ["policy,variant,channel,seed,finish_s,tail_s,blocks_done"]
    for name, kind, window in [("P0", "p0", 1), ("Staggered W=32", "staggered", 32), ("Joint W=64", "joint", 64)]:
        for chan in ("parfait", "classe1", "saut1", "iid1", "classe3", "iid3"):
            cells = []
            variants = ("reel",) if chan.startswith("iid") else ("reel", "resonant", "decorrele")
            for variant in variants:
                deterministic = chan in ("parfait", "classe1", "classe3") and variant != "decorrele"
                if chan == "saut1" and variant != "reel":
                    continue
                runs = []
                for sd in (seeds[:1] if deterministic else seeds):
                    dec = simulate(geom, kind, window, variant, chan, sd)
                    fin, tail, done = summarize(dec)
                    runs.append((fin, tail, done))
                    csv.append(f"{name},{variant},{chan},{sd},{'' if fin is None else f'{fin:.2f}'},"
                               f"{'' if tail is None else f'{tail:.2f}'},{done}")
                ok = [r for r in runs if r[0] is not None]
                if len(ok) == len(runs):
                    fins = sorted(r[0] for r in ok)
                    tails = sorted(r[1] for r in ok)
                    cells.append(f"{variant} {fins[len(fins) // 2]:6.1f} / {tails[len(tails) // 2]:5.1f}")
                else:
                    cells.append(f"{variant} inachevé ({min(r[2] for r in runs)}/16 blocs)")
            say(f"  {name:15s} {chan:8s} : " + " | ".join(cells))
    with open(os.path.join(out_dir, "sched_completion.csv"), "w", encoding="utf-8", newline="\n") as fh:
        fh.write("\n".join(csv) + "\n")
    with open(os.path.join(out_dir, "sched_resonance.txt"), "w", encoding="utf-8", newline="\n") as fh:
        fh.write("\n".join(lines) + "\n")


if __name__ == "__main__":
    main()
