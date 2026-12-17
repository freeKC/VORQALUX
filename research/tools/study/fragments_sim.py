#!/usr/bin/env python3
"""Lot « étude fragments » - SIMULATION au niveau paquet du carrousel P0 et des options de
protection des fragments V1 (research/reports/M4_etude_fragments.md).

Tout ce que produit ce script est de la SIMULATION. Seules les entrées « trace » viennent de
mesures réelles (traces de l'essai physique 2, via trace_losses.py).

Modèle d'émission (identique pour toutes les options : débit d'émission égal) :
  - 4 voies B, H, V, D ; 18 tuiles ; un paquet de 96 octets par tuile et par voie et par état ;
    états tenus 12 (B) et 6 (H, V, D) rafraîchissements à f_d Hz ;
  - slot s d'une voie : s mod 16 == 0 -> manifeste, sinon paquet de données suivant ;
  - ordre P0 exact (DOSSIER §7.1, crates/sched/src/policy.rs) : décalage floor(lane·C/4), visite
    de bloc = K sources puis R = ceil(K/4) réparations, ESI de réparation K + (4e+lane)·R + j ;
  - le paquet n de la voie porte l'état n // 18, tuile n % 18 (fragments consécutifs, ordre tuile).

Options (une « émission de symbole » = P paquets consécutifs de la voie) :
  a  V1 sans report      : 8 fragments, symbole utile seulement si ses 8 fragments arrivent
                           dans la MÊME émission (aucun report entre visites ni entre voies) ;
  b  V1 actuel           : 8 fragments ; fragments des SOURCES conservés et cumulés entre
                           visites et voies (persist_fragments, ADR 0007) ; réparations : non ;
  h  V1 actuel, R = K/2  : comme b avec deux fois plus de réparations par visite (variante
                           d'ordonnancement compatible V1 côté récepteur) ;
  c  XOR 9/8             : 8 fragments + 1 fragment de parité XOR ; 8 fragments distincts sur 9 ;
  d1 RS(10,8)            : 2 fragments de parité (code MDS par colonne d'octets) ; 8 sur 10 ;
  d2 produit 8×8 XOR     : groupe de 8 symboles consécutifs + 1 symbole de parité, chaque symbole
                           en 8 fragments + 1 parité ; 81 paquets pour 64 ; décodage itératif
                           (oracle v3_vectors.py : une parité par axe) ;
  e  T = 32              : un symbole RaptorQ par paquet (K ≈ 8196), aucun fragment ;
  es T = 32, petits blocs : variante du kit (DOSSIER §5 « T=32 avec blocs plus petits ») : chunks
                           de 32 Kio au lieu de 256 Kio (K ≈ 1031), donc 8 fois plus de blocs dans
                           le carrousel ; suppose un nouveau découpage en chunks et un Merkle plus
                           profond (d + 3) ;
  f4 bulk sur 4 tuiles   : HYPOTHÈSE de mapping PHY nouveau (pas P0) : un paquet bulk V2 de 384
                           octets réparti sur 4 tuiles, décodable si 3 tuiles sur 4 arrivent
                           (48 effacements par mot RS(192,144)) ; borne optimiste.
Pour c, d1, d2, e, f4 les fragments/symboles sources sont cumulés entre visites comme en b.

Modèles de pertes :
  iid:p    - chaque paquet émis perdu indépendamment avec la probabilité p ;
  state:p  - chaque ÉTAT d'une voie (18 paquets) perdu avec la probabilité p (pertes groupées) ;
  trace:I / trace:S - rejeu des taux d'échec PAR CAPTURE mesurés seconde par seconde et par voie
           (trace_profile.json), avec une caméra à 30 i/s, pose 20 ms, décalage de 1,6 ms par
           rangée de tuiles (obturateur roulant) ; une émission est reçue si au moins une capture
           la décode ; I = échecs indépendants par tuile et par capture ; S = échecs
           « structurels » : une capture échoue si sa pose chevauche une transition d'état avec
           une part minoritaire supérieure à un seuil réglé pour reproduire le taux mesuré
           (au-delà de la fraction de poses à cheval, échecs indépendants en plus).

Décodage RaptorQ : un bloc est décodé à l'arrivée du (K+h)-ième symbole distinct, h tiré selon les
taux d'échec MESURÉS avec la crate raptorq (crates/sim/examples/fragments_study, mode overhead).

Usage :
  python research/tools/study/fragments_sim.py calibrate     # essai 2 rejoué, option b, ajustement de t0
  python research/tools/study/fragments_sim.py campaign      # toutes options × profils × graines
  python research/tools/study/fragments_sim.py funnel        # entonnoir jusqu'à l'arrêt forcé
  python research/tools/study/fragments_sim.py tail          # visites du carrousel et instants des chunks
  python research/tools/study/fragments_sim.py tailgrid      # queue 93,75→100 % sur une grille (t0, décalage)
  --trace2-offset X : décale la trace 2 du profil (étude de sensibilité ; défaut : profil tel quel)
"""
import argparse
import json
import math
import os
import sys
import time
from multiprocessing import Pool

os.environ.setdefault("OPENBLAS_NUM_THREADS", "1")
os.environ.setdefault("OMP_NUM_THREADS", "1")
import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.abspath(os.path.join(HERE, "..", "..", ".."))
OUT = os.path.join(HERE, "out")

TILES = 18
MAN_PERIOD = 16
LANES = "BHVD"
HOLD = {"B": 12, "H": 6, "V": 6, "D": 6}
CHUNK = 262144
EXPOSURE = 0.020        # pose mesurée (trace : exposure_ns = 19 990 000)
ROW_SKEW = 0.0016       # décalage entre rangées de tuiles (hypothèse ; readout mesuré 6,54 ms/image)
CAM_FPS = 30.1          # images traitées par seconde, moyenne mesurée (trace_losses.py)

# Échecs de décodage RaptorQ avec exactement K+h symboles distincts aléatoires, MESURÉS
# (research/tools/study/out/raptorq_overhead.txt) ; remplacés à l'exécution si le fichier existe.
RQ_FAIL = {256: [0.01, 1e-4, 1e-6], 32: [0.01, 1e-4, 1e-6]}


def load_overhead():
    fn = os.path.join(OUT, "raptorq_overhead.txt")
    if not os.path.exists(fn):
        return
    vals = {}
    for line in open(fn, encoding="utf-8", errors="replace"):
        if line.startswith("T=") and " h=" in line:
            t = int(line.split()[0][2:])
            h = int(line.split("h=")[1].split()[0])
            fails = int(line.split(":")[1].split()[0])
            trials = int(line.split("/")[1].split()[0])
            vals.setdefault(t, {})[h] = (fails, trials)
    for t, d in vals.items():
        # Estimateur prudent : au moins 0,5/n quand aucun échec n'est observé.
        RQ_FAIL[t] = [max(d[h][0], 0.5) / d[h][1] if h in d else RQ_FAIL[t][h] for h in range(3)]


class Option:
    def __init__(self, key, label, T=256, P=8, need=8, carry=True, rfrac=0.25, kind="frag", sched="p0",
                 chunk=CHUNK):
        self.key, self.label, self.T, self.P, self.need = key, label, T, P, need
        self.carry, self.rfrac, self.kind, self.sched = carry, rfrac, kind, sched
        self.chunk = chunk


OPTIONS = {
    "a": Option("a", "V1 sans report (8/8 dans la même émission)", carry=False),
    "b": Option("b", "V1 actuel (sources cumulées entre visites)"),
    "h": Option("h", "V1 actuel + R = K/2 (ordonnancement)", rfrac=0.5),
    "c": Option("c", "XOR 9/8 par symbole", P=9),
    "d1": Option("d1", "RS(10,8) par symbole", P=10),
    "d2": Option("d2", "produit 8×8 XOR (R6, 81/64)", P=9, kind="product"),
    "e": Option("e", "T = 32, un symbole par paquet", T=32, P=1, need=1),
    "es": Option("es", "T = 32, petits blocs 32 Kio (K ≈ 1031)", T=32, P=1, need=1, chunk=32768),
    "f4": Option("f4", "bulk V2 sur 4 tuiles (hypothèse PHY)", P=4, need=3),
    # Comparaison hors périmètre (ordonnancement, autre lot) : symboles entrelacés entre blocs.
    "bi": Option("bi", "V1 actuel, ordre entrelacé (comparaison)", sched="il"),
    "ei": Option("ei", "T = 32, ordre entrelacé (comparaison)", T=32, P=1, need=1, sched="il"),
}


def n_blocks(C, opt):
    """Nombre de blocs RaptorQ du carrousel pour un fichier de C chunks de 256 Kio."""
    return C * CHUNK // opt.chunk


class Geom:
    def __init__(self, C, opt):
        """C = nombre de blocs du carrousel (voir n_blocks)."""
        self.C = C
        d = 0 if C <= 1 else math.ceil(math.log2(C))
        self.F = opt.chunk + 32 * d
        self.K = math.ceil(self.F / opt.T)
        self.R = math.ceil(self.K * opt.rfrac)
        self.V = self.K + self.R


# --------------------------------------------------------------------------- pertes

def slot_times(lane, t0, f_d, n):
    sd = HOLD[lane] / f_d
    return t0 + (np.arange(n) // TILES) * sd


def recv_iid(n, p, rng):
    return rng.random(n) >= p


def recv_state(n, p, rng):
    ns = n // TILES + 1
    lost = rng.random(ns) < p
    return ~np.repeat(lost, TILES)[:n]


def shift_profile(profile, offset):
    """Copie du profil avec la trace 2 décalée de `offset` s dans l'horloge de la trace 1."""
    delta = offset - profile["trace2_offset_s"]
    out = dict(profile)
    out["per_second"] = [dict(r, t=r["t"] + delta) if r["trace"] == 2 else dict(r) for r in profile["per_second"]]
    out["trace2_offset_s"] = offset
    return out


def loop_from_for(profile):
    """Début de la partie rejouée en boucle : caméra active dans la trace 2 (≈ 2 s après son début)."""
    return int(round(profile["trace2_offset_s"] + 2))


def build_timeline(profile, horizon, loop_from):
    """Tableaux par seconde entière [k, k+1) : images, et par voie (réussites, tentatives).
    Au-delà de la fin de la trace, la partie [loop_from, fin) est rejouée en boucle."""
    per = profile["per_second"]
    end = int(math.ceil(max(r["t"] for r in per)))
    frames = np.zeros(end + 1)
    att = {L: np.zeros(end + 1) for L in LANES}
    fail = {L: np.zeros(end + 1) for L in LANES}
    for r in per:
        k = int(round(r["t"])) - 1
        if 0 <= k <= end:
            frames[k] += r["frames"]
            for L in LANES:
                att[L][k] += r[L]["att"]
                fail[L][k] += r[L]["fail"]
    H = int(math.ceil(horizon)) + 2
    if H > end + 1:
        idx = np.concatenate([np.arange(end + 1), loop_from + (np.arange(H - end - 1) % (end + 1 - loop_from))])
        frames = frames[idx]
        att = {L: att[L][idx] for L in LANES}
        fail = {L: fail[L][idx] for L in LANES}
    return frames[:H], att, fail


CAPTURE_LOG = []   # (voie, instants des captures réussies) - mode funnel uniquement
LOG_CAPTURES = False


def recv_trace(lane, n, t0, f_d, timeline, model, rng, cam_phase):
    """Réception par capture (voir l'en-tête). Retourne un booléen par slot émis."""
    frames, att, fail = timeline
    H = len(frames)
    sd = HOLD[lane] / f_d
    sigma = EXPOSURE / sd
    recv = np.zeros(n, dtype=bool)
    # Grille caméra régulière ; dans chaque seconde on garde le nombre d'images traitées mesuré.
    tj = cam_phase + np.arange(int(H * CAM_FPS)) / CAM_FPS
    sec = tj.astype(int)
    tj, sec = tj[sec < H], sec[sec < H]
    keep_p = np.clip(frames[sec] / CAM_FPS, 0, 1)
    locked_p = np.where(frames[sec] > 0, np.clip(att[lane][sec] / (TILES * np.maximum(frames[sec], 1)), 0, 1), 0)
    ok_frame = rng.random(len(tj)) < keep_p * locked_p
    tj, sec = tj[ok_frame], sec[ok_frame]
    f = np.where(att[lane][sec] > 0, fail[lane][sec] / np.maximum(att[lane][sec], 1), 1.0)
    for row in range(3):
        c = tj + row * ROW_SKEW
        u = (c - t0) / sd
        s0 = np.floor(u).astype(np.int64)
        x = (s0 + 1 - u) * sd                     # temps restant dans l'état s0
        straddle = x < EXPOSURE
        minority = np.where(straddle, np.minimum(x, EXPOSURE - x) / EXPOSURE, 0.0)
        dom = np.where(straddle & (x < EXPOSURE / 2), s0 + 1, s0)
        for col in range(6):
            tile = row * 6 + col
            if model == "I":
                ok = rng.random(len(tj)) >= f
            else:
                thr = np.where(f <= sigma, 0.5 * (1 - f / sigma), -1.0)
                eps = np.where(f > sigma, (f - sigma) / (1 - sigma), 0.0)
                ok = (minority <= np.maximum(thr, 0)) & ~((f > sigma) & straddle)
                ok &= rng.random(len(tj)) >= eps
                if col > 0:
                    # Même pose pour toute la rangée : seul le tirage indépendant diffère.
                    pass
            slot = dom * TILES + tile
            good = ok & (dom >= 0) & (slot < n)
            recv[slot[good]] = True
            if LOG_CAPTURES:
                CAPTURE_LOG.append((lane, tj[good]))
    return recv


# --------------------------------------------------------------------------- symboles

def lane_streams(opt, g, lane_idx, recv, times):
    """Découpe le flux de données d'une voie en émissions de symboles (ou de groupes)."""
    n = len(recv)
    D = n - (n + MAN_PERIOD - 1) // MAN_PERIOD
    d = np.arange(D)
    slot = d + d // (MAN_PERIOD - 1) + 1
    P = opt.P if opt.kind == "frag" else 81
    nem = D // P
    slot = slot[: nem * P].reshape(nem, P)
    return recv[slot], times[slot]


def rth_time(rcv, tf, r):
    """Instant d'arrivée du r-ième fragment reçu de chaque émission (inf si moins de r)."""
    cs = np.cumsum(rcv, axis=1)
    okr = cs[:, -1] >= r
    pos = np.argmax(cs >= r, axis=1)
    t = tf[np.arange(len(tf)), pos]
    return np.where(okr, t, np.inf)


def symbol_times_frag(opt, g, recvs, times):
    """Instants de disponibilité de chaque ESI distinct, par bloc : (blocks, t)."""
    K, V, C = g.K, g.V, g.C
    first = np.full((C * K, opt.P), np.inf) if opt.carry else None
    src_best = np.full(C * K, np.inf)
    rep_b, rep_t = [], []
    for li, L in enumerate(LANES):
        rcv, tf = lane_streams(opt, g, li, recvs[L], times[L])
        m = np.arange(len(rcv))
        off = (li * C) // 4
        if opt.sched == "il":
            # Entrelacé : le bloc change à chaque symbole ; chaque bloc reçoit à son tour
            # K sources puis R réparations de cette voie (mêmes ESI que P0).
            # Chaque voie commence la séquence d'un bloc à floor(lane·V/4) pour ne pas répéter
            # les mêmes sources que les autres voies au même moment (variante naïve, non optimisée).
            block = (off + m) % C
            jj = m // C + (li * V) // 4
            v = jj // V * C                # « époque » équivalente : un tour complet de tous les blocs
            j = jj % V
        else:
            v = m // V
            j = m % V
            block = (off + v) % C
        is_src = j < K
        key = block * K + j
        if opt.carry:
            sel = np.nonzero(is_src[:, None] & rcv)
            np.minimum.at(first, (key[sel[0]], sel[1]), tf[sel])
        else:
            ts = rth_time(rcv[is_src], tf[is_src], opt.need)
            np.minimum.at(src_best, key[is_src], ts)
        tr = rth_time(rcv[~is_src], tf[~is_src], opt.need)
        fin = np.isfinite(tr)
        rep_b.append(block[~is_src][fin])
        rep_t.append(tr[fin])
        # Réparations au-delà de la borne d'ESI : sans objet aux horizons simulés (e·4R << 2^24).
    if opt.carry:
        src_best = np.sort(first, axis=1)[:, opt.need - 1]
    fin = np.isfinite(src_best)
    blocks = np.concatenate([np.nonzero(fin)[0] // K] + rep_b)
    ts = np.concatenate([src_best[fin]] + rep_t)
    return blocks, ts


def peel(mask, iters=12):
    """Décodage itératif d'un produit XOR 9×9 (une parité par ligne et par colonne)."""
    m = mask.copy()
    for _ in range(iters):
        rows1 = (m.sum(axis=2) == 8)
        cols1 = (m.sum(axis=1) == 8)
        if not rows1.any() and not cols1.any():
            break
        m |= rows1[:, :, None]
        m |= cols1[:, None, :]
    return m


def symbol_times_product(opt, g, recvs, times):
    K, V, C = g.K, g.V, g.C
    Gv = math.ceil(V / 8)
    Gsrc = K // 8                      # groupes entièrement sources (répétés à chaque visite)
    src_best = np.full(C * K, np.inf)
    rep_b, rep_t = [], []
    acc_keys, acc_masks, acc_t = [], [], []
    for li, L in enumerate(LANES):
        rcv, tf = lane_streams(opt, g, li, recvs[L], times[L])
        ng = len(rcv)
        mask = rcv.reshape(ng, 9, 9).copy()
        tg = tf[:, -1]
        gg = np.arange(ng)
        v = gg // Gv
        gi = gg % Gv
        off = (li * C) // 4
        block = (off + v) % C
        # Lignes de bourrage (membres au-delà de V) : connues.
        for r in range(8):
            pad = 8 * gi + r >= V
            mask[pad, r, :] = True
        pure = gi < Gsrc
        acc_keys.append((block * Gsrc + gi)[pure])
        acc_masks.append(mask[pure])
        acc_t.append(tg[pure])
        # Groupes non purs : sans report.
        npm = ~pure
        pm = peel(mask[npm])
        full = pm[:, :8, :].all(axis=2)              # (n, 8) membre récupéré
        for r in range(8):
            j = 8 * gi[npm] + r
            ok = full[:, r] & (j < V)
            isrc = ok & (j < K)
            np.minimum.at(src_best, (block[npm] * K + j)[isrc], tg[npm][isrc])
            irep = ok & (j >= K)
            rep_b.append(block[npm][irep])
            rep_t.append(tg[npm][irep])
    # Groupes purs : OU cumulé des masques par clé dans l'ordre du temps.
    keys = np.concatenate(acc_keys)
    masks = np.concatenate(acc_masks)
    tg = np.concatenate(acc_t)
    order = np.lexsort((tg, keys))
    keys, masks, tg = keys[order], masks[order], tg[order]
    newkey = np.r_[True, keys[1:] != keys[:-1]]
    rank = np.arange(len(keys)) - np.maximum.accumulate(np.where(newkey, np.arange(len(keys)), 0))
    cum = masks.copy()
    for r in range(1, int(rank.max()) + 1 if len(rank) else 1):
        idx = np.nonzero(rank == r)[0]
        cum[idx] |= cum[idx - 1]
    pm = peel(cum)
    full = pm[:, :8, :].all(axis=2)
    blk = keys // Gsrc
    gi = keys % Gsrc
    for r in range(8):
        j = 8 * gi + r
        ok = full[:, r]
        np.minimum.at(src_best, (blk * K + j)[ok], tg[ok])
    fin = np.isfinite(src_best)
    blocks = np.concatenate([np.nonzero(fin)[0] // K] + rep_b)
    ts = np.concatenate([src_best[fin]] + rep_t)
    return blocks, ts


def decode_times(opt, g, blocks, ts, rng):
    """Instant de décodage de chaque bloc : arrivée du (K+h)-ième symbole distinct."""
    fails = RQ_FAIL[opt.T]
    u = rng.random(g.C)
    h = np.where(u >= fails[0], 0, np.where(u >= fails[1], 1, np.where(u >= fails[2], 2, 3)))
    order = np.lexsort((ts, blocks))
    blocks, ts = blocks[order], ts[order]
    starts = np.searchsorted(blocks, np.arange(g.C))
    ends = np.searchsorted(blocks, np.arange(g.C), side="right")
    need = g.K + h
    out = np.full(g.C, np.inf)
    ok = ends - starts >= need
    out[ok] = ts[(starts + need - 1)[ok]]
    return out, blocks, ts


# --------------------------------------------------------------------------- une exécution

def run_one(task):
    opt = OPTIONS[task["opt"]]
    C = task["C"]
    g = Geom(n_blocks(C, opt), opt)
    seed = task["seed"]
    f_d = task.get("f_d", 120.0)
    rng = np.random.default_rng(seed)
    loss = task["loss"]
    # Cycle d'une voie de détail (sert à tirer la phase d'arrivée du récepteur).
    pk_per_visit = g.V * (opt.P if opt.kind == "frag" else 81 / 8)
    det_rate = TILES * f_d / HOLD["H"] * (MAN_PERIOD - 1) / MAN_PERIOD
    cycle_det = g.C * pk_per_visit / det_rate
    if "t0" in task:
        t0 = task["t0"]
    else:
        t0 = -rng.random() * 2 * cycle_det          # récepteur arrivant à une phase quelconque
    horizon = task.get("horizon", 4 * cycle_det + 300)
    profile = task.get("profile")
    while True:
        recvs, times = {}, {}
        sub = np.random.default_rng(seed + 7919)
        cam_phase = sub.random() / CAM_FPS
        timeline = None
        if loss.startswith("trace"):
            timeline = build_timeline(profile, horizon, task.get("loop_from", loop_from_for(profile)))
        for L in LANES:
            n = int((horizon - t0) * f_d / HOLD[L]) * TILES + TILES
            tt = slot_times(L, t0, f_d, n)
            if loss.startswith("iid:"):
                r = recv_iid(n, float(loss[4:]), sub)
            elif loss.startswith("state:"):
                r = recv_state(n, float(loss[6:]), sub)
            else:
                r = recv_trace(L, n, t0, f_d, timeline, loss[6:], sub, cam_phase)
            r &= tt >= 0.0                             # rien avant l'arrivée du récepteur
            recvs[L], times[L] = r, tt
        if opt.kind == "product":
            blocks, ts = symbol_times_product(opt, g, recvs, times)
        else:
            blocks, ts = symbol_times_frag(opt, g, recvs, times)
        dec, sb, st = decode_times(opt, g, blocks, ts, np.random.default_rng(seed + 104729))
        if np.isfinite(dec).all() or horizon >= task.get("max_horizon", 20000):
            break
        horizon *= 2
    sdec = np.sort(dec)
    n93 = math.ceil(0.9375 * g.C)
    res = {
        "opt": opt.key, "C": C, "blocks": g.C, "loss": loss, "seed": seed, "t0": t0,
        "complete": float(sdec[-1]), "t93": float(sdec[n93 - 1]),
        "censored": bool(not np.isfinite(sdec[-1])), "horizon": horizon, "K": g.K, "R": g.R,
    }
    if task.get("curve"):
        # Compteur « symboles uniques » du récepteur : symboles d'un bloc non encore décodé.
        useful = st < dec[sb]
        res["unique_t"] = np.sort(st[useful]).tolist()
        res["block_dec"] = dec.tolist()
    return res


# --------------------------------------------------------------------------- calibration

def load_profile(args):
    """Profil de trace_losses.py, avec la trace 2 décalée si --trace2-offset est donné."""
    profile = json.load(open(os.path.join(OUT, "trace_profile.json"), encoding="utf-8"))
    if getattr(args, "trace2_offset", None) is not None:
        profile = shift_profile(profile, args.trace2_offset)
    return profile


def real_curves(profile):
    per = profile["per_second"]
    t = np.array([r["t"] for r in per])
    tr = np.array([r["trace"] for r in per])
    uniq = np.array([r["unique"] for r in per], dtype=float)
    last1 = uniq[tr == 1][-1]
    cum = np.where(tr == 1, uniq, uniq + last1)
    ver = np.array([r["verified"] for r in per])
    return t, cum, ver


def calibrate(args):
    profile = load_profile(args)
    t, cum, ver = real_curves(profile)
    real_ver_times = [float(t[np.argmax(ver >= k)]) for k in range(1, 17)]
    tasks = []
    for model in ("I", "S"):
        for t0 in np.arange(-14.0, 5.5, 1.0):
            for seed in range(args.seeds):
                tasks.append({"opt": "b", "C": 16, "loss": "trace:" + model, "seed": 1000 + seed,
                              "t0": float(t0), "f_d": 119.10, "profile": profile, "horizon": 400.0,
                              "max_horizon": 400.0, "curve": True})
    with Pool(args.jobs) as pool:
        res = pool.map(run_one, tasks)
    rows = {}
    for r in res:
        key = (r["loss"], r["t0"])
        ut = np.array(r["unique_t"])
        simcum = np.searchsorted(ut, t, side="right")
        mask = t <= 360
        rms = float(np.sqrt(np.mean((simcum[mask] - cum[mask]) ** 2)))
        bd = np.sort(np.array(r["block_dec"]))
        verr = float(np.sqrt(np.mean((np.minimum(bd, 500) - np.array(real_ver_times)) ** 2)))
        u91 = int(np.searchsorted(ut, 91.9, side="right"))
        rows.setdefault(key, []).append((rms, verr, u91, float(bd[14]), float(bd[15])))
    out = []
    for (loss, t0), v in sorted(rows.items()):
        a = np.array(v)
        out.append({"loss": loss, "t0": t0, "rms_unique": float(a[:, 0].mean()), "rms_chunk_times": float(a[:, 1].mean()),
                    "unique_at_stop": float(a[:, 2].mean()), "t15": float(np.median(a[:, 3])), "t16": float(np.median(a[:, 4]))})
    print("Réel : symboles uniques à l'arrêt forcé 9973 ; chunks 15/16 et 16/16 à "
          f"{real_ver_times[14]:.0f} s et {real_ver_times[15]:.0f} s (horloge trace 1)")
    for m in ("trace:I", "trace:S"):
        best = sorted([o for o in out if o["loss"] == m], key=lambda o: o["rms_unique"] + 20 * o["rms_chunk_times"])
        print(f"\nModèle {m} - meilleurs t0 (écart quadratique moyen sur la courbe des symboles uniques et sur les instants des 16 chunks) :")
        for o in best[:5]:
            print(f"  t0 = {o['t0']:+.0f} s : RMS uniques {o['rms_unique']:.0f}, RMS instants chunks {o['rms_chunk_times']:.1f} s, "
                  f"uniques à l'arrêt {o['unique_at_stop']:.0f}, 15/16 à {o['t15']:.0f} s, 16/16 à {o['t16']:.0f} s")
    json.dump({"real_chunk_times": real_ver_times, "grid": out}, open(os.path.join(OUT, "calibration.json"), "w"), indent=1)


# --------------------------------------------------------------------------- campagne

def summarize(res):
    by = {}
    for r in res:
        by.setdefault((r["C"], r["loss"], r["opt"]), []).append(r)
    rows = []
    for (C, loss, opt), v in sorted(by.items()):
        comp = np.array([r["complete"] - max(0.0, 0.0) for r in v])
        tail = np.array([r["complete"] - r["t93"] for r in v])
        cens = sum(r["censored"] for r in v)
        S = C * CHUNK
        rows.append({
            "C": C, "loss": loss, "opt": opt, "n": len(v), "censored": cens,
            "complete_p50": float(np.median(comp)), "complete_p95": float(np.percentile(comp, 95)),
            "tail_p50": float(np.median(tail)), "tail_p95": float(np.percentile(tail, 95)),
            "kib_s_p50": float(S / 1024 / np.median(comp)),
        })
    return rows


def campaign(args):
    profile = load_profile(args)
    cal = json.load(open(os.path.join(OUT, "calibration.json"), encoding="utf-8")) if os.path.exists(os.path.join(OUT, "calibration.json")) else None
    opts = args.opts.split(",")
    losses = args.losses.split(",")
    tasks = []
    for C in [int(c) for c in args.C.split(",")]:
        for loss in losses:
            for o in opts:
                for s in range(args.seeds):
                    t = {"opt": o, "C": C, "loss": loss, "seed": 10_000 * (1 + s) + C}
                    if loss.startswith("trace"):
                        # Essai 2 rejoué : t0 ajusté par `calibrate`, même horloge que la trace.
                        best = min((x for x in cal["grid"] if x["loss"] == loss),
                                   key=lambda x: x["rms_unique"] + 20 * x["rms_chunk_times"])
                        t.update({"t0": best["t0"], "f_d": 119.10, "profile": profile, "horizon": 600.0})
                    tasks.append(t)
    t_start = time.time()
    with Pool(args.jobs) as pool:
        res = pool.map(run_one, tasks, chunksize=1)
    rows = summarize(res)
    fn = os.path.join(OUT, f"campaign_{args.tag}.json")
    json.dump({"rq_fail": RQ_FAIL, "rows": rows, "runs": res}, open(fn, "w"), indent=1)
    print(f"{len(tasks)} exécutions en {time.time() - t_start:.0f} s ; échecs RaptorQ utilisés {RQ_FAIL}")
    for C in sorted({r['C'] for r in rows}):
        print(f"\n=== C = {C} ({C * CHUNK // 1048576} Mio), {args.seeds} graines - SIMULATION ===")
        for loss in losses:
            print(f"-- pertes {loss}")
            for r in [x for x in rows if x["C"] == C and x["loss"] == loss]:
                print(f"   {r['opt']:>3} {OPTIONS[r['opt']].label:<46} fin p50 {r['complete_p50']:8.0f} s  p95 {r['complete_p95']:8.0f} s"
                      f"  | 93,75 %→100 % p50 {r['tail_p50']:7.0f} s p95 {r['tail_p95']:7.0f} s | {r['kib_s_p50']:6.1f} Kio/s"
                      + (f"  [{r['censored']} censurés]" if r["censored"] else ""))
    print(f"\nRésultats : {os.path.relpath(fn, ROOT)}")


def funnel(args):
    """Entonnoir captures -> paquets -> symboles sur la trace 1 (avant l'arrêt forcé), modèle
    calibré, comparé aux compteurs réels (168 053 captures valides, 9 973 symboles uniques)."""
    profile = load_profile(args)
    cal = json.load(open(os.path.join(OUT, "calibration.json"), encoding="utf-8"))
    stop = profile["force_stop_s"]
    global LOG_CAPTURES
    LOG_CAPTURES = True
    rows = []
    for model in ("S", "I"):
        best = min((x for x in cal["grid"] if x["loss"] == "trace:" + model),
                   key=lambda x: x["rms_unique"] + 20 * x["rms_chunk_times"])
        for seed in range(args.seeds):
            CAPTURE_LOG.clear()
            opt = OPTIONS["b"]
            g = Geom(16, opt)
            f_d = 119.10
            t0 = best["t0"]
            sub = np.random.default_rng(1000 + seed + 7919)
            cam_phase = sub.random() / CAM_FPS
            timeline = build_timeline(profile, 400.0, loop_from_for(profile))
            recvs, times = {}, {}
            for L in LANES:
                n = int((400.0 - t0) * f_d / HOLD[L]) * TILES + TILES
                tt = slot_times(L, t0, f_d, n)
                r = recv_trace(L, n, t0, f_d, timeline, model, sub, cam_phase) & (tt >= 0)
                recvs[L], times[L] = r, tt
            caps = sum(int((t <= stop).sum()) for _, t in CAPTURE_LOG)
            emitted = sum(int(((times[L] >= 0) & (times[L] <= stop)).sum()) for L in LANES)
            got = sum(int((recvs[L] & (times[L] <= stop)).sum()) for L in LANES)
            # Temps verrouillé : depuis le premier verrouillage réel (aucune réception avant).
            lock0 = profile["first_lock_s"]
            emitted_locked = sum(int(((times[L] >= lock0) & (times[L] <= stop)).sum()) for L in LANES)
            got_locked = sum(int((recvs[L] & (times[L] >= lock0) & (times[L] <= stop)).sum()) for L in LANES)
            # Symboles émis complets dans une même émission (sans report) et ESI distincts.
            full_emis = 0
            full_locked, sym_locked = 0, 0
            for li, L in enumerate(LANES):
                rcv, tf = lane_streams(opt, g, li, recvs[L], times[L])
                done = rcv.all(axis=1) & (tf[:, -1] <= stop)
                full_emis += int(done.sum())
                in_lock = (tf[:, 0] >= lock0) & (tf[:, -1] <= stop)
                full_locked += int((done & in_lock).sum())
                sym_locked += int(in_lock.sum())
            blocks, ts = symbol_times_frag(opt, g, recvs, times)
            dec, sb, st = decode_times(opt, g, blocks, ts, np.random.default_rng(seed + 104729))
            distinct = int((st <= stop).sum())
            useful = int(((st <= stop) & (st < dec[sb])).sum())
            sym_emitted = emitted * (MAN_PERIOD - 1) / MAN_PERIOD / 8
            rows.append((model, caps, emitted, got, full_emis, distinct, useful, sym_emitted, int((dec <= stop).sum()),
                         emitted_locked, got_locked, full_locked, sym_locked))
    print("Trace 1 jusqu'à l'arrêt forcé (91,9 s) - SIMULATION calibrée vs RÉEL")
    print("RÉEL : captures valides 168 053 ; symboles uniques 9 973 ; chunks vérifiés 7")
    for model in ("S", "I"):
        a = np.array([r[1:] for r in rows if r[0] == model], dtype=float).mean(axis=0)
        print(f"Modèle {model} (moyenne {args.seeds} graines) : captures valides {a[0]:.0f} ; paquets émis {a[1]:.0f} "
              f"(≈ {a[6]:.0f} symboles de données) ; paquets distincts reçus {a[2]:.0f} ({100*a[2]/a[1]:.1f} %) ; "
              f"émissions de symbole 8/8 complètes {a[3]:.0f} ; ESI distincts disponibles {a[4]:.0f} ; "
              f"dont utiles (bloc non encore décodé) {a[5]:.0f} ; chunks décodés {a[7]:.1f}")
        cf = independent_counterfactual(a[8], a[9])
        print(f"   temps verrouillé (≥ {profile['first_lock_s']:.2f} s) : paquets émis {a[8]:.0f}, reçus {a[9]:.0f} "
              f"({100*cf['packet_rate']:.1f} %) ; contre-factuel « 8 fragments perdus indépendamment » "
              f"{100*cf['packet_rate']:.1f} %^8 = {100*cf['symbol_rate']:.1f} % [RAISONNEMENT] ; symboles émis "
              f"entièrement dans le temps verrouillé {a[11]:.0f}, complets 8/8 {a[10]:.0f} ({100*a[10]/a[11]:.1f} %) "
              f"[SIMULATION] ; tous symboles : complets / émis = {100*a[3]/a[6]:.1f} %")


def independent_counterfactual(emitted_locked, received, frags=8):
    """Si chaque paquet émis pendant le temps verrouillé était perdu indépendamment, un symbole de
    `frags` fragments serait complet avec la probabilité (reçus / émis)^frags."""
    p = received / emitted_locked
    return {"packet_rate": p, "symbol_rate": p ** frags}


def summarize_grid(runs):
    """Queue 93,75→100 % et temps total : médiane sur les graines en chaque point (décalage, t0) de
    la grille, puis plage (min, max) de ces médianes sur la grille, par option."""
    pts = {}
    for r in runs:
        pts.setdefault((r["opt"], r["offset"], r["t0"]), []).append(r)
    by_opt = {}
    for (opt, off, t0), v in pts.items():
        tail_m = float(np.median([x["complete"] - x["t93"] for x in v]))
        comp_m = float(np.median([x["complete"] for x in v]))
        by_opt.setdefault(opt, []).append((off, t0, tail_m, comp_m))
    rows = []
    for opt, v in by_opt.items():
        a = np.array([(x[2], x[3]) for x in v])
        rows.append({"opt": opt, "points": len(v),
                     "tail_min": float(a[:, 0].min()), "tail_max": float(a[:, 0].max()),
                     "complete_min": float(a[:, 1].min()), "complete_max": float(a[:, 1].max()),
                     "grid": sorted(v)})
    return rows


def run_one_tagged(task):
    r = run_one(task)
    r["offset"] = task["offset"]
    return r


def tailgrid(args):
    """Sensibilité de la queue de l'essai 2 rejoué (modèle S) au calage : t0 sur une grille et
    décalage de la trace 2 à 99 s (heure de relance) et à la valeur déduite de `complete`."""
    base = load_profile(argparse.Namespace())
    offsets = [float(x) for x in args.offsets.split(",")]
    t0s = [float(x) for x in args.t0s.split(",")]
    opts = args.opts.split(",")
    C = int(args.C.split(",")[0])
    tasks = []
    for off in offsets:
        prof = shift_profile(base, off)
        for t0 in t0s:
            for o in opts:
                for s in range(args.seeds):
                    tasks.append({"opt": o, "C": C, "loss": "trace:S", "seed": 10_000 * (1 + s) + C,
                                  "t0": t0, "f_d": 119.10, "profile": prof, "horizon": 600.0, "offset": off})
    t_start = time.time()
    with Pool(args.jobs) as pool:
        res = pool.map(run_one_tagged, tasks, chunksize=1)
    rows = summarize_grid(res)
    name = "tailgrid.json" if C == 16 else f"tailgrid_c{C}.json"
    json.dump({"C": C, "offsets": offsets, "t0s": t0s, "seeds": args.seeds, "rows": rows},
              open(os.path.join(OUT, name), "w"), indent=1)
    print(f"{len(tasks)} exécutions en {time.time() - t_start:.0f} s - SIMULATION, essai 2 rejoué (modèle S), C = {C}")
    print(f"Grille : décalage de la trace 2 {offsets} s × t0 {t0s} s ; {args.seeds} graines par point (médiane)")
    print("Plage sur la grille des médianes par point : queue 93,75 %→100 % | temps total")
    order = {k: i for i, k in enumerate(OPTIONS)}
    for r in sorted(rows, key=lambda r: order[r["opt"]]):
        print(f"  {r['opt']:>3} {OPTIONS[r['opt']].label:<46} queue {r['tail_min']:5.0f} à {r['tail_max']:5.0f} s"
              f" | total {r['complete_min']:5.0f} à {r['complete_max']:5.0f} s")
    print("Détail (décalage, t0 : queue / total) :")
    for r in sorted(rows, key=lambda r: order[r["opt"]]):
        print(f"  {r['opt']:>3} " + " ; ".join(f"{off:g},{t0:+g}: {tm:.0f}/{cm:.0f}" for off, t0, tm, cm in r["grid"]))


def tail(args):
    """Explique la queue de l'essai 2 : visites P0 de chaque voie (t0 calibré, 119,10 Hz) et
    instants de décodage des 16 blocs simulés (modèle S, option b) comparés au réel."""
    profile = load_profile(args)
    cal = json.load(open(os.path.join(OUT, "calibration.json"), encoding="utf-8"))
    best = min((x for x in cal["grid"] if x["loss"] == "trace:S"),
               key=lambda x: x["rms_unique"] + 20 * x["rms_chunk_times"])
    t0, f_d, C = best["t0"], 119.10, 16
    g = Geom(C, OPTIONS["b"])
    print(f"t0 calibré = {t0:+.0f} s ; durée d'une visite : B {g.V*8*16/15/TILES/(f_d/12):.1f} s, "
          f"H/V/D {g.V*8*16/15/TILES/(f_d/6):.1f} s")
    for li, L in enumerate(LANES):
        rate = TILES * f_d / HOLD[L] * 15 / 16 / 8          # symboles de données par seconde
        visit_s = g.V / rate
        seq = []
        for v in range(0, 14):
            a = t0 + v * visit_s
            if a > 400:
                break
            seq.append(f"{(li * C // 4 + v) % C}@{a:.0f}")
        print(f"  voie {L} (visite {visit_s:.1f} s) : bloc@début " + " ".join(seq))
    res = run_one({"opt": "b", "C": 16, "loss": "trace:S", "seed": 1000, "t0": t0, "f_d": f_d,
                   "profile": profile, "horizon": 400.0, "max_horizon": 400.0, "curve": True})
    order = np.argsort(res["block_dec"])
    print("Décodage simulé (modèle S, option b) : " + " ".join(f"{b}@{res['block_dec'][b]:.0f}" for b in order))
    print("Réel : instants des chunks 1..16 (horloge trace 1) : " + " ".join(f"{x:.0f}" for x in cal["real_chunk_times"]))
    # Contrôle du modèle de carrousel (ordre P0, 119,10 Hz) contre le bilan émetteur : le bloc en
    # cours après 374,6 s d'émission ne dépend que de cette durée, PAS de t0.
    elapsed = 374.6
    cur = []
    for li, L in enumerate(LANES):
        rate = TILES * f_d / HOLD[L] * 15 / 16 / 8
        cur.append(f"{L} {(li * C // 4 + int(elapsed * rate // g.V)) % C}")
    print(f"Bloc en cours après {elapsed} s d'émission (modèle) : " + ", ".join(cur)
          + " ; bilan émetteur data/m3_essai2_tx.json : B 6, H 0, V 4, D 8 (contrôle du carrousel, indépendant de t0)")


def main():
    sys.stdout.reconfigure(encoding="utf-8")
    load_overhead()
    ap = argparse.ArgumentParser()
    ap.add_argument("mode", choices=["calibrate", "campaign", "funnel", "tail", "tailgrid"])
    ap.add_argument("--seeds", type=int, default=20)
    ap.add_argument("--jobs", type=int, default=max(1, (os.cpu_count() or 2) - 4))
    ap.add_argument("--C", default="16")
    ap.add_argument("--opts", default="a,b,h,c,d1,d2,e,f4")
    ap.add_argument("--losses", default="iid:0,iid:0.01,iid:0.02,iid:0.05,iid:0.1,iid:0.2,state:0.05,state:0.1")
    ap.add_argument("--tag", default="main")
    ap.add_argument("--trace2-offset", type=float, default=None,
                    help="décale la trace 2 du profil (s) ; défaut : valeur du profil")
    ap.add_argument("--offsets", default="99.0,101.4", help="tailgrid : décalages de la trace 2 (s)")
    ap.add_argument("--t0s", default="-4,-3,-2,-1,0,1,2,3,4", help="tailgrid : valeurs de t0 (s)")
    args = ap.parse_args()
    os.makedirs(OUT, exist_ok=True)
    if args.mode == "calibrate":
        calibrate(args)
    elif args.mode == "funnel":
        funnel(args)
    elif args.mode == "tail":
        tail(args)
    elif args.mode == "tailgrid":
        tailgrid(args)
    else:
        campaign(args)


if __name__ == "__main__":
    main()
