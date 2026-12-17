#!/usr/bin/env python3
"""FAUX `vorqalux-tx` des tests du labo (research/lab/tools/test_seance.py) : AUCUNE fenêtre, aucun écran.

Joue `vorqalux-tx send FICHIER --profile fast … --display N --txlog F --report F` (chemin plein
écran du lot L5, apps/desktop/src/fast_window.rs) avec le QueryPerformanceCounter réel du PC
(instants en ns = QPC × 10⁹ / fréquence, comme `win32::qpc_ns`), pour exercer sans plein écran
`lab-run.sh --ff1` : refus des options comme le produit (code 2), préparation du fichier (SHA-256),
refus d'un écran HDR actif (code 1, avant toute image, message de app.rs), journal
`vorqalux-ff1-txlog-1` (lignes start et first_present VIDÉES aussitôt, une ligne state par état
présenté, puis end), bilan --report (objet window), arrêt seul après --duration s comptées depuis
la première image.

Tampon du journal comme le VRAI écrivain (apps/desktop/src/fast_log.rs : `BufWriter` de 64 Kio) :
les lignes state ne sont écrites sur disque que quand le tampon de 65 536 octets déborde, ou au
vidage explicite (start, first_present, end, fin normale). Un émetteur TUÉ ou planté perd donc
jusqu'à 64 Kio de lignes : ≈ 124 lignes state de ce faux (≈ 528 octets, ≈ 8 s en tenue 8), ≈ 107
lignes du vrai (≈ 610 octets, ≈ 7 s). Le contrôle de couverture rend alors NON COUVERT ou
INDÉTERMINÉ (jamais « couvert » à tort) ; un NON COUVERT peut être dû au seul tampon perdu.

Modèle des lignes : journal RÉEL produit le 2026-12-04 par `vorqalux-tx send f2m.bin --profile fast
--code 3 --offscreen DIR --paced --states 60 --txlog F` (mêmes clés, mêmes types) ; ici nature
« ecran », `utc_ref` et `first_present.unix_ms` remplis comme dans le chemin fenêtre. Les instants
sont ceux du calendrier de présentation à 120 Hz (instant visé), pas des présentations réelles.

Sous-commandes : `--version`, `displays --json` (contenu de $FAKE_DISPLAYS), `send` ; tout le reste
est refusé (code 1). Environnement :
  FAKE_VQTX_PREP           secondes de « préparation » avant la ligne start (défaut 0,5)
  FAKE_VQTX_HDR=1          refuse l'écran : « HDR actif sur l'écran N … » (code 1)
  FAKE_VQTX_DIE_AFTER      secondes après la première image : erreur simulée (journal vidé, ligne end
                           avec error, stopped_by « erreur », code 1) : émetteur qui meurt avant la fin
  FAKE_VQTX_CRASH_AFTER    secondes après la première image : arrêt brutal (code 3) SANS vider le tampon
                           ni écrire end (lignes state encore dans le tampon de 64 Kio perdues : toutes
                           celles des ≈ 8 premières secondes si l'arrêt vient avant)
  FAKE_VQTX_PROLONG_EVERY  un état sur N prolongé (16 présentations au lieu de la tenue)
  FAKE_TX_STOPFILE         fichier dont l'apparition arrête l'émetteur sans journal de fin (les tests
                           arrêtent ainsi un émetteur orphelin) ; arrêt aussi si le dossier du journal
                           disparaît

Émission CONTINUE de la séance G (research/lab/tools/seanceG/emission.py, lancée détachée par powershell
Start-Process) : `send F --profile fast --program "c2:3x4,c2:2x3,…" --hold 6 --loop [--duration S]`
(session à types mêlés, révision FF1-H : objet `program` dans start.emission, `type_index`, `cell`,
`code` dans chaque ligne state selon la table T ; `--program` avec `--code` ou `--cell` refusé, code
2 ; sans --duration : jusqu'à l'arrêt). Compteur initial TIRÉ AU HASARD (comme le produit) : une
relance donne une autre ligne start. Environnement de plus :
  FAKE_VQTX_CLOSEFILE      fichier dont l'apparition arrête l'émetteur PROPREMENT (doublure de
                           WM_CLOSE / Échap : ligne end « Échap ou fermeture de la fenêtre », journal
                           vidé, bilan --report, code 0)
  FAKE_VQTX_CRASHFILE      fichier dont l'apparition tue l'émetteur (code 3, tampon perdu, aucune
                           ligne end) : émetteur mort en pleine prise
  FAKE_VQTX_HZ             rafraîchissement de l'écran simulé (défaut 120) : ligne start (refresh_hz,
                           nominal_states_per_s) et calendrier des états ; 60 : écran passé à 60 Hz
"""
import ctypes
import hashlib
import json
import os
import sys
import time

VERSION = "vorqalux-tx 0.0.0-faux"
HZ = float(os.environ.get("FAKE_VQTX_HZ") or 120.0)   # FAKE_VQTX_HZ : écran à un autre rafraîchissement


def qpc_ns():
    v, f = ctypes.c_int64(), ctypes.c_int64()
    ctypes.windll.kernel32.QueryPerformanceCounter(ctypes.byref(v))
    ctypes.windll.kernel32.QueryPerformanceFrequency(ctypes.byref(f))
    return v.value * 1_000_000_000 // f.value


def utc_rfc3339(t):
    return time.strftime("%Y-%m-%dT%H:%M:%S", time.gmtime(t)) + f".{int(t * 1000) % 1000:03d}Z"


def dumps(o):
    return json.dumps(o, ensure_ascii=False, separators=(",", ":"))


def parse(argv):
    flags = {"--experimental-codes", "--loop", "--single-pass", "--paced", "--verify", "--no-overlay"}
    opts, pos, i = {}, [], 0
    while i < len(argv):
        a = argv[i]
        if a in flags:
            opts[a[2:]] = True
            i += 1
        elif a.startswith("--") and i + 1 < len(argv):
            opts[a[2:]] = argv[i + 1]
            i += 2
        else:
            pos.append(a)
            i += 1
    return opts, pos


CELLS = (2, 3, 4, 6, 8, 12)
# m et blocs par état d'un type, par cellule (ordre de grandeur des capacités réelles à M = 20 sur
# 3200 × 2000 ; le FAUX émetteur ne les calcule pas).
FAKE_M = {2: 6, 3: 6, 4: 6, 6: 5, 8: 3, 12: 3}
FAKE_BLOCKS = {2: 59, 3: 26, 4: 14, 6: 6, 8: 3, 12: 1}


def parse_program(text):
    """« c2:3x4,c2:2x3 » → ([(cellule, code, nombre)], table T) ; ValueError si mal formé. Table T :
    répartition régulière des résidus (le FAUX émetteur n'applique pas la règle du § 1.2)."""
    types = []
    for e in text.split(","):
        e = e.strip()
        cell, rest = e[1:].split(":")
        code, n = rest.split("x")
        cell, code, n = int(cell), int(code), int(n)
        if not e.startswith("c") or cell not in CELLS or not 0 <= code <= 3 or n < 1:
            raise ValueError(f"entrée invalide « {e} »")
        if any((c, k) == (cell, code) for c, k, _ in types):
            raise ValueError(f"type répété « {e} »")
        types.append((cell, code, n))
    p = sum(n for _, _, n in types)
    if p not in (16, 32, 64) or len(types) > 6:
        raise ValueError(f"période {p} ∉ {{16, 32, 64}} ou plus de 6 types")
    slots, given = [], [0] * len(types)
    for r in range(p):
        t = max(range(len(types)), key=lambda i: (types[i][2] * (r + 1) / p - given[i], -i))
        given[t] += 1
        slots.append(t)
    return types, slots


def send(argv):
    opts, pos = parse(argv)
    if opts.get("profile") != "fast":
        print("faux vorqalux-tx : seul « send --profile fast » est simulé", file=sys.stderr)
        return 2
    if opts.get("offscreen"):
        print("faux vorqalux-tx : --offscreen non simulé (utiliser le vrai binaire, sans fenêtre)", file=sys.stderr)
        return 2
    program = None
    if opts.get("program") is not None:
        if opts.get("code") is not None or opts.get("cell") is not None or opts.get("single-pass"):
            print("erreur : --program s'exclut avec --code, --cell et --single-pass", file=sys.stderr)
            return 2
        try:
            program = parse_program(opts["program"])
        except (ValueError, IndexError) as e:
            print(f"erreur : --program : {e}", file=sys.stderr)
            return 2
    try:
        code, hold = int(opts.get("code", 1)), int(opts.get("hold", 8))
        # Session continue (séance G) : sans --duration avec --loop, jusqu'à l'arrêt (borne de 2 h).
        duration = float(opts["duration"]) if (opts.get("duration") is not None or not opts.get("loop")) else 7200.0
        display = int(opts["display"])
    except (KeyError, ValueError) as e:
        print(f"erreur : options du faux émetteur : {e}", file=sys.stderr)
        return 2
    if code > 6 or hold not in (6, 8):
        print("erreur : code ou tenue refusés", file=sys.stderr)
        return 2
    if code >= 4 and not opts.get("experimental-codes"):
        print(f"erreur : code {code} EXPÉRIMENTAL : --experimental-codes requis", file=sys.stderr)
        return 2
    if opts.get("loop") and opts.get("single-pass"):
        print("erreur : --loop et --single-pass s'excluent", file=sys.stderr)
        return 2
    if not pos or not os.path.isfile(pos[0]):
        print(f"erreur : {pos[0] if pos else '?'} : fichier introuvable", file=sys.stderr)
        return 1
    path, txlog, report = pos[0], opts.get("txlog"), opts.get("report")
    fh = open(txlog, "w", encoding="utf-8", newline="\n") if txlog else None   # check_writable du produit
    stopfile = os.environ.get("FAKE_TX_STOPFILE")
    logdir = os.path.dirname(os.path.abspath(txlog)) if txlog else None

    def stop_asked():
        return bool((stopfile and os.path.exists(stopfile)) or (logdir and not os.path.isdir(logdir)))

    print(f"préparation de {path} …", file=sys.stderr, flush=True)
    with open(path, "rb") as f:
        data = f.read()
    sha = hashlib.sha256(data).hexdigest()
    time.sleep(float(os.environ.get("FAKE_VQTX_PREP", "0.5")))
    if os.environ.get("FAKE_VQTX_HDR") == "1":
        print(f"erreur : HDR actif sur l'écran {display} : le profil rapide exige HDR coupé (les niveaux "
              "affichés ne seraient pas les octets émis)", file=sys.stderr)
        return 1
    buf = []
    cap = 1 << 16                       # BufWriter::with_capacity(1 << 16, …) du vrai écrivain
    used = [0]                          # octets en tampon (UTF-8, fin de ligne comprise)

    def drain():
        if fh is not None and buf:
            fh.write("".join(buf))
            fh.flush()
            os.fsync(fh.fileno())
            buf.clear()
            used[0] = 0

    def put(rec, flush=False):
        if fh is None:
            return
        line = dumps(rec) + "\n"
        n = len(line.encode("utf-8"))
        if used[0] + n > cap:
            drain()                     # débordement : le tampon plein part sur disque
        buf.append(line)
        used[0] += n
        if flush:
            drain()

    period = 1e9 / HZ
    emission = {"blocks_per_chunk_pass": 189, "chunk_count": max(1, len(data) >> 18), "epsilon": 0.1,
                "file_name": os.path.basename(path), "file_sha256": sha, "file_size": len(data),
                "format": {"cell_px": 2, "code": code, "experimental_code": code >= 4, "height": 2000, "module": 20,
                           "width": 3200},
                "initial_counter": 1000, "k": 1025, "render_threads": 8, "rho": 0.0, "single_pass": False,
                "tag": sha[:16], "window": 128, "windows": 1}
    counter0 = 1000
    if program is not None:
        # Session mêlée (révision FF1-H) : compteur initial tiré au hasard, objet program comme le produit.
        counter0 = int.from_bytes(os.urandom(4), "little")
        types, slots = program
        emission.update({"initial_counter": counter0, "quota_symbols_per_chunk_pass": 1130,
                         "program": {"text": ",".join(f"c{c}:{k}x{n}" for c, k, n in types), "flags": 2,
                                     "p": len(slots), "slots": slots, "most_robust": len(types) - 1,
                                     "types": [{"cell": c, "code": k, "count": n, "m": FAKE_M[c], "blocks": FAKE_BLOCKS[c],
                                                "data_symbols": FAKE_BLOCKS[c] * FAKE_M[c]} for c, k, n in types]}})
        emission["format"]["code"] = types[0][1]
    t_ref = qpc_ns()
    put({"clock": "QueryPerformanceCounter (ns)", "emission": emission, "format": "vorqalux-ff1-txlog-1",
         "hold": hold, "nature": "ecran", "nominal_states_per_s": HZ / hold, "profile": "fast", "refresh_hz": HZ,
         "screen": f"écran {display} 3200×2000 (FAUX émetteur)", "software": {"name": "vorqalux-tx", "version": "0.0.0-faux"},
         "t_ns_ref": t_ref, "type": "start", "utc_ref": utc_rfc3339(time.time()), "warnings": [], "faux": True}, True)
    time.sleep(0.3)   # amorçage : deux états préparés avant la première image
    if os.environ.get("FAKE_VQTX_NOSHOW") == "1":   # aucune image : attend d'être arrêté (lab-run.sh, --tx-max)
        t_end = time.monotonic() + duration + 60
        while not stop_asked() and time.monotonic() < t_end:
            time.sleep(0.1)
        return 3
    base = qpc_ns()
    put({"type": "first_present", "present": 0, "t_acquired_ns": base, "t_presented_ns": base + 200_000,
         "unix_ms": int(time.time() * 1000), "seq": 0}, True)
    print(f"vorqalux-tx : première image FF1 présentée (unix_ms {int(time.time() * 1000)}) [FAUX]", file=sys.stderr,
          flush=True)
    die = os.environ.get("FAKE_VQTX_DIE_AFTER")
    crash = os.environ.get("FAKE_VQTX_CRASH_AFTER")
    closefile = os.environ.get("FAKE_VQTX_CLOSEFILE")
    crashfile = os.environ.get("FAKE_VQTX_CRASHFILE")
    every = int(os.environ.get("FAKE_VQTX_PROLONG_EVERY", "0") or 0)
    t0 = time.monotonic()
    p, seq, prolonged_n, error, stopped_by = 0, 0, 0, None, f"durée de {duration:g} s atteinte"
    closed = False
    while True:
        prol = bool(every) and seq % every == every - 1
        n = 2 * hold if prol else hold
        t_first, t_last = base + int(p * period), base + int((p + n - 1) * period)
        # Attente de la fin de l'état (instant visé), arrêts demandés compris.
        while (qpc_ns() - base) < (p + n) * period:
            el = time.monotonic() - t0
            if stop_asked():
                return 3
            if crash and el >= float(crash):
                os._exit(3)          # tampon perdu, aucune ligne end
            if crashfile and os.path.exists(crashfile):
                os._exit(3)          # mort en pleine émission : tampon perdu, aucune ligne end
            if closefile and os.path.exists(closefile):
                closed = True        # WM_CLOSE / Échap : l'état en cours quitte l'écran, fin propre
                break
            if die and el >= float(die):
                error = "périphérique graphique perdu (SIMULÉ par le faux émetteur)"
                break
            time.sleep(0.005)
        if error:
            stopped_by = "erreur"
            break
        rec = {"type": "state", "seq": seq, "counter": counter0 + seq, "tour": seq // 400, "window": 0, "hold": hold,
               "presents": n, "underflow_presents": n - hold, "missed_est": 0, "missed_at_boundary": 0, "refreshes_est": n,
               "prolonged": prol, "prolonged_uncertain": False, "truncated": False, "first_present": p,
               "last_present": p + n - 1, "t_first_ns": t_first, "t_last_ns": t_last, "t_ready_ns": t_first - 80_000_000,
               "lead_ms": 80.0, "prep_ms": 33.0, "symbols_ms": 2.6, "render_ms": 30.4, "upload_ms": 1.1,
               "manifest_blocks": 1, "data_blocks": 58, "catchup_blocks": 0, "padding_blocks": 0, "data_symbols": 353}
        if program is not None:
            types, slots = program
            t = slots[(counter0 + seq) % len(slots)]
            rec = dict(rec, tour=seq // 14)
            rec = {**{k: rec[k] for k in ("type", "seq", "counter", "tour", "window")},
                   "type_index": t, "cell": types[t][0], "code": types[t][1],
                   **{k: v for k, v in rec.items() if k not in ("type", "seq", "counter", "tour", "window")}}
        if closed:
            n = min(n, max(1, int((qpc_ns() - base) / period) - p))
            rec.update({"presents": n, "last_present": p + n - 1, "t_last_ns": base + int((p + n - 1) * period)})
        put(rec)
        prolonged_n += int(prol)
        p += n
        seq += 1
        if closed:
            stopped_by = "Échap ou fermeture de la fenêtre"
            break
        if (qpc_ns() - base) / 1e9 >= duration:
            break
    span = p / HZ
    summary = {"presents": p, "states_presented": seq, "states_complete": seq, "states_prolonged": prolonged_n,
               "states_prolonged_uncertain": 0, "states_truncated": 0,
               "prolonged_ratio": prolonged_n / seq if seq else 0.0, "states_per_s": seq / span if span else None,
               "span_s": span, "underflow_presents": prolonged_n * hold, "late_presents": 0, "missed_refreshes_est": 0}
    put({"type": "end", "nature": "ecran", "end_reason": None, "stopped_by": stopped_by, "presents": summary,
         "acquire_failures": 0, "error": error}, True)
    if fh:
        fh.close()
    if report:
        with open(report, "w", encoding="utf-8", newline="\n") as r:
            json.dump({"software": {"name": "vorqalux-tx", "version": "0.0.0-faux"}, "profile": "fast",
                       "keep_awake_ok": True, "faux": True,
                       "window": {"nature": "ecran", "display": f"écran {display}", "refresh_hz": HZ, "hold": hold,
                                  "nominal_states_per_s": HZ / hold, "emission": emission, "end_reason": None,
                                  "stopped_by": stopped_by, "presents": summary, "acquire_failures": 0,
                                  "warnings": [], "error": error}}, r, ensure_ascii=False, indent=1)
    if error:
        print(f"erreur : {error}", file=sys.stderr)
        return 1
    return 0


def main():
    a = sys.argv[1:]
    if a[:1] == ["--version"]:
        print(VERSION)
        return 0
    if a[:1] == ["displays"]:
        with open(os.environ["FAKE_DISPLAYS"], encoding="utf-8") as fh:
            sys.stdout.write(fh.read())
        return 0
    if a[:1] == ["send"]:
        return send(a[1:])
    print(f"faux vorqalux-tx : « {a[0] if a else ''} » interdit dans les tests (aucune fenêtre)", file=sys.stderr)
    return 1


if __name__ == "__main__":
    sys.exit(main())
