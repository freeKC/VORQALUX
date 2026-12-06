"""Plan de la séance G à la main, corrigé après relecture : volumes, groupes, durée de présence. CALCUL.

Volumes : luminance 8 bits, largeur × hauteur octets par image, images = ⌈secondes × 30⌉ + 2 (comme le
générateur de plan) ; Gio = 2³⁰ octets. Garde-fou ≤ 8 Gio non rapatriés (lab-run.sh,
--max-unpulled-gib) ; groupes ≤ 7,90 Gio (règle cumulative du plan § 2).
Durées de capture : apres_c0_registre.out § 6 (recopiées ci-dessous).

Durée de présence : fondée sur la CONDUITE MESURÉE de C0 (../c0_calage/seance/etapes.csv ; fin de séance
19 h 07, docs/reports/C0_calage.md l. 3) : conduite = durée de séance − captures − rapatriements, répartie
par prise (modèle A, retenu pour décider des coupes) ; décomposition en intervalles entre prises d'un
même groupe et en transitions de groupe (modèle B, information : les causes des transitions ne sont
pas dans les pièces). Rapatriement : prises ≥ 1 Gio entre les débits extrêmes MESURÉS de C0 sur ces
prises ; prises < 1 Gio au débit de A-m6 (720p, 0,32 Gio), la plus lente des petites prises filmées.

Usage (depuis ce dossier) : python -I apres_c0_seance.py > apres_c0_seance.out
"""
import csv
import io
import math
import os
import sys

sys.stdout.reconfigure(encoding="utf-8", newline="\n")

ICI = os.path.dirname(os.path.abspath(__file__))
with io.open(os.path.join(ICI, "..", "c0_calage", "seance", "etapes.csv"), encoding="utf-8", newline="") as f:
    ETAPES_C0 = list(csv.DictReader(f))


def hms(t):
    h, m, s = (int(x) for x in t.split(":"))
    return 3600 * h + 60 * m + s


# --- Conduite mesurée de C0 ------------------------------------------------------------------------
FIN_C0 = hms("19:07:00")
debut = hms(ETAPES_C0[0]["heure_debut_capture"])
cap_s = sum(int(r["images"]) / float(r["ips"]) for r in ETAPES_C0)
rap_s = sum(float(r["volume_gib"]) * 1024 / float(r["rapatriement_mib_s"]) for r in ETAPES_C0)
vol_c0 = sum(float(r["volume_gib"]) for r in ETAPES_C0)
n_c0 = len(ETAPES_C0)
conduite_s = FIN_C0 - debut - cap_s - rap_s
COND_PAR_PRISE = conduite_s / n_c0 / 60
debits = [float(r["rapatriement_mib_s"]) for r in ETAPES_C0]
grands = [float(r["rapatriement_mib_s"]) for r in ETAPES_C0 if float(r["volume_gib"]) >= 1.0]
V_PETIT = next(float(r["rapatriement_mib_s"]) for r in ETAPES_C0 if r["etape"] == "A-m6")
V_LENT, V_RAPIDE = min(grands), max(grands)

print("# Séance G à la main : volumes, groupes, durée de présence (CALCUL)")
print()
print("## 1. Conduite mesurée de C0")
print(f"- {n_c0} prises, {vol_c0:.2f} Gio, de {ETAPES_C0[0]['heure_debut_capture']} à 19:07:00 "
      f"({(FIN_C0 - debut) / 60:.1f} min) ; captures {cap_s / 60:.1f} min ; rapatriements aux débits mesurés "
      f"{rap_s / 60:.1f} min ; conduite {conduite_s / 60:.1f} min, soit {COND_PAR_PRISE:.2f} min par prise (modèle A)")
print(f"- débits de rapatriement de C0 : {min(debits)} à {max(debits)} Mio/s ; prises ≥ 1 Gio : {V_LENT} à "
      f"{V_RAPIDE} ; A-m6 (0,32 Gio) : {V_PETIT}")
print("- modèle B (information) : intervalles entre débuts de prises successives d'un même groupe, moins la capture :")
groupes_c0, cur = [], [ETAPES_C0[0]]
for a, b in zip(ETAPES_C0, ETAPES_C0[1:]):
    if hms(b["heure_debut_capture"]) - hms(a["heure_debut_capture"]) > 300:
        groupes_c0.append(cur)
        cur = []
    cur.append(b)
groupes_c0.append(cur)
inter = []
for g in groupes_c0:
    for a, b in zip(g, g[1:]):
        inter.append(hms(b["heure_debut_capture"]) - hms(a["heure_debut_capture"])
                     - int(a["images"]) / float(a["ips"]))
print(f"    {len(inter)} intervalles : {min(inter):.0f} à {max(inter):.0f} s hors capture "
      f"(médiane {sorted(inter)[len(inter) // 2]:.0f} s)")
fins = [hms(g[-1]["heure_debut_capture"]) + int(g[-1]["images"]) / float(g[-1]["ips"]) for g in groupes_c0]
for i, g in enumerate(groupes_c0):
    rap_g = sum(float(r["volume_gib"]) * 1024 / float(r["rapatriement_mib_s"]) for r in g)
    suivant = hms(groupes_c0[i + 1][0]["heure_debut_capture"]) if i + 1 < len(groupes_c0) else FIN_C0
    trans = suivant - fins[i] - rap_g
    print(f"    groupe {i + 1} ({', '.join(r['etape'] for r in g)}) : transition vers la suite "
          f"{(suivant - fins[i]) / 60:.1f} min, dont rapatriement {rap_g / 60:.1f} min, reste {trans / 60:.1f} min")
print()

# --- Prises de G ------------------------------------------------------------------------------------
TAILLE = {"3840x2160": (3840, 2160), "2560x1440": (2560, 1440), "1920x1080": (1920, 1080),
          "1280x720": (1280, 720), "640x360": (640, 360)}


def gib(size, s, fps=30):
    w, h = TAILLE[size]
    images = math.ceil(s * fps) + 2
    return images, w * h * images / 2 ** 30


# (étape, émission, récepteur, taille, secondes, priorité, groupe, description)
# Durées : apres_c0_registre.out § 6 ; témoin FF1 code 0 : 1,25 × 12 288 / 784,8 = 19,6 s → 20 s.
PRISES = [
    ("GC-E4", "G-C", "E4", "1280x720", 58, 1, 1, "720p de près, première prise (porte d'interprétation de E4 à E6)"),
    ("GC-E1", "G-C", "E1", "3840x2160", 17, 1, 1, "4K de près"),
    ("GC-E3", "G-C", "E3", "1920x1080", 58, 1, 2, "1080p de près"),
    ("GC-E5'", "G-C", "E5'", "640x360", 58, 2, 2, "640 × 360 de près (outil : taille à admettre)"),
    ("GC-E5", "G-C", "E5", "1280x720", 58, 2, 2, "720p à double distance"),
    ("GC-E2", "G-C", "E2", "2560x1440", 20, 2, 3, "1440p de près"),
    ("GC-E6", "G-C", "E6", "640x360", 20, 3, 3, "640 × 360 à double distance (point négatif prédit)"),
    ("GA-E1", "G-A", "E1", "3840x2160", 13, 1, 4, "4K de près"),
    ("GA-E3", "G-A", "E3", "1920x1080", 54, 1, 4, "1080p de près"),
    ("GA-E4", "G-A", "E4", "1280x720", 20, 3, 4, "720p de près (point négatif prédit)"),
    ("GA-E1b", "G-A bis", "E1", "3840x2160", 13, 3, 5, "réplication : nouvelle émission"),
    ("GA-E3b", "G-A bis", "E3", "1920x1080", 54, 3, 5, "réplication : nouvelle émission"),
    ("GT-r3", "FF1 code 3", "E1", "3840x2160", 13, 3, 6, "témoin de contrôle"),
    ("GT-t0", "FF1 code 0", "E3", "1920x1080", 20, 3, 6, "témoin de contrôle"),
    ("GC-E1b", "G-C bis", "E1", "3840x2160", 17, 3, 7, "réplication : nouvelle émission"),
    ("GC-E3b", "G-C bis", "E3", "1920x1080", 58, 3, 7, "réplication : nouvelle émission"),
    ("GC-E4b", "G-C bis", "E4", "1280x720", 58, 3, 8, "réplication : nouvelle émission"),
]

print("## 2. Prises")
print("etape,emission,recepteur,taille,secondes,images,gib,rapatriement_min,priorite,groupe,description")
rows = []
for e, em, rec, size, s, prio, g, desc in PRISES:
    im, v = gib(size, s)
    if v >= 1.0:
        r_lo, r_hi = v * 1024 / V_RAPIDE / 60, v * 1024 / V_LENT / 60
    else:
        r_lo = r_hi = v * 1024 / V_PETIT / 60
    rows.append((e, em, rec, size, s, im, v, r_lo, r_hi, prio, g))
    print(f'{e},{em},{rec},{size},{s},{im},{v:.2f},{r_lo:.1f}-{r_hi:.1f},{prio},{g},"{desc}"')
print()
print("## 3. Groupes (≤ 7,90 Gio)")
for g in sorted({r[10] for r in rows}):
    lst = [r for r in rows if r[10] == g]
    vol = sum(r[6] for r in lst)
    assert vol <= 7.90, g
    print(f"- groupe {g} ({', '.join(r[0] for r in lst)}) : {vol:.2f} Gio")
print()


def duree(sel):
    cap = sum(r[4] for r in sel) / 60
    cond = COND_PAR_PRISE * len(sel)
    r_lo = sum(r[7] for r in sel)
    r_hi = sum(r[8] for r in sel)
    return cap, cond, r_lo, r_hi


print("## 4. Durée de présence par priorité cumulée (modèle A : conduite de C0 par prise)")
for p in (1, 2, 3):
    sel = [r for r in rows if r[9] <= p]
    cap, cond, r_lo, r_hi = duree(sel)
    vol = sum(r[6] for r in sel)
    print(f"- priorité ≤ {p} : {len(sel)} prises, {vol:.2f} Gio ; captures {cap:.1f} min ; conduite {cond:.1f} min ; "
          f"rapatriement {r_lo:.1f} à {r_hi:.1f} min ; total {cap + cond + r_lo:.1f} à {cap + cond + r_hi:.1f} min")
print()
print("Ajout prise par prise dans l'ordre de priorité puis de déroulé, jusqu'à 60 min (borne haute du modèle A) :")
t_hi, t_lo, tenu = 0.0, 0.0, []
for r in sorted(rows, key=lambda r: (r[9], rows.index(r))):
    add_hi = r[4] / 60 + COND_PAR_PRISE + r[8]
    add_lo = r[4] / 60 + COND_PAR_PRISE + r[7]
    if t_hi + add_hi > 60:
        print(f"- {r[0]} ne tient plus (borne haute {t_hi + add_hi:.1f} min)")
        continue
    t_hi += add_hi
    t_lo += add_lo
    tenu.append(r[0])
print(f"- tenues : {', '.join(tenu)} ; {t_lo:.1f} à {t_hi:.1f} min")
print()
print("Modèle de l'ancien plan (information) : 1 min de conduite par prise :")
for p in (1, 2, 3):
    sel = [r for r in rows if r[9] <= p]
    cap, cond, r_lo, r_hi = duree(sel)
    print(f"- priorité ≤ {p} : {cap + len(sel) + r_lo:.1f} à {cap + len(sel) + r_hi:.1f} min")
print()
print("## 5. Place sur D: et déchargement après la séance (3,0 à 3,7 Mio/s, MESURE de C0)")
for p in (1, 2, 3):
    v = sum(r[6] for r in rows if r[9] <= p)
    print(f"- priorité ≤ {p} : {v:.2f} Gio filmés ; place exigée {v + 2:.2f} Gio ; déchargement "
          f"{v * 1024 / 3.7 / 60:.0f} à {v * 1024 / 3.0 / 60:.0f} min")
