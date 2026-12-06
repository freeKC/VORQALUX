"""Tableaux de la séance B (FF1, 2026-12-04) recalculés à partir des pièces de ce dossier.

Bibliothèque standard seulement. Usage (depuis n'importe où) :
  python -I -X utf8 tableau.py            → écrit cadrages.csv et rafales.csv à côté de ce script
                                            et affiche les chiffres dérivés du rapport (CALCUL)

Statuts : les colonnes reprises de decode/rapport (fast-decode) sont des MESURES (transfert
physique décodé hors ligne) ; celles de diag/ (ff1-labreplay ff1-run) sont des REJEUX en coset
référencé ; les débits en Mio/s et les écarts sont des CALCULS (1 Mio/s = 1 024 Kio/s).
"""
import csv
import datetime as dt
import json
import os

ICI = os.path.dirname(os.path.abspath(__file__))
RAFALES = ["F-r1", "F-r2", "F-r3", "F-r4"]
RENDEMENT = {1: "1/2", 3: "2/3", 4: "3/4", 5: "4/5"}
PARIS = dt.timezone(dt.timedelta(hours=1))  # heure normale d'Europe centrale (décembre)


def lire_json(*p):
    with open(os.path.join(ICI, *p), encoding="utf-8") as f:
        return json.load(f)


def lire_csv(*p):
    with open(os.path.join(ICI, *p), encoding="utf-8", newline="") as f:
        return list(csv.DictReader(f))


def ecrire_csv(nom, lignes):
    with open(os.path.join(ICI, nom), "w", encoding="utf-8", newline="\n") as f:
        w = csv.DictWriter(f, fieldnames=list(lignes[0]), lineterminator="\n")
        w.writeheader()
        w.writerows(lignes)


# --- Cadrages ---------------------------------------------------------------------------------
cadrages = []
for h in sorted(os.listdir(os.path.join(ICI, "cadrages"))):
    c = lire_json("cadrages", h, "cadrage.json")
    m = c["marqueurs_vus"]
    e = c["echelle_cible_taille"]
    cadrages.append({
        "heure": f"{h[0:2]}:{h[2:4]}:{h[4:6]}",
        "echelle_3840x2160": "" if e is None else f"{e:.4f}",
        "verdict_outil": c["verdict"],
        "images_verrouillees": f"{c['images_verrouillees']}/{c['images_analysees']}",
        "marqueurs_vus_hg_hd_bd_bg": "/".join(str(m[k]) for k in ("haut-gauche", "haut-droit", "bas-droit", "bas-gauche")),
        "distance_supposee_cm": c["distance_supposee_cm"],
        "consigne": c["consigne"],
        "source": f"cadrages/{h}/cadrage.json",
    })

# --- Rafales ----------------------------------------------------------------------------------
lignes = []
for r in RAFALES:
    s = lire_json(r, "decode", "rapport", "summary.json")
    v = lire_json(r, "diag", "verdict.json")
    t = lire_json(r, "tx_check.json")
    st = lire_json(r, "capture", "stats.json")
    code = s["format"]["code"]
    debut = dt.datetime.fromtimestamp(st["clock"]["recording_start_wall_ms"] / 1000, PARIS)
    # cadrage = dernier contrôle de cadrage lancé avant la rafale
    avant = [c for c in cadrages if c["heure"] <= debut.strftime("%H:%M:%S") and c["echelle_3840x2160"]]
    cad = avant[-1]
    tim = s["timing"]
    c0 = s["codes"][0]
    lignes.append({
        "rafale": r,
        "code": code,
        "rendement": RENDEMENT[code],
        "tenue": t["tenue"],
        "fichier_octets": s["file_size"],
        "debut_enregistrement": debut.strftime("%H:%M:%S"),
        "cadrage_heure": cad["heure"],
        "cadrage_echelle": cad["echelle_3840x2160"],
        "images": s["frames"],
        "images_perdues": st["frames"]["dropped_total"],
        "images_verrouillees": s["frames_locked"],
        "images_avec_observations": s["frames_with_observations"],
        "bandeaux_refuses": s["banner_errors"],
        "etats_decodes": s["states_decoded"],
        "etats_jamais_decodes": s["states_missing"],
        "blocs_decodes": s["blocks_decoded"],
        "blocs_affiches": s["blocks_shown"],
        "pertes_blocs_pct": f"{100 * s['block_loss']:.4f}",
        "iterations_moyennes": f"{c0['iterations'] / c0['blocks']:.2f}",
        "temps_capteur_s": f"{s['seconds_useful_to_complete']:.3f}",
        "debit_utile_kio_s": f"{s['useful_kio_s']:.1f}",
        "debit_utile_mio_s": f"{s['useful_kio_s'] / 1024:.3f}",
        "sha256_identique": "oui" if (s["sha_match"] and s["expected_match"]) else "NON",
        "cadence_etats_s_recepteur": f"{s['states_per_s']:.3f}",
        "etats_prolonges_rafale": f"{t['etats_prolonges_rafale']}/{t['etats_rafale']}",
        "couverture_emetteur": t["verdict"],
        "erreur_dure_rejeu": f"{v['ber_hard']:.4f}",
        "information_mutuelle_rejeu": f"{v['mi_state_bits']:.4f}",
        "front_ms_image": f"{tim['front_ms']['mean']:.1f}",
        "marqueurs_ms_image": f"{tim['front_stage_mean_ms'][0]:.2f}",
        "ldpc_ms_etat": f"{tim['ldpc_ms']['mean']:.1f}",
        "decodage_s": f"{tim['wall_s']:.1f}",
    })

if __name__ == "__main__":
    ecrire_csv("cadrages.csv", cadrages)
    ecrire_csv("rafales.csv", lignes)
    for x in lignes:
        print(f"{x['rafale']} : code {x['code']} ({x['rendement']}), tenue {x['tenue']}, cadrage "
              f"{x['cadrage_echelle']} ({x['cadrage_heure']}), {x['debit_utile_kio_s']} Kio/s = "
              f"{x['debit_utile_mio_s']} Mio/s, pertes {x['pertes_blocs_pct']} %, erreur dure "
              f"{x['erreur_dure_rejeu']}")
    # Carte par zones (REJEU) : colonne de gauche (zx = 0) et zone centrale (zx 3-4, zy 2-3), en %
    for r in RAFALES:
        z = lire_csv(r, "diag", "zones.csv")
        g = [float(a["ber"]) for a in z if a["zx"] == "0"]
        c = [float(a["ber"]) for a in z if a["zx"] in ("3", "4") and a["zy"] in ("2", "3")]
        d = [float(a["ber"]) for a in z if a["zx"] == "6" and a["zy"] in ("2", "3")]
        e_tot = sum(int(a["erreurs"]) for a in z)
        n_tot = sum(int(a["cellules_observees"]) for a in z)
        e_g = sum(int(a["erreurs"]) for a in z if a["zx"] == "0")
        n_g = sum(int(a["cellules_observees"]) for a in z if a["zx"] == "0")
        print(f"{r} : bord gauche {100 * min(g):.1f} à {100 * max(g):.1f} % ; centre "
              f"{100 * min(c):.2f} à {100 * max(c):.2f} % ; zx = 6, zy = 2-3 : "
              f"{100 * min(d):.1f} à {100 * max(d):.1f} % ; colonne de gauche : "
              f"{100 * e_g / n_g:.2f} % d'erreur dure, {100 * e_g / e_tot:.1f} % des erreurs pour "
              f"{100 * n_g / n_tot:.1f} % des cellules ; reste de l'écran {100 * (e_tot - e_g) / (n_tot - n_g):.2f} %")
