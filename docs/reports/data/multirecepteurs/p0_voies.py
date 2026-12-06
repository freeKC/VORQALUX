"""P0 vu comme un signal à couches : réception par voie (B, H, V, D) dans l'essai M3 n° 2.

Lit les traces physiques du récepteur (docs/reports/data/m3_essai2_trace_*.jsonl, une ligne
« progress » par seconde et par voie, compteurs CUMULÉS depuis le début de chaque trace) et le
bilan de l'émetteur (m3_essai2_tx.json). Écrit p0_voies.csv (par trace et par voie) et imprime
le CALCUL « récepteur limité à la voie B » avec ses hypothèses.

Usage : python -I -X utf8 docs/reports/data/multirecepteurs/p0_voies.py [--out DIR]
Nature : MESURE (compteurs des traces) pour les taux par capture ; CALCUL pour la voie B seule.

Corrections après relecture : (1) la colonne « secondes stables » (secondes choisies sur le taux
d'échec de la voie B elle-même, donc circulaire) est retirée ; (2) le seuil de perte tolérée
emploie (K + 2) / (K + R), conformément à l'hypothèse « K + 2 symboles » ; (3) les deux
hypothèses du CALCUL de durée sont signalées comme rejetée (pertes indépendantes : addendum de
M3_physique_essai2.md) et périmée (carrousel séquentiel 0.1.0 : ADR 0010) ; seule la borne basse,
qui ne dépend que du débit émis sur B, ne dépend ni de l'ordonnancement ni du modèle de pertes.
Les taux par capture mêlent échelle spatiale et cadence (B à 10 états/s, ≈ 3 captures par état ;
H, V, D à 20 états/s, ≈ 1,5 capture par état) : ils ne séparent pas l'effet des couches.
"""

import csv
import json
import math
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
DATA = os.path.normpath(os.path.join(HERE, ".."))
TRACES = [
    ("avant_arret", os.path.join(DATA, "m3_essai2_trace_avant_arret.jsonl")),
    ("apres_reprise", os.path.join(DATA, "m3_essai2_trace_apres_reprise.jsonl")),
]
TX = os.path.join(DATA, "m3_essai2_tx.json")
LANES = ["B", "H", "V", "D"]

# Paramètres de l'essai (M3_physique_essai2.md, m3_essai2_tx.json).
FILE_BYTES = 4_194_304
C = 16  # chunks
K = 1025  # symboles sources par bloc
R = 257  # réparations par visite (ceil(K/4))
FRAGS = 8  # paquets (fragments) par symbole de 256 octets
TILES = 18  # paquets par état et par voie


def load(path):
    rows = []
    with open(path, encoding="utf-8") as f:
        for line in f:
            d = json.loads(line)
            if d.get("event") == "progress":
                rows.append(d)
    return rows


def per_lane_series(rows):
    """{lane: [(t_s, valid, fail)]} (cumulés) ; t depuis le début de la trace."""
    out = {ln: [] for ln in LANES}
    for d in rows:
        ln = d.get("lane")
        if ln in out:
            out[ln].append((d["monotonic_ns"] / 1e9, d["packets_valid"], d["rs_failures"]))
    return out


def wilson(k, n, z=1.96):
    if n == 0:
        return (float("nan"), float("nan"))
    p = k / n
    den = 1 + z * z / n
    c = (p + z * z / (2 * n)) / den
    h = z * math.sqrt(p * (1 - p) / n + z * z / (4 * n * n)) / den
    return (c - h, c + h)


def main():
    out_dir = HERE
    if "--out" in sys.argv:
        out_dir = sys.argv[sys.argv.index("--out") + 1]
    tx = json.load(open(TX, encoding="utf-8"))
    st = tx["stats"]
    elapsed = st["elapsed_s"]
    emitted = {ln["lane"]: ln["packets"] for ln in st["lanes"]}
    states_per_s = {ln["lane"]: ln["states_per_s"] for ln in st["lanes"]}
    print(f"Émetteur : {elapsed:.1f} s ; paquets émis par voie {emitted}")
    print("  paquets émis par seconde : "
          + ", ".join(f"{k} {v / elapsed:.1f}" for k, v in emitted.items()))
    rows_out = []
    for name, path in TRACES:
        series = per_lane_series(load(path))
        for ln in LANES:
            s = series[ln]
            t0, t1 = s[0][0], s[-1][0]
            v, f = s[-1][1], s[-1][2]
            n = v + f
            lo, hi = wilson(f, n)
            rows_out.append({
                "trace": name, "voie": ln, "duree_s": round(t1 - t0, 1),
                "paquets_valides": v, "echecs_rs_crc": f,
                "echec_par_capture": round(f / n, 4) if n else "",
                "echec_ic95_blocs_lo": round(lo, 4), "echec_ic95_blocs_hi": round(hi, 4),
                "valides_par_s": round(v / (t1 - t0), 1) if t1 > t0 else "",
                "emis_par_s": round(emitted[ln] / elapsed, 1),
                "etats_par_s": round(states_per_s[ln], 2),
            })
    path = os.path.join(out_dir, "p0_voies.csv")
    with open(path, "w", encoding="utf-8", newline="\n") as f:
        w = csv.DictWriter(f, fieldnames=list(rows_out[0].keys()), lineterminator="\n")
        w.writeheader()
        w.writerows(rows_out)
    for r in rows_out:
        print(r)

    # --- CALCUL : récepteur limité à la voie B -------------------------------------------
    b_pkt_s = emitted["B"] / elapsed  # paquets émis par seconde sur B
    sym_s = b_pkt_s / FRAGS  # symboles de 256 o par seconde sur B
    manifest = 16 / 15  # un créneau sur 16 porte le manifeste (t05_optical.rs)
    t_visit = (K + R) * FRAGS / b_pkt_s * manifest  # une visite de bloc sur B
    t_seq = C * t_visit  # carrousel séquentiel 0.1.0 : chaque bloc visité une fois
    t_lower = C * K * FRAGS / b_pkt_s * manifest  # borne basse : K symboles par bloc
    need = (K + 2) / (K + R)  # part des symboles d'une visite qui doit aboutir (K + 2)
    p_max = 1 - need ** (1 / FRAGS)  # perte par paquet ÉMIS tolérée en une visite
    print()
    print("CALCUL voie B seule (hypothèses : carrousel séquentiel 0.1.0, ESI 0..K-1 + R "
          "réparations propres à la voie, symbole perdu si un de ses 8 fragments manque, pertes "
          "par paquet émis indépendantes, RaptorQ décodable avec K symboles + 2) :")
    print("  ATTENTION : pertes indépendantes REJETÉES par l'addendum de M3_physique_essai2.md ; "
          "carrousel séquentiel 0.1.0 PÉRIMÉ (ADR 0010) ; la borne basse ne dépend que du débit "
          "émis sur B.")
    print(f"  symboles/s sur B : {sym_s:.2f} ; visite d'un bloc : {t_visit:.1f} s")
    print(f"  perte par paquet émis tolérée en une visite : {p_max:.4f} "
          f"(il faut {K + 2} symboles sur {K + R})")
    print(f"  durée carrousel séquentiel (16 visites) : {t_seq:.0f} s -> "
          f"{FILE_BYTES / 1024 / t_seq:.2f} Kio/s")
    print(f"  borne basse (K symboles par bloc, sans perte) : {t_lower:.0f} s -> "
          f"{FILE_BYTES / 1024 / t_lower:.2f} Kio/s")
    calc_path = os.path.join(out_dir, "p0_voie_b_seule_calcul.txt")
    with open(calc_path, "w", encoding="utf-8", newline="\n") as f:
        f.write("CALCUL voie B seule, essai M3 n° 2 (fichier 4 Mio, C=16, K=1025, R=257)\n")
        f.write("Hypothèses : carrousel séquentiel 0.1.0 (PÉRIMÉ : ADR 0010) ; pertes par paquet "
                "émis indépendantes (REJETÉES par l'addendum de M3_physique_essai2.md) ; symbole "
                "perdu si un de ses 8 fragments manque ; RaptorQ décodable avec K + 2 symboles ; "
                "manifeste sur 1 créneau de 16.\n")
        f.write("La borne basse ne dépend que du débit émis sur B (ni ordonnancement ni pertes) : "
                "c'est un PLAFOND de débit pour un récepteur limité à B dans cette configuration.\n")
        f.write(f"paquets B émis par s (bilan émetteur) : {b_pkt_s:.2f}\n")
        f.write(f"symboles B par s : {sym_s:.3f}\n")
        f.write(f"visite d'un bloc sur B (manifeste 1/16 compris) : {t_visit:.1f} s\n")
        f.write(f"perte par paquet émis tolérée en une visite (K + 2 symboles sur K + R) : {p_max:.4f}\n")
        f.write(f"durée carrousel séquentiel (16 visites ; ordre de grandeur sous les deux "
                f"hypothèses ci-dessus, ne vaut ni pour la trace réelle ni pour l'émetteur actuel) : "
                f"{t_seq:.0f} s ; utile {FILE_BYTES / 1024 / t_seq:.2f} Kio/s\n")
        f.write(f"borne basse (plafond de débit) : {t_lower:.0f} s ; utile {FILE_BYTES / 1024 / t_lower:.2f} Kio/s\n")
        f.write("mesuré B+H+V+D (addendum de l'essai) : 4096 Kio en 363 s, 11,3 Kio/s\n")


if __name__ == "__main__":
    main()
