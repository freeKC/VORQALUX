"""Parts par étage du banc du téléphone (S24+), relues dans les sorties console de
`vq_fast_bench stages` (`stages_c*_console.txt`) : moyennes publiées par réglage, CALCUL de la
charge à 30 images/s et 20 états/s, sans remesure. Plusieurs dossiers (une date chacun).
Usage : python -I -X utf8 parts_telephone.py DATE=DOSSIER [DATE=DOSSIER ...] > telephone_parts.csv
"""
import re, sys, pathlib

IMG = [("marqueurs", "marqueurs"), ("bandeaux", "bandeaux"), ("regles", "règles"),
       ("recalage", "recalage"), ("echantillonnage", "échantillonnage"),
       ("egalisation_front", "égalisation"), ("assemblage_divers", "assemblage et divers")]
ETAT = [("etalonnage", "étalonnage"), ("egaliseur_voisinage", "dont égaliseur à voisinage"),
        ("pi_inverse", "π⁻¹ et débrouillage"), ("ldpc", "LDPC (lots")]

def moy(sec, debut):
    for l in sec.splitlines():
        if l.strip().startswith(debut):
            m = re.search(r"moy\.\s+([\d.]+)", l)
            return float(m.group(1)) if m else 0.0
    return 0.0

print("date,classe,reglage,etage,ms_par_s,part")
for arg in sys.argv[1:]:
    date, dossier = arg.split("=", 1)
    for p in sorted(pathlib.Path(dossier).glob("stages_c*_console.txt")):
        classe = p.stem.split("_")[1]
        t = p.read_text(encoding="utf-8").split("== Côte à côte")[0]
        for sec in re.split(r"^== Réglage ", t, flags=re.M)[1:]:
            nom = sec.split(" ", 1)[0]
            parimg, paretat = sec.split("Par état", 1)
            c = {k: 30 * moy(parimg, s) for k, s in IMG}
            eg = moy(paretat, ETAT[1][1])
            c["etalonnage_llr"] = 20 * (moy(paretat, ETAT[0][1]) - eg)
            c["egaliseur_voisinage"] = 20 * eg
            c["pi_inverse"] = 20 * moy(paretat, ETAT[2][1])
            c["ldpc"] = 20 * moy(paretat, ETAT[3][1])
            tot = sum(c.values())
            for k, v in c.items():
                print(f"{date},{classe},{nom},{k},{v:.1f},{v / tot:.4f}")
            print(f"{date},{classe},{nom},total,{tot:.1f},1.0000")
