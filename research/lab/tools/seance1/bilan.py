#!/usr/bin/env python3
"""Question (e) : rassemble toutes les étapes d'une séance et prépare le bilan chiffré.

Usage : python -I -X utf8 research/lab/tools/seance1/bilan.py <dossier de séance>

Lit chaque <séance>/<étape>/run.json, analyse/conditions.csv, multires/multires.csv (s'il existe)
et check.json, puis écrit dans <séance>/bilan/ :
  - conditions.csv : une ligne par (étape, condition), plus une par rejeu réduit (facteur ≠ 1),
    avec la nature (SIMULATION ou mesure physique), la configuration de capture, les métriques et
    les six débits en Kio/s (mêmes noms que METRIQUES.md §2) ;
  - bilan.md : par étape, verdict de validité, meilleure information et meilleur utile_final ;
    pour les étapes « modulations », meilleur point de chaque famille (binaire, PAM, Haar P0, Haar
    P1, témoin multitaille binary_mix) avec l'intervalle de Wilson des blocs, et la mention
    « départage impossible » quand les intervalles se chevauchent (MODULATIONS.md §6, règle 6) ;
    position par rapport aux objectifs 100 / 500 / 1 024 Kio/s.
La comparaison multirésolution P1 / témoins (MODULATIONS.md §6.1) est faite par multirecepteurs.py.
Rien n'est extrapolé ici : ce sont des maxima de conditions mesurées (ou simulées). Les
projections (autre cadence, autre code) se font dans le rapport, à partir de ces tableaux.
"""
import csv
import glob
import json
import os
import sys

TARGETS = (100.0, 500.0, 1024.0)  # Kio/s utiles soutenus
FAMILY = {"binary": "binaire", "pam": "PAM", "haar_p0": "Haar P0", "haar_p1": "Haar P1",
          "binary_mix": "témoin multitaille (binary_mix)"}


def fnum(x):
    try:
        v = float(x)
        return v if v == v else None
    except (TypeError, ValueError):
        return None


def kio_bits(x):
    v = fnum(x)
    return None if v is None else v / 8192.0


def kio_bytes(x):
    v = fnum(x)
    return None if v is None else v / 1024.0


def fmt(v, nd=1):
    return "-" if v is None else f"{v:.{nd}f}"


def read_csv(p):
    if not os.path.exists(p):
        return []
    with open(p, encoding="utf-8", newline="") as fh:
        return list(csv.DictReader(fh))


def family(row):
    return FAMILY.get(row.get("modulation"), None)


def raw_state(run, rj):
    """Où est le brut de l'étape : « local », « déchargé, vérifié » (offload.json du mode B,
    PROCEDURE.md §0) ou « absent » (supprimé par --drop-raw, mode A, ou perdu). Le bilan ne lit
    que les analyses : un brut déchargé ne change rien aux chiffres."""
    if os.path.exists(os.path.join(run, "capture", rj.get("set", ""), "luma.raw")):
        return "local"
    p = os.path.join(run, "offload.json")
    if os.path.exists(p):
        try:
            with open(p, encoding="utf-8") as fh:
                oj = json.load(fh)
        except (OSError, ValueError):
            oj = {}
        if oj.get("verified") is True:
            return "déchargé, vérifié"
    return "absent"


def main():
    if len(sys.argv) != 2:
        print(__doc__)
        return 2
    sess = sys.argv[1]
    out_dir = os.path.join(sess, "bilan")
    os.makedirs(out_dir, exist_ok=True)
    rows = []
    steps = []
    for rp in sorted(glob.glob(os.path.join(sess, "*", "run.json"))):
        run = os.path.dirname(rp)
        rj = json.load(open(rp, encoding="utf-8"))
        nature = "SIMULATION" if rj.get("mode") == "simulate" else "mesure physique"
        chk = {}
        if os.path.exists(os.path.join(run, "check.json")):
            chk = json.load(open(os.path.join(run, "check.json"), encoding="utf-8"))
        name = os.path.basename(run)
        steps.append((name, rj, nature, chk))
        base = {"etape": name, "nature": nature, "campagne": os.path.basename(rj["campaign"]),
                "ecran": rj["screen"], "capture": rj["size"], "cadence_i_s": f"{float(rj['rate_hz']):.3f}",
                "pose_us": rj["exposure_us"], "iso": rj.get("iso"), "verdict": chk.get("verdict"),
                "rejeu": "direct"}
        for c in read_csv(os.path.join(run, "analyse", "conditions.csv")):
            r = dict(base)
            r.update({
                "label": c["label"], "modulation": c["modulation"], "cell_px": c["cell_px"],
                "levels": c["levels"], "etats_s": c["states_per_s"],
                "fraction_states_clean": c["fraction_states_clean"], "clean_row_fraction": c["clean_row_fraction"],
                "ser": c["ser"], "ber": c["ber"], "mi_bits": c["mi_bits"], "discernible_levels": c["discernible_levels"],
                "brut_affiche_kio_s": kio_bits(c["brut_affiche_bit_s"]),
                "brut_recu_correct_kio_s": kio_bits(c["brut_recu_correct_bit_s"]),
                "information_kio_s": kio_bits(c["information_bit_s"]),
                "corrige_kio_s": kio_bytes(c["corrige_octet_s"]),
                "nouveaux": c["nouveaux"], "doublons": c["doublons"],
                "utile_final_kio_s": kio_bytes(c["utile_final_octet_s"]),
                "blocs_affiches": c["blocks_displayed"], "blocs_uniques": c["blocks_unique_verified"],
                "ic95_bas": c["verified_fraction_ci95_lo"], "ic95_haut": c["verified_fraction_ci95_hi"],
            })
            rows.append(r)
        for m in read_csv(os.path.join(run, "multires", "multires.csv")):
            if m.get("stage") != "*" or fnum(m.get("factor")) in (None, 1.0):
                continue
            r = dict(base)
            r.update({
                "rejeu": f"réduit ÷{fnum(m['factor']):g} (sigma {m['sigma_px']}, bruit {m['noise_std']}, NON VALIDÉ sur matériel)",
                "capture": f"{m['sensor_w']}x{m['sensor_h']}", "label": m["label"], "modulation": m["modulation"],
                "cell_px": m["cell_px"], "ser": m["ser"], "ber": m["ber"], "mi_bits": m["mi_bits"],
                "brut_affiche_kio_s": kio_bits(m["brut_affiche_bit_s"]),
                "brut_recu_correct_kio_s": kio_bits(m["brut_recu_correct_bit_s"]),
                "information_kio_s": kio_bits(m["information_bit_s"]),
                "utile_final_kio_s": kio_bytes(m["utile_final_octet_s"]),
                "blocs_affiches": m["blocks_displayed"], "blocs_uniques": m["blocks_unique_verified"],
            })
            rows.append(r)
    cols = ["etape", "nature", "rejeu", "campagne", "ecran", "capture", "cadence_i_s", "pose_us", "iso", "verdict",
            "label", "modulation", "cell_px", "levels", "etats_s", "fraction_states_clean", "clean_row_fraction",
            "ser", "ber", "mi_bits", "discernible_levels", "brut_affiche_kio_s", "brut_recu_correct_kio_s",
            "information_kio_s", "corrige_kio_s", "nouveaux", "doublons", "utile_final_kio_s", "blocs_affiches",
            "blocs_uniques", "ic95_bas", "ic95_haut"]
    with open(os.path.join(out_dir, "conditions.csv"), "w", encoding="utf-8", newline="") as fh:
        w = csv.DictWriter(fh, fieldnames=cols, extrasaction="ignore")
        w.writeheader()
        for r in rows:
            w.writerow({k: (f"{v:.3f}" if isinstance(v, float) else v) for k, v in r.items()})

    md = [f"# Bilan de séance - {os.path.basename(os.path.normpath(sess))}", "",
          "Généré par `research/lab/tools/seance1/bilan.py` : maxima de conditions, sans extrapolation. "
          "Nature de chaque ligne indiquée (SIMULATION ≠ mesure physique). Débits en Kio/s "
          "(METRIQUES.md §2).", ""]
    md += ["## Étapes", "", "| Étape | Nature | Capture | Cadence | Pose (µs) | ISO | Verdict | Échelle | Skew (ms) | Brut |",
           "|---|---|---|---|---|---|---|---|---|---|"]
    for name, rj, nature, chk in steps:
        f = chk.get("facts", {})
        md.append(f"| {name} | {nature} | {rj['size']} | {float(rj['rate_hz']):.2f} | {rj['exposure_us']} | "
                  f"{rj.get('iso') or 'AE'} | {chk.get('verdict', '-')} | {f.get('sensor_px_per_screen_px', '-')} | "
                  f"{f.get('rolling_shutter_skew_ms_median', '-')} | {raw_state(os.path.join(sess, name), rj)} |")
    md.append("")
    best_all = None
    for name, rj, nature, chk in steps:
        direct = [r for r in rows if r["etape"] == name]
        if not direct:
            continue
        md += [f"## {name} - {rj.get('description', '')}", ""]
        for rejeu in sorted({r["rejeu"] for r in direct}):
            sub = [r for r in direct if r["rejeu"] == rejeu]
            info = [r for r in sub if r.get("information_kio_s")]
            util = [r for r in sub if r.get("utile_final_kio_s") is not None]
            md.append(f"Rejeu : {rejeu} ({sub[0]['capture']}).")
            if info:
                top = sorted(info, key=lambda r: -r["information_kio_s"])[:5]
                md.append("Information (borne de capacité, sans code) : " + " ; ".join(
                    f"`{r['label']}` {fmt(r['information_kio_s'])}" for r in top) + ".")
            if util:
                top = sorted(util, key=lambda r: -r["utile_final_kio_s"])[:5]
                md.append("`utile_final` (RS(255,191), décision dure) : " + " ; ".join(
                    f"`{r['label']}` {fmt(r['utile_final_kio_s'])} [{r.get('blocs_uniques')}/{r.get('blocs_affiches')} blocs]"
                    for r in top) + ".")
                if rejeu == "direct":
                    b = top[0]
                    if best_all is None or b["utile_final_kio_s"] > best_all["utile_final_kio_s"]:
                        best_all = b
            fams = {}
            for r in sub:
                fam = family(r)
                if fam and r.get("utile_final_kio_s") is not None:
                    if fam not in fams or r["utile_final_kio_s"] > fams[fam]["utile_final_kio_s"]:
                        fams[fam] = r
            if len(fams) >= 2:
                md += ["", "| Famille | Meilleur point | utile_final | fraction vérifiée IC95 | information du même point |",
                       "|---|---|---|---|---|"]
                for fam, r in sorted(fams.items(), key=lambda kv: -kv[1]["utile_final_kio_s"]):
                    md.append(f"| {fam} | `{r['label']}` | {fmt(r['utile_final_kio_s'])} | "
                              f"[{fmt(fnum(r.get('ic95_bas')), 3)} ; {fmt(fnum(r.get('ic95_haut')), 3)}] | "
                              f"{fmt(r.get('information_kio_s'))} |")
                ranked = sorted(fams.values(), key=lambda r: -r["utile_final_kio_s"])
                a, b = ranked[0], ranked[1]
                lo_a, hi_b = fnum(a.get("ic95_bas")), fnum(b.get("ic95_haut"))
                if lo_a is None or hi_b is None:
                    md.append("\nDépartage : intervalles absents (rejeu réduit) - pas de conclusion.")
                elif a["brut_affiche_kio_s"] and b["brut_affiche_kio_s"] and \
                        lo_a * a["brut_affiche_kio_s"] > hi_b * b["brut_affiche_kio_s"]:
                    md.append(f"\nDépartage : {family(a)} devant {family(b)} (bornes de Wilson × débit "
                              "affiché disjointes).")
                else:
                    md.append(f"\nDépartage : **impossible** entre {family(a)} et {family(b)} "
                              "(intervalles qui se chevauchent).")
            md.append("")
    md += ["## Objectifs", ""]
    if best_all is None:
        md.append("Aucun `utile_final` mesuré (aucune condition codée analysée).")
    else:
        u = best_all["utile_final_kio_s"]
        md.append(f"Meilleur `utile_final` direct : `{best_all['label']}` ({best_all['etape']}, "
                  f"{best_all['nature']}) = {fmt(u)} Kio/s.")
        for t in TARGETS:
            md.append(f"- {t:g} Kio/s : {'atteint' if u >= t else 'non atteint'} "
                      f"({100 * u / t:.0f} % de l'objectif) - {best_all['nature']}")
    with open(os.path.join(out_dir, "bilan.md"), "w", encoding="utf-8", newline="\n") as fh:
        fh.write("\n".join(md) + "\n")
    print(f"{len(rows)} lignes, {len(steps)} étapes → {out_dir}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
