"""Tableau des passes temps réel du banc FF1 sur le téléphone (rapport FF1_L8_banc_S24.md).

Usage : python -I -X utf8 tableau.py [DOSSIER_JSON ...]
Sans argument : run1/json, soutenu/json, soutenu2/json à côté de ce script.
Une ligne par fichier realtime_*.json, dans l'ordre d'exécution (horodatage du rapport).

Sorties de `tools/ff1_bench_phone.sh soutenu` (banc v2, docs/reports/FF1_banc_telephone_v2.md) :
colonne « Égaliseur » (dès qu'une sortie porte le champ `egaliseur_voisinage`), synthèse par
réglage (fils de front, vitesse, égaliseur), colonne « Hors rejeu (s) » et tableau des relevés
`releves.txt` (format « # releves v2 ») : alimentation (branché ou non), état de charge, niveau,
état thermique, températures SKIN / BAT / AP lues dans la section « Current temperatures from
HAL » de dumpsys thermalservice (à défaut, valeur de la section « Cached » marquée « (cache) »),
mémoire du processus, fréquences courante et maximale permise par groupe de cœurs. Les sorties
d'avant le banc v2 donnent exactement le tableau d'origine.

« Hors rejeu » : durée murale de la passe (`mur_s` d'avancement.txt, écrite par le script du
téléphone avec `date`, horloge qui CONTINUE pendant une mise en veille) moins la durée mesurée
par le binaire (`replay_wall_s` + `drain_s` + `amorcage_ms`, mesurées par `Instant`, soit
CLOCK_MONOTONIC, qui S'ARRÊTE pendant la veille). Coût normal : chargement de l'extrait et
écriture des sorties, 1 à 2 s (± 1 s : `date +%s` est à la seconde) ; au-delà de 5 s, la passe
est marquée « VEILLE ? » : le téléphone a probablement dormi pendant la passe. (/proc/uptime ne
convient pas : il suit CLOCK_BOOTTIME, qui compte aussi le temps de veille.)
"""
import glob
import json
import os
import re
import sys

ici = os.path.dirname(os.path.abspath(__file__))
dossiers = sys.argv[1:] or [os.path.join(ici, d, "json") for d in ("run1", "soutenu", "soutenu2")]


def fmax(freqs):
    """Fréquence maximale PERMISE (MHz) d'un cœur de chaque classe (c0/c1/c2/c3 : cœurs 0, 4, 7, 9).

    Autre appareil que le S24+ (moins de dix cœurs) : un nombre par suite de cœurs consécutifs
    de même plafond."""
    try:
        if len(freqs) >= 10:
            return "/".join(str(round(freqs[c]["khz_max_permis"] / 1000)) for c in (0, 4, 7, 9))
        vals = [round(f["khz_max_permis"] / 1000) for f in freqs]
        return "/".join(str(v) for i, v in enumerate(vals) if i == 0 or v != vals[i - 1])
    except (IndexError, TypeError, KeyError):
        return "?"




def murs(d):
    """Durée murale de chaque passe (étiquette → secondes) lue dans avancement.txt, s'il existe."""
    r = {}
    try:
        with open(os.path.join(d, "avancement.txt"), encoding="utf-8", errors="replace") as fh:
            for l in fh:
                m = re.match(r"^fin (\S+) \d+ rc=\S+ mur_s=(\d+)", l.strip())
                if m:
                    r[m.group(1)] = int(m.group(2))
    except OSError:
        pass
    return r


def hors_rejeu(mur, s):
    if mur is None:
        return "-"
    try:
        h = mur - (s["replay_wall_s"] + s.get("drain_s", 0.0) + s.get("amorcage_ms", 0.0) / 1000.0)
    except (KeyError, TypeError):
        return "?"
    return f"{h:.0f}" + (" VEILLE ?" if h > 5 else "")


passes = []
for d in dossiers:
    lignes = []
    for f in glob.glob(os.path.join(d, "realtime_*.json")):
        s = json.load(open(f, encoding="utf-8"))
        lignes.append((s.get("horodatage_unix_s", 0), f, s))
    passes.append((d, sorted(lignes, key=lambda x: (x[0], x[1]))))
v2 = any("egaliseur_voisinage" in s.get("parametres", {}) for _, ls in passes for _, _, s in ls)

print("| Passe | Vitesse | Fronts | " + ("Égaliseur | " if v2 else "") + "Durée (s) | Temps réel | États perdus / clos | Blocs décodés / affichés "
      "| Images retirées | Front p50 / p95 (ms) | Étalonnage p50 | LDPC p50 | État p95 (ms) | Fils occupés "
      "| Mémoire pic (Mio) | Fréquence max permise avant → après (MHz, c0/c1/c2/c3) |" + (" Hors rejeu (s) |" if v2 else ""))
print("|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|" + ("---|---|" if v2 else ""))
groupes = {}
for d, lignes in passes:
    mu = murs(d)
    for _, f, s in lignes:
        L = s["latency_ms"]
        p = s["parametres"]
        th = p.get("threads", {})
        fronts = th[0] if isinstance(th, list) and th else "?"
        ta = fmax(s.get("frequences_avant"))
        tb = fmax(s.get("frequences_apres"))
        nom = os.path.basename(f)[len("realtime_"):-len(".json")]
        eq = "OUI" if p.get("egaliseur_voisinage") else "non"
        print(f"| {os.path.basename(os.path.dirname(d))}/{nom} | ×{p['speed']} | {fronts} "
              + (f"| {eq} " if v2 else "")
              + f"| {s['replay_wall_s']:.0f} "
              f"| {'TENU' if s['realtime_held'] else 'non tenu'} | {s['states_lost']} / {s['states_closed']} "
              f"| {s['blocks_decoded']} / {s['blocks_shown']} | {s['evicted_predicted_covered']} "
              f"| {L['front']['p50']:.1f} / {L['front']['p95']:.1f} | {L['calib']['p50']:.1f} "
              f"| {L['ldpc']['p50']:.1f} | {L['state_total']['p95']:.0f} "
              f"| {s['busy_threads_equivalent']:.2f} | {s['memoire'].get('processus_pic_mio', '?')} "
              f"| {ta} → {tb} |"
              + (f" {hors_rejeu(mu.get(nom), s)} |" if v2 else ""))
        g = groupes.setdefault((p["speed"], fronts, eq), [0, 0, 0, 0, 0, 0])
        g[0] += 1
        g[1] += int(bool(s["realtime_held"]))
        g[2] += s["states_lost"]
        g[3] += s["states_closed"]
        g[4] += s["blocks_decoded"]
        g[5] += s["blocks_shown"]

if v2 and groupes:
    print()
    print("Synthèse par réglage (toutes les passes de ce réglage, dans l'ordre du plan ou non) :")
    print()
    print("| Vitesse | Fronts | Égaliseur | Passes | Tenues | États perdus / clos | Blocs décodés / affichés |")
    print("|---|---|---|---|---|---|---|")
    for (v, fr, eq), g in sorted(groupes.items(), key=lambda x: (x[0][0], str(x[0][1]), x[0][2])):
        print(f"| ×{v} | {fr} | {eq} | {g[0]} | {g[1]} | {g[2]} / {g[3]} | {g[4]} / {g[5]} |")


def releves(path):
    """Blocs d'un releves.txt du banc v2 (première ligne « # releves v2 »), dans l'ordre."""
    with open(path, encoding="utf-8", errors="replace") as fh:
        texte = fh.read().replace("\r", "")
    if not texte.startswith("# releves v2"):
        return []
    blocs, b, section = [], None, ""
    for l in texte.split("\n"):
        m = re.match(r"^=== (.*?) \| (\d+) \| (\S+)", l)
        if m:
            b = {"nom": m.group(1), "unix": int(m.group(2)), "heure": m.group(3), "temp": {},
                 "temp_autre": {}, "freq": [], "proc": []}
            blocs.append(b)
            section = ""
            continue
        if b is None:
            continue
        t = l.strip()
        m = re.match(r"^(AC powered|USB powered|Wireless powered|Dock powered|status|level|temperature|current now|voltage|Charge counter): (.*)$", t)
        if m:
            b[m.group(1)] = m.group(2).strip()
            continue
        m = re.match(r"^Thermal Status: (\d+)", t)
        if m:
            b["thermique"] = m.group(1)
            continue
        if t.endswith("emperatures:") or "emperatures from HAL" in t:
            section = t
            continue
        m = re.search(r"Temperature\{mValue=([-0-9.]+), .*mName=([A-Z]+),", t)
        if m:
            cible = b["temp"] if "HAL" in section else b["temp_autre"]
            cible[m.group(2)] = m.group(1)
            continue
        if t.startswith("processus "):
            rss = re.search(r"VmRSS: *(\d+)", t)
            hwm = re.search(r"VmHWM: *(\d+)", t)
            b["proc"].append((int(rss.group(1)) // 1024 if rss else None, int(hwm.group(1)) // 1024 if hwm else None))
            continue
        m = re.match(r"^frequence (\S+) coeurs (\S*) cur (\S*) max_permis (\S*) max_nominal (\S*)", t)
        if m:
            b["freq"].append(m.groups())
    return blocs


def mhz(v):
    try:
        return str(round(int(v) / 1000))
    except (TypeError, ValueError):
        return "?"


ALIM = (("AC powered", "secteur"), ("USB powered", "USB"), ("Wireless powered", "sans fil"), ("Dock powered", "socle"))
CHARGE = {"1": "inconnu", "2": "en charge", "3": "décharge", "4": "pas en charge", "5": "pleine"}

for d in dossiers:
    p = os.path.join(d, "releves.txt")
    if not os.path.isfile(p):
        continue
    bl = releves(p)
    if not bl:
        continue
    print()
    print(f"Relevés de {os.path.basename(os.path.dirname(d))} (dumpsys battery et thermalservice, /proc, /sys ; "
          "températures : section « Current temperatures from HAL », à défaut valeur « Cached » marquée « (cache) » ; "
          "mise en veille : voir la colonne « Hors rejeu » des passes) :")
    print()
    print("| Relevé | Heure | Écoulé (s) | Alimentation | Charge | Niveau (%) | État thermique | SKIN (°C) | BAT (°C) | AP (°C) "
          "| Processus RSS / pic (Mio) | Fréquence courante (MHz, par groupe) | Fréquence max permise / nominale (MHz, par groupe) |")
    print("|---|---|---|---|---|---|---|---|---|---|---|---|---|")
    t0 = bl[0]["unix"]
    for b in bl:
        branche = [nom for k, nom in ALIM if b.get(k) == "true"]
        alim = "+".join(branche) if branche else ("non" if any(k in b for k, _ in ALIM) else "?")
        temp = {k: (b["temp"][k] if k in b["temp"] else (f"{b['temp_autre'][k]} (cache)" if k in b["temp_autre"] else "?"))
                for k in ("SKIN", "BAT", "AP")}
        proc = " ; ".join(f"{r if r is not None else '?'} / {h if h is not None else '?'}" for r, h in b["proc"]) or "-"
        cur = "/".join(mhz(f[2]) for f in b["freq"]) or "?"
        mx = "/".join(f"{mhz(f[3])}" for f in b["freq"]) or "?"
        nomi = "/".join(f"{mhz(f[4])}" for f in b["freq"]) or "?"
        print(f"| {b['nom']} | {b['heure']} | {b['unix'] - t0} | {alim} | {CHARGE.get(b.get('status', ''), b.get('status', '?'))} "
              f"| {b.get('level', '?')} | {b.get('thermique', '?')} | {temp.get('SKIN', '?')} | {temp.get('BAT', '?')} "
              f"| {temp.get('AP', '?')} | {proc} | {cur} | {mx} / {nomi} |")
