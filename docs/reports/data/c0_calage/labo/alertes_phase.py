"""Séance C0 (2026-12-05), lot « labo » : explication des ALERTES des six rafales du labo
(A-m1, A-m5, A-m3, A-m6, A-d3, A-d6), à partir des pièces de la séance, en LECTURE SEULE :
`<étape>/analyse/frames.csv` (par image : verrouillage, masque des marqueurs, échelle, en-têtes,
fraction de rangées propres, état identifié), `<étape>/analyse/conditions.csv` et
`<étape>/tx_log.jsonl` (journal de l'émetteur : un enregistrement par état affiché, `prolonged`
quand l'état a duré 9 rafraîchissements au lieu de 8, faute d'une image rendue à temps).

Ce que le script établit (CALCUL sur MESURE) :
  1. chaque image identifiée est rattachée à une occurrence d'état de l'émetteur (numéro `seq`),
     en suivant l'ordre du journal ;
  2. les images NON identifiées « en alternance » (une image sur deux : l'image chevauche le
     changement d'état, phase caméra / écran) sont groupées en plages ; pour chaque début et chaque
     fin de plage, on cherche un état PROLONGÉ de l'émetteur dans les états qui l'encadrent
     (± 1 état) : un état prolongé décale de 8,33 ms tous les changements suivants et déplace donc
     la phase caméra / écran ;
  3. pour chaque occurrence d'état affichée pendant la rafale : nombre d'images qui la portent et
     meilleure fraction de rangées propres ; « propre » approché par « une image à ≥ 0,99 de rangées
     propres » (vqlab : une image contenant ≥ 99 % des symboles ; l'écart d'approximation est publié
     contre `states_clean` de conditions.csv) ; les états non propres sont classés : une seule image
     (l'autre chevauche un changement) ou deux images, toutes deux sous 0,99 ;
  4. images verrouillées sur 3 marqueurs : masque (bit i = marqueur i ; 0 haut gauche, 1 haut droit,
     2 bas droit, 3 bas gauche, `lab/crates/vq-lab-core/src/layout.rs`), plage d'images, échelle et
     fraction de rangées propres de ces images contre les autres.

Usage (racine du dépôt) :
    python -I -X utf8 docs/reports/data/c0_calage/labo/alertes_phase.py \
        [--seance D:/dev/VORQALUX/work/lab/seanceC0-20261205] [--out docs/reports/data/c0_calage/labo]
Écrit : alertes_plages.csv, alertes_etats.csv, alertes_par_etape.csv. Bibliothèque standard seulement.
"""
import csv
import json
import os
import statistics
import sys

ARGS = {"--seance": "D:/dev/VORQALUX/work/lab/seanceC0-20261205",
        "--out": os.path.dirname(os.path.abspath(__file__))}
a = sys.argv[1:]
for i in range(0, len(a) - 1, 2):
    ARGS[a[i]] = a[i + 1]
S, OUT = ARGS["--seance"], ARGS["--out"]
STEPS = ["A-m1", "A-m5", "A-m3", "A-m6", "A-d3", "A-d6"]
CLEAN = 0.99
GAP = 6          # plages d'alternance : interruption tolérée (images)
LONG = 10        # plage « longue » : au moins 10 images non identifiées


def rd(p):
    with open(p, encoding="utf-8", newline="") as fh:
        return list(csv.DictReader(fh))


def wr(name, rows, cols):
    with open(os.path.join(OUT, name), "w", encoding="utf-8", newline="") as fh:
        w = csv.DictWriter(fh, fieldnames=cols, lineterminator="\n")
        w.writeheader()
        for r in rows:
            w.writerow({k: r.get(k, "") for k in cols})


def fl(x):
    try:
        return float(x)
    except (TypeError, ValueError):
        return None


plages, etats, par_etape = [], [], []
for st in STEPS:
    fr = rd(os.path.join(S, st, "analyse", "frames.csv"))
    conds = rd(os.path.join(S, st, "analyse", "conditions.csv"))
    labels = {int(c["index"]): c["label"] for c in conds}
    tx = [json.loads(l) for l in open(os.path.join(S, st, "tx_log.jsonl"), encoding="utf-8")]
    states = sorted((x for x in tx if x.get("type") == "state"), key=lambda x: x["seq"])
    by_seq = {x["seq"]: x for x in states}
    prolonged = {x["seq"] for x in states if x.get("prolonged")}

    # 1. rattachement image -> seq (ordre du journal, recherche vers l'avant)
    seq_of = [None] * len(fr)
    p = 0
    for i, r in enumerate(fr):
        g = r["groups"]
        if not g:
            continue
        c, s = (int(v) for v in g.split(":")[:2])
        for q in range(p, min(p + 60, len(states))):
            if states[q]["cond"] == c and states[q]["state"] == s:
                seq_of[i] = states[q]["seq"]
                p = q
                break
    ident = [i for i in range(len(fr)) if seq_of[i] is not None]
    unmatched = sum(1 for r in fr if r["groups"]) - len(ident)
    seq_lo, seq_hi = (seq_of[ident[0]], seq_of[ident[-1]]) if ident else (None, None)

    # 2. plages d'images non identifiées en alternance
    unid = [i for i, r in enumerate(fr) if not r["groups"]]
    alt = [i for i in unid if (i - 1 < 0 or fr[i - 1]["groups"]) and (i + 1 >= len(fr) or fr[i + 1]["groups"])]
    # une plage tolère une brève interruption (≤ GAP images entre deux non identifiées)
    runs = []
    for i in alt:
        if runs and i - runs[-1][-1] <= GAP:
            runs[-1].append(i)
        else:
            runs.append([i])

    def near_prolonged(seq):
        if seq is None:
            return ""
        return " ".join(f"{q}({labels.get(by_seq[q]['cond'], by_seq[q]['cond'])}:{by_seq[q]['state']})"
                        for q in (seq - 1, seq, seq + 1) if q in prolonged)

    n_start_ok = n_end_ok = n_bounds = 0
    for run in runs:
        s0, s1 = run[0], run[-1]
        before = seq_of[s0 - 1] if s0 - 1 >= 0 else None
        after = seq_of[s1 + 1] if s1 + 1 < len(fr) else None
        last_in = seq_of[s1 - 1] if s1 - 1 >= 0 else None
        ps = near_prolonged(before) if s0 > 1 else "(début de rafale)"
        pe = near_prolonged(after) or near_prolonged(last_in) if s1 < len(fr) - 2 else "(fin de rafale)"
        if len(run) >= LONG:
            if s0 > 1:
                n_bounds += 1
                n_start_ok += bool(ps)
            if s1 < len(fr) - 2:
                n_bounds += 1
                n_end_ok += bool(pe)
        plages.append({"etape": st, "premiere_image": s0, "derniere_image": s1, "images_non_identifiees": len(run),
                       "seq_avant": before if before is not None else "", "seq_apres": after if after is not None else "",
                       "etat_prolonge_au_debut": ps, "etat_prolonge_a_la_fin": pe})

    # 3. états affichés pendant la rafale : images, meilleure fraction de rangées propres
    frames_of, m3_of = {}, {}
    for i in ident:
        frames_of.setdefault(seq_of[i], []).append(fl(fr[i]["clean_row_fraction"]) or 0.0)
        m3_of[seq_of[i]] = m3_of.get(seq_of[i], 0) + (fr[i]["markers"] != "15")
    n_disp = n_clean = n_one = n_two_low = n_zero = n_bad_m3 = 0
    per_cond = {}
    if ident:
        for q in range(seq_lo, seq_hi + 1):
            if q not in by_seq:
                continue
            x = by_seq[q]
            lst = frames_of.get(q, [])
            best = max(lst) if lst else None
            clean = best is not None and best >= CLEAN
            kind = ("propre" if clean else "aucune image" if not lst else
                    "une seule image, sous 0,99" if len(lst) == 1 else f"{len(lst)} images, toutes sous 0,99")
            n_disp += 1
            n_clean += clean
            n_one += (not clean and len(lst) == 1)
            n_two_low += (not clean and len(lst) >= 2)
            n_zero += (not lst)
            all_m3 = bool(lst) and m3_of.get(q, 0) == len(lst)
            n_bad_m3 += (not clean and all_m3)
            pc = per_cond.setdefault(x["cond"], [0, 0])
            pc[0] += 1
            pc[1] += clean
            etats.append({"etape": st, "seq": q, "tour": x["tour"], "condition": labels.get(x["cond"], x["cond"]),
                          "etat": x["state"], "prolonge_emetteur": "oui" if x.get("prolonged") else "non",
                          "images": len(lst), "images_sur_3_marqueurs": m3_of.get(q, 0),
                          "meilleure_fraction_rangees": f"{best:.4f}" if best is not None else "",
                          "classement": kind})
    # comparaison à conditions.csv (vqlab)
    diffs = []
    for c in conds:
        k = int(c["index"])
        if k in per_cond:
            diffs.append(abs(per_cond[k][1] - int(c["states_clean"])))
    m3 = [i for i, r in enumerate(fr) if r["locked"] == "1" and r["markers"] != "15"]
    m4 = [i for i, r in enumerate(fr) if r["locked"] == "1" and r["markers"] == "15"]
    masks = sorted({fr[i]["markers"] for i in m3})

    def med(idx, key):
        v = [fl(fr[i][key]) for i in idx if fl(fr[i][key]) is not None and (key != "clean_row_fraction" or fr[i]["groups"])]
        return f"{statistics.median(v):.4f}" if v else ""

    unloc = [i for i, r in enumerate(fr) if r["locked"] != "1"]
    end = next((x for x in tx if x.get("type") == "end"), {})
    dx = end.get("dxgi") or {}
    par_etape.append({
        "etape": st, "images": len(fr), "identifiees": len(ident) + unmatched,
        "identifiees_non_rattachees_au_journal": unmatched,
        "non_identifiees": len(unid), "non_identifiees_en_alternance": len(alt), "plages_alternance": len(runs),
        "bornes_de_plage_ge3_images": n_bounds, "bornes_expliquees_par_etat_prolonge": n_start_ok + n_end_ok,
        "etats_prolonges_emetteur_pendant_la_rafale": sum(1 for q in prolonged if seq_lo is not None and seq_lo <= q <= seq_hi),
        "etats_prolonges_passage_complet": f"{end.get('states_prolonged', '')}/{end.get('states_shown', '')}",
        "rafraichissements_manques_dxgi": dx.get("missed_refreshes_dxgi", ""),
        "rendu_max_ms": f"{(end.get('render_ms') or {}).get('max_ms', 0):.1f}",
        "processeur_graphique": (end.get("gpu") or {}).get("device_type", ""),
        "etats_affiches_pendant_la_rafale": n_disp, "etats_propres_approx": n_clean,
        "etats_non_propres_une_image": n_one, "etats_non_propres_deux_images_ou_plus": n_two_low,
        "etats_sans_image": n_zero, "etats_non_propres_toutes_images_sur_3_marqueurs": n_bad_m3,
        "ecart_max_approx_contre_vqlab_par_condition": max(diffs) if diffs else "",
        "etats_propres_vqlab": sum(int(c["states_clean"]) for c in conds),
        "etats_affiches_vqlab": sum(int(c["states_displayed"]) for c in conds),
        "non_verrouillees": len(unloc), "plage_non_verrouillees": f"{unloc[0]}-{unloc[-1]}" if unloc else "",
        "verrouillees_3_marqueurs": len(m3), "masques_3_marqueurs": " ".join(masks),
        "plage_3_marqueurs": f"{m3[0]}-{m3[-1]}" if m3 else "",
        "echelle_mediane_3_marqueurs": med(m3, "scale"), "echelle_mediane_4_marqueurs": med(m4, "scale"),
        "rangees_propres_mediane_3_marqueurs": med(m3, "clean_row_fraction"),
        "rangees_propres_mediane_4_marqueurs": med(m4, "clean_row_fraction"),
    })

wr("alertes_plages.csv", plages, ["etape", "premiere_image", "derniere_image", "images_non_identifiees", "seq_avant",
                                  "seq_apres", "etat_prolonge_au_debut", "etat_prolonge_a_la_fin"])
wr("alertes_etats.csv", etats, ["etape", "seq", "tour", "condition", "etat", "prolonge_emetteur", "images",
                                "images_sur_3_marqueurs", "meilleure_fraction_rangees", "classement"])
wr("alertes_par_etape.csv", par_etape, list(par_etape[0].keys()))
L = ["Séance C0, lot labo : alertes des six rafales (régénéré par alertes_phase.py ; CALCUL sur MESURE)", ""]
for r in par_etape:
    L.append(
        f"{r['etape']} : émetteur {r['etats_prolonges_passage_complet']} états prolongés sur le passage "
        f"({r['etats_prolonges_emetteur_pendant_la_rafale']} pendant la rafale ; {r['rafraichissements_manques_dxgi']} "
        f"rafraîchissements manqués DXGI ; rendu max {r['rendu_max_ms']} ms) ; images non identifiées "
        f"{r['non_identifiees']} / {r['images']} dont {r['non_identifiees_en_alternance']} en alternance, "
        f"{r['plages_alternance']} plage(s), bornes de longue plage expliquées par un état prolongé "
        f"{r['bornes_expliquees_par_etat_prolonge']} / {r['bornes_de_plage_ge3_images']} ; états propres (approx. "
        f"≥ {CLEAN} de rangées) {r['etats_propres_approx']} / {r['etats_affiches_pendant_la_rafale']} (vqlab "
        f"{r['etats_propres_vqlab']} / {r['etats_affiches_vqlab']}, écart max {r['ecart_max_approx_contre_vqlab_par_condition']} "
        f"par condition) ; non propres : {r['etats_non_propres_une_image']} à une image, "
        f"{r['etats_non_propres_deux_images_ou_plus']} à deux images ou plus, {r['etats_sans_image']} sans image, "
        f"{r['etats_non_propres_toutes_images_sur_3_marqueurs']} dont toutes les images sont sur 3 marqueurs ; "
        f"3 marqueurs : {r['verrouillees_3_marqueurs']} images (masque {r['masques_3_marqueurs'] or '-'}, images "
        f"{r['plage_3_marqueurs'] or '-'}, rangées propres médianes {r['rangees_propres_mediane_3_marqueurs'] or '-'} "
        f"contre {r['rangees_propres_mediane_4_marqueurs']} sur 4) ; non verrouillées {r['non_verrouillees']} "
        f"({r['plage_non_verrouillees'] or '-'})")
L.append("")
L.append(f"Plages longues (≥ {LONG} images non identifiées en alternance) :")
for r in plages:
    if r["images_non_identifiees"] >= LONG:
        L.append(f"  {r['etape']} images {r['premiere_image']}-{r['derniere_image']} ({r['images_non_identifiees']} non "
                 f"identifiées) : état prolongé au début {r['etat_prolonge_au_debut'] or 'aucun à ± 1 état'} ; à la fin "
                 f"{r['etat_prolonge_a_la_fin'] or 'aucun à ± 1 état'}")
with open(os.path.join(OUT, "alertes_resume.txt"), "w", encoding="utf-8", newline="\n") as fh:
    fh.write("\n".join(L) + "\n")
print("\n".join(L))
