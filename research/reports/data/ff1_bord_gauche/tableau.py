# Tableaux du rapport FF1_bord_gauche.md, recalculés à partir des pièces de ff1-edge
# (bibliothèque standard seulement). Usage : python -I -X utf8 tableau.py <dossier ff1-edge>
import csv
import math
import sys

# Sortie en LF même sous Windows (règle du dépôt : fichiers nouveaux en LF).
sys.stdout.reconfigure(newline=chr(10))

d = sys.argv[1]


def rows(name):
    return list(csv.DictReader(open(f"{d}/{name}", encoding="utf-8")))


def fl(x):
    try:
        return float(x)
    except (TypeError, ValueError):
        return float("nan")


Z = rows("zones_fines.csv")
nx = max(int(r["zx"]) for r in Z) + 1
ny = max(int(r["zy"]) for r in Z) + 1


def agg(sel, key, wkey=None):
    if wkey is None:
        # Mesures de l'état (moyenne des observations) : pondérées par les cellules de l'état.
        etat = key.startswith("etat_") or key in ("mi_locale", "gmi_table_globale", "seuil_local")
        wkey = "etat_cellules" if etat else "obs_cellules"
    num = den = 0.0
    for r in Z:
        if not sel(r):
            continue
        v, w = fl(r[key]), fl(r[wkey])
        if math.isnan(v) or math.isnan(w):
            continue
        num += v * w
        den += w
    return num / den if den else float("nan")


def col8(k):
    return lambda r: int(r["zx"]) * 8 // nx == k


print("## Par colonne de zones (8 colonnes de 175 cellules, moyennes pondérées des zones fines)")
keys = [
    ("obs_ber", "erreur dure (obs.)", 100, "%"),
    ("etat_ber", "erreur dure (état)", 100, "%"),
    ("etat_ber_seuil_local", "id. meilleur seuil local", 100, "%"),
    ("ber_recale", "id. décalage local optimal", 100, "%"),
    ("mi_locale", "IM locale (bit)", 1, ""),
    ("gmi_table_globale", "GMI table globale", 1, ""),
    ("diaphonie_h", "diaphonie horizontale", 1, ""),
    ("diaphonie_v", "diaphonie verticale", 1, ""),
    ("gain_bit", "gain d'un bit (codes)", 1, ""),
    ("bruit_residuel", "écart résiduel (codes)", 1, ""),
    ("snr_gain_bruit", "gain / écart", 1, ""),
    ("noir_brut", "noir (voisines noires)", 1, ""),
    ("blanc_brut", "blanc (voisines blanches)", 1, ""),
    ("brut0_moy", "moyenne brute bit 0", 1, ""),
    ("brut1_moy", "moyenne brute bit 1", 1, ""),
    ("souple0_moy", "souple bit 0", 1, ""),
    ("souple1_moy", "souple bit 1", 1, ""),
    ("sat_haut", "saturées hautes", 100, "%"),
]
print("| Mesure | " + " | ".join(f"zx = {k}" for k in range(8)) + " |")
print("|---|" + "---|" * 8)
for key, label, mul, unit in keys:
    vals = [agg(col8(k), key) * mul for k in range(8)]
    fmt = (lambda v: f"{v:.2f}") if unit == "%" else (lambda v: f"{v:.3f}")
    print(f"| {label}{' (' + unit + ')' if unit else ''} | " + " | ".join(fmt(v).replace(".", ",") for v in vals) + " |")

print()
print("## Gauche (zx = 0) contre reste, ensemble")
for name, sel in (("gauche", col8(0)), ("reste", lambda r: int(r["zx"]) * 8 // nx != 0), ("tout", lambda r: True)):
    print(name, " ".join(f"{k}={agg(sel, k):.5f}" for k in ("repro_ber", "obs_ber", "etat_ber", "etat_ber_seuil_local", "ber_recale", "mi_locale", "gmi_table_globale")))

print()
print("## Colonnes de cellules (H6)")
C = rows("colonnes.csv")
b = [fl(r["etat_ber"]) for r in C]
print("64 premières (‰) :", " ".join(f"{1000 * x:.0f}" for x in b[:64]))
print("par 16 colonnes jusqu'à 400 (‰) :", " ".join(f"{1000 * sum(b[i:i + 16]) / 16:.0f}" for i in range(0, 400, 16)))
diffs = [abs(b[i + 1] - b[i]) for i in range(1, 200)]
print("plus grande marche entre colonnes voisines 1..200 (‰) :", f"{1000 * max(diffs):.1f}", "à cx =", 1 + diffs.index(max(diffs)))
print("dernières 16 (‰) :", " ".join(f"{1000 * x:.0f}" for x in b[-16:]))

print()
print("## Variantes (blocs perdus, %)")
try:
    V = rows("variantes.csv")
except FileNotFoundError:
    V = []
codes = sorted({r["code"] for r in V})
names = []
for r in V:
    if r["variante"] not in names:
        names.append(r["variante"])
print("| Variante | " + " | ".join(f"code {c}" for c in codes) + " | GMI |")
print("|---|" + "---|" * (len(codes) + 1))
for n in names:
    rr = {r["code"]: r for r in V if r["variante"] == n}
    g = next((fl(r["gmi"]) for r in rr.values() if not math.isnan(fl(r["gmi"]))), float("nan"))
    print(f"| {n} | " + " | ".join(f"{fl(rr[c]['perdus_pct']):.3f} ({rr[c]['perdus']} / {rr[c]['blocs']})".replace(".", ",") for c in codes) + f" | {g:.4f} |".replace(".", ","))
try:
    VZ = rows("variantes_zones.csv")
    print()
    print("## GMI par colonne de zones (premier code, 1 cellule sur 4)")
    for n in names:
        print(f"| {n} | " + " | ".join(f"{fl(r['gmi_echantillon']):.3f}".replace(".", ",") for r in VZ if r["variante"] == n) + " |")
except FileNotFoundError:
    pass
