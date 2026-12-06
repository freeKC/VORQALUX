# Chiffres dérivés cités par le rapport corrigé (séance 1, A-d1-partiel).
# Entrées : best.csv, conditions.csv, tx_log.jsonl, codes_states.csv ; sortie sur stdout.
import csv, json, collections

W = "D:/dev/VORQALUX/work/lab/seance1-20261203"
A = W + "/A-d1-partiel"
K = 1024.0
best = {r["label"]: r for r in csv.DictReader(open(A + "/codes/best.csv", encoding="utf-8"))}
cond = {r["label"]: r for r in csv.DictReader(open(A + "/analyse/conditions.csv", encoding="utf-8"))}

# 1. pam8-c4 : rapport de durée sans l'état tronqué en fin d'émission.
ref = hold = 0
for line in open(W + "/A-d1/tx_log.jsonl", encoding="utf-8"):
    d = json.loads(line)
    if d.get("type") == "state" and d["cond"] == 6 and not (d["tour"] == 2 and d["state"] == 4):
        ref += d["refreshes_est"]; hold += d["hold"]
r_tool = float(cond["pam8-c4"]["tx_refresh_ratio"]); r_ok = ref / hold
f = r_tool / r_ok
b = best["pam8-c4"]
print(f"pam8-c4 : rapport outil {r_tool:.6f}, sans état tronqué {ref}/{hold} = {r_ok:.6f}, facteur {f:.6f}")
print(f"  utile {float(b['best_octet_s'])/K*f:.1f} [{float(b['best_ci_lo_states'])/K*f:.1f} ; "
      f"{float(b['best_ci_hi_states'])/K*f:.1f}] ; information {float(cond['pam8-c4']['information_bit_s'])/8192*f:.1f} ; "
      f"CRC déduit {float(b['best_octet_s'])/K*f*80/84:.1f}")

# 2. CRC de 4 octets déduit (k/8 - 4) pour les codes retenus.
for lab, kb in (("bin-c2-rs", 1008), ("bin-c3-rs", 1344), ("bin-c4-rs", 1680), ("bin-c8-rs", 210),
                ("pam4-c4-rs", 126), ("p0-c2-rs", 504), ("bin-c2", 1008)):
    u = float(best[lab]["best_octet_s"]) / K
    print(f"{lab:12s} best {u:.1f} ; CRC déduit {u*(kb-4)/kb:.1f}")
# bin-c3-rs validé (pli pair : LDPC(16128,12096) 69 blocs ; pli impair : LDPC(16128,10752) 90 blocs)
T = float(cond["bin-c3-rs"]["duration_s"])
print(f"bin-c3-rs VC : {(69*1512+90*1344)/T/K:.1f} ; CRC déduit {(69*1508+90*1340)/T/K:.1f}")

# 3. Comparaisons au critère de l'amendement 3 (bas_E > haut_F), RS dur, intervalles par états.
def rs(lab):
    c = cond[lab]; bd = float(c["blocks_displayed"]); T = float(c["duration_s"])
    return (bd*187*float(c["verified_fraction_states_ci95_lo"])/T/K, bd*187*float(c["verified_fraction_states_ci95_hi"])/T/K)
others = ["p0-c2-rs", "p1d2-c1-rs", "p1d2-c2-rs", "p1d3-c1-rs", "p1d3-c1-fins-rs",
          "mix248-equi-rs", "mix248-prop-b-rs", "mix248-prop-rs", "mix1248-prop-rs"]
for e in ("bin-c3-rs", "bin-c4-rs"):
    lo = rs(e)[0]
    print(f"RS dur {e} bas {lo:.1f} : significatif contre", [o for o in others if lo > rs(o)[1]])
