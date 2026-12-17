"""Phase caméra / écran de la rafale du soir (CALCUL sur journaux réels ; aucune image relue).

Entrées : `analyse/frames.csv` du labo (horodatage capteur de début d'exposition de chaque image,
fraction de rangées propres, état identifié) et `tx_log.jsonl` de l'émetteur (événements
« state » : début `qpc_first` de chaque état affiché, horloge QPC du PC à 10 MHz). Les deux
horloges sont indépendantes : leur décalage est estimé sur les images IDENTIFIÉES, comme
l'intervalle des décalages qui placent le début d'exposition de chaque image identifiée dans
l'affichage de l'état qu'elle montre (une seule constante, dérive négligée sur 31 s ; le
décalage retenu est le milieu de l'intervalle). Pour chaque image : phase = début d'exposition
(ramené à l'horloge du PC) − début de l'état affiché à cet instant, en ms. Ce calcul ne tient
compte ni du balayage du capteur (rangées exposées plus tard) ni de celui du panneau : il TESTE
seulement si les images entièrement impures se distinguent des autres par leur phase.

Usage : python -I -X utf8 phase.py <étape du labo : analyse/frames.csv et tx_log.jsonl>
"""
import bisect
import csv
import json
import os
import statistics
import sys


def main():
    sys.stdout.reconfigure(newline="\n")  # sorties en LF, même sous Windows
    step = sys.argv[1]
    states = []
    with open(os.path.join(step, "tx_log.jsonl"), encoding="utf-8") as f:
        for line in f:
            e = json.loads(line)
            if e.get("type") == "state":
                states.append((e["qpc_first"] * 100, e["cond"], e["state"], e["seq"], bool(e.get("prolonged"))))
    states.sort()
    starts = [s[0] for s in states]
    with open(os.path.join(step, "analyse", "frames.csv"), encoding="utf-8") as f:
        frames = list(csv.DictReader(f))
    # Intervalle des décalages compatibles (décalage = t_capteur − t_pc).
    lo, hi = -float("inf"), float("inf")
    by_key = {}
    for i, s in enumerate(states):
        by_key.setdefault((s[1], s[2]), []).append(i)
    # Première estimation : la première image identifiée et la PREMIÈRE visite de son état.
    first = next(r for r in frames if r["groups"])
    c, s = (int(x) for x in first["groups"].split(":")[:2])
    off0 = int(first["sensor_timestamp_ns"]) - states[by_key[(c, s)][0]][0]
    used = 0
    for r in frames:
        if not r["groups"]:
            continue
        c, s = (int(x) for x in r["groups"].split(":")[:2])
        t = int(r["sensor_timestamp_ns"])
        # Visite la plus proche de l'estimation initiale.
        cand = by_key.get((c, s), [])
        if not cand:
            continue
        j = min(cand, key=lambda j: abs(t - off0 - states[j][0]))
        end = states[j + 1][0] if j + 1 < len(states) else states[j][0] + 70_000_000
        lo = max(lo, t - end)
        hi = min(hi, t - states[j][0])
        used += 1
    off = (lo + hi) / 2
    print(f"# images identifiées utilisées : {used} ; intervalle du décalage compatible : "
          f"{(hi - lo) / 1e6:.3f} ms de large ({'COHÉRENT' if hi >= lo else 'INCOHÉRENT'})")
    print("index,sensor_ms,clean_row_fraction,impure,cond,state,seq,prolonged,phase_ms,duree_etat_ms")
    rows = []
    for r in frames:
        t = int(r["sensor_timestamp_ns"]) - off
        j = bisect.bisect_right(starts, t) - 1
        if j < 0:
            continue
        end = states[j + 1][0] if j + 1 < len(states) else states[j][0] + 66_666_667
        ph = (t - states[j][0]) / 1e6
        imp = float(r["clean_row_fraction"]) == 0.0
        rows.append((int(r["index"]), imp, ph, states[j]))
        print(f"{r['index']},{int(r['sensor_timestamp_ns']) / 1e6:.3f},{r['clean_row_fraction']},{int(imp)},"
              f"{states[j][1]},{states[j][2]},{states[j][3]},{int(states[j][4])},{ph:.3f},{(end - states[j][0]) / 1e6:.3f}")
    # Écart circulaire (ms) entre le début d'exposition et le changement d'état le plus proche
    # (fin de l'état courant ou début de l'état courant).
    def gap(x):
        j = states.index(x[3])
        end = states[j + 1][0] if j + 1 < len(states) else states[j][0] + 66_666_667
        return min(x[2], (end - states[j][0]) / 1e6 - x[2])

    imp = [gap(x) for x in rows if x[1]]
    cln = [gap(x) for x in rows if not x[1]]
    print(f"# écart au changement d'état le plus proche, images entièrement impures (n = {len(imp)}) : "
          f"min {min(imp):.2f} médiane {statistics.median(imp):.2f} max {max(imp):.2f} ms ; "
          f"autres images (n = {len(cln)}) : min {min(cln):.2f} médiane {statistics.median(cln):.2f} ms")
    sep = max(imp) < min(cln)
    print(f"# séparation complète par cet écart : {'OUI' if sep else 'NON'} (seuil entre "
          f"{max(imp):.2f} et {min(cln):.2f} ms ; incertitude commune du décalage : ± "
          f"{(hi - lo) / 2e6:.2f} ms, qui déplace toutes les phases ensemble)")
    pos = {}
    for x in rows:
        k = round((x[2] % (1000 / 30)) / (1000 / 120))  # position sur la grille de rafraîchissement
        pos.setdefault(k % 4, [0, 0])[int(x[1])] += 1
    print("# positions de phase (modulo une période d'image, pas de 8,33 ms) : "
          + " ; ".join(f"{k} : {v[0]} propres, {v[1]} impures" for k, v in sorted(pos.items())))
    prol = sorted({x[3][3] for x in rows if x[3][4]})
    print(f"# états prolongés (seq) pendant la rafale filmée : {prol}")


if __name__ == "__main__":
    main()
