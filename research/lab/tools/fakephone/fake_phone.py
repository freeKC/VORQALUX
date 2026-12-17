#!/usr/bin/env python3
"""Faux téléphone pour les tests SANS MATÉRIEL de lab-run.sh, pull-capture.sh et bench-pull.sh.

Joue l'application VORQALUX Lab Capture (CAPTURE_ANDROID.md §4) derrière le faux `adb` (même
dossier) : status.json (seq, last_command, last_result, burst, disk), commandes CAPTURE, DELETE,
CONFIG, STATUS, PREVIEW, LIST, STOP par `am start` (exécutées quand l'activité est visible, sinon
mises en attente) ou par `am broadcast` (IGNORÉES sans erreur quand l'activité n'est pas au premier
plan, comme sur le Galaxy S24+ le 2026-12-03), dumpsys power / window / activity, input keyevent.
Une rafale « écrit » un jeu `vqlab-capture-1` copié d'un modèle produit par `vqlab simulate`
(SIMULATION, aucune mesure physique).

Pannes injectables (état JSON $FAKE_PHONE/state.json, `fake_phone.py ctl clé=valeur-json`) :
  device            "device" | "offline" | "absent" ; reconnect_fixes : `adb reconnect offline` répare
  awake, locked     écran allumé, écran de verrouillage ; top : "lab" | "launcher"
  drop_deletes      nombre de DELETE ignorés silencieusement (aucun effet, aucune réponse)
  ignore_config     CONFIG accepté mais plafond NON appliqué
  cap_bytes, free_bytes   plafond de l'application, espace libre du téléphone (hors jeux)
  capture_seconds   durée simulée d'une rafale ; freeze_burst : verrouille le téléphone en pleine rafale
  abort_on_lock     rafale en cours quand l'activité n'est plus visible (verrouillage, arrière-plan) :
                    "truncate" (défaut, comme CaptureEngine.pause() en enregistrement : jeu COMPLET
                    écourté, meta.json, finish_reason « application mise en arrière-plan »),
                    "partial" (meta.partial.json, stats.json "ok":false : écriture interrompue),
                    null (rafale suspendue, reprise au déverrouillage)
  cut_bytes         coupure USB pendant le prochain transfert de luma.raw après N octets (appareil absent)
  fail_match        {"motif": N} : les N prochains appels shell / exec-out contenant « motif » échouent
                    (« error: closed », rien n'est exécuté), l'appareil restant « device » ;
                    {"motif": [S, N]} : les S premiers passent, les N suivants échouent
  offline_during_burst  [A, D] : appareil « offline » pendant D s, A s après l'acceptation de la
                    commande CAPTURE (la rafale continue ; `adb reconnect` n'y peut rien)
  view              {"occupancy": 0.95, "offset_y_px": 30, …} : géométrie du canal « typical »
                    remplacée (cadrage simulé, lab-run.sh --cadrage) ; absent : canal typical
  announced_sizes   liste « LxH » des tailles YUV annoncées : une CAPTURE d'une autre taille est
                    refusée comme par l'application (« taille … non annoncée ») ; null (défaut) :
                    toutes admises. S24_SIZES : tailles annoncées par le Galaxy S24+ (probe.json de
                    la séance 1), 640 × 360 comprise
  ae_range          plage AE résolue écrite dans stats.json → resolved.ae_range (défaut « [fps,fps] »,
                    comme l'application quand la plage [fps, fps] est annoncée)
  touch_on_capture  chemin d'un fichier créé à l'acceptation de la prochaine CAPTURE (puis oublié) :
                    les tests y accrochent un incident simultané (émetteur qui meurt pendant la prise)

Environnement : FAKE_PHONE (dossier d'état), FAKE_TEMPLATES (modèles de jeux), FAKE_LAB (research/lab/),
VQLAB (vqlab.exe). Tout reste local : aucun réseau, aucun appareil.
"""
import glob
import json
import os
import shutil
import subprocess
import sys
import time

PKG = "com.vorqalux.lab"
GIB = 1 << 30
DEFAULTS = {
    "serial": "FAKE0001", "device": "device", "reconnect_fixes": True, "awake": True, "locked": False,
    "top": "lab", "drop_deletes": 0, "ignore_config": False, "cap_bytes": 8192 << 20, "free_bytes": 64 * GIB,
    "capture_seconds": 0.5, "freeze_burst": False, "cut_bytes": None, "seq": 0, "last_command": None,
    "last_result": None, "burst": None, "pending": [], "log": [], "abort_on_lock": "truncate", "fail_match": {},
}
# Tailles YUV_420_888 annoncées par le Galaxy S24+ (probe.json de la séance 1, caméra 0).
S24_SIZES = ["4080x3060", "4000x3000", "4000x2252", "2992x2992", "3840x2160", "4000x1848", "2560x1440", "1920x1440",
             "2336x1080", "1920x1080", "1920x886", "1440x1080", "1232x1008", "1088x1088", "1280x720", "960x720",
             "720x480", "640x480", "640x360", "352x288", "320x240", "256x144", "176x144"]
KNOWN = {"cmd", "req_id", "set", "name", "camera", "size", "width", "height", "fps", "frames", "seconds",
         "exposure_ns", "exposure_us", "iso", "focus", "ois", "vstab", "nr", "edge", "dc", "chroma",
         "warmup_ms", "notes", "preview", "storage", "pool_mib", "force", "overwrite", "template", "cap_mib", "mib",
         "frame_duration_ns"}


def root():
    return os.environ["FAKE_PHONE"]


def spath():
    return os.path.join(root(), "state.json")


def load():
    st = dict(DEFAULTS)
    if os.path.exists(spath()):
        with open(spath(), encoding="utf-8") as fh:
            st.update(json.load(fh))
    return st


def save(st):
    tmp = spath() + ".tmp"
    with open(tmp, "w", encoding="utf-8") as fh:
        json.dump(st, fh, ensure_ascii=False, indent=1)
    os.replace(tmp, spath())


def data_dir():
    return os.path.join(root(), "data")


def cap_root(storage):
    return os.path.join(root(), "ext" if storage == "external" else "data", "files", "captures")


def dir_size(p):
    return sum(os.path.getsize(f) for f in glob.glob(os.path.join(p, "**", "*"), recursive=True) if os.path.isfile(f))


def used_bytes():
    return sum(dir_size(cap_root(k)) for k in ("internal", "external") if os.path.isdir(cap_root(k)))


def started(st):
    return st["awake"] and not st["locked"] and st["top"] == "lab"


def uptime_ns():
    """Horloge « elapsedRealtime » du faux téléphone (servie aussi pour `cat /proc/uptime`)."""
    return int(time.monotonic() * 1e9)


def publish(st, force=False):
    """status.json n'est réécrit que si l'activité est visible (sinon : figé, application gelée)."""
    if not started(st) and not force:
        return
    st["seq"] += 1
    used = used_bytes()
    doc = {
        "app": "vqlab-capture", "version": "fake", "seq": st["seq"], "elapsed_ms": uptime_ns() // 1_000_000,
        "wall_ms": int(time.time() * 1000), "state": "recording" if st["burst"] else "ready", "error": None,
        "last_command": st["last_command"], "burst": None, "last_result": st["last_result"],
        "disk": {"cap_bytes": st["cap_bytes"], "used_bytes": used, "free_internal_bytes": st["free_bytes"] - used},
        "thermal": {"thermal_status_name": "NONE", "battery_temp_c": 30.0},
    }
    b = st["burst"]
    if b:
        doc["burst"] = {"set": b["set"], "req_id": b["req_id"], "frames_target": b["frames"], "written": 0,
                        "dropped_total": 0, "pool_drops": 0, "lock_pending": False}
    os.makedirs(os.path.join(data_dir(), "files"), exist_ok=True)
    with open(os.path.join(data_dir(), "files", "status.json"), "w", encoding="utf-8", newline="\n") as fh:
        fh.write(json.dumps(doc, ensure_ascii=False) + "\n")


def accept(st, c, name, msg):
    st["last_command"] = {"req_id": c.get("req_id"), "cmd": name, "accepted": True, "message": msg}


def reject(st, c, name, msg):
    st["last_command"] = {"req_id": c.get("req_id"), "cmd": name, "accepted": False, "message": msg}


def campaign_file(name):
    lab = os.environ["FAKE_LAB"]
    hits = glob.glob(os.path.join(lab, "campaigns", "**", name + ".json"), recursive=True)
    if not hits:
        raise SystemExit(f"faux téléphone : campagne {name} introuvable")
    return hits[0]


def typical_channel(view):
    """Canal « typical » de vq-sim (crates/sim, ChannelParams::typical_phone, recopié champ pour champ)
    dont la géométrie (ScreenView : occupation, rotation, inclinaisons, décalage) est remplacée par
    `view` : cadrages simulés (lab-run.sh --cadrage). Occupation 1 = l'écran remplit le capteur dans sa
    dimension limitante (échelle = occupation × min(W / sw, H / sh))."""
    geo = {"kind": "screen_view", "occupancy": 0.85, "rotation_deg": 2.0, "yaw_deg": 6.0, "pitch_deg": -4.0,
           "offset_x_px": 12.0, "offset_y_px": -8.0, "hfov_deg": 70.0}
    geo.update(view)
    return {
        "seed": 1,
        "display": {"refresh_hz": 60.0, "phase_s": 0.0031, "response_time_s": 0.003, "tx_encoding": {"kind": "srgb"},
                    "quantize_8bit": True, "panel_curve": {"kind": "gamma", "gamma": 2.2}, "peak": 0.85,
                    "black": 0.004, "repeat_prob": 0.002},
        "geometry": geo,
        "optics": {"psf_sigma_px": 1.0, "vignetting": 0.25, "gain_gradient_x": 0.03, "gain_gradient_y": -0.02,
                   "ambient": {"constant": 0.02, "gradient_x": 0.01, "gradient_y": 0.005, "spot_amplitude": 0.04,
                               "spot_x": 0.7, "spot_y": 0.3, "spot_radius": 0.15}},
        "sensor": {"width": 1920, "height": 1080, "exposure_s": 1 / 120, "readout_s": 0.02, "exposure_gain": 1.0,
                   "full_well_e": 6000.0, "read_noise": 0.002, "tone": {"kind": "srgb"}},
        "clock": {"fps": 29.97, "phase_s": 0.0047, "jitter_s": 0.0003, "clock_offset_s": 1234.5, "drift_ppm": 20.0,
                  "loss": {"p_good_to_bad": 0.01, "p_bad_to_good": 0.3, "loss_good": 0.002, "loss_bad": 0.3},
                  "duplicate_prob": 0.002},
    }


def template(c, view=None):
    """Jeu modèle (vqlab simulate) pour la campagne des notes, la taille et le nombre d'images ;
    `view` (état « view ») : géométrie du canal remplacée (cadrage simulé)."""
    notes = dict(kv.split("=", 1) for kv in (c.get("notes") or "").split(",") if "=" in kv)
    camp = notes.get("campaign", "multirecepteurs_ecranA")
    size, frames = c.get("size", "1280x720"), int(c.get("frames", 30))
    key = f"{camp}_{size}_{frames}"
    channel = "typical"
    if view:
        vkey = "_".join(f"{k}{view[k]}" for k in sorted(view))
        key += "_" + "".join(ch if ch.isalnum() or ch in "._-" else "-" for ch in vkey)
        channel = os.path.join(os.environ["FAKE_TEMPLATES"], key + ".channel.json")
    tdir = os.path.join(os.environ["FAKE_TEMPLATES"], key)
    if not os.path.exists(os.path.join(tdir, "meta.json")):
        screen, refresh = ("1920x1080", "74.97") if camp.endswith("ecranB") or "ecranB_" in camp else ("3200x2000", "120")
        exp_ms = f"{int(c.get('exposure_us', 8000)) / 1000:.3f}"
        os.makedirs(os.path.dirname(tdir), exist_ok=True)
        if view:
            with open(channel, "w", encoding="utf-8", newline="\n") as fh:
                json.dump(typical_channel(view), fh)
        subprocess.run([os.environ["VQLAB"], "simulate", campaign_file(camp), "--out", tdir, "--screen", screen,
                        "--refresh", refresh, "--channel", channel, "--sensor", size, "--fps", c.get("fps", "30"),
                        "--exposure-ms", exp_ms, "--frames", str(frames), "--start-refresh", "0"],
                       check=True, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    return tdir


def planned_bytes(c):
    w, h = (int(v) for v in c.get("size", "1920x1080").split("x"))
    return w * h * int(c.get("frames", 90)) * (1.5 if c.get("chroma") == "true" else 1)


def execute(st, c):
    name = (c.get("cmd") or "").upper()
    unknown = [k for k in c if k not in KNOWN]
    if unknown:
        return reject(st, c, "INVALID", "extras inconnus : " + ", ".join(sorted(unknown)))
    if name == "CAPTURE":
        if st["burst"]:
            return reject(st, c, name, "occupé (recording)")
        planned = planned_bytes(c)
        used = used_bytes()
        if used + planned > st["cap_bytes"]:
            return reject(st, c, name, f"plafond disque : {used >> 20} Mio utilisés + {int(planned) >> 20} Mio prévus > "
                                       f"plafond {st['cap_bytes'] >> 20} Mio")
        if (st["free_bytes"] - used) - planned < 2 * GIB:
            return reject(st, c, name, "espace libre insuffisant")
        if os.path.exists(os.path.join(cap_root(c.get("storage", "internal")), c["set"])):
            return reject(st, c, name, "jeu existant")
        sizes = st.get("announced_sizes")
        if sizes is not None and c.get("size", "1920x1080") not in sizes:
            w, h = c.get("size", "1920x1080").split("x")
            return reject(st, c, name, f"taille {w}×{h} non annoncée en YUV_420_888 (FAUX téléphone)")
        if st.get("touch_on_capture"):
            with open(st.pop("touch_on_capture"), "w", encoding="utf-8") as fh:
                fh.write("capture acceptée\n")
        st["burst"] = {"set": c["set"], "req_id": c.get("req_id"), "frames": int(c.get("frames", 90)),
                       "t_done": time.time() + st["capture_seconds"], "spec": c, "t0_up": uptime_ns()}
        if st.get("offline_during_burst"):
            a, d = st.pop("offline_during_burst")
            st["_offline_win"] = [time.time() + a, time.time() + a + d]
        if st.get("freeze_burst"):  # verrouillé juste après l'acceptation (publiée d'abord)
            st["freeze_burst"], st["_freeze_now"] = False, True
        return accept(st, c, name, f"rafale « {c['set']} »")
    if name == "DELETE":
        if st["drop_deletes"] > 0:
            st["drop_deletes"] -= 1
            st["log"].append("DELETE IGNORÉ (simulé)")
            return None
        target = c.get("set") or c.get("name")
        if not target:
            return reject(st, c, name, "DELETE : extra « set » requis")
        if st["burst"] and target in ("all", st["burst"]["set"]):
            return reject(st, c, name, "jeu en cours d'enregistrement")
        n = 0
        for k in ("internal", "external"):
            r = cap_root(k)
            for d in (glob.glob(os.path.join(r, "*")) if target == "all" else [os.path.join(r, target)]):
                if os.path.isdir(d):
                    shutil.rmtree(d)
                    n += 1
        return accept(st, c, name, f"supprimés : {n} jeu(x)")
    if name == "CONFIG":
        if c.get("cap_mib") and not st["ignore_config"]:
            st["cap_bytes"] = int(c["cap_mib"]) << 20
        return accept(st, c, name, f"plafond disque {st['cap_bytes'] >> 20} Mio")
    if name == "BENCH":
        doc = {"req_id": c.get("req_id"), "storage": c.get("storage", "internal"), "mib": c.get("mib"),
               "mib_per_s": None, "nature": "FAUX TÉLÉPHONE : aucune mesure"}
        with open(os.path.join(data_dir(), "files", "diskbench.json"), "w", encoding="utf-8", newline="\n") as fh:
            fh.write(json.dumps(doc, ensure_ascii=False) + "\n")
        return accept(st, c, name, "écriture séquentielle (simulée)")
    if name in ("STATUS", "PREVIEW", "STOP", "PROBE"):
        return accept(st, c, name, "ok (faux téléphone)")
    if name == "LIST":
        return accept(st, c, name, "liste")
    return reject(st, c, "INVALID", f"commande inconnue : {name}")


def finish_burst(st, abort=None):
    """Fin de rafale. abort : None (nombre d'images atteint), "truncate" (activité plus visible en
    enregistrement : jeu complet écourté), "partial" (écriture interrompue : meta.partial.json)."""
    b = st["burst"]
    c = b["spec"]
    tdir = template(c, st.get("view"))
    dest = os.path.join(cap_root(c.get("storage", "internal")), b["set"])
    os.makedirs(os.path.dirname(dest), exist_ok=True)
    shutil.copytree(tdir, dest)
    reason = "nombre d'images atteint" if abort is None else "application mise en arrière-plan"
    error = "écriture interrompue (simulée)" if abort == "partial" else None
    if abort == "partial":
        os.replace(os.path.join(dest, "meta.json"), os.path.join(dest, "meta.partial.json"))
    tp = os.path.join(dest, "truth_sim.jsonl")
    if os.path.exists(tp):
        os.remove(tp)
    # Horodatages capteur ramenés sur l'horloge du faux téléphone (/proc/uptime).
    fp = os.path.join(dest, "frames.jsonl")
    rows = [json.loads(line) for line in open(fp, encoding="utf-8") if line.strip()]
    t0 = rows[0]["sensor_timestamp_ns"]
    # Première image à l'acceptation de la commande + chauffe (warmup_ms, 1500 par défaut comme
    # l'application), et non à la fin constatée, qui dépend de la charge du PC.
    if b.get("t0_up"):
        base = b["t0_up"] + int(float(c.get("warmup_ms", 1500)) * 1e6)
    else:
        base = uptime_ns() - int(st["capture_seconds"] * 1e9)
    with open(fp, "w", encoding="utf-8", newline="\n") as fh:
        for r in rows:
            r["sensor_timestamp_ns"] = base + (r["sensor_timestamp_ns"] - t0)
            fh.write(json.dumps(r) + "\n")
    w, h = (int(v) for v in c.get("size", "1920x1080").split("x"))
    fps = int(float(c.get("fps", "30")))
    stats = {"format": "vqlab-capture-stats-1", "ok": error is None, "error": error, "settings_confirmed": True,
             "req_id": b["req_id"], "finish_reason": reason,
             # Mode résolu comme l'application (CaptureFormat.kt : plage AE [fps, fps] si annoncée).
             "resolved": {"camera_id": "0", "width": w, "height": h, "fps": fps,
                          "ae_range": st.get("ae_range") or f"[{fps},{fps}]", "nature": "FAUX téléphone"},
             "frames": {"written": len(rows), "dropped_total": 0, "pool_drops": 0},
             "thermal_end": {"thermal_status_name": "NONE"}, "nature": "FAUX TÉLÉPHONE (simulation vq-sim)"}
    with open(os.path.join(dest, "stats.json"), "w", encoding="utf-8", newline="\n") as fh:
        json.dump(stats, fh)
    st["last_result"] = {"set": b["set"], "req_id": b["req_id"], "ok": error is None, "error": error,
                         "frames_written": len(rows), "dropped_total": 0, "pool_drops": 0,
                         "recorded_fps": 30.0, "sensor_fps": 30.0, "settings_confirmed": True,
                         "finish_reason": reason}
    st["burst"] = None


def tick(st):
    if started(st):
        while st["pending"]:
            execute(st, st["pending"].pop(0))
        b = st["burst"]
        if b and time.time() >= b["t_done"]:
            finish_burst(st)
    elif st["burst"] and st.get("abort_on_lock"):
        # Activité plus visible (verrouillage, arrière-plan) : la rafale s'arrête (CaptureEngine.pause()).
        finish_burst(st, abort=st["abort_on_lock"])
    publish(st)


def parse_extras(args):
    c, i, action = {}, 0, None
    while i < len(args):
        a = args[i]
        if a in ("--es", "--ei", "--el", "--ez", "--ef") and i + 2 < len(args) + 1:
            c[args[i + 1]] = args[i + 2]
            i += 3
        elif a == "-a":
            action = args[i + 1]
            i += 2
        elif a in ("-n", "-p"):
            i += 2
        else:
            i += 1
    return action, c


def cmd_am(st, args):
    sub, rest = args[0], args[1:]
    action, c = parse_extras(rest)
    st["log"].append(" ".join(["am"] + args))
    if sub == "start":
        if st["awake"] and not st["locked"]:
            st["top"] = "lab"
        print(f"Starting: Intent {{ cmp={PKG}/.LabActivity }}")
        if action and action.startswith(PKG + ".") and not action.endswith(".COMMAND"):
            c["cmd"] = action[len(PKG) + 1:]
        if c.get("cmd"):
            if started(st):
                execute(st, c)
            else:
                st["pending"].append(c)
    elif sub == "broadcast":
        print("Broadcasting: Intent { act=com.vorqalux.lab.COMMAND }\nBroadcast completed: result=0")
        if started(st) and c.get("cmd"):
            execute(st, c)
        # Activité pas au premier plan : récepteur désinscrit, diffusion perdue SANS erreur.
    publish(st)
    if st.pop("_freeze_now", False):
        st["locked"], st["awake"] = True, False


def cmd_dumpsys(st, args):
    what = " ".join(args)
    if what.startswith("power"):
        print("POWER MANAGER (dumpsys power)\n  mWakefulness=" + ("Awake" if st["awake"] else "Asleep")
              + "\n  mWakefulnessChanging=false")
    elif what.startswith("window"):
        print("WINDOW MANAGER POLICY STATE (dumpsys window policy)\n    mDreamingLockscreen="
              + ("true" if st["locked"] else "false") + "\n  KeyguardServiceDelegate\n    showing="
              + ("true" if st["locked"] else "false"))
    elif what.startswith("activity"):
        top = (f"{PKG}/.LabActivity" if st["top"] == "lab" and started(st)
               else "com.sec.android.app.launcher/.activities.LauncherActivity")
        if st["locked"]:
            top = "com.android.systemui/.keyguard.KeyguardActivity"
        print(f"  topResumedActivity=ActivityRecord{{1a2b3c u0 {top} t42}}")


def cmd_input(st, args):
    st["log"].append(" ".join(["input"] + args))
    if "KEYCODE_WAKEUP" in args:
        st["awake"] = True
    elif "KEYCODE_HOME" in args:
        st["top"] = "launcher"
    publish(st)


def dev_state(st):
    """État vu par adb : celui de l'état JSON, ou « offline » dans la fenêtre offline_during_burst."""
    w = st.get("_offline_win")
    if w and st["device"] == "device" and w[0] <= time.time() < w[1]:
        return "offline"
    return st["device"]


def device_error(st, want):
    if dev_state(st) == "absent" or (want and want != st["serial"]):
        return f"error: device '{want or st['serial']}' not found"
    if dev_state(st) == "offline":
        return "error: device offline"
    return None


def fake_adb(st, argv):
    """Un appel du faux `adb` en UN processus : rend le code de sortie (l'état est sauvé ensuite)."""
    serial = ""
    if argv[:1] == ["-s"]:
        serial, argv = argv[1], argv[2:]
    cmd, rest = (argv[0], argv[1:]) if argv else ("", [])
    if cmd == "reconnect":
        if st["device"] == "offline" and st["reconnect_fixes"]:
            st["device"] = "device"
        print(f"reconnecting {st['serial']} [{st['device']}]")
        return 0
    if cmd == "devices":
        print("List of devices attached")
        if dev_state(st) != "absent":
            print(f"{st['serial']}\t{dev_state(st)}")
        return 0
    if cmd == "version":
        print("Android Debug Bridge (FAUX adb des tests du labo)")
        return 0
    err = device_error(st, serial)
    if err:
        print(err, file=sys.stderr)
        return 1
    if cmd == "get-state":
        print("device")
        return 0
    if cmd in ("shell", "exec-out"):
        line = " ".join(rest)
        for pat, n in list((st.get("fail_match") or {}).items()):
            skip, n = (n if isinstance(n, list) else [0, n])
            if n and pat in line:
                if skip:
                    st["fail_match"][pat] = [skip - 1, n]
                    continue
                st["fail_match"][pat] = [0, n - 1]
                st["log"].append(f"ÉCHEC adb simulé ({pat})")
                print("error: closed", file=sys.stderr)
                return 1
        tick(st)
        words = line.split()
        if line.strip() == "cat /proc/uptime":
            u = uptime_ns() / 1e9
            print(f"{u:.2f} {u * 0.9:.2f}")
            return 0
        if words and words[0] in ("am", "dumpsys", "input"):
            import shlex
            w = shlex.split(line)
            {"am": cmd_am, "dumpsys": cmd_dumpsys, "input": cmd_input}[w[0]](st, w[1:])
            return 0
        line = line.replace(f"/sdcard/Android/data/{PKG}", os.path.join(root(), "ext").replace("\\", "/"))
        cut = None
        if st.get("cut_bytes") and "luma.raw" in line and ("cat " in line or "tar " in line):
            cut, st["cut_bytes"] = int(st["cut_bytes"]), None
        elif st.get("cut_bytes") and "tar " in line and "-cf" in line:
            cut, st["cut_bytes"] = int(st["cut_bytes"]), None
        env = dict(os.environ)
        env["PATH"] = os.environ["FAKE_PHONEBIN"] + os.pathsep + env.get("PATH", "")
        env["FAKE_DATA"] = data_dir().replace("\\", "/")
        sys.stdout.flush()
        if cut is not None:
            p = subprocess.run([os.environ["FAKE_BASH"], "-c", line], cwd=root(), env=env, stdout=subprocess.PIPE)
            sys.stdout.buffer.write(p.stdout[:cut])
            sys.stdout.flush()
            st["device"] = "absent"
            print(f"error: device '{serial}' not found (coupure USB simulée)", file=sys.stderr)
            return 1
        return subprocess.run([os.environ["FAKE_BASH"], "-c", line], cwd=root(), env=env).returncode
    if cmd == "pull":
        tick(st)
        src = rest[0].replace(f"/sdcard/Android/data/{PKG}", os.path.join(root(), "ext"))
        dst = rest[1]
        target = os.path.join(dst, os.path.basename(src.rstrip("/\\")))
        shutil.copytree(src, target)
        print(f"{src}: pulled (FAUX adb)")
        return 0
    print(f"faux adb : commande non simulée : {cmd}", file=sys.stderr)
    return 1


def main():
    cmd, args = sys.argv[1], sys.argv[2:]
    st = load()
    rc = 0
    if cmd == "adb":
        rc = fake_adb(st, args)
        save(st)
        return rc
    if cmd == "init":
        st = dict(DEFAULTS)
        for kv in args:
            k, v = kv.split("=", 1)
            st[k] = json.loads(v)
        for d in (os.path.join(data_dir(), "files", "captures"), cap_root("external")):
            os.makedirs(d, exist_ok=True)
        publish(st, force=True)
    elif cmd == "ctl":
        for kv in args:
            k, v = kv.split("=", 1)
            st[k] = json.loads(v)
    elif cmd == "get":
        print(json.dumps(st.get(args[0])))
        return 0
    elif cmd == "check-device":
        want = args[0] if args else ""
        if st["device"] == "absent" or (want and want != st["serial"]):
            print(f"error: device '{want or st['serial']}' not found", file=sys.stderr)
            return 1
        if st["device"] == "offline":
            print("error: device offline", file=sys.stderr)
            return 1
        return 0
    elif cmd == "uptime":
        u = uptime_ns() / 1e9
        print(f"{u:.2f} {u * 0.9:.2f}")
        return 0
    elif cmd == "get-state":
        print("device")
        return 0
    elif cmd == "devices":
        print("List of devices attached")
        if st["device"] != "absent":
            print(f"{st['serial']}\t{st['device']}")
        return 0
    elif cmd == "reconnect":
        if st["device"] == "offline" and st["reconnect_fixes"]:
            st["device"] = "device"
        print(f"reconnecting {st['serial']} [{st['device']}]")
    elif cmd == "tick":
        tick(st)
    elif cmd == "take-cut":
        line = " ".join(args)
        if st.get("cut_bytes") and "luma.raw" in line and ("cat " in line or "tar " in line):
            print(st["cut_bytes"])
            st["cut_bytes"] = None
        elif st.get("cut_bytes") and " tar " in f" {line} " and "-cf" in line:
            print(st["cut_bytes"])
            st["cut_bytes"] = None
    elif cmd == "unplug":
        st["device"] = "absent"
    elif cmd == "am":
        cmd_am(st, args)
    elif cmd == "dumpsys":
        cmd_dumpsys(st, args)
        return 0
    elif cmd == "input":
        cmd_input(st, args)
    else:
        print(f"faux téléphone : commande inconnue {cmd}", file=sys.stderr)
        return 2
    save(st)
    return rc


if __name__ == "__main__":
    sys.exit(main())
