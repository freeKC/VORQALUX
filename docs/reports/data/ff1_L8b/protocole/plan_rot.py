"""Plan dos à dos de la campagne de correction (lot L8b) : à chaque tour, chaque vitesse, chaque
réglage une fois ; l'ordre des réglages tourne d'un cran à chaque tour (aucun réglage toujours
premier ou dernier).

Usage : plan_rot.py SORTIE PREFIXE TOURS REGLAGE...
  REGLAGE : nom:binaire:fils_front:vitesses[:options séparées par des virgules]
            vitesses séparées par « / » (ex. 1/1.25/1.5/2)
Ex. : plan_rot.py plan.txt c 8 c3P:bin_corr:3:1/1.5:--pin,p-cores,--read-ahead,32
"""
import sys

out, prefix, tours = sys.argv[1], sys.argv[2], int(sys.argv[3])
BIN = {
    "bin_avant": "D:/dev/VORQALUX/work/ff1/L8b/bin_avant/vorqalux.exe",
    "bin_corr": "D:/dev/VORQALUX/work/ff1/L8b/corrections/bin_corr/vorqalux.exe",
}
cfgs = []
for c in sys.argv[4:]:
    parts = c.split(":")
    name, binary, ff, speeds = parts[0], parts[1], parts[2], parts[3].split("/")
    opts = parts[4].replace(",", " ") if len(parts) > 4 else ""
    cfgs.append((name, BIN[binary], ff, speeds, opts))
all_speeds = sorted({float(s) for c in cfgs for s in c[3]})
n = 0
with open(out, "w", encoding="utf-8", newline="\n") as f:
    for t in range(1, tours + 1):
        k = (t - 1) % len(cfgs)
        order = cfgs[k:] + cfgs[:k]
        for sp in all_speeds:
            for name, exe, ff, speeds, opts in order:
                s = next((x for x in speeds if float(x) == sp), None)
                if s is None:
                    continue
                tag = s.replace(".", "")
                f.write(f"{prefix}_{name}_x{tag}_{t:02d} {exe} {s} {ff} {opts}".rstrip() + "\n")
                n += 1
print(n, "essais")
