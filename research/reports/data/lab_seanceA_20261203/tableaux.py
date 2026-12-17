"""Réimprime les nombres des tableaux de docs/reports/LAB_seanceA.md à partir des seules pièces.

Usage (depuis n'importe quel dossier) : python -X utf8 tableaux.py > tableaux_sortie.txt
Lit : etapes/<étape>/…, rejeu/<rafale>/…, echecs_par_etat.csv, tx_etats.csv (ce dossier) et, pour la comparaison
avec le matin et midi, ../lab_seance1_20261203/ (pièces déjà versionnées de la séance 1).
Aucune dépendance hors bibliothèque standard. Étiquettes : MESURE (capture analysée par le labo),
REJEU (décodage hors ligne d'une capture), CALCUL (formule appliquée à ces nombres).
"""
import csv
import datetime as dt
import json
import math
import os
import re
import statistics as st

HERE = os.path.dirname(os.path.abspath(__file__))
S1 = os.path.join(HERE, "..", "lab_seance1_20261203")
STEPS = ["A-reglage", "A-r0a", "A-r0b", "A-r1", "A-r2", "A-r1-main", "A-r1-main2"]
FROZEN = ("a-hist64x2-w8", "moyenne", "entier_lot16", "etat-labo", "0")
# Réserve ε de la table D5 de l'ADR 0012 pour p = 3 % de blocs perdus, selon m (symboles par bloc).
# m = 2 (LDPC(16128,5376), non aligné) n'a pas de colonne dans D5.
EPS_D5_P3 = {3: 0.064, 4: 0.068, 5: 0.077}
Z = 1.959964


def eps_d5(m):
    return EPS_D5_P3.get(m)


def p(*a):
    print(*a)


def rcsv(*parts):
    with open(os.path.join(*parts), encoding="utf-8") as f:
        return list(csv.DictReader(f))


def rjson(*parts):
    with open(os.path.join(*parts), encoding="utf-8") as f:
        return json.load(f)


def wilson_lo(ok, n):
    if n == 0:
        return 0.0
    ph = ok / n
    d = 1 + Z * Z / n
    c = ph + Z * Z / (2 * n)
    r = Z * math.sqrt(ph * (1 - ph) / n + Z * Z / (4 * n * n))
    return (c - r) / d


def m_of(k):
    """Symboles de 256 o par bloc : aligné k = 96 + 2048 m (ADR D4), sinon conteneur de net_rates.py."""
    return (k - 96) // 2048 if (k - 96) % 2048 == 0 else (k // 8 - 12) // 256


def fr(x, d=1):
    s = f"{x:,.{d}f}".replace(",", " ").replace(".", ",")
    return s


# --------------------------------------------------------------------------------------------
p("=" * 100)
p("T1. Inventaire des rafales (MESURE : stats.json, analyse/frames.csv, tx_check.json, check.json)")
p("étape | début (heure locale) | taille | écrites | perdues | verrouillées | échelle méd. [min ; max] |"
  " émetteur | appels d'écriture Mio/s | batterie fin °C | verdict check | défilement capteur ms |"
  " mise au point dioptries")
for s in STEPS:
    sj = rjson(HERE, "etapes", s, "stats.json")
    fr_rows = rcsv(HERE, "etapes", s, "analyse", "frames.csv")
    locked = [r for r in fr_rows if r["locked"] == "1"]
    sc = [float(r["scale"]) for r in locked if r["scale"]]
    t0 = dt.datetime.fromtimestamp(sj["clock"]["recording_start_wall_ms"] / 1000,
                                   dt.timezone(dt.timedelta(hours=1)))
    tx = rjson(HERE, "etapes", s, "tx_check.json")
    ck = rjson(HERE, "etapes", s, "check.json")
    scs = f"{st.median(sc):.4f} [{min(sc):.4f} ; {max(sc):.4f}]" if sc else "-"
    p(f"{s} | {t0:%H:%M:%S} | {sj['spec']['size']} | {sj['frames']['written']} | "
      f"{sj['frames']['dropped_total']} | {len(locked)} | {scs} | {tx['verdict']} "
      f"(marge de fin {tx['marge_fin_s']} s) | {sj['write']['write_mib_s_calls']:.0f} | "
      f"{sj['thermal_end']['battery_temp_c']} | {ck['verdict']} | "
      f"{sj['rolling_shutter_skew_ns']['median'] / 1e6:.3f} | {sj['focus_distance']['median']}")
p("")
r1 = rcsv(HERE, "etapes", "A-r1", "analyse", "frames.csv")
z = [r for r in r1 if r["markers"] == "0"]
first_locked = min(int(r["index"]) for r in r1 if r["locked"] == "1")
p(f"A-r1 : images sans marqueur (markers = 0) : {len(z)} ; première image verrouillée : n° {first_locked}"
  f" ; dernière image sans marqueur : n° {max(int(r['index']) for r in z)}")
a = rjson(HERE, "etapes", "A-r0a", "check.json")["facts"]["sensor_px_per_screen_px"]
b = rjson(HERE, "etapes", "A-r0b", "check.json")["facts"]["sensor_px_per_screen_px"]
p(f"R0 (CALCUL) : échelle 4080×3060 / 3840×2160 au même poste = {b} / {a} = {b / a:.4f}"
  f" (4080/3840 = {4080 / 3840:.4f})")
r2s = rjson(HERE, "etapes", "A-r2", "check.json")["facts"]["sensor_px_per_screen_px"]
p(f"A-r2 (CALCUL) : en 3840×2160 au même poste ≈ {r2s} / {b / a:.4f} = {r2s / (b / a):.4f} px capteur / px écran")
with open(os.path.join(S1, "midi", "A-d1-r2", "check.txt"), encoding="utf-8") as f:
    midi_sc = float(re.search(r"sensor_px_per_screen_px = ([0-9.]+)", f.read()).group(1))
p(f"A-r2 / midi (CALCUL) : {r2s} / {midi_sc} = {r2s / midi_sc:.3f} (soit {100 * (1 - r2s / midi_sc):.1f} % de moins)")
p(f"Déplacement A-r0b → A-r2 (CALCUL, 4080×3060) : {r2s} / {b} − 1 = {100 * (r2s / b - 1):.1f} %")
r1s = rjson(HERE, "etapes", "A-r1", "check.json")["facts"]["sensor_px_per_screen_px"]
p(f"Fin de A-r1 ramenée en 4080×3060 (CALCUL, rapport R0) : {r1s} × {b / a:.4f} = {r1s * b / a:.4f} ;"
  f" puis jusqu'à A-r2 : {100 * (r2s / (r1s * b / a) - 1):.1f} %")
m2 = rjson(HERE, "etapes", "A-r1-main2", "stats.json")
p(f"A-r1-main2 : images capteur = écrites + perdues = {m2['frames']['written'] + m2['frames']['dropped_total']}"
  f" ; plus longue suite perdue {m2['frames']['max_dropped_run']} ; cadence enregistrée"
  f" {m2['timing']['recorded_fps']:.2f} i/s sur {m2['timing']['span_s']:.2f} s ;"
  f" file d'écriture max {m2['write']['pool_max_queued']}")
with open(os.path.join(HERE, "etapes", "phone_reserve.jsonl"), encoding="utf-8") as f:
    res = [json.loads(x) for x in f if x.strip()]
p("Occupation du stockage du téléphone avant chaque rafale (phone_reserve.jsonl) :")
for x in res:
    p(f"  {x['date']} étape « {x['step']} » : occupé {x['used_bytes']} o = {x['used_bytes'] / 1e9:.2f} Go"
      f" ({x['used_bytes'] / 2**30:.2f} Gio) ; libre {x['free_bytes'] / 1e9:.2f} Go")
p("  (les deux dernières lignes, étape « A-r1 », précèdent A-r1-main puis A-r1-main2 : voir les heures"
  " de début de T1)")

# --------------------------------------------------------------------------------------------
p("")
p("=" * 100)
p("T2. Émetteur (MESURE : tx_bilan.json, journal de lab-tx ; PC chargé)")
p("étape | états affichés | prolongés | % | Hz moyen mesuré | arrêt | par condition (affichés/prolongés)")
for s in STEPS:
    b = rjson(HERE, "etapes", s, "tx_bilan.json")["summary"]
    per = "; ".join(f"{c['label']} {c['states_shown']}/{c['states_prolonged']}" for c in b["conditions"])
    p(f"{s} | {b['states_shown']} | {b['states_prolonged']} | "
      f"{100 * b['states_prolonged'] / b['states_shown']:.1f} | {b['measured_hz_mean']:.2f} | "
      f"{b['stopped_by']} | {per}")

# --------------------------------------------------------------------------------------------
p("")
p("=" * 100)
p("T3. Canal mesuré par le labo (MESURE : analyse/conditions.csv ; GMI : codes/gmi.csv)")
p("étape | condition | px capteur / px écran | px capteur / cellule | états affichés / vus / propres |"
  " rangées propres | SER | I bit/cellule | information Kio/s | GMI gauss | GMI hist")
for s in STEPS:
    sc = rjson(HERE, "etapes", s, "check.json")["facts"].get("sensor_px_per_screen_px")
    gmi = {}
    if os.path.exists(os.path.join(HERE, "etapes", s, "codes", "gmi.csv")):
        gmi = {r["label"]: r for r in rcsv(HERE, "etapes", s, "codes", "gmi.csv")}
    for r in rcsv(HERE, "etapes", s, "analyse", "conditions.csv"):
        if r["modulation"] == "flat" or not r["symbols_observed"] or r["symbols_observed"] == "0":
            continue
        g = gmi.get(r["label"])
        gs = f"{float(g['gmi_gauss_bits']):.3f} | {float(g['gmi_hist_bits']):.3f}" if g else "- | -"
        p(f"{s} | {r['label']} | {sc} | {sc * int(r['cell_px']):.2f} | {r['states_displayed']} / "
          f"{r['states_seen']} / {r['states_clean']} | {float(r['clean_row_fraction']):.3f} | "
          f"{float(r['ser']):.4f} | {float(r['mi_bits']):.3f} | {float(r['information_bit_s']) / 8192:.1f} | {gs}")
p("")
p("T3b. Comparaison matin / midi (pièces de la séance 1, HDR actif, ISO 77) - même métrique")
for tag, base in (("matin A-d1 (complet)", "A-d1-complet"), ("midi A-d1-r2", os.path.join("midi", "A-d1-r2"))):
    with open(os.path.join(S1, base, "check.txt"), encoding="utf-8") as f:
        txt = f.read()
    sc = float(re.search(r"sensor_px_per_screen_px = ([0-9.]+)", txt).group(1))
    iso = re.search(r"iso_median = ([0-9.]+)", txt).group(1)
    gmi = {r["label"]: r for r in rcsv(S1, base, "codes", "gmi.csv") if r.get("class", "*") == "*"}
    for r in rcsv(S1, base, "analyse", "conditions.csv"):
        if r["label"] in ("bin-c2", "bin-c2-rs"):
            g = gmi[r["label"]]
            p(f"{tag} | {r['label']} | {sc} | ISO {iso} | états {r['states_seen']} | SER {float(r['ser']):.4f} |"
              f" I {float(r['mi_bits']):.3f} | GMI gauss {float(g['gmi_gauss_bits']):.3f} |"
              f" GMI hist {float(g['gmi_hist_bits']):.3f}")


# --------------------------------------------------------------------------------------------
def frozen_rows(path):
    return [r for r in rcsv(path) if (r["calib"], r["combine"], r["decoder"], r["perm"], r["sweep"]) == FROZEN]


def rates(r):
    n, k = int(r["n"]), int(r["k"])
    states, disp = int(r["states"]), int(r["blocks_displayed"])
    ok, ev = int(r["blocks_ok"]), int(r["blocks_evaluated"])
    dur = float(r["duration_tx_s"])
    m = m_of(k)
    sym = disp / states * m - 1
    sps = states / dur
    brut = sym * 256 * sps / 1024
    utile, lo = float(r["utile_tx_kio_s"]), float(r["utile_lo_states_tx_kio_s"])
    ratio = lo / utile if utile else 0.0
    return dict(n=n, k=k, m=m, states=states, disp=disp, ok=ok, ev=ev, dur=dur, sym=sym, sps=sps,
                brut=brut, utile=utile, lo=lo, ratio=ratio, q=ok / ev,
                aligned=(k - 96) % 2048 == 0)


p("")
p("=" * 100)
p("T4. Rejeu aveugle de A-r2 (REJEU, rejeu/A-r2/blocks.csv, variante gelée a-hist64x2-w8 / moyenne /"
  " entier_lot16 ; nets : CALCUL)")
p("Net(ε) = (blocs/état × m − 1) × 256 × états/s / (1 + ε) × 0,998 / 1024 ; borne basse = net × (utile_lo/utile)")
p("ε D5 = valeur de la table D5 de l'ADR pour p = 3 % et le m du code (m = 3 : 6,4 % ; m = 4 : 6,8 % ;"
  " m = 5 : 7,7 % ; m = 2 : absente)")
p("code | m | blocs ok/évalués | sans syndrome (mots faux) | itér. moy. | états/s | labo k/8 [bas] |"
  " brut sym | net 10 % [bas] | ε D5 : net [bas] | ε pour net = 1024 | ε pour bas = 1024 |"
  " ε pour net = 500 | ε pour bas = 500 | q_bas (Wilson états) | BLER haut = 1 − q_bas | ε requis à q_bas")
blk_r2 = os.path.join(HERE, "rejeu", "A-r2", "blocks.csv")
r2_nets = {}
for r in frozen_rows(blk_r2):
    x = rates(r)
    net10 = x["brut"] / 1.10 * 0.998
    ed = eps_d5(x["m"])
    if ed is None:
        d5 = "- (m absent de D5)"
    else:
        nd = x["brut"] / (1 + ed) * 0.998
        d5 = f"{100 * ed:.1f} % : {nd:.1f} [{nd * x['ratio']:.1f}]"
    e1024 = x["brut"] * 0.998 / 1024 - 1
    e1024lo = x["brut"] * 0.998 * x["ratio"] / 1024 - 1
    e500 = x["brut"] * 0.998 / 500 - 1
    e500lo = x["brut"] * 0.998 * x["ratio"] / 500 - 1
    qlo = x["q"] * x["ratio"]
    r2_nets[r["code"]] = (x, net10)
    tag = "" if x["aligned"] else " (non aligné)"
    p(f"{r['code']}{tag} | {x['m']} | {x['ok']}/{x['ev']} | {r['undetected']} | {float(r['iter_mean']):.2f} |"
      f" {x['sps']:.3f} | {x['utile']:.1f} [{x['lo']:.1f}] | {x['brut']:.1f} | {net10:.1f} [{net10 * x['ratio']:.1f}] |"
      f" {d5} | {100 * e1024:.2f} % | {100 * e1024lo:.2f} % | {100 * e500:.2f} % | {100 * e500lo:.2f} % |"
      f" {qlo:.5f} | {100 * (1 - qlo):.2f} % | {100 * (1.01 / qlo - 1):.2f} %")
p("")
p("T4b. Durée d'affichage des états filmés (MESURE : tx_etats.csv, extrait de tx_log.jsonl par extrait_tx.py ;"
  " corrections : CALCUL)")
p("duration_tx_s du rejeu = durée nominale × rapport moyen de prolongation de la condition entière ;"
  " ci-dessous, somme état par état des rafraîchissements (refreshes_est / 120 Hz) des états filmés"
  " (du premier au dernier état vu, tour 0)")
txs = rcsv(HERE, "tx_etats.csv")
for rj, path in (("A-r2", blk_r2), ("A-r1-main2", os.path.join(HERE, "rejeu", "A-r1-main2", "blocks.csv"))):
    sts = [r for r in rcsv(HERE, "rejeu", rj, "states.csv") if r["combine"] == "moyenne"]
    for r in frozen_rows(path):
        if r["code"] != "LDPC(18720,6240)":
            continue
        ids = [int(s["state"]) for s in sts if s["cond"] == r["cond"]]
        lo_id, hi_id = min(ids), max(ids)
        sel = [t for t in txs if t["step"] == rj and t["cond"] == r["cond"] and t["tour"] == "0"
               and lo_id <= int(t["state"]) <= hi_id]
        refr = sum(int(t["refreshes_est"]) for t in sel)
        hold = int(sel[0]["hold"])
        dur = refr / 120
        dtx = float(r["duration_tx_s"])
        prol = sum(int(t["prolonged"]) for t in sel)
        p(f"  {rj} {r['label']} : états {lo_id} à {hi_id} ({len(sel)} affichés, {prol} prolongés) ;"
          f" {refr} rafraîchissements = {dur:.4f} s (× {refr / (len(sel) * hold):.4f} du nominal) ;"
          f" duration_tx_s du rejeu {dtx:.4f} s ; états affichés/s {len(sel) / dur:.4f} contre"
          f" {len(sel) / dtx:.4f} ; facteur sur les nets {dtx / dur:.5f}")
        if rj == "A-r2":
            fac = dtx / dur
            for code, (x, net10) in r2_nets.items():
                if x["aligned"]:
                    p(f"     {code} : net 10 % {net10:.1f} [{net10 * x['ratio']:.1f}] → {net10 * fac:.1f}"
                      f" [{net10 * x['ratio'] * fac:.1f}]")
p("")
p("Codec de blocs du produit (REJEU, rejeu/A-r2/ff1_blocks.csv) :")
for r in rcsv(HERE, "rejeu", "A-r2", "ff1_blocks.csv"):
    p(f"  {r['code']} : {r['blocks_ok']}/{r['blocks_evaluated']} ; charge fausse {r['wrong_payload']} ;"
      f" non convergés {r['not_converged']} ; CRC en défaut {r['crc_mismatch']} ; itér. {r['mean_iterations']} ;"
      f" decode_ms {r['decode_ms']} ; total_ms {r['total_ms']}")
p("")
p("Blocs en échec par état, variante gelée (echecs_par_etat.csv, A-r2) :")
ech = rcsv(HERE, "echecs_par_etat.csv")
for code in sorted({e["code"] for e in ech if e["rejeu"] == "A-r2"}):
    es = [e for e in ech if e["rejeu"] == "A-r2" and e["code"] == code]
    p(f"  {code} : {len(es)} état(s) touché(s) ; "
      + ", ".join(f"état {e['state']} {e['echecs']}/{e['blocs']}" for e in es))

p("")
p("T5. Robustesse (REJEU, A-r2, moyenne, entier_lot16, etat-labo, sweeps 0 et 1) : blocs corrects min – max"
  " par famille d'étalonnage ; « u » = mots faux à syndrome nul cumulés")
rows = rcsv(blk_r2)
fam = {"a-hist (aveugles histogramme)": lambda c: c.startswith("a-hist"),
       "a-gauss (aveugles gaussiens)": lambda c: c.startswith("a-gauss"),
       "b-mix (mélange)": lambda c: c.startswith("b-mix"),
       "o-hist (oracle histogramme)": lambda c: c == "o-hist",
       "o-gauss (oracle gaussien)": lambda c: c == "o-gauss"}
codes = ["LDPC(18720,6240)", "LDPC(16576,8288)", "LDPC(18088,10336)", "LDPC(16128,10752)"]
for fname, pred in fam.items():
    cells = []
    for code in codes:
        sel = [r for r in rows if r["combine"] == "moyenne" and r["decoder"] == "entier_lot16"
               and r["perm"] == "etat-labo" and r["code"] == code and pred(r["calib"])]
        if not sel:
            cells.append("-")
            continue
        oks = [int(r["blocks_ok"]) for r in sel]
        cells.append(f"{min(oks)}–{max(oks)}/{sel[0]['blocks_evaluated']} ({len(sel)} var., "
                     f"u {sum(int(r['undetected']) for r in sel)})")
    p(f"  {fname} | " + " | ".join(cells))
p("  Variante gelée, autres assemblages et décodeurs (sweep 0, etat-labo) :")
for code in codes + ["LDPC(16128,5376)", "LDPC(16128,8064)"]:
    sel = [r for r in rows if r["calib"] == "a-hist64x2-w8" and r["code"] == code and r["sweep"] == "0"
           and r["perm"] == "etat-labo"]
    p(f"  {code} : " + " ; ".join(f"{r['combine']}/{r['decoder']} {r['blocks_ok']}/{r['blocks_evaluated']}"
                                   for r in sorted(sel, key=lambda r: (r["combine"], r["decoder"]))))
und_all = {}
for r in rows:
    und_all[r["code"]] = und_all.get(r["code"], 0) + int(r["undetected"])
p(f"  Mots faux à syndrome nul, toutes lignes de blocks.csv ({len(rows)} lignes) : {und_all}")
p("  Classement demandé par FF1_L1_rejeu.md §10 (moyenne, entier_lot16, etat-labo) : blocs corrects")
for cal in ("a-hist64x2-w8", "a-hist64-w8", "a-hist64x4-w8", "o-hist"):
    sel = {r["code"]: r["blocks_ok"] for r in rows if r["calib"] == cal and r["combine"] == "moyenne"
           and r["decoder"] == "entier_lot16" and r["perm"] == "etat-labo"}
    p(f"    {cal} : " + " ; ".join(f"{c} {sel.get(c, '-')}" for c in codes))
p("  Permutation π FF1 (perm = ff1) : lignes par assemblage "
  + str({c: sum(1 for r in rows if r["perm"] == "ff1" and r["combine"] == c)
         for c in ("meilleure", "moyenne", "union")}))
for r in rows:
    if r["perm"] == "ff1" and r["calib"] == "a-hist64x2-w8" and r["code"] in codes:
        p(f"    ff1 / {r['calib']} / {r['combine']} / {r['decoder']} : {r['code']} {r['blocks_ok']}/{r['blocks_evaluated']}")

p("")
p("T5b. GMI aveugle contre oracle (REJEU, rejeu/*/gmi.csv, assemblage moyenne)")
for rj in ("A-r2", "A-r1-main2"):
    for r in rcsv(HERE, "rejeu", rj, "gmi.csv"):
        if r["combine"] == "moyenne" and r["calib"] in ("a-hist64x2-w8", "o-hist", "o-gauss"):
            p(f"  {rj} {r['label']} {r['calib']} : GMI i8 {float(r['gmi_i8_bits']):.4f} ; rapport à l'oracle"
              f" histogramme {r['ratio_to_oracle_hist_i8']}")
p("")
p("Front produit contre front du labo (rejeu/*/summary.txt, passe B) :")
for rj in ("A-r2", "A-r1-main2"):
    with open(os.path.join(HERE, "rejeu", rj, "summary.txt"), encoding="utf-8") as f:
        for line in f:
            if line.startswith("passe B") or line.startswith("dérive") or line.startswith("images démodulées"):
                p(f"  {rj} : {line.strip()}")

# --------------------------------------------------------------------------------------------
p("")
p("=" * 100)
p("T6. Rejeu aveugle de A-r1-main2, tenue à la main (REJEU ; nets CALCUL)")
blk_m2 = os.path.join(HERE, "rejeu", "A-r1-main2", "blocks.csv")
cond_m2 = {r["label"]: r for r in rcsv(HERE, "etapes", "A-r1-main2", "analyse", "conditions.csv")}
states_m2 = {(r["label"], r["state"]): r for r in rcsv(HERE, "rejeu", "A-r1-main2", "states.csv")
             if r["combine"] == "moyenne"}
ech_m2 = [e for e in ech if e["rejeu"] == "A-r1-main2"]
p("(a) Couverture des états vus et états en échec (states.csv, moyenne ; echecs_par_etat.csv)")
for lab in ("bin-c2-h8", "bin-c2-h6", "bin-c3-h8"):
    cov = {s: int(r["cells_observed"]) / int(r["cells_displayed"]) for (l, s), r in states_m2.items() if l == lab}
    full = {s for s, c in cov.items() if c >= 0.9}
    part = {s for s, c in cov.items() if c < 0.9}
    failed = {e["state"] for e in ech_m2 if e["label"] == lab}
    failed_all_codes = {e["state"] for e in ech_m2 if e["label"] == lab and e["echecs"] == e["blocs"]}
    obs = {}
    for (l, s), r in states_m2.items():
        if l == lab:
            obs[r["observations"]] = obs.get(r["observations"], 0) + 1
    p(f"  {lab} : affichés {cond_m2[lab]['states_displayed']} ; vus {len(cov)} (observations par état : {obs}) ;"
      f" complets (≥ 90 % des cellules) {len(full)} ; partiels {len(part)} "
      f"(couverture {', '.join(f'{100 * cov[s]:.1f} %' for s in sorted(part, key=lambda s: cov[s]))}) ;"
      f" couverture min des complets {100 * min(cov[s] for s in full):.1f} %")
    p(f"     états en échec (variante gelée, tous codes) : {sorted(failed, key=int)} ; dont partiels :"
      f" {sorted(failed & part, key=int)} ; complets touchés : "
      + (", ".join(f"état {e['state']} {e['code']} {e['echecs']}/{e['blocs']}" for e in ech_m2
                   if e["label"] == lab and e["state"] in full) or "aucun"))
p("  Images qui ont vu les états en échec (etapes/A-r1-main2/analyse/frames.csv, colonne groups"
  " « cond:état:cellules ») : index, dropped_before (images perdues juste avant), clean_row_fraction")
fr_m2 = rcsv(HERE, "etapes", "A-r1-main2", "analyse", "frames.csv")
condnum = {"bin-c2-h8": "1", "bin-c2-h6": "2", "bin-c3-h8": "3"}
failed_any = sorted({(e["label"], e["state"]) for e in ech_m2}, key=lambda t: (t[0], int(t[1])))
for lab, s in failed_any:
    seen = []
    for fr_ in fr_m2:
        for g in fr_["groups"].split(";"):
            parts = g.split(":")
            if len(parts) >= 2 and parts[0] == condnum[lab] and parts[1] == s:
                seen.append(f"image {fr_['index']} (perdues avant {fr_['dropped_before']},"
                            f" rangées propres {float(fr_['clean_row_fraction']):.4f})")
    p(f"    {lab} état {s} : " + ("; ".join(seen) or "aucune"))
nlow = sum(1 for fr_ in rcsv(HERE, "etapes", "A-r2", "analyse", "frames.csv") if float(fr_["clean_row_fraction"] or 0) < 0.5)
ndrop = sum(int(fr_["dropped_before"]) for fr_ in rcsv(HERE, "etapes", "A-r2", "analyse", "frames.csv"))
p(f"  (pour comparaison) A-r2 : images à moins de 50 % de rangées propres {nlow} sur 300 ; images perdues {ndrop}")
groupless = [fr_["index"] for fr_ in fr_m2 if not fr_["groups"]]
p(f"  A-r1-main2 : images sans aucun groupe (aucun état exploitable) : {groupless}")
obs_r2 = {}
for r in rcsv(HERE, "rejeu", "A-r2", "states.csv"):
    if r["combine"] == "moyenne":
        obs_r2[r["observations"]] = obs_r2.get(r["observations"], 0) + 1
p(f"  (pour comparaison) A-r2 bin-c2-h8 : observations par état {obs_r2}")
cells = {l: r["cells_displayed"] for (l, s), r in states_m2.items()}
p(f"  cellules de données par état (cells_displayed) : {cells}")
for stp in ("A-r1-main2", "A-r2"):
    ck = rjson(HERE, "etapes", stp, "check.json")["facts"]
    win = ck["exposure_ns_median"] / 1e6 + ck["rolling_shutter_skew_ms_median"]
    size = rjson(HERE, "etapes", stp, "stats.json")["spec"]["size"]
    p(f"  CALCUL simplifié tenue 6 ({size}, check.json de {stp}) : état de {6000 / 120:.1f} ms ; image = pose"
      f" {ck['exposure_ns_median'] / 1e6:.1f} + défilement {ck['rolling_shutter_skew_ms_median']:.3f} = {win:.3f} ms ;"
      f" période {1000 / 30:.2f} ms ; marge = {6000 / 120 - win - 1000 / 30:.3f} ms (balayage de l'écran,"
      f" temps de réponse, gigue et prolongations ignorés)")
p("")
p("(b) Deux comptabilités du débit. net_rates.py : états/s = états VUS / durée d'affichage (états non vus"
  " retirés du débit), p = échecs parmi les blocs ÉVALUÉS (non vus ignorés). Côté émetteur : tous les"
  " états affichés émis, p_tot = 1 − blocs corrects / blocs affichés (non vus = effacements).")
p("cond | code | états vus/affichés | net_rates : états/s, net 10 % [bas], valide ? |"
  " émetteur : brut émis, p_tot %, valide à 10 % ?, ε_min %, net à ε_min (= net_max)")
for r in frozen_rows(blk_m2):
    x = rates(r)
    lab = r["label"]
    disp_states = int(cond_m2[lab]["states_displayed"])
    net10 = x["brut"] / 1.1 * 0.998
    valid = x["q"] * 1.1 >= 1.01
    bps = x["disp"] / x["states"]
    brut_emis = (bps * x["m"] - 1) * 256 * disp_states / x["dur"] / 1024
    qtot = x["ok"] / (bps * disp_states)
    eps_min = 1.01 / qtot - 1
    netmax = brut_emis * qtot * 0.998 / 1.01
    tag = "" if x["aligned"] else " (non aligné)"
    p(f"{lab} | {r['code']}{tag} | {x['states']}/{disp_states} | {x['sps']:.3f}, {net10:.1f} "
      f"[{net10 * x['ratio']:.1f}], {'oui' if valid else 'NON'} | {brut_emis:.1f}, {100 * (1 - qtot):.2f},"
      f" {'oui' if qtot * 1.1 >= 1.01 else 'NON'}, {100 * eps_min:.1f}, {netmax:.1f}")
p("")
p("(c) CALCUL, extrapolation à pleine cadence sans image perdue : chaque état affiché supposé vu en"
  " entier et décodé comme les états complets de la rafale ; borne basse = net × Wilson 95 % (états"
  " complets sans échec / états complets), donnée pour la tenue 8 seulement : en tenue 6, la couverture"
  " à pleine cadence n'a pas été mesurée et aucune borne basse n'est donnée")
p("cond | code | états/s (affichés/durée) | états complets sans échec | net 10 % [bas] | ε D5 : net [bas]")
for r in frozen_rows(blk_m2):
    x = rates(r)
    lab = r["label"]
    if lab == "bin-c3-h8":
        continue
    disp_states = int(cond_m2[lab]["states_displayed"])
    cov = {s: int(rr["cells_observed"]) / int(rr["cells_displayed"]) for (l, s), rr in states_m2.items() if l == lab}
    full = {s for s, c in cov.items() if c >= 0.9}
    bad = {e["state"] for e in ech_m2 if e["label"] == lab and e["code"] == r["code"] and e["state"] in full}
    wl = wilson_lo(len(full) - len(bad), len(full))
    sps_full = disp_states / x["dur"]
    bps = x["disp"] / x["states"]
    brut = (bps * x["m"] - 1) * 256 * sps_full / 1024
    h8 = lab == "bin-c2-h8"
    cells = []
    for e in (0.10, eps_d5(x["m"])):
        if e is None:
            cells.append("- (m absent de D5)")
            continue
        net = brut / (1 + e) * 0.998
        pre = "" if e == 0.10 else f"{100 * e:.1f} % : "
        cells.append(f"{pre}{net:.1f} [{net * wl:.1f}]" if h8 else f"{pre}{net:.1f} [sans objet]")
    tag = "" if x["aligned"] else " (non aligné)"
    p(f"{lab} | {r['code']}{tag} | {sps_full:.3f} | {len(full) - len(bad)}/{len(full)}"
      + (f" (Wilson {wl:.4f})" if h8 else "") + " | " + " | ".join(cells))

# --------------------------------------------------------------------------------------------
p("")
p("=" * 100)
p("T7. Codes du labo, LLR gaussiens étalonnés à bits connus (REJEU, codes/codes.csv ; au plus 4000 blocs"
  " décodés par évaluation, blocks_ok extrapolé)")
p("rafale | condition | code | blocs affichés / perdus / évalués | corrects estimés | part des évalués |"
  " part des affichés | utile labo Kio/s [bas]")
for s in ("A-r2", "A-r1-main2"):
    for r in rcsv(HERE, "etapes", s, "codes", "codes.csv"):
        if r["family"] != "ldpc" or r["label"] not in ("bin-c2-h8", "bin-c2-h6"):
            continue
        ok, ev, disp = float(r["blocks_ok"]), int(r["blocks_eval"]), int(r["blocks_displayed"])
        p(f"{s} | {r['label']} | {r['code']} | {disp} / {r['blocks_lost']} / {ev} | {ok:.1f} | {100 * ok / ev:.1f} % |"
          f" {100 * ok / disp:.1f} % | {float(r['utile_octet_s']) / 1024:.1f} [{float(r['utile_ci_lo_states_octet_s']) / 1024:.1f}]")

# --------------------------------------------------------------------------------------------
p("")
p("=" * 100)
p("T8. Coût de décodage relevé par l'outil de rejeu (REJEU, durées murales sur PC chargé, 32 fils rayon ;"
  " variante gelée)")
p("rafale | condition | code | blocs évalués | decode_ms | durée affichée s | decode / durée")
for rj, path in (("A-r2", blk_r2), ("A-r1-main2", blk_m2)):
    for r in frozen_rows(path):
        d = float(r["duration_tx_s"])
        p(f"{rj} | {r['label']} | {r['code']} | {r['blocks_evaluated']} | {r['decode_ms']} | {d:.3f} |"
          f" {float(r['decode_ms']) / (1000 * d):.3f}")
p("")
p("=" * 100)
p("T9. CALCUL indicatif : codes alignés de rendement 2/3 (JAMAIS construits ni rejoués), M = 20,"
  " 1 102 500 cellules de données par état, états/s de A-r2")
x = rates(frozen_rows(blk_r2)[0])
for m in (5, 6):
    k = 96 + 2048 * m
    n = k * 3 // 2
    bps = 1102500 // n
    sym = bps * m - 1
    brut = sym * 256 * x["sps"] / 1024
    p(f"  LDPC({n},{k}) : n % 3 = {n % 3}, k % 8 = {k % 8} ; {bps} blocs/état ; {sym} symboles/état ;"
      f" brut {brut:.1f} ; net 10 % {brut / 1.1 * 0.998:.1f}")

for rj in ("A-r2", "A-r1-main2"):
    tm = {r["stage"]: r for r in rcsv(HERE, "rejeu", rj, "timings.csv")}
    for stg in ("front_image_total", "front_marqueurs_homographie", "calib_a-hist64x2-w8_moyenne_par_etat",
                "signes_permutation_etat", "decodage_entier_lot16_ms_par_bloc_n18088"):
        t = tm.get(stg)
        if t:
            p(f"  {rj} {stg} : n {t['n']} ; médiane {t['median_ms']} ms ; p95 {t['p95_ms']} ms")
