# Analyse des pièces des quatre rafales (zones_etats.csv, observations.csv, frames.csv) : stabilité
# temporelle du bord gauche, dépendance à la rangée de zones, au type d'image.
import csv, sys, statistics as S

# Sortie en LF même sous Windows (règle du dépôt : fichiers nouveaux en LF).
sys.stdout.reconfigure(newline=chr(10))
from collections import defaultdict
base = sys.argv[1]
out = []
for r in (1, 2, 3, 4):
    d = f"{base}/F-r{r}/diag"
    zs = defaultdict(lambda: [0, 0])          # (zx, zy) -> n, e
    per = defaultdict(lambda: defaultdict(lambda: [0, 0]))  # compteur -> zx -> n,e
    for row in csv.DictReader(open(f"{d}/zones_etats.csv", encoding="utf-8")):
        c, zx, zy = int(row["compteur"]), int(row["zx"]), int(row["zy"])
        n, e = int(row["cellules_observees"]), int(row["erreurs"])
        zs[(zx, zy)][0] += n; zs[(zx, zy)][1] += e
        per[c][zx][0] += n; per[c][zx][1] += e
    cs = sorted(per)
    # Quartiles temporels : erreur colonne 0, colonne 1, reste (zx 1..7), centre (zx 3,4).
    q = len(cs) // 4
    for k in range(4):
        part = cs[k * q:(k + 1) * q] if k < 3 else cs[3 * q:]
        def ber(zxs):
            n = sum(per[c][z][0] for c in part for z in zxs); e = sum(per[c][z][1] for c in part for z in zxs)
            return e / n if n else float("nan")
        out.append((f"F-r{r}", "quartile", k + 1, len(part), ber([0]), ber([1]), ber(range(1, 8)), ber([3, 4])))
    # Par rangée de zones : excès gauche.
    for zy in range(5):
        n0, e0 = zs[(0, zy)]; nr = sum(zs[(z, zy)][0] for z in range(1, 8)); er = sum(zs[(z, zy)][1] for z in range(1, 8))
        out.append((f"F-r{r}", "rangee", zy, 0, e0 / n0, zs[(1, zy)][1] / zs[(1, zy)][0], er / nr, float("nan")))
    # Corrélation état par état : erreur gauche contre erreur du reste.
    xs = [per[c][0][1] / per[c][0][0] for c in cs if per[c][0][0] > 0]
    ys = [sum(per[c][z][1] for z in range(1, 8)) / max(1, sum(per[c][z][0] for z in range(1, 8))) for c in cs if per[c][0][0] > 0]
    rr = S.correlation(xs, ys) if len(xs) > 2 else float("nan")
    ratio = [x / y for x, y in zip(xs, ys) if y > 0]
    out.append((f"F-r{r}", "etats", len(xs), 0, S.median(xs), S.pstdev(xs), S.median(ys), rr))
    out.append((f"F-r{r}", "rapport_gauche_reste", len(ratio), 0, S.median(ratio), min(ratio), max(ratio), float("nan")))
w = csv.writer(sys.stdout, lineterminator="\n")
w.writerow(["rafale", "coupe", "k", "etats", "ber_zx0", "ber_zx1_ou_et", "ber_reste", "ber_centre_ou_corr"])
for o in out:
    w.writerow([o[0], o[1], o[2], o[3]] + [f"{x:.5f}" if isinstance(x, float) else x for x in o[4:]])
