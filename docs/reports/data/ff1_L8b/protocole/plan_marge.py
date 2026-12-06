"""Plan de la campagne de marge (lot L8b), dos à dos : à chaque tour, chaque vitesse, chaque
réglage une fois, dans l'ordre (réglages alternés dans la même boucle).

Usage : plan_marge.py SORTIE PREFIXE TOURS VITESSES [REGLAGE...]
  VITESSES : liste séparée par des virgules (1,1.25,1.5,2,3)
  REGLAGE  : nom:binaire:fils_front[:options séparées par des virgules]
Ex. : plan_marge.py plan.txt m 5 1,2 avant:bin_avant:2 apresP:bin_final:2:--pin,p-cores
"""
import sys

out, prefix, tours, speeds = sys.argv[1], sys.argv[2], int(sys.argv[3]), sys.argv[4].split(",")
B = "D:/dev/VORQALUX/work/ff1/L8b/{}/vorqalux.exe"
cfgs = []
for c in sys.argv[5:]:
    parts = c.split(":")
    name, binary, ff = parts[0], parts[1], parts[2]
    opts = parts[3].replace(",", " ") if len(parts) > 3 else ""
    cfgs.append((name, B.format(binary), ff, opts))
with open(out, "w", encoding="utf-8", newline="\n") as f:
    for t in range(1, tours + 1):
        for s in speeds:
            for name, exe, ff, opts in cfgs:
                tag = s.replace(".", "")
                f.write(f"{prefix}_{name}_x{tag}_{t:02d} {exe} {s} {ff} {opts}".rstrip() + "\n")
print(open(out, encoding="utf-8").read().count("\n"), "essais")
