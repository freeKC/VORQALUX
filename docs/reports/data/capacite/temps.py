"""Budget de capacité, partie « temps » : mélange des états par l'obturateur déroulant mesuré sur
F-r3 (REJEU, `ff1-labreplay ff1-cap`, pièce temps_bandes.csv) et CALCUL de ce qu'il resterait à
tenue 5 (24 états/s) et 4 (30 états/s), et au-delà de 30 états/s.

Usage :
  python -I -X utf8 temps.py <sortie ff1-cap> <images.csv du produit> <dossier capacite>
Écrit : temps_images.csv (une ligne par image : poids des états c−1 … c+2 en haut, au milieu et en
bas de la zone de données), temps_tenues.csv, temps_information.csv, temps_dispersion.csv,
temps.txt (LF).

Modèle du CALCUL (hypothèses écrites dans temps.txt) :
  - une rangée de cellules voit, pendant une fenêtre efficace E (pose de 8 ms élargie par la
    réponse de l'écran), la moyenne des états affichés ; transitions instantanées sinon ;
  - le décalage temporel entre le haut et le bas de la zone (balayage de l'écran moins défilement
    du capteur) vaut ρ, déduit de la pente mesurée du poids dans les images partielles ;
  - la phase entre écran et caméra est uniforme (dérive lente ; elle ne l'est PAS sur une rafale
    courte : à tenue 4, elle est quasi figée pendant toute la rafale) ;
  - pour l'information : états binaires indépendants ; bruit gaussien d'écart-type total σ
    (relatif au contraste), soit indépendant d'une observation à l'autre, soit scindé en un
    bruit d'une image à l'autre σ_t et une part fixe σ_f commune aux observations d'un même état
    (ce que mesure le § 2.2 du rapport) ; poids de mélange connus du récepteur (date de la
    rangée) ; décodeurs : effacement des mélanges, état dominant, treillis à poids connus.
"""

import bisect
import csv
import math
import random
import sys
from pathlib import Path

T_FRAME = 1000.0 / 30.0  # ms (frame_duration_ns 33 333 000 dans frames.jsonl)
REFRESH = 1000.0 / 120.0  # ms (119,99988 Hz dans tx_log.jsonl)


def lire(p):
    with open(p, encoding="utf-8", newline="") as f:
        return list(csv.DictReader(f))


def ecrire(p, rows):
    with open(p, "w", encoding="utf-8", newline="\n") as f:
        w = csv.DictWriter(f, fieldnames=list(rows[0].keys()), lineterminator="\n")
        w.writeheader()
        for r in rows:
            w.writerow({k: (f"{v:.5g}" if isinstance(v, float) else v) for k, v in r.items()})


def fl(x):
    try:
        return float(x)
    except (TypeError, ValueError):
        return float("nan")


# ------------------------------------------------------------------ mesure (REJEU)

def poids_images(cap):
    """Par image : poids normalisés des états c−1 … c+2 par bande de rangées."""
    rows = lire(cap / "temps_bandes.csv")
    img = {}
    for r in rows:
        if fl(r["cellules"]) < 500:
            continue
        a = [fl(r[k]) for k in ("alpha_m1", "alpha_0", "alpha_p1", "alpha_p2")]
        if not all(math.isfinite(x) for x in a):
            continue
        s = sum(a)
        if s <= 1.0:
            continue
        img.setdefault(int(r["image"]), {"c": int(r["compteur"]), "ts": r["ts_ns"], "b": []})
        img[int(r["image"])]["b"].append((int(r["bande"]), [x / s for x in a], s,
                                          fl(r["ecart_residuel"])))
    return img


def resume_images(img):
    out = []
    for k in sorted(img):
        bands = sorted(img[k]["b"])
        if len(bands) < 10:
            continue
        def at(frac):
            i = min(int(frac * (len(bands) - 1) + 0.5), len(bands) - 1)
            return bands[i][1]
        top, mid, bot = at(0.0), at(0.5), at(1.0)
        pure = all(max(b[1]) >= 0.95 for b in bands)
        frac_pure = sum(1 for b in bands if max(b[1]) >= 0.95) / len(bands)
        out.append({
            "image": k, "compteur": img[k]["c"], "pure": int(pure),
            "bandes_pures": frac_pure,
            **{f"haut_{n}": top[i] for i, n in enumerate(("m1", "0", "p1", "p2"))},
            **{f"milieu_{n}": mid[i] for i, n in enumerate(("m1", "0", "p1", "p2"))},
            **{f"bas_{n}": bot[i] for i, n in enumerate(("m1", "0", "p1", "p2"))},
            "contraste_milieu": bands[len(bands) // 2][2],
            "ecart_residuel_milieu": bands[len(bands) // 2][3],
        })
    return out


# ------------------------------------------------------------------ CALCUL

def chevauchement(a0, a1, b0, b1):
    return max(0.0, min(a1, b1) - max(a0, b0))


def bornes(motif, phi, n_states):
    """Débuts des états (ms) pour un motif de tenues répété (rafraîchissements par état)."""
    t = [phi]
    for n in range(n_states):
        t.append(t[-1] + motif[n % len(motif)] * REFRESH)
    return t


def fenetres(t, e_eff):
    """Pour chaque image (début k·T_FRAME, fenêtre e_eff) : (état n, poids sur n, poids sur n+1)."""
    out = []
    k = 0
    while True:
        t0 = k * T_FRAME
        if t0 + e_eff > t[-1]:
            break
        if t0 >= t[0]:
            n = bisect.bisect_right(t, t0) - 1
            w0 = chevauchement(t0, t0 + e_eff, t[n], t[n + 1]) / e_eff
            out.append((n, w0, 1.0 - w0))
        k += 1
    return out


def couverture(motif, e_eff, rho, n_phase=40, n_rows=11, n_states=120):
    """Fractions (état, rangée) : vu au moins une fois proprement (≥ 95 % de la fenêtre dans
    l'état), vu seulement en mélange, jamais vu ; moyenne sur la phase et la hauteur (la
    rangée du bas est décalée de rho ms par rapport à celle du haut)."""
    period = sum(motif) * REFRESH
    clean = mixed = unseen = tot = 0
    for ip in range(n_phase):
        phi = (ip + 0.5) / n_phase * period
        for ir in range(n_rows):
            t = bornes(motif, phi + rho * ir / (n_rows - 1), n_states)
            best = [0.0] * (n_states + 1)
            for n, w0, w1 in fenetres(t, e_eff):
                best[n] = max(best[n], w0)
                best[n + 1] = max(best[n + 1], w1)
            for n in range(5, n_states - 5):
                tot += 1
                if best[n] >= 0.95:
                    clean += 1
                elif best[n] > 0.0:
                    mixed += 1
                else:
                    unseen += 1
    return clean / tot, mixed / tot, unseen / tot


MODES = ("efface", "dominant", "traite")


def info_rangee(motif, e_eff, phi, sig_t, sig_f, n_states, rng, mode, kdec=1.0):
    """Information par état (bits) d'une rangée, états binaires i.i.d.

    Canal VRAI : y_k = w0·(s_n + f_n) + w1·(s_(n+1) + f_(n+1)) + t_k, où f_n ~ N(0, sig_f) est
    une part fixe propre à l'état n (commune à toutes les observations qui le voient : diaphonie
    et défauts stables) et t_k ~ N(0, sig_t) le bruit d'une image à l'autre. Avec sig_f = 0, le
    bruit est indépendant d'une observation à l'autre.

    DÉCODEUR (métrique gaussienne d'écart-type kdec·σ, σ = √(sig_t² + sig_f²), observations
    supposées indépendantes ; kdec > 1 tempère la confiance d'un décodeur qui ignore la part
    commune) : `efface` ignore les observations mélangées (pureté < 95 %, critère du
    produit) ; `dominant` attribue une observation mélangée à l'état dominant (poids 1) ;
    `traite` utilise les poids connus (w0, w1) dans un treillis à deux états.

    Estimateur : information mutuelle généralisée du décodeur (GMI, paramètre 1), bornée
    inférieurement par construction : [log2 q(y|s) − log2 q(y)] / n_states, évalués sur les MÊMES
    tirages (variance réduite ; égale à l'information mutuelle quand le décodeur est adapté)."""
    t = bornes(motif, phi, n_states + 1)
    s = [int(rng.random() < 0.5) for _ in range(n_states + 2)]
    f = [rng.gauss(0.0, sig_f) if sig_f > 0.0 else 0.0 for _ in range(n_states + 2)]
    sigma = kdec * math.sqrt(sig_t * sig_t + sig_f * sig_f)
    inv2 = 1.0 / (2.0 * sigma * sigma)
    lc = -0.5 * math.log(2 * math.pi * sigma * sigma)
    by_n = {}
    logq_ys = 0.0
    for n, w0, w1 in fenetres(t, e_eff):
        if n + 1 >= n_states:
            continue
        y = w0 * (s[n] + f[n]) + w1 * (s[n + 1] + f[n + 1]) + rng.gauss(0.0, sig_t)
        if w0 >= 0.95:
            k, d0, d1 = n, 1.0, 0.0
        elif w1 >= 0.95:
            k, d0, d1 = n + 1, 1.0, 0.0
        elif mode == "efface":
            continue
        elif mode == "dominant":
            k, d0, d1 = (n, 1.0, 0.0) if w0 >= 0.5 else (n + 1, 1.0, 0.0)
        else:
            k, d0, d1 = n, w0, w1
        by_n.setdefault(k, []).append((d0, d1, y))
        logq_ys += lc - (y - d0 * s[k] - d1 * s[k + 1]) ** 2 * inv2
    alpha = [0.5, 0.5]
    logq_y = 0.0
    for n in range(n_states):
        obs = by_n.get(n, [])
        es = []
        for sn in (0, 1):
            for sn1 in (0, 1):
                e = 0.0
                for (d0, d1, y) in obs:
                    e -= (y - d0 * sn - d1 * sn1) ** 2 * inv2
                es.append((sn, sn1, e))
        em = max(x[2] for x in es)
        nxt = [0.0, 0.0]
        for sn, sn1, e in es:
            nxt[sn1] += alpha[sn] * 0.5 * math.exp(e - em)
        z = nxt[0] + nxt[1]
        logq_y += math.log(z) + em + len(obs) * lc
        alpha = [nxt[0] / z, nxt[1] / z]
    return (logq_ys - logq_y) / math.log(2) / n_states


def info_motif(motif, e_eff, sig_t, sig_f, mode, n_phase=12, n_states=3000, seed=7, kdec=1.0):
    """Moyenne, min et max sur la phase de l'information par état (bits)."""
    rng = random.Random(seed)
    period = sum(motif) * REFRESH
    v = [info_rangee(motif, e_eff, (i + 0.5) / n_phase * period, sig_t, sig_f, n_states, rng,
                     mode, kdec)
         for i in range(n_phase)]
    return sum(v) / len(v), min(v), max(v)


KDEC = (1.0, 1.25, 1.5)


def info_best(motif, e_eff, sig_t, sig_f, mode, seed=7):
    """Comme info_motif ; si une part fixe existe, meilleur des décodeurs kdec ∈ KDEC (chacun
    réalisable : le maximum reste une borne inférieure atteignable). Renvoie (moy, min, max, kdec)."""
    best = None
    for k in (KDEC if sig_f > 0.0 else (1.0,)):
        r = info_motif(motif, e_eff, sig_t, sig_f, mode, seed=seed, kdec=k)
        if best is None or r[0] > best[0]:
            best = (*r, k)
    return best


# Contrainte sur la fenêtre efficace E (CALCUL ; hypothèses dans temps.txt).
SKEW_MS = 6.54075  # rolling_shutter_skew_ns 6 540 750 (frames.jsonl de F-r3), 2160 rangées
SY = {"haut": 1.01487, "centre": 0.97285, "bas": 0.93339}  # ff1_bord_gauche/F-r3/echelles.csv
ZONE_ROWS_SCREEN = 1600  # zone de données à M = 20 (layout.rs)


MOTIFS = [(8,), (6,), (5,), (4, 5), (4,), (3,)]


def mi_binaire(sigma, n=4001):
    """Information mutuelle (bits) d'une entrée binaire équiprobable {0, 1}, bruit gaussien σ."""
    lo, hi = -9 * sigma, 1 + 9 * sigma
    dy = (hi - lo) / (n - 1)
    c = 1.0 / (sigma * math.sqrt(2 * math.pi))
    tot = 0.0
    for j in range(n):
        y = lo + j * dy
        p0 = c * math.exp(-0.5 * (y / sigma) ** 2)
        p1 = c * math.exp(-0.5 * ((y - 1) / sigma) ** 2)
        py = 0.5 * (p0 + p1)
        for q in (p0, p1):
            if q > 1e-300:
                tot += 0.5 * q * math.log2(q / py)
    return tot * dy


def sigma_equivalent(mi):
    """σ (relatif au contraste) d'un canal binaire gaussien d'information `mi` (bissection)."""
    a, b = 0.01, 3.0
    for _ in range(60):
        m = 0.5 * (a + b)
        if mi_binaire(m) > mi:
            a = m
        else:
            b = m
    return 0.5 * (a + b)


def nom(motif):
    return "/".join(str(x) for x in motif)


def main():
    cap, images_csv, dcap = Path(sys.argv[1]), Path(sys.argv[2]), Path(sys.argv[3])
    lines = []
    P = lines.append
    P("# Temps : mélange mesuré (F-r3, REJEU) et CALCUL des tenues 6, 5, 4, 3")
    img = poids_images(cap)
    res = resume_images(img)
    # Une image partielle n'a de champ de décalages emprunté que si une observation propre la
    # précède (ff1-cap) ; sinon (début de rafale) sa mesure du bas de la zone ne vaut rien.
    vu_pure = False
    for r in res:
        if r["pure"]:
            vu_pure = True
            r["champ"] = "propre"
        else:
            r["champ"] = "emprunte" if vu_pure else "sans_champ_propre"
    ecrire(dcap / "temps_images.csv", res)
    pures = [r for r in res if r["pure"]]
    exclues = [r for r in res if r["champ"] == "sans_champ_propre"]
    part = [r for r in res if r["champ"] == "emprunte"]
    P(f"images mesurées {len(res)} ; pures (toutes bandes ≥ 95 % d'un état) {len(pures)} ; "
      f"partielles {len(part) + len(exclues)}, dont {len(exclues)} sans observation propre "
      f"antérieure, exclue(s) des moyennes (image(s) "
      f"{', '.join(str(r['image']) for r in exclues)})")
    # Produit : rangées propres par image.
    pr = [fl(r["rangees_propres"]) for r in lire(images_csv)]
    P(f"produit (images.csv) : images {len(pr)} ; rangées propres ≥ 0,95 : "
      f"{sum(1 for x in pr if x >= 0.95)} ; < 0,95 : {sum(1 for x in pr if x < 0.95)} ; "
      f"moyenne des partielles {sum(x for x in pr if x < 0.95) / max(1, sum(1 for x in pr if x < 0.95)):.3f}")
    # Poids dans les images partielles : état dominant en haut et en bas.
    def dom(r, where):
        ws = [r[f"{where}_{n}"] for n in ("m1", "0", "p1", "p2")]
        return ws
    if part:
        P("Images partielles : poids moyens (c−1, c, c+1, c+2) en haut / milieu / bas de la zone :")
        for where in ("haut", "milieu", "bas"):
            m = [sum(dom(r, where)[i] for r in part) / len(part) for i in range(4)]
            P(f"  {where:6s} " + " ".join(f"{x:6.3f}" for x in m))
        # Écart de poids du haut au bas (pente sur la zone).
        d = []
        for r in part:
            h, b = dom(r, "haut"), dom(r, "bas")
            i = max(range(4), key=lambda j: h[j] + b[j])
            d.append(h[i] - b[i])
        d.sort()
        P(f"  écart du poids de l'état dominant entre haut et bas : médiane {d[len(d) // 2]:.3f} "
          f"(quartiles {d[len(d) // 4]:.3f} ; {d[3 * len(d) // 4]:.3f})")
        slope = abs(d[len(d) // 2])
    else:
        slope = float("nan")
    if pures:
        m = [sum(max(dom(r, w)) for r in pures) / len(pures) for w in ("haut", "milieu", "bas")]
        P(f"Images pures : poids de l'état dominant haut / milieu / bas {m[0]:.4f} / {m[1]:.4f} / {m[2]:.4f}")
    # Bruit relatif d'une observation (modèle de la cellule).
    mz = [r for r in lire(dcap / "modele_zones.csv") if r["zx"] != "tout"]
    w = [fl(r["cellules"]) for r in mz]
    srel = math.sqrt(sum(wi * (0.5 * (fl(r["sigma_res0"]) ** 2 + fl(r["sigma_res1"]) ** 2))
                         / fl(r["contraste"]) ** 2 for wi, r in zip(w, mz)) / sum(w))
    P(f"bruit relatif d'une observation σ/contraste (moyenne quadratique pondérée, modèle linéaire "
      f"à voisinage connu) {srel:.3f}")
    cm = {(r["observations"], r["scenario"], r["M"]): fl(r["bits_par_cellule"])
          for r in lire(dcap / "capacite_m.csv")}
    sig = {"genie_lin": srel,
           "lineaire": sigma_equivalent(cm[("une_observation", "lineaire", "2")]),
           "sans": sigma_equivalent(cm[("une_observation", "sans", "2")])}
    P("σ équivalents (canal binaire gaussien de même information par observation que le modèle) : "
      + " ; ".join(f"{k} {v:.3f} ({mi_binaire(v):.3f} bit)" for k, v in sig.items()))
    st = math.sqrt(sum(wi * (0.5 * (fl(r["sigma_t0"]) ** 2 + fl(r["sigma_t1"]) ** 2))
                       / fl(r["contraste"]) ** 2 for wi, r in zip(w, mz)) / sum(w))
    P(f"bruit d'une image à l'autre σ_t/contraste (paires, moyenne quadratique pondérée) {st:.4f} ; "
      "part fixe par état σ_f = √(σ² − σ_t²) : "
      + " ; ".join(f"{k} {math.sqrt(max(v * v - st * st, 0.0)):.4f}" for k, v in sig.items()))
    # Contrainte sur E (CALCUL).
    sy = (SY["haut"] + 4 * SY["centre"] + SY["bas"]) / 6
    rows_cap = ZONE_ROWS_SCREEN * sy
    lecture = SKEW_MS * rows_cap / 2160
    P("")
    P("Contrainte sur la fenêtre efficace E (CALCUL). Hypothèses : capteur lu dans le sens des "
      "rangées de l'écran et dans le même sens que le balayage du panneau (le sens opposé donnerait "
      "ρ ≥ 11 ms, donc E > 60 ms, incompatible avec la pose de 8 ms) ; balayage du panneau sur "
      "toute la période de 8,33 ms (sans suppression) ou sur 8,0 ms (≈ 4 % de suppression "
      "verticale) ; ρ = balayage de la zone − lecture de la zone ; E = ρ / pente mesurée.")
    P(f"  zone : {ZONE_ROWS_SCREEN} rangées écran × échelle verticale moyenne {sy:.4f} = "
      f"{rows_cap:.0f} rangées capteur ; lecture {lecture:.2f} ms (défilement {SKEW_MS} ms pour 2160)")
    for scan in (REFRESH, 8.0):
        rho = scan * ZONE_ROWS_SCREEN / 2000 - lecture
        if math.isfinite(slope) and slope > 0:
            P(f"  balayage {scan:.2f} ms : ρ = {rho:.2f} ms ; E = {rho / slope:.1f} ms "
              f"(pente {slope:.3f})")
    P("")
    P("Hypothèses du CALCUL : fenêtre efficace E ∈ {8 ; 10 ; 12 ; 14} ms ; décalage haut-bas de la "
      "zone ρ = E × (écart de poids mesuré) ; phase uniforme ; poids connus du récepteur.")
    rows = []
    for e_eff in (8.0, 10.0, 12.0, 14.0):
        rho = e_eff * slope if math.isfinite(slope) else 0.0
        for motif in MOTIFS:
            cl, mx, un = couverture(motif, e_eff, rho)
            rows.append({"E_ms": e_eff, "rho_ms": rho, "tenue": nom(motif),
                         "etats_par_s": 120.0 * len(motif) / sum(motif),
                         "propre_au_moins_une_fois": cl,
                         "seulement_melange": mx, "jamais_vu": un})
    ecrire(dcap / "temps_tenues.csv", rows)
    P(f"{'E':>4s} {'ρ':>5s} {'tenue':>5s} {'états/s':>7s} {'propre':>7s} {'mélange':>7s} {'jamais':>7s}")
    for r in rows:
        P(f"{r['E_ms']:4.0f} {r['rho_ms']:5.2f} {r['tenue']:>5s} {r['etats_par_s']:7.1f} "
          f"{r['propre_au_moins_une_fois']:7.3f} {r['seulement_melange']:7.3f} {r['jamais_vu']:7.3f}")
    # Information par état et par seconde (binaire), avec et sans traitement des mélanges.
    P("")
    P("Information binaire par rangée de cellule (CALCUL, Monte-Carlo, 12 phases × 3 000 états, "
      "graine 7 ; GMI du décodeur sur les mêmes tirages) : bits par état [min ; max sur la phase], "
      "bits par seconde. Bruit « independant » : σ tiré à chaque observation ; « fixe_par_etat » : "
      "σ_t par observation + σ_f commun aux observations d'un même état (décodeur qui l'ignore, "
      "meilleur kdec). Décodeurs : efface (critère du produit), dominant, traite (poids connus).")
    configs = [("genie_lin", "independant"), ("genie_lin", "fixe_par_etat"),
               ("lineaire", "independant"), ("lineaire", "fixe_par_etat"), ("sans", "independant")]
    inf_rows = []
    for snom, bruit in configs:
        srel = sig[snom]
        s_t, s_f = (srel, 0.0) if bruit == "independant" else (st, math.sqrt(srel ** 2 - st ** 2))
        for e_eff in (8.0, 10.0, 12.0, 14.0):
            for motif in MOTIFS + [(2,)]:
                sps = 120.0 * len(motif) / sum(motif)
                for mode in MODES:
                    m, lo, hi, kd = info_best(motif, e_eff, s_t, s_f, mode)
                    inf_rows.append({"sigma": snom, "bruit": bruit, "sigma_rel": srel,
                                     "sigma_t": s_t, "sigma_f": s_f, "E_ms": e_eff,
                                     "tenue": nom(motif), "etats_par_s": sps, "decodeur": mode,
                                     "kdec": kd, "bits_par_etat": m, "min_phase": lo,
                                     "max_phase": hi, "bits_par_s": m * sps,
                                     "bits_par_s_pire_phase": lo * sps})
                    P(f"  σ {snom:9s} {bruit:13s} E {e_eff:4.0f} tenue {nom(motif):>5s} "
                      f"({sps:5.1f} états/s) {mode:8s} : {m:.3f} [{lo:.3f} ; {hi:.3f}] bit/état "
                      f"(kdec {kd}), {m * sps:6.2f} bit/s")
    ecrire(dcap / "temps_information.csv", inf_rows)
    # Dispersion de Monte-Carlo (graines 7 à 11), récepteur linéaire, E = 10 ms.
    P("")
    P("Dispersion de Monte-Carlo (graines 7 à 11 ; σ lineaire ; E = 10 ms) : [min ; max] sur les "
      "graines de la moyenne de phase et de la pire phase, et du rapport à la tenue 6 (même graine)")
    disp = []
    for bruit in ("independant", "fixe_par_etat"):
        srel = sig["lineaire"]
        s_t, s_f = (srel, 0.0) if bruit == "independant" else (st, math.sqrt(srel ** 2 - st ** 2))
        base = {}
        for seed in range(7, 12):
            base[seed] = info_best((6,), 10.0, s_t, s_f, "traite", seed=seed)[0] * 20.0
        for motif in [(5,), (4, 5), (4,)]:
            sps = 120.0 * len(motif) / sum(motif)
            for mode in ("efface", "traite"):
                v = [info_best(motif, 10.0, s_t, s_f, mode, seed=seed) for seed in range(7, 12)]
                rm = [x[0] * sps / base[sd] for x, sd in zip(v, range(7, 12))]
                rp = [x[1] * sps / base[sd] for x, sd in zip(v, range(7, 12))]
                disp.append({"bruit": bruit, "tenue": nom(motif), "decodeur": mode,
                             "moyenne_min": min(x[0] for x in v), "moyenne_max": max(x[0] for x in v),
                             "pire_min": min(x[1] for x in v), "pire_max": max(x[1] for x in v),
                             "rapport_t6_min": min(rm), "rapport_t6_max": max(rm),
                             "rapport_t6_pire_min": min(rp), "rapport_t6_pire_max": max(rp)})
                d = disp[-1]
                P(f"  {bruit:13s} tenue {nom(motif):>4s} {mode:7s} : moyenne [{d['moyenne_min']:.3f} ; "
                  f"{d['moyenne_max']:.3f}] ; pire phase [{d['pire_min']:.3f} ; {d['pire_max']:.3f}] ; "
                  f"rapport à la tenue 6 [{d['rapport_t6_min']:.3f} ; {d['rapport_t6_max']:.3f}], "
                  f"pire phase [{d['rapport_t6_pire_min']:.3f} ; {d['rapport_t6_pire_max']:.3f}]")
    ecrire(dcap / "temps_dispersion.csv", disp)
    txt = "\n".join(lines) + "\n"
    (dcap / "temps.txt").write_text(txt, encoding="utf-8", newline="\n")
    print(txt)


if __name__ == "__main__":
    main()
