#!/usr/bin/env python3
"""Faux `lab-tx play` des tests du labo (research/lab/tools/test_seance.py) : AUCUNE fenêtre, aucun écran.

Écrit un journal --log au format `vqlab-txlog-1` (EMETTEUR.md §7) avec le QueryPerformanceCounter
réel du PC, comme lab-tx, pour exercer sans plein écran le chemin `lab-run.sh --play` : attente du
signe d'affichage, contrôle « l'émetteur affichait-il pendant toute la rafale ? » (tx_check.json),
attente bornée de la fin de l'émetteur. Repris de la relecture adverse du lot O (2026-12-03).

Environnement :
  FAKE_TX_MODE     « new » (défaut) : lignes start et first_present vidées sur disque dès leur écriture
                   et « lab-tx : première image présentée » sur la sortie d'erreur (lab-tx du lot C) ;
                   « old » : tout le journal écrit à la fin (binaire de la séance 1)
  FAKE_TX_START    secondes entre le lancement et la première présentation (défaut 5)
  FAKE_TX_NOSHOW=1 aucune présentation (start seulement)
  FAKE_TX_OVERRUN  secondes d'émission AU-DELÀ de --seconds (émetteur lent à s'arrêter ; défaut 0)
  FAKE_TX_STOPFILE fichier dont l'apparition arrête l'émetteur sans journal de fin (les tests
                   arrêtent ainsi un émetteur orphelin) ; il s'arrête aussi si le dossier du journal
                   disparaît
"""
import ctypes
import json
import os
import sys
import time


def qpc():
    v = ctypes.c_int64()
    ctypes.windll.kernel32.QueryPerformanceCounter(ctypes.byref(v))
    return v.value


def freq():
    v = ctypes.c_int64()
    ctypes.windll.kernel32.QueryPerformanceFrequency(ctypes.byref(v))
    return v.value


def dumps(o):
    return json.dumps(o, separators=(",", ":"))


def main():
    a = sys.argv[1:]
    if not a or a[0] != "play":
        print(f"faux lab-tx : « {a[0] if a else ''} » non simulé", file=sys.stderr)
        return 1
    opts = {}
    i = 2
    while i < len(a):
        if a[i].startswith("--") and i + 1 < len(a):
            opts[a[i][2:]] = a[i + 1]
            i += 2
        else:
            i += 1
    secs = float(opts["seconds"]) + float(os.environ.get("FAKE_TX_OVERRUN", "0"))
    mode = os.environ.get("FAKE_TX_MODE", "new")
    start_s = float(os.environ.get("FAKE_TX_START", "5"))
    noshow = os.environ.get("FAKE_TX_NOSHOW") == "1"
    f = freq()
    t0 = time.monotonic()
    q0 = qpc()
    lines = []
    fh = open(opts["log"], "w", encoding="utf-8", newline="\n")
    stopfile = os.environ.get("FAKE_TX_STOPFILE")
    logdir = os.path.dirname(os.path.abspath(opts["log"]))

    def wait_until(t_rel):
        """Attend jusqu'à t0 + t_rel ; False si l'arrêt est demandé (émetteur orphelin des tests)."""
        while time.monotonic() - t0 < t_rel:
            if (stopfile and os.path.exists(stopfile)) or not os.path.isdir(logdir):
                return False
            time.sleep(0.1)
        return True

    def emit(rec, flush):
        lines.append(dumps(rec))
        if mode == "new" and flush:
            fh.write("\n".join(lines) + "\n")
            fh.flush()
            os.fsync(fh.fileno())
            lines.clear()

    emit({"type": "start", "format": "vqlab-txlog-1", "qpc_frequency": f, "qpc_start": q0,
          "display": {"hdr_enabled": False}, "faux": True}, True)
    if noshow:
        wait_until(secs)
        emit({"type": "end", "stopped_by": "durée --seconds atteinte", "error": None}, True)
        if lines:
            fh.write("\n".join(lines) + "\n")
        fh.close()
        return 0
    if not wait_until(start_s):
        return 3
    qp = qpc()
    emit({"type": "first_present", "present": 0, "qpc_presented": qp, "unix_ms": int(time.time() * 1000),
          "lead_in": True}, True)
    if mode == "new":
        print("lab-tx : première image présentée (présentation 0, FAUX lab-tx)", file=sys.stderr, flush=True)
    if not wait_until(secs):
        return 3
    q_end = qpc()
    # Présentations à 120 Hz de la première présentation à la fin (écrites à la fin : tampon).
    step = f / 120.0
    n = int((q_end - qp) / step)
    for k in range(n + 1):
        lines.append(dumps({"type": "present", "present": k, "qpc_presented": int(qp + k * step), "lead_in": k < 60}))
    lines.append(dumps({"type": "end", "stopped_by": "durée --seconds atteinte", "error": None}))
    fh.write("\n".join(lines) + "\n")
    fh.close()
    if opts.get("report"):
        with open(opts["report"], "w", encoding="utf-8") as r:
            r.write(dumps({"faux": True, "first_present_after_s": round(start_s, 3)}) + "\n")
    return 0


if __name__ == "__main__":
    sys.exit(main())
