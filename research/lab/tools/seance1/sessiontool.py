#!/usr/bin/env python3
"""Outils de séance de lab-run.sh : capturer d'abord, rapatrier ensuite (rapatriement différé).

Usage : python -I -B -X utf8 research/lab/tools/seance1/sessiontool.py <commande> …

  plan-bytes PLAN ÉTAPE[,ÉTAPE…]     octets prévus (images × plan, × 1,5 avec chroma) : « total » puis
                                     une ligne par étape ; code 3 si une étape manque au plan
  display DISPLAYS.json LxH [INDEX]   écran de l'étape dans `lab-tx displays --json` : « INDEX HDR(oui|non)
                                     LxH nom » ; par index si donné, sinon par résolution (code 3 :
                                     introuvable ou ambigu)
  qpc-anchor                          ancre horloge du PC : QPC (QueryPerformanceCounter) ↔ temps Unix (JSON)
  txcheck --txlog F --frames F --clock F [--out F] [--margin S] [--gap-ms M]
                                      l'émetteur affichait-il pendant toute la rafale ? (journal lab-tx
                                      `vqlab-txlog-1` ou journal du produit `vorqalux-ff1-txlog-1`,
                                      reconnu par sa ligne start ; horodatages capteur du téléphone,
                                      ancres d'horloge) ; code 0 COUVERT, 3 PARTIEL (≤ 5 % de la rafale
                                      sans émetteur ou dans l'incertitude), 1 NON COUVERT, 2 INDÉTERMINÉ ;
                                      FF1 : aussi états prolongés (nombre, part) et cadence d'états
                                      mesurée pendant la rafale
  runenv ÉTAPE                        affectations bash (quotées) tirées de run.json (--finish)
  mark ÉTAPE ÉTAT [DÉTAIL]            consigne un état dans <étape>/finish.json (et run.json → pull_state) ;
                                      étape close (abandonnée, sans jeu) : historique seulement
  stages ÉTAPE                        états consignés dans finish.json (un par ligne)
  pending SÉANCE|ÉTAPE                étapes à terminer (capture à vérifier, rapatriement différé…), dans
                                      l'ORDRE DE CAPTURE ; jamais une étape close
  status SÉANCE|ÉTAPE [--seuil-gib N] où en est chaque étape : capturée / rapatriée / téléphone vidé /
                                      analysée / contrôlée / codes / déchargée ; pour une séance, rappel
                                      des rafales non rapatriées (suivi, phone_reserve.jsonl) et du seuil
                                      de lab-run.sh (--max-unpulled-gib)

Banc de mesure seulement : rien n'est jamais renvoyé à l'émetteur (protocole unidirectionnel).
"""
import calendar
import csv
import glob
import json
import math
import os
import re
import shlex
import sys
import time

FINISH_FORMAT = "vqlab-finish-1"
OFFLOAD_FORMAT = "vqlab-offload-1"
# États consignés dans finish.json, dans l'ordre du cycle d'une étape différée.
STAGES = ("capture_sent", "captured", "pulled", "phone_deleted", "analyzed", "multires", "checked", "codes",
          "offloaded")
# États qui ne sont pas des étapes du cycle : consignés dans « stages » (sauf pull_failed : historique).
OTHER = ("phone_delete_pending", "pull_failed", "discarded", "tx_not_covered", "capture_unsure", "capture_absent",
         "partial_accepted", "decoded",
         # Prise FF1-H « à vérifier » dont la continuité de l'émission n'a pu être établie a posteriori
         # (lab-run.sh --finish, seanceG/emission.py apres --differe ; relecture du lot G0).
         "emission_rompue")
FF1_TXLOG_FORMAT = "vorqalux-ff1-txlog-1"
# Étape CLOSE : abandonnée par l'opérateur (--discard) ou sans aucun jeu sur le téléphone (commande
# refusée, rien d'enregistré, constaté par --finish) : plus jamais reprise, plus rien n'y est changé.
CLOSED = ("discarded", "capture_absent")
# run.json → pull_state, lisible par l'opérateur et par les autres outils.
PULL_STATE = {"capture_sent": "capture en cours", "captured": "en attente", "pulled": "rapatrié, vérifié",
              "pull_failed": "en attente (échec, reprise)", "capture_unsure": "à vérifier",
              "capture_absent": "aucun jeu enregistré", "discarded": "abandonné"}


def load_json(p):
    with open(p, encoding="utf-8") as fh:
        return json.load(fh)


def dump_json(p, obj):
    tmp = p + ".tmp"
    with open(tmp, "w", encoding="utf-8", newline="\n") as fh:
        json.dump(obj, fh, ensure_ascii=False, indent=1)
        fh.write("\n")
    os.replace(tmp, p)


# ------------------------------------------------------------------------------------------ plan
def plan_rows(plan):
    rows = {}
    with open(plan, encoding="utf-8") as fh:
        for line in fh:
            if not line.strip() or line.startswith("#"):
                continue
            f = line.rstrip("\r\n").split("\t")
            if f[0] == "step" or len(f) < 13:
                continue
            rows[f[0]] = f
    return rows


def step_bytes(row):
    w, h = (int(v) for v in row[4].split("x"))
    frames = int(row[11])
    chroma = row[8].strip().lower() == "true"
    return int(round(w * h * frames * (1.5 if chroma else 1.0)))


def cmd_plan_bytes(args):
    plan, steps = args[0], [s for s in args[1].split(",") if s]
    rows = plan_rows(plan)
    missing = [s for s in steps if s not in rows]
    if missing:
        print("absentes du plan : " + ", ".join(missing), file=sys.stderr)
        return 3
    per = [(s, step_bytes(rows[s])) for s in steps]
    print(sum(b for _, b in per))
    for s, b in per:
        print(f"{s} {b}")
    return 0


# ------------------------------------------------------------------------------------------ écrans
def cmd_display(args):
    path, wh = args[0], args[1]
    index = args[2] if len(args) > 2 and args[2] != "" else None
    try:
        ds = load_json(path)
    except (OSError, ValueError) as e:
        print(f"displays.json illisible : {e}", file=sys.stderr)
        return 3
    w, h = (int(v) for v in wh.split("x"))
    if index is not None:
        cand = [d for d in ds if str(d.get("index")) == str(index)]
        if cand and (cand[0].get("width"), cand[0].get("height")) != (w, h):
            print(f"écran {index} : {cand[0].get('width')}×{cand[0].get('height')} ≠ {w}×{h} attendu "
                  f"(index faux ? lire `lab-tx displays`)", file=sys.stderr)
            return 3
    else:
        cand = [d for d in ds if (d.get("width"), d.get("height")) == (w, h)]
    if len(cand) != 1:
        what = f"index {index}" if index is not None else f"{w}×{h}"
        print(f"écran {what} : {len(cand)} correspondance(s) dans displays.json "
              f"({', '.join(str(d.get('index')) + '=' + str(d.get('width')) + 'x' + str(d.get('height')) for d in ds)})",
              file=sys.stderr)
        return 3
    d = cand[0]
    hdr = d.get("hdr_enabled")
    print(f"{d.get('index')} {'oui' if hdr else ('non' if hdr is False else 'inconnu')} "
          f"{d.get('width')}x{d.get('height')} {d.get('gdi_name') or ''}".rstrip())
    return 0


# ------------------------------------------------------------------------------------------ horloges
def qpc_now():
    import ctypes
    v = ctypes.c_int64()
    ctypes.windll.kernel32.QueryPerformanceCounter(ctypes.byref(v))
    return v.value


def qpc_freq():
    import ctypes
    v = ctypes.c_int64()
    ctypes.windll.kernel32.QueryPerformanceFrequency(ctypes.byref(v))
    return v.value


def cmd_qpc_anchor(_args):
    """Paire (QPC, temps Unix) prise au plus serré (meilleure de 20 encadrements)."""
    if os.name != "nt":
        print(json.dumps({"error": "QPC indisponible hors Windows"}))
        return 2
    best = None
    for _ in range(20):
        a = qpc_now()
        t = time.time_ns()
        b = qpc_now()
        if best is None or b - a < best[1] - best[0]:
            best = (a, b, t)
    a, b, t = best
    print(json.dumps({"qpc": (a + b) // 2, "qpc_frequency": qpc_freq(), "unix_ns": t,
                      "uncertainty_ns": int((b - a) * 1e9 / qpc_freq())}))
    return 0


def read_jsonl(p):
    out = []
    with open(p, encoding="utf-8") as fh:
        for line in fh:
            line = line.strip()
            if line:
                try:
                    out.append(json.loads(line))
                except ValueError:
                    pass  # dernière ligne tronquée (journal en cours d'écriture)
    return out


def phone_offset(clock):
    """Décalage temps Unix du PC − horloge capteur du téléphone (REALTIME = elapsedRealtime =
    CLOCK_BOOTTIME, lue dans /proc/uptime), en ns, et son incertitude. Rend (None, raison) si
    les échantillons manquent ou se contredisent."""
    best = None
    for s in clock.get("phone_samples") or []:
        try:
            before, after = int(s["pc_before_ns"]), int(s["pc_after_ns"])
            up_ns = int(round(float(str(s["uptime"]).split()[0]) * 1e9))
        except (KeyError, ValueError, TypeError, IndexError):
            continue
        if after < before:
            continue
        half = (after - before) // 2
        off = before + half - up_ns
        unc = half + 10_000_000  # résolution de /proc/uptime : 10 ms
        if best is None or unc < best[1]:
            best = (off, unc)
    if best is None:
        return None, "aucun échantillon /proc/uptime exploitable"
    # Contrôle croisé : elapsed_ms de status.json (republié chaque seconde) doit être proche.
    xs = clock.get("status_elapsed_ms")
    xs_pc = clock.get("status_pc_ns")
    if isinstance(xs, (int, float)) and isinstance(xs_pc, int):
        est = xs_pc - best[0]  # horloge téléphone estimée au moment de la lecture, ns
        if not (-5e9 <= est - xs * 1e6 <= 5e9):
            return None, (f"/proc/uptime et status.json → elapsed_ms se contredisent "
                          f"({(est - xs * 1e6) / 1e9:+.1f} s) : horloge capteur non reliée")
    return best, None


def cmd_txcheck(args):
    opts = {}
    i = 0
    while i < len(args):
        if args[i].startswith("--") and i + 1 < len(args):
            opts[args[i][2:]] = args[i + 1]
            i += 2
        else:
            i += 1
    out = {"format": "vqlab-txcheck-1", "nature": "contrôle de banc (horloges PC et téléphone reliées)",
           "verdict": "INDÉTERMINÉ", "raisons": []}
    code = 2
    try:
        res = txcheck(opts, out)
        code = res
    except (OSError, ValueError, KeyError) as e:
        out["raisons"].append(f"lecture impossible : {e}")
    if opts.get("out"):
        dump_json(opts["out"], out)
    print(f"émetteur pendant la rafale : {out['verdict']}"
          + (f" - {'; '.join(out['raisons'])}" if out["raisons"] else ""))
    for k in ("avance_s", "marge_fin_s", "trou_max_ms", "incertitude_ms", "etats_rafale", "etats_prolonges_rafale",
              "part_prolongee_rafale", "cadence_etats_mesuree", "cadence_etats_nominale", "etats_prolonges_total",
              "part_prolongee_total"):
        if k in out:
            print(f"   {k} = {out[k]}")
    return code


def txcheck(opts, out):
    margin = float(opts.get("margin", "0.10"))
    gap_limit_ms = float(opts.get("gap-ms", "100"))
    recs = read_jsonl(opts["txlog"])
    start = next((r for r in recs if r.get("type") == "start"), None)
    if start is not None and start.get("format") == FF1_TXLOG_FORMAT:
        return txcheck_ff1(opts, out, recs, start, margin, gap_limit_ms)
    end = next((r for r in recs if r.get("type") == "end"), None)
    pres = [r for r in recs if r.get("type") == "present" and r.get("qpc_presented") is not None]
    if start is None or not pres:
        out["raisons"].append("journal sans enregistrement start ou sans présentation (lab-tx arrêté ? "
                              "journal non vidé ?)")
        return 2
    if end is None:
        out["raisons"].append("journal sans enregistrement end : émetteur interrompu (Échap, erreur) ?")
    elif end.get("error"):
        out["raisons"].append(f"émetteur en erreur : {end.get('error')}")
    freq = float(start.get("qpc_frequency") or 1e7)
    clock = load_json(opts["clock"])
    anc = clock.get("qpc_anchor") or {}
    if not anc.get("qpc") or not anc.get("unix_ns"):
        # Repli : la ligne first_present du journal (lab-tx du lot C) porte qpc_presented et unix_ms.
        fp = next((r for r in recs if r.get("type") == "first_present"), None)
        if fp and fp.get("qpc_presented") and fp.get("unix_ms"):
            anc = {"qpc": fp["qpc_presented"], "unix_ns": int(fp["unix_ms"]) * 1_000_000, "uncertainty_ns": 1_000_000}
            out["ancre"] = "journal (first_present.unix_ms)"
        else:
            out["raisons"].append("ancre QPC absente")
            return 2

    def q2u(q):
        return anc["unix_ns"] + (q - anc["qpc"]) * 1e9 / freq

    best, why = phone_offset(clock)
    if best is None:
        out["raisons"].append(why)
        return 2
    off, unc = best
    frames = [f for f in read_jsonl(opts["frames"]) if f.get("sensor_timestamp_ns") is not None]
    if not frames:
        out["raisons"].append("frames.jsonl sans horodatage capteur")
        return 2
    exp_ns = max((f.get("exposure_ns") or 0) for f in frames)
    f0 = frames[0]["sensor_timestamp_ns"] + off
    f1 = frames[-1]["sensor_timestamp_ns"] + off + exp_ns
    p_first = q2u(pres[0]["qpc_presented"])
    p_last = q2u(pres[-1]["qpc_presented"])
    # Trou le plus long entre deux présentations PENDANT la rafale (écran figé, émetteur gelé).
    inside = [q2u(r["qpc_presented"]) for r in pres if f0 - 1e9 <= q2u(r["qpc_presented"]) <= f1 + 1e9]
    gap = max((b - a for a, b in zip(inside, inside[1:])), default=float("nan"))
    lead = (f0 - p_first) / 1e9
    tail = (p_last - f1) / 1e9
    u = unc / 1e9 + (anc.get("uncertainty_ns") or 0) / 1e9
    out.update({
        "premiere_presentation_unix": round(p_first / 1e9, 3), "derniere_presentation_unix": round(p_last / 1e9, 3),
        "premiere_image_unix": round(f0 / 1e9, 3), "fin_derniere_image_unix": round(f1 / 1e9, 3),
        "avance_s": round(lead, 3), "marge_fin_s": round(tail, 3),
        "trou_max_ms": None if math.isnan(gap) else round(gap / 1e6, 1),
        "incertitude_ms": round(u * 1e3, 1), "marge_exigee_s": margin,
        "presentations": len(pres), "images": len(frames),
        "lead_in_presents": sum(1 for r in pres if r.get("lead_in")),
        "arret_emetteur": (end or {}).get("stopped_by"),
    })
    burst = max((f1 - f0) / 1e9, 1e-3)
    out["rafale_s"] = round(burst, 3)
    bad = []
    if lead < margin + u:
        bad.append(f"l'émetteur a commencé {(-lead):.2f} s APRÈS la première image" if lead < 0 else
                   f"avance {lead:.2f} s < marge {margin + u:.2f} s")
    if tail < margin + u:
        bad.append(f"l'émetteur s'est arrêté {(-tail):.2f} s AVANT la fin de la rafale" if tail < 0 else
                   f"marge de fin {tail:.2f} s < {margin + u:.2f} s")
    gap_s = 0.0 if math.isnan(gap) else gap / 1e9
    if gap_s * 1e3 > gap_limit_ms:
        bad.append(f"trou de {gap_s * 1e3:.0f} ms entre deux présentations pendant la rafale")
    # Part de la rafale filmée sans émetteur (au pire, incertitude comprise).
    uncovered = max(0.0, u - lead) + max(0.0, u - tail) + (gap_s if gap_s * 1e3 > gap_limit_ms else 0.0)
    out["part_non_couverte"] = round(min(1.0, uncovered / burst), 4)
    if bad:
        # PARTIEL : au plus 5 % de la rafale en cause (ALERTE) ; au-delà : NON COUVERT (refaire).
        partial = uncovered <= 0.05 * burst
        out["verdict"] = "PARTIEL" if partial else "NON COUVERT"
        out["raisons"] = bad + out["raisons"]
        return 3 if partial else 1
    if end is None or (end or {}).get("error"):
        out["verdict"] = "INDÉTERMINÉ"
        return 2
    out["verdict"] = "COUVERT"
    return 0


def utc_ns(s):
    """Heure RFC 3339 « AAAA-MM-JJTHH:MM:SS[.fff]Z » (ligne start du journal FF1) → ns Unix, ou None."""
    m = re.fullmatch(r"(\d{4})-(\d\d)-(\d\d)T(\d\d):(\d\d):(\d\d)(?:\.(\d{1,9}))?Z", str(s or ""))
    if not m:
        return None
    y, mo, d, h, mi, se = (int(x) for x in m.groups()[:6])
    frac = (m.group(7) or "0").ljust(9, "0")[:9]
    return calendar.timegm((y, mo, d, h, mi, se, 0, 0, 0)) * 10**9 + int(frac)


def ff1_anchor(recs, start, clock):
    """Ancre (instant du journal en ns, temps Unix en ns, incertitude en ns, source) reliant les
    instants du journal FF1 (`t_*_ns` = QPC × 10⁹ / fréquence, `win32::qpc_ns` de vorqalux-tx) au
    temps Unix du PC. Préférence : clock.json → qpc_anchor (même horloge QPC, prise par lab-run.sh
    juste après la rafale, incertitude sub-microseconde) ; sinon first_present.unix_ms (lu juste
    après la première présentation : ± 2 ms) ; sinon start.utc_ref (millisecondes : ± 2 ms). Rend
    None si aucune ancre n'existe."""
    anc = clock.get("qpc_anchor") or {}
    try:
        q, f, u = int(anc["qpc"]), int(anc["qpc_frequency"]), int(anc["unix_ns"])
        if f > 0 and u > 0:
            return q * 10**9 // f, u, int(anc.get("uncertainty_ns") or 0), "clock.json (QPC du PC)"
    except (KeyError, TypeError, ValueError):
        pass
    fp = next((r for r in recs if r.get("type") == "first_present"), None)
    if fp and fp.get("unix_ms") and (fp.get("t_presented_ns") or fp.get("t_acquired_ns")):
        t = int(fp.get("t_presented_ns") or fp["t_acquired_ns"])
        return t, int(fp["unix_ms"]) * 1_000_000, 2_000_000, "journal (first_present.unix_ms)"
    u = utc_ns(start.get("utc_ref"))
    if u is not None and start.get("t_ns_ref") is not None:
        return int(start["t_ns_ref"]), u, 2_000_000, "journal (start.utc_ref)"
    return None


def txcheck_ff1(opts, out, recs, start, margin, gap_limit_ms):
    """Journal `vorqalux-ff1-txlog-1` (émetteur du produit, `vorqalux-tx send --profile fast`) : une
    ligne `state` par état RÉELLEMENT présenté, écrite quand il quitte l'écran (`t_first_ns`,
    `t_last_ns` : première et dernière présentation, ns QPC). L'émetteur affichait du début de la
    première présentation du premier état à la fin du dernier rafraîchissement du dernier état
    journalisé ; un trou entre deux états (ou des lignes manquantes) au-delà de --gap-ms est compté
    comme non couvert. La couverture n'est jamais déduite d'autre chose que de ces lignes : un
    journal hors écran (horloge simulée), sans ligne state, sans ancre d'horloge ou sans horodatage
    capteur rend INDÉTERMINÉ ; des lignes tamponnées perdues (émetteur tué) ne peuvent que faire
    paraître la couverture plus courte, jamais plus longue."""
    out["journal"] = FF1_TXLOG_FORMAT
    end = next((r for r in recs if r.get("type") == "end"), None)
    states = sorted((r for r in recs if r.get("type") == "state" and isinstance(r.get("t_first_ns"), int)
                     and isinstance(r.get("t_last_ns"), int)), key=lambda r: r.get("seq") or 0)
    nature = str(start.get("nature") or "")
    if "simulation" in nature or "sans écran" in nature:
        out["raisons"].append(f"journal hors écran (« {nature} ») : aucune image n'a été affichée")
        return 2
    if not states:
        out["raisons"].append("journal sans ligne state (émetteur arrêté avant ou juste après sa première image, "
                              "ou tué avant d'avoir vidé son journal)")
        return 2
    notes = []
    extrait = next((r for r in recs if r.get("type") == "extrait"), None)
    if end is None and extrait is not None:
        # Portion d'un journal CONTINU (séance G, seanceG/emission.py couverture) : l'émetteur tournait
        # encore ; son état avant et après la prise est jugé par emission_prise.json.
        notes.append(f"extrait du journal d'une émission continue ({extrait.get('emission')})")
    elif end is None:
        notes.append("journal sans enregistrement end : émetteur tué ou mort (lignes state tamponnées perdues "
                     "possibles)")
    elif end.get("error"):
        notes.append(f"émetteur en erreur : {end.get('error')}")
    hz = float(start.get("refresh_hz") or 120.0)
    period = 1e9 / hz
    a = ff1_anchor(recs, start, load_json(opts["clock"]))
    if a is None:
        out["raisons"].append("ancre d'horloge absente (clock.json sans qpc_anchor, journal sans first_present.unix_ms "
                              "ni start.utc_ref)")
        return 2
    a_t, a_u, a_unc, out["ancre"] = a

    def t2u(t):
        return a_u + (t - a_t)

    best, why = phone_offset(load_json(opts["clock"]))
    if best is None:
        out["raisons"].append(why)
        return 2
    off, unc = best
    frames = [f for f in read_jsonl(opts["frames"]) if f.get("sensor_timestamp_ns") is not None]
    if not frames:
        out["raisons"].append("frames.jsonl sans horodatage capteur")
        return 2
    exp_ns = max((f.get("exposure_ns") or 0) for f in frames)
    f0 = frames[0]["sensor_timestamp_ns"] + off
    f1 = frames[-1]["sensor_timestamp_ns"] + off + exp_ns
    p_first = t2u(states[0]["t_first_ns"])
    p_end = t2u(states[-1]["t_last_ns"]) + period  # le dernier état reste affiché au moins un rafraîchissement
    # Trous entre états consécutifs autour de la rafale (nominal : une période, ≈ 8,3 ms à 120 Hz).
    gap, missing = float("nan"), 0
    for x, y in zip(states, states[1:]):
        ta, tb = t2u(x["t_last_ns"]), t2u(y["t_first_ns"])
        if tb < f0 - 1e9 or ta > f1 + 1e9:
            continue
        if isinstance(x.get("seq"), int) and isinstance(y.get("seq"), int) and y["seq"] > x["seq"] + 1:
            missing += y["seq"] - x["seq"] - 1  # lignes perdues : intervalle inconnu, ni trou ni couverture
            continue
        gap = tb - ta if math.isnan(gap) else max(gap, tb - ta)
    in_burst = [s for s in states if t2u(s["t_last_ns"]) + period > f0 and t2u(s["t_first_ns"]) < f1]
    prol = sum(1 for s in in_burst if s.get("prolonged"))
    prol_unc = sum(1 for s in in_burst if s.get("prolonged_uncertain"))
    starts = [t2u(s["t_first_ns"]) for s in states if f0 <= t2u(s["t_first_ns"]) <= f1]
    cad = None
    if len(starts) >= 3 and starts[-1] > starts[0]:
        cad = round((len(starts) - 1) / ((starts[-1] - starts[0]) / 1e9), 3)
    pres = (end or {}).get("presents") or {}
    lead = (f0 - p_first) / 1e9
    tail = (p_end - f1) / 1e9
    u = unc / 1e9 + a_unc / 1e9
    out.update({
        "premiere_presentation_unix": round(p_first / 1e9, 3), "fin_affichage_unix": round(p_end / 1e9, 3),
        "premiere_image_unix": round(f0 / 1e9, 3), "fin_derniere_image_unix": round(f1 / 1e9, 3),
        "avance_s": round(lead, 3), "marge_fin_s": round(tail, 3),
        "trou_max_ms": None if math.isnan(gap) else round(gap / 1e6, 1), "lignes_state_manquantes": missing,
        "incertitude_ms": round(u * 1e3, 1), "marge_exigee_s": margin, "images": len(frames),
        "etats_journal": len(states), "etats_rafale": len(in_burst), "etats_prolonges_rafale": prol,
        "etats_prolonges_incertains_rafale": prol_unc,
        "part_prolongee_rafale": round(prol / len(in_burst), 4) if in_burst else None,
        "cadence_etats_mesuree": cad, "cadence_etats_nominale": start.get("nominal_states_per_s"),
        "tenue": start.get("hold"), "code": ((start.get("emission") or {}).get("format") or {}).get("code"),
        "fichier_sha256": (start.get("emission") or {}).get("file_sha256"),
        "etats_prolonges_total": pres.get("states_prolonged"), "part_prolongee_total": pres.get("prolonged_ratio"),
        "arret_emetteur": (end or {}).get("stopped_by"), "fin_emetteur": (end or {}).get("end_reason"),
        "erreur_emetteur": (end or {}).get("error"),
    })
    burst = max((f1 - f0) / 1e9, 1e-3)
    out["rafale_s"] = round(burst, 3)
    bad = []
    if lead < margin + u:
        bad.append(f"l'émetteur a commencé {(-lead):.2f} s APRÈS la première image" if lead < 0 else
                   f"avance {lead:.2f} s < marge {margin + u:.2f} s")
    if tail < margin + u:
        bad.append(f"l'émetteur a cessé d'afficher {(-tail):.2f} s AVANT la fin de la rafale" if tail < 0 else
                   f"marge de fin {tail:.2f} s < {margin + u:.2f} s")
    gap_s = 0.0 if math.isnan(gap) else gap / 1e9
    if gap_s * 1e3 > gap_limit_ms:
        bad.append(f"trou de {gap_s * 1e3:.0f} ms entre deux états pendant la rafale")
    uncovered = max(0.0, u - lead) + max(0.0, u - tail) + (gap_s if gap_s * 1e3 > gap_limit_ms else 0.0)
    out["part_non_couverte"] = round(min(1.0, uncovered / burst), 4)
    if out["part_prolongee_rafale"] is not None and out["part_prolongee_rafale"] > 0.02:
        notes.append(f"états prolongés pendant la rafale : {prol} / {len(in_burst)} "
                     f"({100 * out['part_prolongee_rafale']:.1f} % > 2 %, critère L5)")
    if bad:
        partial = uncovered <= 0.05 * burst
        out["verdict"] = "PARTIEL" if partial else "NON COUVERT"
        out["raisons"] = bad + notes + out["raisons"]
        return 3 if partial else 1
    if missing:
        # Lignes perdues (journal plein, émetteur tué) sans trou mesurable : rien n'est affirmé.
        out["raisons"] = [f"{missing} ligne(s) state manquante(s) pendant la rafale (journal incomplet)"] + notes
        return 2
    # Couverture établie par les lignes state elles-mêmes (écrites pour des états présentés) ;
    # fin anormale de l'émetteur APRÈS la rafale : signalée, sans effet sur le verdict.
    out["raisons"] = notes + out["raisons"]
    out["verdict"] = "COUVERT"
    return 0


# ------------------------------------------------------------------------------------------ étapes
def runenv(run):
    rj = load_json(os.path.join(run, "run.json"))

    def q(v):
        return shlex.quote("" if v is None else str(v))

    lines = []
    for var, key in (("SET", "set"), ("STEP", "step"), ("CAMP", "campaign"), ("CAMPREL", "campaign_rel"),
                     ("SCREEN", "screen"), ("SCREEN_WH", "screen_wh"), ("SIZE", "size"),
                     ("RUN_SERIAL", "serial"), ("RUN_MULTIRES", "multires"), ("RUN_TXLOG", "txlog"),
                     ("RUN_MODE", "mode"), ("RUN_CHANNEL", "channel")):
        lines.append(f"{var}={q(rj.get(key))}")
    lines.append(f"REFRESH={q(fmt_num(rj.get('refresh_hz')))}")
    lines.append(f"RUN_ANALYZE={'1' if rj.get('analyze', True) is not False else '0'}")
    lines.append(f"RUN_CODES={'1' if rj.get('codes') else '0'}")
    lines.append(f"RUN_DEFERRED={'1' if rj.get('deferred_pull') else '0'}")
    an = rj.get("analyze_args") or []
    ca = rj.get("codes_args")
    lines.append("RUN_ANARGS=(" + " ".join(q(a) for a in an) + ")")
    lines.append("RUN_CARGS=(" + " ".join(q(a) for a in (ca or [])) + ")")
    # Rafale FF1 (lab-run.sh --ff1) ou prise FF1-H sur une émission continue (séance G, profile
    # « ff1h ») : fichier émis et son empreinte (décodage --expect-sha256) ; même chemin de --finish.
    ff = rj.get("ff1") if rj.get("profile") in ("ff1", "ff1h") else None
    lines.append(f"RUN_PROFILE={q('ff1' if ff is not None else '')}")
    lines.append(f"RUN_FF1H={'1' if rj.get('profile') == 'ff1h' else '0'}")
    ff = ff or {}
    lines.append(f"RUN_FF1_FILE={q(ff.get('file'))}")
    lines.append(f"RUN_FF1_SHA={q(ff.get('sha256'))}")
    lines.append(f"RUN_FF1_SIZE={q(ff.get('size'))}")
    lines.append(f"RUN_FF1_EXP={'1' if ff.get('experimental') else '0'}")
    return "\n".join(lines)


def fmt_num(v):
    if v is None:
        return ""
    f = float(v)
    return str(int(f)) if f == int(f) else repr(f)


def finish_path(run):
    return os.path.join(run, "finish.json")


def load_finish(run):
    p = finish_path(run)
    if os.path.exists(p):
        try:
            d = load_json(p)
            if isinstance(d, dict) and d.get("format") == FINISH_FORMAT:
                return d
        except (OSError, ValueError):
            pass
    return None


def cmd_mark(args):
    run, state = args[0], args[1]
    detail = args[2] if len(args) > 2 else None
    if state not in STAGES + OTHER:
        print(f"état inconnu : {state}", file=sys.stderr)
        return 2
    rj = load_json(os.path.join(run, "run.json"))
    d = load_finish(run) or {"format": FINISH_FORMAT, "step": os.path.basename(run.rstrip("/\\")),
                             "set": rj.get("set"), "stages": {}, "history": []}
    now = time.strftime("%Y-%m-%dT%H:%M:%S")
    closed = [k for k in CLOSED if k in d["stages"]]
    if closed and state not in CLOSED:
        # Étape close : l'événement est seulement consigné dans l'historique, rien n'est changé.
        d["history"].append({"date": now, "event": state, "detail": detail, "ignore": f"étape close ({closed[0]})"})
        dump_json(finish_path(run), d)
        return 0
    if state != "pull_failed":
        d["stages"][state] = {"date": now, "detail": detail}
    if state == "phone_deleted":
        d["stages"].pop("phone_delete_pending", None)
    if state == "captured":
        d["stages"].pop("capture_unsure", None)
    d["history"].append({"date": now, "event": state, "detail": detail})
    dump_json(finish_path(run), d)
    ps = PULL_STATE.get(state)
    if state == "capture_unsure" and detail:
        ps = f"{ps} ({detail})"
    if ps:
        rj["pull_state"] = ps
        dump_json(os.path.join(run, "run.json"), rj)
    return 0


def step_dirs(path):
    if os.path.isfile(os.path.join(path, "run.json")):
        return [path]
    return sorted(os.path.dirname(p) for p in glob.glob(os.path.join(path, "*", "run.json")))


def captured_order(runs):
    def key(r):
        try:
            rj = load_json(os.path.join(r, "run.json"))
            return (rj.get("captured_unix") or 0, os.path.basename(r))
        except (OSError, ValueError):
            return (0, os.path.basename(r))
    return sorted(runs, key=key)


def pull_verified(run, rj):
    pj = os.path.join(run, "capture", rj.get("set") or "", "pull.json")
    if not os.path.exists(pj):
        return False, False
    try:
        d = load_json(pj)
    except (OSError, ValueError):
        return False, False
    return d.get("verified_sizes") is True, d.get("verified_sha256") is True


def offloaded(run):
    p = os.path.join(run, "offload.json")
    if not os.path.exists(p):
        return False
    try:
        d = load_json(p)
    except (OSError, ValueError):
        return False
    return d.get("format") == OFFLOAD_FORMAT and d.get("verified") is True


def is_pending(run):
    """Étape suivie dont le cycle n'est pas terminé (capture à vérifier, rapatriement, suppression,
    analyse, rejeux multires ou contrôle). Une étape close (abandonnée, sans jeu) ne l'est jamais."""
    try:
        rj = load_json(os.path.join(run, "run.json"))
    except (OSError, ValueError):
        return False
    fin = load_finish(run)
    st = (fin or {}).get("stages") or {}
    if any(k in st for k in CLOSED):
        return False
    if os.path.exists(os.path.join(run, "PULL_PENDING")):
        return True
    if fin is None:  # étape antérieure à finish.json : jamais reprise automatiquement
        return False
    need = ["pulled", "checked"]
    if rj.get("analyze", True) is not False:
        need.append("analyzed")
        if rj.get("multires"):
            need.append("multires")
    if not rj.get("keep_on_phone"):
        need.append("phone_deleted")
    return any(k not in st for k in need)


def cmd_stages(args):
    for k in ((load_finish(args[0]) or {}).get("stages") or {}):
        print(k)
    return 0


def cmd_pending(args):
    for r in captured_order([r for r in step_dirs(args[0]) if is_pending(r)]):
        print(r.replace("\\", "/"))
    return 0


def step_state(run):
    rj = load_json(os.path.join(run, "run.json"))
    fin = load_finish(run) or {}
    st = fin.get("stages") or {}
    sim = rj.get("mode") == "simulate"
    sizes, sha = pull_verified(run, rj)
    off = offloaded(run)
    if sim:
        pulled = "simulation"
    elif "capture_absent" in st:
        pulled = "aucun jeu enregistré"
    elif "discarded" in st and not (sizes or off):
        pulled = "abandonné"
    elif "capture_sent" in st and "captured" not in st:
        why = (st.get("capture_unsure") or {}).get("detail")
        pulled = "À VÉRIFIER (--finish)" + (f" : {why}" if why else " : capture en cours ou interrompue")
    elif os.path.exists(os.path.join(run, "PULL_PENDING")):
        hist = fin.get("history") or []
        failed = any(h.get("event") == "pull_failed" for h in hist)
        pulled = "EN ATTENTE" + (" (échec, reprise)" if failed else "")
    elif sizes and sha:
        pulled = "vérifié (tailles, SHA-256)"
    elif sizes:
        pulled = "vérifié (tailles)"
    elif off:
        pulled = "brut déchargé"
    else:
        pulled = "absent"
    if sim:
        phone = "-"
    elif "phone_deleted" in st:
        phone = "supprimé, vérifié"
    elif "discarded" in st:
        phone = "abandonné, jeu supprimé"
    elif "capture_absent" in st:
        phone = "aucun jeu"
    elif "phone_delete_pending" in st:
        phone = "SUPPRESSION EN ATTENTE"
    elif rj.get("deferred_pull") or os.path.exists(os.path.join(run, "PULL_PENDING")):
        phone = "jeu sur le téléphone"
    else:
        phone = "non suivi (étape non différée)"
    verdict = "-"
    if os.path.exists(os.path.join(run, "check.json")):
        try:
            verdict = load_json(os.path.join(run, "check.json")).get("verdict") or "?"
        except (OSError, ValueError):
            verdict = "illisible"
    tx = "-"
    if os.path.exists(os.path.join(run, "tx_check.json")):
        try:
            tx = load_json(os.path.join(run, "tx_check.json")).get("verdict") or "?"
        except (OSError, ValueError):
            tx = "illisible"
    ff1 = rj.get("profile") in ("ff1", "ff1h")
    analyse = ("faite" if os.path.exists(os.path.join(run, "analyse", "report.json")) else
               ("non demandée" if rj.get("analyze") is False else "à faire"))
    codes = "faits" if os.path.exists(os.path.join(run, "codes", "codes_states.csv")) else "-"
    if ff1:
        # Rafale FF1 : pas d'analyse lab-frame ; colonne « codes » = décodage fast-decode (decode.json).
        analyse = "sans objet (FF1)"
        codes = "fast-decode à faire"
        dp = os.path.join(run, "decode.json")
        if os.path.exists(dp):
            try:
                dj = load_json(dp)
                codes = f"fast-decode {dj.get('status') or '?'} (code {dj.get('rc')})"
            except (OSError, ValueError):
                codes = "decode.json illisible"
    return {
        "etape": os.path.basename(run.rstrip("/\\")), "jeu": rj.get("set"),
        "capture": time.strftime("%H:%M:%S", time.localtime(rj["captured_unix"])) if rj.get("captured_unix") else "?",
        "taille": rj.get("size"), "go": rj.get("gib_planned"), "emetteur": tx,
        "rapatriement": pulled, "telephone": phone,
        "analyse": analyse,
        "controle": verdict,
        "codes": codes,
        "dechargee": "oui, vérifié" if off else "-",
        "en_attente": is_pending(run),
    }


ON_PHONE = ("jeu sur le téléphone", "SUPPRESSION EN ATTENTE")


def unpulled_reminder(path, rows, seuil_gib):
    """Rappel du garde-fou de lab-run.sh (--max-unpulled-gib, code 27) : volume des rafales que le
    suivi de la séance sait encore sur le téléphone (Gio prévus du plan, run.json → gib_planned) et
    dernier relevé de status.json (phone_reserve.jsonl). Sans adb : rien n'est relu sur le téléphone."""
    on = [r for r in rows if r["telephone"] in ON_PHONE or str(r["rapatriement"]).startswith("À VÉRIFIER")]
    gib = sum(float(r["go"] or 0) for r in on)
    seuil = f" ; seuil de lab-run.sh {seuil_gib:g} Gio (--max-unpulled-gib)" if seuil_gib is not None else ""
    lines = [f"téléphone : {gib:.2f} Gio de rafales non rapatriées d'après le suivi ({len(on)} étape(s)){seuil}",
             "  suivi de cette séance seulement, téléphone non relu : jeux d'autres séances par "
             "research/lab/tools/pull-capture.sh <série> --list (lab-run.sh relit l'occupation réelle avant chaque rafale)"]
    last = None
    pr = os.path.join(path, "phone_reserve.jsonl")
    if os.path.isfile(pr):
        recs = [r for r in read_jsonl(pr) if isinstance(r.get("used_bytes"), int)]
        last = recs[-1] if recs else None
    if last:
        lines.append(f"  dernier relevé de status.json ({str(last.get('date', '?')).replace('T', ' ')}, avant "
                     f"{last.get('step') or 'la réserve'}) : {last['used_bytes'] / 2 ** 30:.2f} Gio occupés à ce "
                     "moment-là (rapatriements suivants non compris)")
    if seuil_gib is not None and gib > 0.8 * seuil_gib:
        lines.append(f"  RAPPEL : au-delà de {seuil_gib:g} Gio (non rapatrié + rafale suivante), lab-run.sh refuse "
                     "toute nouvelle rafale (code 27) : --finish de la séance AVANT toute autre grosse rafale")
    elif gib > 0:
        lines.append("  règle : rapatrier (--finish) avant d'enchaîner une autre grosse rafale (2026-12-03 : "
                     "337 images perdues avec ≈ 15 Go non rapatriés)")
    return lines


def cmd_status(args):
    seuil = None
    if "--seuil-gib" in args:
        i = args.index("--seuil-gib")
        try:
            seuil = float(args[i + 1])
        except (IndexError, ValueError):
            print("--seuil-gib : nombre de Gio attendu", file=sys.stderr)
            return 2
        args = args[:i] + args[i + 2:]
    runs = captured_order(step_dirs(args[0]))
    if not runs:
        print(f"aucune étape (run.json) dans {args[0]}")
        if os.path.isdir(args[0]) and not os.path.isfile(os.path.join(args[0], "run.json")):
            for line in unpulled_reminder(args[0], [], seuil):   # séance neuve : rappel quand même
                print(line)
        return 0
    cols = [("etape", "étape"), ("capture", "capturée à"), ("taille", "capteur"), ("go", "Gio"),
            ("emetteur", "émetteur"), ("rapatriement", "rapatriement"), ("telephone", "téléphone"),
            ("analyse", "analyse"), ("controle", "contrôle"), ("codes", "codes"), ("dechargee", "déchargée")]
    rows = [step_state(r) for r in runs]
    width = {k: max(len(h), *(len(str(r[k])) for r in rows)) for k, h in cols}
    print("  ".join(h.ljust(width[k]) for k, h in cols))
    for r in rows:
        print("  ".join(str(r[k]).ljust(width[k]) for k, _ in cols))
    n = sum(1 for r in rows if r["en_attente"])
    print(f"{n} étape(s) à terminer (lab-run.sh --finish)" if n else "aucune étape en attente")
    if not os.path.isfile(os.path.join(args[0], "run.json")):  # séance (pas une étape seule)
        for line in unpulled_reminder(args[0], rows, seuil):
            print(line)
    return 0


def main():
    if len(sys.argv) < 2:
        print(__doc__)
        return 2
    cmd, args = sys.argv[1], sys.argv[2:]
    table = {"plan-bytes": (cmd_plan_bytes, 2), "display": (cmd_display, 2), "qpc-anchor": (cmd_qpc_anchor, 0),
             "txcheck": (cmd_txcheck, 0), "mark": (cmd_mark, 2), "pending": (cmd_pending, 1), "stages": (cmd_stages, 1),
             "status": (cmd_status, 1)}
    if cmd == "runenv" and len(args) == 1:
        print(runenv(args[0]))
        return 0
    if cmd not in table or len(args) < table[cmd][1]:
        print(__doc__)
        return 2
    return table[cmd][0](args)


if __name__ == "__main__":
    sys.exit(main())
