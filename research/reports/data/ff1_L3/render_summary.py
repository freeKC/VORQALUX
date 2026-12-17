"""Résumé des mesures de rendu (render.csv, render_burnN.csv) : par régime et par mode,
p50 et p99 extrêmes sur les 9 réglages, et nombre de réglages dont le p99 dépasse 66 ms.
Usage : python -I -B -X utf8 render_summary.py SORTIE.txt FICHIER.csv [FICHIER.csv ...]"""
import csv
import sys

out = open(sys.argv[1], "w", encoding="utf-8", newline="\n")
out.write("regime,mode,fils,reglages,p50_min_ms,p50_max_ms,p99_min_ms,p99_max_ms,reglages_p99_sup_66ms,max_ms,charge_avant,charge_pendant,charge_apres_min,charge_apres_max\n")
for path in sys.argv[2:]:
    rows = list(csv.DictReader(open(path, encoding="utf-8")))
    modes = []
    for r in rows:
        if r["mode"] not in modes:
            modes.append(r["mode"])
    for m in modes:
        rs = [r for r in rows if r["mode"] == m]
        p50 = [float(r["total_p50_ms"]) for r in rs]
        p99 = [float(r["total_p99_ms"]) for r in rs]
        mx = [float(r["total_max_ms"]) for r in rs]
        after = [r["load_after_pct"] for r in rs]
        after_n = [float(a) for a in after if a != "NA"]
        regime = "burn" + rs[0]["burn_threads"]
        out.write(
            f"{regime},{m},{rs[0]['threads']},{len(rs)},{min(p50):.2f},{max(p50):.2f},{min(p99):.2f},{max(p99):.2f},"
            f"{sum(1 for x in p99 if x > 66.0)},{max(mx):.2f},{rs[0]['load_before_pct']},{rs[0]['load_with_burn_pct']},"
            + (f"{min(after_n):.0f},{max(after_n):.0f}" if after_n else "NA,NA")
            + "\n"
        )
out.close()
print(open(sys.argv[1], encoding="utf-8").read())
