"""Relevés de la séance G (LECTURE SEULE du dossier de séance) : continuité des journaux d'émission,
prises (horodatage, échelle médiane des images verrouillées), cadrages.

Usage : python -I -B -X utf8 releves.py <séance> <sortie.json>
Échelle : colonne `echelle` de <séance>/analyse/<émission>/rx/<prise>/dec_eq/rapport/images.csv (front de
vorqalux fast-decode, images verrouillées), mêmes définitions que geometrie.py de C0 (médiane ; éq. 4K =
échelle × 3840 / largeur de capture ; début et fin : moyenne à ± 0,25 s du premier et du dernier instant).
"""
import collections, csv, glob, json, os, statistics, sys
S = sys.argv[1].rstrip("/")
OUT = sys.argv[2]
EM = {"GC": "E20261206-223329-GC", "GA": "E20261206-231249-GA"}
PRISES = ["GC-E4", "GC-E1", "GC-E3", "GC-E5p", "GC-E5", "GC-E2", "GA-E1", "GA-E3"]
res = {"emissions": {}, "prises": {}, "cadrages": []}
for lab, E in EM.items():
    p = f"{S}/emissions/{E}/txlog.jsonl"
    types = collections.Counter(); seqs = []; counters = []; tags = set(); progs = set(); start = end = None
    n = 0; prolonged = 0; par_tranche = collections.Counter()
    with open(p, encoding="utf-8") as fh:
        for line in fh:
            n += 1
            j = json.loads(line)
            t = j.get("type")
            if t == "start" or (t is None and "emission" in j):
                t = "start"; start = j
                tags.add(j["emission"]["tag"]); progs.add(j["emission"]["program"]["text"])
            types[t] += 1
            if t == "state":
                seqs.append(j["seq"]); counters.append(j["counter"]); prolonged += bool(j["prolonged"])
                par_tranche[j["seq"] // 1000 * 1000] += bool(j["prolonged"])
            if t == "end":
                end = j
    contig_seq = seqs == list(range(len(seqs)))
    contig_cnt = all(b - a == 1 for a, b in zip(counters, counters[1:]))
    res["emissions"][E] = {"lignes": n, "types_de_lignes": dict(types), "etats": len(seqs),
        "seq_contigus": contig_seq, "compteurs_contigus": contig_cnt, "compteur_initial": counters[0],
        "compteur_final": counters[-1], "etiquettes": sorted(tags), "programmes": sorted(progs),
        "prolonges": prolonged, "prolonges_par_tranche_de_1000_etats": {str(k): v for k, v in sorted(par_tranche.items()) if v},
        "end": end}
for pr in PRISES:
    d = f"{S}/{pr}"
    ep = json.load(open(f"{d}/emission_prise.json", encoding="utf-8"))
    cap = glob.glob(f"{d}/capture/s1_*")[0]
    meta = json.load(open(f"{cap}/meta.json", encoding="utf-8"))
    fr = [json.loads(l) for l in open(f"{cap}/frames.jsonl", encoding="utf-8") if l.strip()]
    E = EM[pr[:2]]
    img = list(csv.DictReader(open(f"{S}/analyse/{E}/rx/{pr}/dec_eq/rapport/images.csv", encoding="utf-8")))
    L = [r for r in img if r["verrouillee"] == "1" and r["echelle"]]
    sc = [float(r["echelle"]) for r in L]
    k4 = 3840 / meta["width"]
    t = [float(r["t_s"]) for r in L]
    def at(t0):
        sel = [float(r["echelle"]) for r in L if abs(float(r["t_s"]) - t0) <= 0.25]
        return statistics.fmean(sel) if sel else None
    deb, fin = at(t[0] + 0.25), at(t[-1] - 0.25)
    q = statistics.quantiles(sc, n=20)
    masks = collections.Counter(r["marqueurs"] for r in img)
    persec = collections.defaultdict(list)
    for r in L: persec[int(float(r["t_s"]))].append(float(r["echelle"]))
    med_s = [statistics.median(v) for k, v in sorted(persec.items())]
    res["prises"][pr] = {
        "emission": E, "capture": f"{meta['width']}x{meta['height']}", "images": len(img),
        "images_meta": meta["frame_count"], "verrouillees": len(L), "masques": dict(masks),
        "echelle_capture_mediane": round(statistics.median(sc), 4), "facteur_eq4K": k4,
        "echelle_eq4K_mediane": round(statistics.median(sc) * k4, 4),
        "echelle_eq4K_min": round(min(sc) * k4, 4), "echelle_eq4K_max": round(max(sc) * k4, 4),
        "echelle_eq4K_p5": round(q[0] * k4, 4), "echelle_eq4K_p95": round(q[-1] * k4, 4),
        "echelle_eq4K_debut": round(deb * k4, 4), "echelle_eq4K_fin": round(fin * k4, 4),
        "derive_pct": round((fin / deb - 1) * 100, 2),
        "etendue_mediane_par_seconde_eq4K": [round(min(med_s) * k4, 4), round(max(med_s) * k4, 4)],
        "rms_px_median": round(statistics.median(float(r["rms_px"]) for r in L if r["rms_px"]), 3),
        "rangees_propres_moy": round(statistics.fmean(float(r["rangees_propres"]) for r in L if r["rangees_propres"]), 4),
        "duree_capteur_s": round((fr[-1]["sensor_timestamp_ns"] - fr[0]["sensor_timestamp_ns"]) / 1e9, 3),
        "pose_ns_med": statistics.median(r["exposure_ns"] for r in fr if r.get("exposure_ns") is not None), "iso_med": statistics.median(r["iso"] for r in fr if r.get("iso") is not None),
        "focus_dpt": [min(r["focus_distance"] for r in fr if r.get("focus_distance") is not None), max(r["focus_distance"] for r in fr if r.get("focus_distance") is not None)],
        "dropped": sum(r.get("dropped_before") or 0 for r in fr),
        "emission_avant_unix": ep["avant"]["unix"], "emission_apres_unix": ep["apres"]["unix"],
        "meme_processus": ep["avant"]["pid"] == ep["apres"].get("pid", ep["avant"]["pid"]) if "pid" in ep["apres"] else None,
        "apres": {k: ep["apres"].get(k) for k in ("processus_vivant", "emission_courante", "start_sha256", "ligne_end", "journal_dernier_seq")},
        "avant_seq": ep["avant"]["journal_dernier_seq"], "start_sha256_avant": ep["avant"]["start_sha256"],
    }
for d in sorted(glob.glob(f"{S}/*-cadrage-*")):
    j = json.load(open(f"{d}/cadrage.json", encoding="utf-8"))
    res["cadrages"].append({"dossier": os.path.basename(d), "etape": j["etape"], "capture": j["capture"],
        "fenetre_eq4k": j["fenetre_eq4k"], "images": j["images"], "verrouillees": j["verrouillees"],
        "a_4_marqueurs": j["a_4_marqueurs"], "echelle_eq4k_mediane": j["echelle_eq4k_mediane"],
        "echelle_eq4k_min": j["echelle_eq4k_min"], "echelle_eq4k_max": j["echelle_eq4k_max"],
        "verdict": j["verdict"]})
json.dump(res, open(OUT, "w", encoding="utf-8", newline="\n"), ensure_ascii=False, indent=1)
