"""Mise en forme des sorties `vq_fast_bench realtime` (JSON) : une ligne par passe.
Usage : python -I -X utf8 resume_rt.py DOSSIER > realtime.csv
"""
import json, sys, pathlib
print("passe,vitesse,fronts,egaliseur,tenu,etats_perdus,blocs_decodes,blocs_affiches,images_retirees,"
      "copie_p50,copie_p95,attente_entree_p95,front_p50,front_p95,attente_ordre_p95,attente_etal_p95,"
      "etal_p50,etal_p95,attente_ldpc_p95,ldpc_p50,ldpc_p95,etat_p50,etat_p95,fils_occupes,"
      "occupation_fronts,occupation_etal,occupation_ldpc")
for p in sorted(pathlib.Path(sys.argv[1]).glob("realtime_*.json")):
    j = json.loads(p.read_text(encoding="utf-8"))
    pr, l = j["parametres"], j["latency_ms"]
    g = lambda k, q: l[k][q] if l[k] else float("nan")
    tb = j["thread_busy"]
    def occ(pref):
        return sum(t["busy_fraction"] for t in tb if t["name"].startswith(pref))
    print(f"{p.stem.replace('realtime_','')},{pr['speed']},{pr['threads'][0]},{int(pr['egaliseur_voisinage'])},"
          f"{int(j['realtime_held'])},{j['states_lost']},{j['blocks_decoded']},{j['blocks_shown']},"
          f"{j['evicted_predicted_covered']},{g('copy','p50'):.2f},{g('copy','p95'):.2f},"
          f"{g('input_wait','p95'):.2f},{g('front','p50'):.1f},{g('front','p95'):.1f},"
          f"{g('front_order_wait','p95'):.1f},{g('calib_wait','p95'):.1f},{g('calib','p50'):.1f},"
          f"{g('calib','p95'):.1f},{g('ldpc_wait','p95'):.1f},{g('ldpc','p50'):.1f},{g('ldpc','p95'):.1f},"
          f"{g('state_total','p50'):.1f},{g('state_total','p95'):.1f},{j['busy_threads_equivalent']:.2f},"
          f"{occ('vq-ff1-front'):.2f},{occ('vq-ff1-etal'):.2f},{occ('vq-ff1-ldpc'):.2f}")
