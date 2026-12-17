"""Lot « résonance » - constantes et lecture des traces, partagées par les scripts du lot.

Bibliothèque standard uniquement (aucune dépendance) : les scripts s'exécutent avec
`python -I research/lab/tools/resonance/<script>.py` depuis la racine du dépôt.

Nature des grandeurs (voir research/lab/docs/RESONANCE.md) :
  - MESURÉ  : lu dans les traces réelles research/reports/data/m3_essai2_trace_*.jsonl et
              m3_essai2_tx.json ;
  - SUPPOSÉ : paramètres physiques non mesurés (temps de réponse de la dalle, balayage de
              l'écran, tolérance du démodulateur à une pose mixte), toujours balayés.
"""
import json
import os
import sys

# `python -I` ignore PYTHONIOENCODING : la console Windows (cp1252) refuserait les flèches et
# les accents. Sortie standard forcée en UTF-8.
if hasattr(sys.stdout, "reconfigure"):
    sys.stdout.reconfigure(encoding="utf-8")

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.abspath(os.path.join(HERE, "..", "..", "..", ".."))
DATA = os.path.join(ROOT, "research", "reports", "data")
OUT = os.path.join(HERE, "out")

LANES = "BHVD"
TILES = 18          # tuiles P0, 3 rangées de 6, ordre ligne-major (crates/sched/src/broadcast.rs)
TILE_ROWS = 3
TILES_PER_ROW = 6

# --- Valeurs MESURÉES de l'essai 2 -----------------------------------------------------------
DISPLAY_HZ_EXACT = 119.99988141542548   # m3_essai2_tx.json params.refresh_hz (QueryDisplayConfig)
DISPLAY_HZ_MEAN = 119.10039662367474    # m3_essai2_tx.json stats.measured_hz_mean
HOLD_B = 12                              # présentations par état B
HOLD_DETAIL = 6                          # présentations par état H, V, D
EXPOSURE_S = 19.99e-3                    # exposure_ns des traces (constant sur tout l'essai)
READOUT_SKEW_S = 6.54075e-3              # readout_skew_ns des traces (SENSOR_ROLLING_SHUTTER_SKEW)
CAMERA_FPS = 30.0                        # cible AE [30,30] ; ~30-31 images/s comptées par seconde
MISSED_REFRESHES = 337                   # stats.missed_refreshes_est (estimation de l'émetteur)
LATE_PRESENTS = 163                      # stats.late_presents (intervalle > 1,5 période)
TX_ELAPSED_S = 374.6007749               # stats.elapsed_s

# Flux d'une voie P0 (DOSSIER §7.1, crates/sched/src/policy.rs).
FRAGMENTS = 8
MANIFEST_PERIOD = 16


def load_trace(name):
    """Charge une trace JSONL ; renvoie (instantanés par horodatage, événements)."""
    path = os.path.join(DATA, name)
    snaps = {}
    events = []
    with open(path, encoding="utf-8") as fh:
        for line in fh:
            r = json.loads(line)
            if r["event"] == "progress":
                snaps.setdefault(r["monotonic_ns"], {})[r["lane"]] = r
            else:
                events.append(r)
    keys = sorted(snaps)
    return [(k / 1e9, snaps[k]) for k in keys], events


def per_second(snaps):
    """Différences entre instantanés successifs (≈ 1 s). Une entrée par intervalle."""
    out = []
    for (t0, a), (t1, b) in zip(snaps, snaps[1:]):
        g0, g1 = a[None], b[None]
        if g0["frame_id"] is None or g1["frame_id"] is None:
            frames = 0
        else:
            frames = g1["frame_id"] - g0["frame_id"]
        rec = {
            "t": t1,
            "dt": t1 - t0,
            "frames": frames,
            "unique": g1["unique_symbols"] - g0["unique_symbols"],
            "dup": g1["duplicate_symbols"] - g0["duplicate_symbols"],
            "verified": g1["verified_chunks"],
            "tiles_last_frame": g1.get("recovered_tile_count"),
            "lanes": {},
        }
        for lane in LANES:
            v = b[lane]["packets_valid"] - a[lane]["packets_valid"]
            f = b[lane]["rs_failures"] - a[lane]["rs_failures"]
            slots = TILES * frames
            rec["lanes"][lane] = {
                "valid": v,
                "fail": f,
                "att": v + f,
                # part des captures tuile×image sans paquet valide, images comptées par frame_id
                "loss_capture": (1.0 - v / slots) if slots else None,
                # échecs RS/CRC rapportés aux seules tentatives (définition du rapport d'essai)
                "fail_attempt": (f / (v + f)) if (v + f) else None,
            }
        out.append(rec)
    return out


def ensure_out():
    os.makedirs(OUT, exist_ok=True)
    return OUT
