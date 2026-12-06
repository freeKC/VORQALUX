# Occupation des fils (rapport summary.json de fast-decode --realtime) : étalonnage, somme des
# fils LDPC, somme des fronts, fils occupés (équivalent). Usage : python occupation.py DOSSIER...
import json, sys, os
print("passe,egaliseur,statut,temps_reel_tenu,etats_perdus,blocs,affiches,occupation_etalonnage,occupation_ldpc,occupation_fronts,fils_occupes")
for d in sys.argv[1:]:
    j = json.load(open(os.path.join(d, "rapport", "summary.json"), encoding="utf-8"))
    tb = j["thread_busy"]
    cal = sum(t["busy_fraction"] for t in tb if "etalonnage" in t["name"])
    ldpc = sum(t["busy_fraction"] for t in tb if "ldpc" in t["name"])
    front = sum(t["busy_fraction"] for t in tb if "front" in t["name"])
    keys = list(j.keys())
    print(",".join(str(x) for x in [os.path.basename(d.rstrip("/")), int(bool(j.get("neighbor_eq"))), j.get("status"), j.get("realtime_held", j.get("realtime_kept")), j.get("states_lost"), j.get("blocks_decoded"), j.get("blocks_shown"), round(cal, 4), round(ldpc, 4), round(front, 4), round(j["busy_threads_equivalent"], 3)]))
