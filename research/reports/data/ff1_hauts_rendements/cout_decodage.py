"""CALCUL du coût de décodage LDPC en temps réel sur le téléphone, à partir des itérations
observées en REJEU (`state_codes.csv`, méthode figée) et des débits MESURÉS sur le Galaxy S24+
(`docs/reports/data/lab_seance1_20261203/telephone_softfec/speed.csv`, canal SYNTHÉTIQUE, un
fil, `bloc_lot16` = chemin produit, débrouillage et CRC compris).

Modèle (hypothèses explicites ; le résultat est une ESTIMATION, pas un majorant) :
- un lot de 16 blocs itère jusqu'à la convergence de sa voie la plus lente : on charge CHAQUE
  lot d'un état du maximum d'itérations de l'état (`iter_max`, itérations majorées ; le rejeu ne
  garde pas le maximum par lot) ; variante basse : itérations moyennes (`iter_sum / blocks`) ;
- le coût d'un lot est supposé proportionnel à n × itérations ; le débit « bit·itération » d'un
  fil est le MINIMUM, sur les trois points mesurés (seuil, +1 dB, +3 dB), de Mbit/s codés ×
  itérations moyennes du code LDPC(16128, ·) de même rendement. Ce produit n'est pas constant
  (coût fixe par bloc : il baisse aux faibles nombres d'itérations, ceux du rejeu) ; le minimum
  est le choix le plus défavorable des points mesurés, sans garantie au-delà. Les codes alignés
  n'ont pas été mesurés sur le téléphone (approximation par le code de 16 128 bits de même
  rendement ; 4/5 : moyenne de 3/4 et 5/6). Temps réel sur le téléphone : NOT RUN.

Usage : python -I -X utf8 cout_decodage.py <speed.csv arm64> <state_codes.csv> [...]
"""
import csv
import sys

REF = {"2/3": "LDPC(16128,10752)", "3/4": "LDPC(16128,12096)", "5/6": "LDPC(16128,13440)",
       "1/2": "LDPC(16128,8064)", "1/3": "LDPC(16128,5376)"}
ALIGNED = {"LDPC(18720,6240)": "1/3", "LDPC(16576,8288)": "1/2", "LDPC(18576,12384)": "2/3",
           "LDPC(16512,12384)": "3/4", "LDPC(18040,14432)": "4/5", "LDPC(19776,16480)": "5/6"}


def bitit(speed, code):
    """(minimum sur les points mesurés de Mbit/s × itérations moyennes, point retenu)."""
    pts = [(float(r["median_mbit_s"]) * float(r["mean_iter"]), r["point"]) for r in speed
           if r["code"] == code and r["decoder"].startswith("bloc_lot16")]
    return min(pts) if pts else (None, "")


def main():
    sys.stdout.reconfigure(newline="\n")  # sorties en LF, même sous Windows
    speed = list(csv.DictReader(open(sys.argv[1], encoding="utf-8")))
    rows = []
    for p in sys.argv[2:]:
        rows += [r for r in csv.DictReader(open(p, encoding="utf-8"))
                 if r["calib"] == "a-hist64x2-w8" and r["decoder"] == "entier_lot16" and r["code"] in ALIGNED]
    print("cond,code,rendement,etats,bits_codes_par_etat,iter_moy,iter_lot_majorees,lots_a_50_pct,"
          "ref_arm64,point_retenu,mbit_it_s_fil,fils_15_etats_s_iter_moy,fils_15_etats_s_iter_maj,"
          "fils_20_etats_s_iter_maj")
    keys = sorted({(r["cond"], r["code"]) for r in rows})
    for cond, code in keys:
        v = [r for r in rows if (r["cond"], r["code"]) == (cond, code)]
        n = int(v[0]["n"])
        b = int(v[0]["blocks"])
        it_mean = sum(int(r["iter_sum"]) for r in v) / (len(v) * b)
        lots = (b + 15) // 16
        it_lot = sum(int(r["iter_max"]) * lots * 16 for r in v) / (len(v) * lots * 16)
        lots50 = sum(lots for r in v if int(r["iter_max"]) >= 50) / (len(v) * lots)
        rate = ALIGNED[code]
        if rate == "4/5":
            (a, pa), (c, pc) = bitit(speed, REF["3/4"]), bitit(speed, REF["5/6"])
            ref, bi, pt = "moyenne 3/4 et 5/6", (a + c) / 2, f"{pa}/{pc}"
        else:
            ref = REF[rate]
            bi, pt = bitit(speed, ref)
        coded = b * n  # bits codés par état
        # Bits·itérations par seconde à décoder (lots complets de 16 : 16 voies par lot).
        need = lambda sps, it: lots * 16 * n * it * sps / 1e6
        print(f"{cond},\"{code}\",{rate},{len(v)},{coded},{it_mean:.2f},{it_lot:.2f},{100 * lots50:.1f},"
              f"\"{ref}\",{pt},{bi:.1f},{need(14.946, it_mean) / bi:.2f},{need(14.946, it_lot) / bi:.2f},"
              f"{need(19.958, it_lot) / bi:.2f}")


if __name__ == "__main__":
    main()
