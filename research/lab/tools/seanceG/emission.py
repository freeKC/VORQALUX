#!/usr/bin/env python3
"""Émission CONTINUE FF1-H de la séance G (ARCHITECTURES_plan.md, révision après C0, R-1.2 (a)).

Usage : python -I -B -X utf8 research/lab/tools/seanceG/emission.py <commande> --session DOSSIER …

  start  --program P --hold H --file F [--display N] [--module 20] [--duration-max S] [--label L]
         [--screen 3200x2000] [--tx-max 60] [--countdown 3] --go
         lance UNE émission `vorqalux-tx send F --profile fast --program P --hold H --module M --loop
         --duration S --display N --txlog … --report …` en processus DÉTACHÉ (powershell
         Start-Process : la commande rend la main, l'émetteur lui survit), PLEIN ÉCRAN sur l'écran N.
         Sans --go : affiche l'avertissement de scintillement et la commande, ne lance RIEN (code 3) :
         le « go » explicite de l'utilisateur est exigé. Refus avant tout lancement : émission déjà
         vivante (29), écran introuvable ou HDR actif ou non vérifiable (25), programme, tenue ou
         fichier invalides (2). Attend la première image (ligne first_present du journal, VIDÉE
         aussitôt par vorqalux-tx) au plus --tx-max s ; émetteur sorti avant : code 1 (25 si HDR).
  etat   état de l'émission en cours : vivante ? depuis quand ? états émis, tour, rebouclage des ESI
         (⌊2²⁴ / (Q + m_max)⌋ tours, ADR 0012 § 3), taille du journal ; code 0 vivante, 1 arrêtée ou
         morte, 2 aucune émission
  liste  toutes les émissions de la séance et les prises filmées dans chacune
  check  --program P --hold H --file-name N --out F
         AVANT une prise ff1h (lab-run.sh) : émission en cours vivante (même processus : numéro ET
         instant de création), journal intact (même ligne start, aucune ligne end), programme, tenue
         et fichier identiques au plan ; instantané écrit dans F ; code 0, ou 29 (rien n'est filmé)
  apres  --run ÉTAPE [--wait-max S] [--differe]
         APRÈS la capture : même émission, même processus vivant, même ligne start, aucune ligne end
         (sinon code 23 : prise en ÉCHEC, point 1 du critère de G) ; puis « couverture ». --differe
         (lab-run.sh --finish d'une prise « à vérifier ») : jugement A POSTERIORI : ligne start intacte et
         (même processus encore vivant, ou état du journal présenté après la fin de la prise), sinon 23
  prises --etapes "E1 E2 …" | --a-refaire
         état de chaque étape (filmée, à vérifier, sans jeu, non filmée ; variantes « -bis » comprises),
         ou étapes à refaire une fois (contrôle en ÉCHEC, ou étape close sans jeu)
  couverture --run ÉTAPE [--wait-max S]
         extrait du journal continu la portion qui couvre la prise (start, first_present, états de
         [début − 3 s, fin + 3 s]) dans <étape>/tx_log.jsonl, bornes dans emission_prise.json ;
         attend que le journal SUR DISQUE dépasse la fin de la prise (code 2 si le délai expire :
         « journal en retard », refait par lab-run.sh --finish)
  stop   [--grace 20] arrêt PROPRE (taskkill sans /F : WM_CLOSE à la fenêtre, comme Échap ; ligne end
         écrite, journal vidé), arrêt forcé (/F /T) au-delà de --grace s ; code 0 propre, 1 forcé

Journal de vorqalux-tx (`apps/desktop/src/fast_log.rs`, constaté dans le code) : lignes start et
first_present VIDÉES sur disque dès leur écriture ; lignes state écrites par un `BufWriter` de
64 Kio sans vidage (elles arrivent sur disque par paquets de 64 Kio, ≈ 100 lignes de session mêlée,
≈ 5 s à 20 états/s) ; ligne end et vidage final à l'arrêt propre seulement (un émetteur tué perd
jusqu'à 64 Kio). Le journal est donc LISIBLE pendant l'émission avec un retard d'au plus ≈ 5 s :
chaque prise attend que la portion qui la couvre soit sur disque (quelques secondes), sans arrêter
l'émetteur.

Dossier : <séance>/emissions/<id>/ (emission.json, txlog.jsonl, report.json, tx.out, tx.err) ;
<séance>/emission_courante : identifiant de l'émission en cours. Banc de mesure seulement : rien
n'est jamais renvoyé à l'émetteur (protocole unidirectionnel ; l'arrêt est une commande locale).

Environnement : VQ_TX (défaut D:/dev/VORQALUX/.target/main/release/vorqalux.exe, application
nommée vorqalux-tx.exe avant IND-I2-13) ; VQ_BASH (Git Bash, pour un émetteur qui n'est pas un
.exe : doublures des tests) ; VQ_G_CLOSE_FILE (tests seulement : fichier créé au lieu de taskkill
pour demander l'arrêt propre au FAUX émetteur).
"""
import ctypes
import hashlib
import json
import os
import re
import shutil
import subprocess
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(os.path.dirname(HERE), "seance1"))
import sessiontool as st  # noqa: E402  (ancres d'horloge, contrôle de couverture du journal FF1)

FORMAT = "vqlab-g-emission-1"
PRISE_FORMAT = "vqlab-g-prise-1"
TX_DEFAULT = "D:/dev/VORQALUX/.target/main/release/vorqalux.exe"
CELLS = ("2", "3", "4", "6", "8", "12")
PROGRAM_RE = re.compile(r"^c(2|3|4|6|8|12):[0-9]x[0-9]{1,9}([,+]c(2|3|4|6|8|12):[0-9]x[0-9]{1,9}){0,5}$")
FILE_RE = re.compile(r"^[A-Za-z0-9._-]{1,128}$")
# Avertissement de l'interface de l'émetteur (apps/desktop/src/gui.rs l. 418), repris tel quel.
SCINTILLEMENT = ("Avertissement : la diffusion fait scintiller des motifs à 5–20 Hz en plein écran. "
                 "Déconseillé aux personnes photosensibles ; ne fixez pas l'écran.")
STILL_ACTIVE = 259
MARGE_EXTRAIT_S = 3.0      # portion du journal gardée de part et d'autre de la prise
MARGE_FIN_S = 1.0          # le journal sur disque doit dépasser la fin de la prise d'au moins 1 s


def out(*a):
    print(*a, flush=True)


def load_json(p):
    with open(p, encoding="utf-8") as fh:
        return json.load(fh)


def dump_json(p, obj):
    tmp = p + ".tmp"
    with open(tmp, "w", encoding="utf-8", newline="\n") as fh:
        json.dump(obj, fh, ensure_ascii=False, indent=1)
        fh.write("\n")
    os.replace(tmp, p)


def sha256_file(p):
    h = hashlib.sha256()
    with open(p, "rb") as fh:
        for b in iter(lambda: fh.read(1 << 20), b""):
            h.update(b)
    return h.hexdigest()


def canon_program(p):
    """« c2:3x4+c2:2x3 » ou « c2:3x4, c2:2x3 » → « c2:3x4,c2:2x3 » (forme de --program)."""
    return ",".join(x.strip() for x in str(p or "").replace("+", ",").split(",") if x.strip())


def hms(unix_s):
    return time.strftime("%H:%M:%S", time.localtime(unix_s)) if unix_s else "?"


def sha_registre(session, name):
    """SHA-256 attendu du fichier `name` d'après <séance>/fichiers_sha256.txt (format sha256sum, tiré du
    registre par preparer_seance_G.sh) ; None si la liste est absente ou ne le nomme pas."""
    try:
        with open(os.path.join(session, "fichiers_sha256.txt"), encoding="utf-8") as fh:
            for ln in fh:
                parts = ln.strip().split()
                if len(parts) == 2 and parts[1].lstrip("*") == name and re.fullmatch(r"[0-9a-f]{64}", parts[0]):
                    return parts[0]
    except OSError:
        return None
    return None


HZ_ATTENDU = 120.0         # registre de G : écran 3200 × 2000 à 120 Hz, tenue 6 → 20 états/s
HZ_TOLERANCE = 0.5
CADENCE_TOLERANCE = 0.01   # cadence d'états nominale de la ligne start : à 1 % de 120 / tenue


# ------------------------------------------------------------------------------ processus (Windows)
class FILETIME(ctypes.Structure):
    _fields_ = [("lo", ctypes.c_uint32), ("hi", ctypes.c_uint32)]


def proc_info(pid):
    """(vivant, instant de création FILETIME, code de sortie) du processus `pid`, ou None s'il
    n'existe plus. Le couple (pid, création) identifie un processus sans ambiguïté (un numéro
    réutilisé a une autre création)."""
    if os.name != "nt":
        return None
    try:
        pid = int(pid)
    except (TypeError, ValueError):
        return None
    k32 = ctypes.windll.kernel32
    k32.OpenProcess.restype = ctypes.c_void_p
    k32.OpenProcess.argtypes = [ctypes.c_uint32, ctypes.c_int, ctypes.c_uint32]
    k32.GetProcessTimes.argtypes = [ctypes.c_void_p] + [ctypes.POINTER(FILETIME)] * 4
    k32.GetExitCodeProcess.argtypes = [ctypes.c_void_p, ctypes.POINTER(ctypes.c_uint32)]
    k32.CloseHandle.argtypes = [ctypes.c_void_p]
    h = k32.OpenProcess(0x1000, 0, pid)   # PROCESS_QUERY_LIMITED_INFORMATION
    if not h:
        return None
    try:
        c, e, kt, ut = FILETIME(), FILETIME(), FILETIME(), FILETIME()
        if not k32.GetProcessTimes(h, ctypes.byref(c), ctypes.byref(e), ctypes.byref(kt), ctypes.byref(ut)):
            return None
        code = ctypes.c_uint32()
        k32.GetExitCodeProcess(h, ctypes.byref(code))
        alive = code.value == STILL_ACTIVE
        return alive, (c.hi << 32) | c.lo, None if alive else code.value
    finally:
        k32.CloseHandle(h)


def same_process_alive(em):
    pi = proc_info(em.get("pid"))
    return bool(pi and pi[0] and pi[1] == em.get("process_creation"))


def find_bash():
    cands = [os.environ.get("VQ_BASH"), "C:/Program Files/Git/usr/bin/bash.exe", "C:/Program Files/Git/bin/bash.exe",
             shutil.which("bash")]
    for c in cands:
        if c and os.path.exists(c) and "system32" not in c.lower():
            return c
    return None


def launch_detached(exe_args, cwd, out_p, err_p):
    """Lance `exe_args` en processus DÉTACHÉ par powershell Start-Process (modèle des rejeux du lot
    A5 : le processus survit à la commande qui l'a lancé), sorties redirigées dans des fichiers.
    Pas de -WindowStyle : un STARTUPINFO « caché » s'appliquerait au premier ShowWindow de la
    fenêtre plein écran. Rend le numéro de processus Windows, ou lève RuntimeError."""
    exe, args = exe_args[0], exe_args[1:]
    if not exe.lower().endswith(".exe"):          # script (doublures des tests) : par Git Bash
        bash = find_bash()
        if not bash:
            raise RuntimeError("Git Bash introuvable (VQ_BASH) pour lancer " + exe)
        exe, args = bash, [exe] + args
    for a in args:
        if '"' in a or "\n" in a:
            raise RuntimeError(f"argument non admis (guillemet ou fin de ligne) : {a!r}")
    # Le numéro de processus passe par un FICHIER, jamais par un tube : l'émetteur hérite des poignées
    # héritables de powershell (Start-Process avec redirection) ; un tube hérité tiendrait ouverte la
    # sortie de la commande de lancement jusqu'à la fin de l'émission (constaté le 2026-12-06 : la
    # commande ne rendait pas la main). powershell ne reçoit donc que NUL et un fichier.
    pid_p, ps_err = os.path.join(cwd, "launch.pid"), os.path.join(cwd, "launch.err")
    env = dict(os.environ)
    env.update({"VQG_EXE": exe, "VQG_ARGS": subprocess.list2cmdline(args), "VQG_CWD": cwd, "VQG_OUT": out_p,
                "VQG_ERR": err_p, "VQG_PID": pid_p})
    ps = ("$ErrorActionPreference = 'Stop'; "
          "$p = Start-Process -FilePath $env:VQG_EXE -ArgumentList $env:VQG_ARGS -WorkingDirectory $env:VQG_CWD "
          "-RedirectStandardOutput $env:VQG_OUT -RedirectStandardError $env:VQG_ERR -PassThru; "
          "[IO.File]::WriteAllText($env:VQG_PID, [string]$p.Id)")
    with open(ps_err, "wb") as eh:
        p = subprocess.run(["powershell", "-NoProfile", "-NonInteractive", "-Command", ps], env=env,
                           stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=eh, timeout=120)
    try:
        with open(pid_p, encoding="utf-8") as fh:
            pid = int(fh.read().strip())
    except (OSError, ValueError):
        pid = None
    if p.returncode != 0 or pid is None:
        with open(ps_err, encoding="utf-8", errors="replace") as fh:
            msg = fh.read().strip()[:400]
        raise RuntimeError(f"Start-Process en échec (code {p.returncode}) : {msg}")
    return pid


def kill_tree(pid):
    subprocess.run(["taskkill", "/F", "/T", "/PID", str(pid)], capture_output=True, timeout=60)


def request_close(pid):
    """Arrêt PROPRE demandé : WM_CLOSE à la fenêtre (taskkill sans /F), que vorqalux-tx traite comme
    Échap (CloseRequested → Command::Stop, apps/desktop/src/app.rs) : ligne end écrite, journal vidé.
    Doublure des tests : VQ_G_CLOSE_FILE (le faux émetteur s'arrête proprement quand ce fichier
    apparaît ; il n'a pas de fenêtre)."""
    f = os.environ.get("VQ_G_CLOSE_FILE")
    if f:
        with open(f, "w", encoding="utf-8") as fh:
            fh.write("close\n")
        return "fichier d'arrêt (doublure des tests)"
    p = subprocess.run(["taskkill", "/PID", str(pid)], capture_output=True, text=True, encoding="utf-8",
                       errors="replace", timeout=60)
    return f"taskkill /PID {pid} (code {p.returncode})"


# ------------------------------------------------------------------------------ séance, émissions
def em_dir(session, eid):
    return os.path.join(session, "emissions", eid)


def pointer(session):
    return os.path.join(session, "emission_courante")


def current_id(session):
    try:
        with open(pointer(session), encoding="utf-8") as fh:
            v = fh.read().strip()
        return v or None
    except OSError:
        return None


def load_em(session, eid):
    p = os.path.join(em_dir(session, eid), "emission.json")
    return load_json(p) if os.path.exists(p) else None


def save_em(session, em):
    dump_json(os.path.join(em_dir(session, em["id"]), "emission.json"), em)


# ------------------------------------------------------------------------------ journal
def read_lines(path):
    """Lignes JSON complètes du journal (la dernière, peut-être tronquée par un écrivain en cours,
    est ignorée) avec leur décalage en octets."""
    recs = []
    with open(path, "rb") as fh:
        data = fh.read()
    pos = 0
    for raw in data.split(b"\n"):
        end = pos + len(raw) + 1
        if raw.strip() and end <= len(data):
            try:
                recs.append((pos, json.loads(raw.decode("utf-8"))))
            except (ValueError, UnicodeDecodeError):
                pass
        pos = end
    return recs, len(data)


def first_line_sha(path):
    try:
        with open(path, "rb") as fh:
            line = fh.readline()
    except OSError:
        return None
    return hashlib.sha256(line).hexdigest() if line.endswith(b"\n") else None


def journal_summary(path):
    """Résumé du journal SUR DISQUE : start, first_present, dernier état, fin éventuelle."""
    s = {"octets": 0, "start": None, "first_present": None, "dernier_etat": None, "end": None, "etats": 0}
    if not os.path.exists(path):
        return s
    recs, size = read_lines(path)
    s["octets"] = size
    for _, r in recs:
        t = r.get("type")
        if t == "start" and s["start"] is None:
            s["start"] = r
        elif t == "first_present" and s["first_present"] is None:
            s["first_present"] = r
        elif t == "state":
            s["dernier_etat"] = r
            s["etats"] += 1
        elif t == "end":
            s["end"] = r
    return s


def wrap_tours(start):
    """Tours avant le rebouclage des ESI : ⌊2²⁴ / (Q + m_max)⌋ (⌊2²³ / …⌋ avec rattrapage), d'après
    la ligne start (quota par passage Q, m des types du programme) ; None si illisible."""
    em = (start or {}).get("emission") or {}
    q = em.get("quota_symbols_per_chunk_pass")
    types = (em.get("program") or {}).get("types") or []
    ms = [t.get("m") for t in types if isinstance(t.get("m"), int)]
    if not isinstance(q, int) or not ms:
        return None
    space = (1 << 24) if not em.get("rho") else (1 << 23)
    return space // (q + max(ms))


def unix_of(rec_t_ns, recs_for_anchor, start, clock=None):
    a = st.ff1_anchor(recs_for_anchor, start or {}, clock or {})
    if a is None or rec_t_ns is None:
        return None
    a_t, a_u, _, _ = a
    return (a_u + (int(rec_t_ns) - a_t)) / 1e9


# ------------------------------------------------------------------------------ start
def emission_en_cours(session):
    """Vrai (refus affiché) si l'émission désignée par emission_courante vit encore ; une émission morte
    sans arrêt constaté est consignée « morte » (puis remplacée)."""
    cur = current_id(session)
    if not cur:
        return False
    em = load_em(session, cur)
    if em and same_process_alive(em):
        out(f"emission start : l'émission {cur} est VIVANTE (pid {em.get('pid')}, état {em.get('etat')}) : "
            "emission_arreter d'abord ; rien n'est lancé")
        return True
    if em and em.get("etat") in ("vivante", "lancement"):   # mort sans arrêt constaté : consigné, puis remplacé
        em["etat"] = "morte"
        em["mort_constatee"] = time.strftime("%Y-%m-%dT%H:%M:%S") + " (au lancement de l'émission suivante)"
        save_em(session, em)
    return False


def verrou_lancement(session):
    """Verrou de LANCEMENT (relecture du lot G0 : deux `emission_demarrer go` presque simultanés lançaient
    deux émetteurs plein écran, un seul suivi) : dossier <séance>/.emission-lancement créé atomiquement,
    portant le processus lanceur (numéro et instant de création). Rend le chemin du verrou, ou None si un
    AUTRE lancement vivant le tient ; un verrou orphelin (lanceur disparu) est repris."""
    d = os.path.join(session, ".emission-lancement")
    me = proc_info(os.getpid())
    for _ in range(3):
        try:
            os.mkdir(d)
        except FileExistsError:
            try:
                held = load_json(os.path.join(d, "lanceur.json"))
            except (OSError, ValueError):
                held = None
            if held is None:                 # verrou en cours d'écriture : relu une fois
                time.sleep(1.0)
                try:
                    held = load_json(os.path.join(d, "lanceur.json"))
                except (OSError, ValueError):
                    held = {}
            pi = proc_info(held.get("pid"))
            if pi and pi[0] and pi[1] == held.get("creation"):
                return None
            shutil.rmtree(d, ignore_errors=True)
            continue
        dump_json(os.path.join(d, "lanceur.json"), {"pid": os.getpid(), "creation": me[1] if me else None,
                                                     "date": time.strftime("%Y-%m-%dT%H:%M:%S")})
        return d
    return None


def cmd_start(o):
    session = o["session"]
    tx = os.environ.get("VQ_TX") or TX_DEFAULT
    prog = canon_program(o.get("program"))
    hold = str(o.get("hold") or "")
    path = o.get("file") or ""
    display = str(o.get("display") or "0")
    module = str(o.get("module") or "20")
    dur = str(o.get("duration-max") or "6000")
    screen = o.get("screen") or "3200x2000"
    label = o.get("label") or "G"
    if not PROGRAM_RE.match(prog):
        out(f"emission start : programme invalide « {o.get('program')} » (grammaire c<cellule>:<code>x<nombre>, "
            "6 types au plus) : rien n'est lancé")
        return 2
    if hold not in ("6", "8") or not display.isdigit() or not module.isdigit() or not dur.isdigit() \
            or not re.fullmatch(r"[0-9]+x[0-9]+", screen) or not re.fullmatch(r"[A-Za-z0-9_-]{1,16}", label):
        out("emission start : --hold 6|8, --display N, --module M, --duration-max S, --screen LxH, --label "
            "[A-Za-z0-9_-] attendus : rien n'est lancé")
        return 2
    if not os.path.isfile(path) or os.path.getsize(path) == 0:
        out(f"emission start : fichier à émettre introuvable ou vide : {path} : rien n'est lancé")
        return 2
    # Fichier émis = fichier du REGISTRE (relecture du lot G0) : SHA-256 comparé à la liste de la séance
    # (fichiers_sha256.txt, écrite par preparer_seance_G.sh depuis registre_G.json).
    attendu = sha_registre(session, os.path.basename(path))
    fsha = sha256_file(path)
    if attendu and attendu != fsha:
        out(f"emission start : {os.path.basename(path)} : SHA-256 {fsha[:16]}… ≠ registre {attendu[:16]}… "
            "(fichiers_sha256.txt de la séance) : fichier modifié, rien n'est lancé")
        return 2
    if emission_en_cours(session):
        return 29
    if not (os.path.isfile(tx) or shutil.which(tx)):
        out(f"emission start : vorqalux-tx introuvable ({tx} ; VQ_TX) : rien n'est lancé")
        return 2
    # Écran : index et HDR lus dans `vorqalux-tx displays --json` (sans fenêtre), comme lab-run.sh --ff1.
    try:
        argv = [tx, "displays", "--json"]
        if not tx.lower().endswith(".exe"):
            argv = [find_bash() or "bash", tx, "displays", "--json"]
        p = subprocess.run(argv, capture_output=True, text=True, encoding="utf-8", errors="replace", timeout=60)
        ds = json.loads(p.stdout)
    except (OSError, ValueError, subprocess.SubprocessError) as e:
        out(f"emission start : état HDR de l'écran non vérifiable (vorqalux-tx displays : {e}) alors que le profil "
            "rapide exige le HDR coupé : rien n'est lancé")
        return 25
    w, h = (int(v) for v in screen.split("x"))
    cand = [d for d in ds if str(d.get("index")) == display]
    if len(cand) != 1 or (cand[0].get("width"), cand[0].get("height")) != (w, h):
        out(f"emission start : écran {display} introuvable ou ≠ {w}×{h} dans vorqalux-tx displays "
            f"({', '.join(str(d.get('index')) + '=' + str(d.get('width')) + 'x' + str(d.get('height')) for d in ds)}) : "
            "rien n'est lancé")
        return 25
    if cand[0].get("hdr_enabled") is not False:
        state = "ACTIF" if cand[0].get("hdr_enabled") else "inconnu"
        out(f"emission start : HDR {state} sur l'écran {display} : le profil rapide exige le HDR COUPÉ. DEMANDER à "
            "l'utilisateur : « appuyez sur Win + Alt + B » ; contrôle : vorqalux-tx displays → « HDR actif non » ; "
            "rien n'est lancé")
        return 25
    # Rafraîchissement de l'écran (relecture du lot G0) : à 60 Hz (économie d'énergie, rafraîchissement
    # dynamique, PC sur batterie), la tenue 6 donnerait 10 états/s et toute la séance sortirait du
    # registre (120 Hz, 20 états/s) sans alerte.
    hz = cand[0].get("refresh_hz_exact", cand[0].get("refresh_hz_winit"))
    if not isinstance(hz, (int, float)) or abs(float(hz) - HZ_ATTENDU) > HZ_TOLERANCE:
        out(f"emission start : écran {display} à {hz if hz is not None else '?'} Hz (vorqalux-tx displays → "
            f"refresh_hz_exact) : le registre exige {HZ_ATTENDU:g} Hz (tenue {hold} → {HZ_ATTENDU / int(hold):g} "
            "états/s). DEMANDER à l'utilisateur : PC sur secteur, écran réglé à 120 Hz (Paramètres > Système > "
            "Affichage > Affichage avancé), rafraîchissement dynamique coupé ; rien n'est lancé")
        return 25
    size = os.path.getsize(path)
    out("   " + SCINTILLEMENT)
    out(f"   émission continue : vorqalux-tx send {os.path.basename(path)} --profile fast --program {prog} --hold {hold} "
        f"--module {module} --loop --duration {dur} --display {display} (PLEIN ÉCRAN, écran {display} {w}×{h})")
    if not o.get("go"):
        out("emission start : « go » de l'utilisateur NON donné (--go absent) : rien n'est lancé. Prévenir l'utilisateur "
            "(plein écran, scintillement), obtenir son « go », puis relancer avec --go")
        return 3
    try:
        cd = int(o.get("countdown") or 3)
    except ValueError:
        cd = 3
    for i in range(min(max(cd, 0), 30), 0, -1):
        out(f"   … {i}")
        time.sleep(float(os.environ.get("VQ_COUNTDOWN_TICK", "1")))
    verrou = verrou_lancement(session)
    if verrou is None:
        out("emission start : un AUTRE lancement d'émission est en cours (emission_demarrer … go) : attendre sa "
            "dernière ligne, puis emission_etat ; rien n'est lancé ; code 29")
        return 29
    try:
        if emission_en_cours(session):      # relu sous le verrou : un lancement concurrent vient de finir
            return 29
        return lancer(session, o, tx, prog, hold, path, display, module, dur, screen, label, w, h, size, fsha)
    finally:
        shutil.rmtree(verrou, ignore_errors=True)


def lancer(session, o, tx, prog, hold, path, display, module, dur, screen, label, w, h, size, fsha):
    """Lancement sous le verrou : dossier, pointeur emission_courante écrit AVANT Start-Process (état
    « lancement » : une commande coupée pendant l'attente de la première image laisse une émission que
    emission_etat et emission_arreter voient), attente de la première image, cadence d'états contrôlée."""
    base = time.strftime("E%Y%m%d-%H%M%S") + "-" + label
    eid, n = base, 1
    while os.path.exists(em_dir(session, eid)):       # même seconde qu'une émission précédente
        n += 1
        eid = f"{base}-{n}"
    d = em_dir(session, eid)
    os.makedirs(d, exist_ok=False)
    txlog, report = os.path.join(d, "txlog.jsonl"), os.path.join(d, "report.json")
    out_p, err_p = os.path.join(d, "tx.out"), os.path.join(d, "tx.err")
    args = ["send", os.path.abspath(path).replace("\\", "/"), "--profile", "fast", "--program", prog, "--hold", hold,
            "--module", module, "--loop", "--duration", dur, "--display", display, "--txlog", txlog.replace("\\", "/"),
            "--report", report.replace("\\", "/")]
    try:
        ver = subprocess.run(([tx] if tx.lower().endswith(".exe") else [find_bash() or "bash", tx]) + ["--version"],
                             capture_output=True, text=True, encoding="utf-8", errors="replace",
                             timeout=60).stdout.strip().splitlines()
    except (OSError, subprocess.SubprocessError):
        ver = []
    txbin = shutil.which(tx) or tx
    em = {"format": FORMAT, "id": eid, "label": label, "etat": "lancement", "cree": time.strftime("%Y-%m-%dT%H:%M:%S"),
          "program": prog, "hold": int(hold), "module": int(module), "display": int(display), "screen": screen,
          "duration_max_s": int(dur),
          "file": {"path": os.path.abspath(path).replace("\\", "/"), "name": os.path.basename(path), "size": size,
                   "sha256": fsha},
          "tx": {"binary": tx, "sha256": sha256_file(txbin) if os.path.isfile(txbin) else None,
                 "version": ver[0] if ver else None, "args": args},
          "txlog": txlog.replace("\\", "/"), "report": report.replace("\\", "/"), "stdout": out_p.replace("\\", "/"),
          "stderr": err_p.replace("\\", "/"), "hdr_actif": False, "pid": None, "process_creation": None,
          "lance_unix": None, "first_present_unix_ms": None, "start_sha256": None, "arret": None,
          "nature": "banc de mesure : émission continue, journal lu sur disque, aucun retour vers l'émetteur"}
    save_em(session, em)
    # Pointeur écrit AVANT le lancement (état « lancement ») ; retiré si l'émission n'aboutit pas.
    with open(pointer(session), "w", encoding="utf-8", newline="\n") as fh:
        fh.write(eid + "\n")

    def close_pointer():
        if current_id(session) == eid:
            try:
                os.remove(pointer(session))
            except OSError:
                pass
    t0 = time.time()
    try:
        pid = launch_detached([tx] + args, d, out_p, err_p)
    except (RuntimeError, OSError, subprocess.SubprocessError) as e:
        em["etat"] = "non lancée"
        em["erreur"] = str(e)
        save_em(session, em)
        close_pointer()
        out(f"emission start : lancement impossible : {e} ; code 1")
        return 1
    pi = proc_info(pid)
    em.update({"pid": pid, "process_creation": pi[1] if pi else None, "lance_unix": round(t0, 3)})
    save_em(session, em)
    tx_max = float(o.get("tx-max") or 60)
    while True:
        js = journal_summary(txlog)
        if js["first_present"] is not None:
            break
        pi = proc_info(pid)
        if not pi or not pi[0]:
            err = ""
            try:
                with open(err_p, encoding="utf-8", errors="replace") as fh:
                    err = fh.read().strip()
            except OSError:
                pass
            em["etat"] = "refusée"
            em["erreur"] = err[-1500:]
            save_em(session, em)
            close_pointer()
            for line in err.splitlines()[-8:]:
                out("   vorqalux-tx : " + line)
            hdr = "HDR actif" in err
            out(f"emission start : vorqalux-tx s'est arrêté AVANT sa première image (pid {pid}"
                + (" ; HDR ACTIF : DEMANDER « Win + Alt + B »" if hdr else "") + f") ; émission {eid} close ; code "
                + ("25" if hdr else "1"))
            return 25 if hdr else 1
        if time.time() - t0 > tx_max:
            kill_tree(pid)
            em["etat"] = "sans affichage"
            save_em(session, em)
            close_pointer()
            out(f"emission start : aucune première image après {tx_max:g} s (--tx-max) : émetteur arrêté de force ; "
                f"émission {eid} close ; code 1")
            return 1
        time.sleep(0.2)
    fp = js["first_present"]
    em.update({"etat": "vivante", "first_present_unix_ms": fp.get("unix_ms"),
               "start_sha256": first_line_sha(txlog), "attente_premiere_image_s": round(time.time() - t0, 1)})
    if js["start"]:
        em["initial_counter"] = (js["start"].get("emission") or {}).get("initial_counter")
        em["tag"] = (js["start"].get("emission") or {}).get("tag")
        em["avertissements"] = js["start"].get("warnings")
        em["cadence_etats_nominale"] = js["start"].get("nominal_states_per_s")
        em["refresh_hz"] = js["start"].get("refresh_hz")
    # Cadence d'états réelle de l'émetteur (ligne start) : 120 Hz / tenue exigés (relecture du lot G0) ;
    # sinon l'émission est arrêtée aussitôt : rien n'a encore été filmé.
    nominal = (js["start"] or {}).get("nominal_states_per_s")
    voulu = HZ_ATTENDU / int(hold)
    if not isinstance(nominal, (int, float)) or abs(float(nominal) - voulu) > CADENCE_TOLERANCE * voulu:
        request_close(pid)
        t1 = time.time()
        while time.time() - t1 < 20 and same_process_alive(em):
            time.sleep(0.3)
        if same_process_alive(em):
            kill_tree(pid)
        if os.environ.get("VQ_G_CLOSE_FILE"):      # doublure des tests : fichier d'arrêt consommé
            try:
                os.remove(os.environ["VQ_G_CLOSE_FILE"])
            except OSError:
                pass
        hz = (js["start"] or {}).get("refresh_hz")
        em["etat"] = "refusée (cadence)"
        em["erreur"] = f"cadence d'états nominale {nominal} ≠ {voulu:g} (écran à {hz} Hz)"
        save_em(session, em)
        close_pointer()
        out(f"emission start : l'émetteur annonce {nominal} états/s (écran à {hz} Hz) au lieu de {voulu:g} (registre : "
            f"120 Hz, tenue {hold}) : émission {eid} ARRÊTÉE aussitôt, rien n'a été filmé. DEMANDER : PC sur secteur, "
            "écran à 120 Hz, rafraîchissement dynamique coupé ; code 25")
        return 25
    save_em(session, em)
    wt = wrap_tours(js["start"])
    out(f"emission start : émission {eid} VIVANTE (pid {pid}, première image après {em['attente_premiere_image_s']} s) ; "
        f"programme {prog}, tenue {hold}, fichier {os.path.basename(path)} ({size} octets, SHA-256 {fsha[:16]}…)"
        + (f" ; rebouclage des ESI après {wt} tours" if wt else "") + " ; code 0")
    return 0


# ------------------------------------------------------------------------------ état, liste
def describe(session, em, js=None):
    js = js or journal_summary(em["txlog"])
    alive = same_process_alive(em)
    t0 = (em.get("first_present_unix_ms") or 0) / 1000 or None
    now = time.time()
    parts = []
    if alive:
        parts.append(f"VIVANTE depuis {hms(t0)} ({(now - t0) / 60:.1f} min)" if t0 else "VIVANTE")
    else:
        parts.append(f"{(em.get('etat') or '?').upper()}" if em.get("etat") != "vivante" else "MORTE (processus absent)")
    parts.append(f"pid {em.get('pid')}")
    parts.append(f"programme {em.get('program')}, tenue {em.get('hold')}, fichier {em['file']['name']}")
    last = js.get("dernier_etat")
    # Cadence lue dans la ligne start de l'émetteur (relecture du lot G0), 120 / tenue à défaut.
    lue = (js.get("start") or {}).get("nominal_states_per_s")
    rate = float(lue) if isinstance(lue, (int, float)) and lue > 0 else 120.0 / float(em.get("hold") or 6)
    if alive and t0:
        parts.append(f"≈ {int((now - t0) * rate)} états émis (cadence nominale {rate:g}/s"
                     + (", ligne start" if isinstance(lue, (int, float)) else ", supposée") + ")")
    anchor_recs = [r for r in (js.get("start"), js.get("first_present")) if r]
    tu = unix_of(last.get("t_first_ns"), anchor_recs, js.get("start")) if last else None
    if last:
        parts.append(f"journal sur disque : état n° {last.get('seq')} ({hms(tu)}), tour {last.get('tour')}")
    else:
        parts.append("journal sur disque : aucune ligne state encore (tampon de 64 Kio)")
    wt = wrap_tours(js.get("start"))
    if not alive:
        wt = None
    if wt and last and isinstance(last.get("tour"), int) and t0:
        tours = last["tour"]
        el = max(1e-3, (tu or now) - t0)
        if tours > 0:
            left = (wt - tours) * el / tours / 60
            parts.append(f"rebouclage des ESI : tour {tours} / {wt}, dans ≈ {left:.0f} min"
                         + (" - PROCHE : arrêter l'émission" if left < 10 else ""))
        else:
            parts.append(f"rebouclage des ESI après {wt} tours (premier tour en cours)")
    elif wt:
        parts.append(f"rebouclage des ESI après {wt} tours")
    if not alive and em.get("arret"):
        a = em["arret"]
        parts.append(f"arrêt {a.get('date')} ({a.get('stopped_by') or a.get('comment')}), "
                     f"{a.get('etats_presentes')} états présentés")
    if em.get("duration_max_s") and alive and t0:
        rest = em["duration_max_s"] - (now - t0)
        parts.append(f"arrêt automatique (--duration) dans {rest / 60:.0f} min" + (" - PROCHE" if rest < 600 else ""))
    parts.append(f"journal {js['octets'] / 2 ** 20:.1f} Mio" + (" , ligne end présente" if js.get("end") else ""))
    return alive, " ; ".join(parts)


def cmd_etat(o):
    session = o["session"]
    eid = current_id(session)
    if not eid:
        last = sorted(os.listdir(os.path.join(session, "emissions"))) if os.path.isdir(os.path.join(session, "emissions")) else []
        out("emission etat : aucune émission en cours" + (f" (dernière : {last[-1]})" if last else "") + " ; code 2")
        return 2
    em = load_em(session, eid)
    if not em:
        out(f"emission etat : emission_courante désigne {eid}, sans emission.json ; code 2")
        return 2
    alive, text = describe(session, em)
    # Intégrité de l'émission (relecture du lot G0) : un journal réécrit ou clos se traite comme une
    # émission MORTE (prise refusée 29 sinon, sans fin).
    _, why, _ = identity(session, eid)
    if alive and why:
        out(f"emission etat : {eid} : {text} ; ÉMISSION INUTILISABLE : {why} : la traiter comme MORTE (emission_arreter, "
            "puis NOUVELLE émission déclarée) ; code 1")
        return 1
    if alive and em.get("etat") == "lancement":
        out(f"emission etat : {eid} : {text} ; EN LANCEMENT (première image pas encore constatée) ; code 1")
        return 1
    out(f"emission etat : {eid} : {text}" + (" ; ligne start intacte" if alive else "") + f" ; code {0 if alive else 1}")
    return 0 if alive else 1


def prises_par_emission(session):
    res = {}
    for d in sorted(os.listdir(session)) if os.path.isdir(session) else []:
        p = os.path.join(session, d, "run.json")
        if not os.path.isfile(p):
            continue
        try:
            rj = load_json(p)
        except (OSError, ValueError):
            continue
        eid = (rj.get("emission") or {}).get("id")
        if eid:
            res.setdefault(eid, []).append(d)
    return res


def cmd_liste(o):
    session = o["session"]
    base = os.path.join(session, "emissions")
    ids = sorted(os.listdir(base)) if os.path.isdir(base) else []
    if not ids:
        out("emission liste : aucune émission dans la séance ; code 0")
        return 0
    pr = prises_par_emission(session)
    cur = current_id(session)
    for eid in ids:
        em = load_em(session, eid)
        if not em:
            continue
        alive, text = describe(session, em)
        out(f"{eid}{' (en cours)' if eid == cur else ''} : {text}")
        out(f"   prises : {', '.join(pr.get(eid, [])) or 'aucune'}")
    out(f"emission liste : {len(ids)} émission(s) ; code 0")
    return 0


def cmd_autres(o):
    """Prises de la séance filmées sur une AUTRE émission du même programme (cadrages exclus) : une
    ligne « étape (émission), … », vide s'il n'y en a pas (lab-run.sh le signale)."""
    session, prog, sauf = o["session"], canon_program(o.get("program")), o.get("sauf")
    seen = set()
    for d in sorted(os.listdir(session)) if os.path.isdir(session) else []:
        p = os.path.join(session, d, "run.json")
        if not os.path.isfile(p):
            continue
        try:
            rj = load_json(p)
        except (OSError, ValueError):
            continue
        em, ff = rj.get("emission") or {}, rj.get("ff1") or {}
        if rj.get("profile") == "ff1h" and em.get("id") and em["id"] != sauf and not rj.get("cadrage") \
                and canon_program(ff.get("program")) == prog:
            seen.add(f"{rj.get('step')} ({em['id']})")
    if seen:
        out(", ".join(sorted(seen)))
    return 0


# ------------------------------------------------------------------------------ prises (reste, a_refaire)
SANS_JEU = ("capture_absent", "discarded")


def etat_dossier(d):
    """État d'un dossier d'étape (relecture du lot G0 : une prise sans jeu passait pour « filmée ») :
    « non filmée » (aucun run.json), « sans jeu » (étape close sans jeu : CAPTURE jamais exécutée,
    jeu absent du téléphone, ou abandonnée par --discard), « à vérifier » (CAPTURE envoyée, fin de
    rafale non constatée : `fin` la vérifie), « filmée » (rafale constatée ou jeu rapatrié vérifié),
    avec le verdict du contrôle s'il existe."""
    if not os.path.isfile(os.path.join(d, "run.json")):
        return "non filmée", None
    try:
        stages = (load_json(os.path.join(d, "finish.json")).get("stages") or {})
    except (OSError, ValueError):
        stages = {}
    verdict = None
    try:
        verdict = load_json(os.path.join(d, "check.json")).get("verdict")
    except (OSError, ValueError):
        pass
    pulled = any(os.path.isfile(p) for p in [os.path.join(d, "capture", x, "pull.json")
                                             for x in (os.listdir(os.path.join(d, "capture"))
                                                       if os.path.isdir(os.path.join(d, "capture")) else [])])
    if any(k in stages for k in SANS_JEU) and not pulled:
        return "sans jeu", verdict
    if "captured" in stages or pulled:
        return "filmée", verdict
    if "capture_sent" in stages:
        return "à vérifier", verdict
    return "filmée", verdict          # étape antérieure à finish.json : jugée sur run.json


def variantes(session, step):
    """Dossiers d'une étape : <étape> puis <étape>-<suffixe> (reprises « -bis »…), sans cadrages ni
    dossiers mis de côté, dans l'ordre des noms."""
    out_ = []
    for n in sorted(os.listdir(session)) if os.path.isdir(session) else []:
        if n != step and not n.startswith(step + "-"):
            continue
        if "-cadrage-" in n or "-avant-capture-" in n or not os.path.isdir(os.path.join(session, n)):
            continue
        out_.append(n)
    return out_


def cmd_prises(o):
    session = o["session"]
    if o.get("a-refaire"):
        # Une ligne par dossier à refaire UNE fois (« -bis ») ; un second échec est seulement signalé.
        for n in sorted(os.listdir(session)) if os.path.isdir(session) else []:
            d = os.path.join(session, n)
            if "-cadrage-" in n or "-avant-capture-" in n or not os.path.isfile(os.path.join(d, "run.json")):
                continue
            etat, verdict = etat_dossier(d)
            if not (verdict == "ÉCHEC" or etat == "sans jeu"):
                continue
            why = "aucun jeu enregistré" if etat == "sans jeu" else "contrôle en ÉCHEC"
            if n.endswith("-bis"):
                print(f"{n} : second échec ({why}), publié en échec (K14), sans troisième essai", file=sys.stderr)
            elif not os.path.isdir(d + "-bis"):
                out(f"{n} ({why})")
        return 0
    for step in str(o.get("etapes") or "").split():
        vs = variantes(session, step)
        etats = [(n, *etat_dossier(os.path.join(session, n))) for n in vs]
        bon = [x for x in etats if x[1] == "filmée" and x[2] != "ÉCHEC"]
        if bon:
            out(f"{step}\tfilmée\t{bon[0][0]}" + (f" (contrôle {bon[0][2]})" if bon[0][2] else " (contrôle à faire : fin)"))
        elif any(x[1] == "à vérifier" for x in etats):
            n = next(x[0] for x in etats if x[1] == "à vérifier")
            out(f"{step}\tà vérifier\t{n} (CAPTURE envoyée, fin de rafale non constatée : « fin » la vérifie)")
        elif any(x[1] == "filmée" for x in etats):
            n = [x[0] for x in etats if x[1] == "filmée"][-1]
            out(f"{step}\tà refaire\t{n} (contrôle en ÉCHEC)")
        elif any(x[1] == "sans jeu" for x in etats):
            n = [x[0] for x in etats if x[1] == "sans jeu"][-1]
            out(f"{step}\tsans jeu\t{n} (étape close sans jeu enregistré)")
        else:
            out(f"{step}\tnon filmée\t-")
    return 0


# ------------------------------------------------------------------------------ check (avant une prise)
def identity(session, eid=None):
    """(émission, raison du refus ou None, résumé du journal)."""
    eid = eid or current_id(session)
    if not eid:
        return None, "aucune émission continue en cours (conduite : emission_demarrer <GC|GA> go)", None
    em = load_em(session, eid)
    if not em:
        return None, f"emission_courante désigne {eid}, sans emission.json", None
    if em.get("etat") != "vivante":
        return em, (f"émission {eid} {str(em.get('etat')).upper()} (non vivante) : émission close ; NOUVELLE émission "
                    "déclarée (emission_demarrer), puis l'autre mode du critère de G refilmé dans celle-ci (ADR 0013, "
                    "Rév. e)"), None
    pi = proc_info(em.get("pid"))
    if not pi or not pi[0] or pi[1] != em.get("process_creation"):
        why = ("processus absent" if not pi else ("processus terminé (code " + str(pi[2]) + ")" if not pi[0]
                                                  else "numéro de processus réutilisé par un autre programme"))
        return em, (f"l'émetteur de l'émission {eid} est MORT ou a été relancé hors des outils ({why}, pid "
                    f"{em.get('pid')}) : émission close ; NOUVELLE émission déclarée (emission_demarrer), puis l'autre "
                    "mode du critère de G refilmé dans celle-ci (ADR 0013, Rév. e)"), None
    js = journal_summary(em["txlog"])
    if first_line_sha(em["txlog"]) != em.get("start_sha256"):
        return em, f"journal de l'émission {eid} réécrit (ligne start changée : émetteur relancé ?)", js
    if js.get("end") is not None:
        return em, f"journal de l'émission {eid} clos (ligne end : {js['end'].get('stopped_by')})", js
    return em, None, js


def cmd_check(o):
    session = o["session"]
    em, why, js = identity(session)
    if why is None:
        stj = (js.get("start") or {})
        sem = stj.get("emission") or {}
        jprog = canon_program((sem.get("program") or {}).get("text"))
        want_prog, want_hold, want_name = canon_program(o.get("program")), str(o.get("hold")), o.get("file-name")
        diffs = []
        if canon_program(em.get("program")) != want_prog:
            diffs.append(f"programme de l'émission {em.get('program')} ≠ plan {want_prog}")
        if jprog and jprog != canon_program(em.get("program")):
            diffs.append(f"programme du journal {jprog} ≠ émission {em.get('program')}")
        if str(em.get("hold")) != want_hold or (stj.get("hold") is not None and str(stj.get("hold")) != want_hold):
            diffs.append(f"tenue de l'émission {em.get('hold')} (journal {stj.get('hold')}) ≠ plan {want_hold}")
        if em["file"]["name"] != want_name:
            diffs.append(f"fichier de l'émission {em['file']['name']} ≠ plan {want_name}")
        if sem.get("file_sha256") and sem.get("file_sha256") != em["file"]["sha256"]:
            diffs.append("SHA-256 du journal ≠ SHA-256 du fichier relevé au lancement")
        if o.get("sha") and o["sha"] != em["file"]["sha256"]:
            diffs.append(f"SHA-256 du fichier émis {em['file']['sha256'][:16]}… ≠ attendu {o['sha'][:16]}…")
        reg = sha_registre(session, em["file"]["name"])
        if reg and reg != em["file"]["sha256"]:
            diffs.append(f"SHA-256 du fichier émis {em['file']['sha256'][:16]}… ≠ registre {reg[:16]}… "
                         "(fichiers_sha256.txt de la séance)")
        if diffs:
            why = "émission en cours DIFFÉRENTE du plan : " + " ; ".join(diffs)
    if why is not None:
        out(f"emission check : REFUS : {why} ; rien n'est filmé ; code 29")
        return 29
    snap = {"format": PRISE_FORMAT, "id": em["id"], "pid": em["pid"], "process_creation": em["process_creation"],
            "start_sha256": em["start_sha256"], "txlog": em["txlog"], "journal_octets": js["octets"],
            "journal_dernier_seq": (js.get("dernier_etat") or {}).get("seq"), "unix": round(time.time(), 3),
            "program": em["program"], "hold": em["hold"], "module": em.get("module"), "display": em.get("display"),
            "file": em["file"], "tx": {k: em["tx"].get(k) for k in ("binary", "sha256", "version")},
            "first_present_unix_ms": em.get("first_present_unix_ms"), "initial_counter": em.get("initial_counter"),
            "tag": em.get("tag")}
    if o.get("out"):
        dump_json(o["out"], snap)
    out(f"emission check : émission {em['id']} vivante (pid {em['pid']}), programme {em['program']}, tenue {em['hold']}, "
        f"fichier {em['file']['name']} : conforme au plan ; code 0")
    return 0


# ------------------------------------------------------------------------------ après une prise
def capture_window(run, clock):
    """Instants Unix (ns) de la première image et de la fin de la dernière, pose comprise."""
    fr = os.path.join(run, "phone_frames.jsonl")
    if not os.path.isfile(fr) or os.path.getsize(fr) == 0:
        rj = load_json(os.path.join(run, "run.json"))
        fr = os.path.join(run, "capture", rj.get("set") or "", "frames.jsonl")
    frames = [f for f in st.read_jsonl(fr) if f.get("sensor_timestamp_ns") is not None] if os.path.isfile(fr) else []
    best, why = st.phone_offset(clock)
    if not frames or best is None:
        return None, why or "horodatages capteur absents"
    off, _ = best
    exp_ns = max((f.get("exposure_ns") or 0) for f in frames)
    return (frames[0]["sensor_timestamp_ns"] + off, frames[-1]["sensor_timestamp_ns"] + off + exp_ns), None


def etats_au_dela(run, avant):
    """Jugement A POSTERIORI (prise « à vérifier », relecture du lot G0) : (vrai, détail) si le journal SUR
    DISQUE de l'émission porte un état présenté au moins MARGE_FIN_S après la fin de la prise (l'émetteur
    vivait donc pendant toute la prise) ; fenêtre de la prise : horodatages capteur du jeu rapatrié et
    horloges reliées (clock.json)."""
    clock = load_json(os.path.join(run, "clock.json")) if os.path.isfile(os.path.join(run, "clock.json")) else {}
    win, why = capture_window(run, clock)
    if win is None:
        return False, f"fenêtre de la prise inconnue ({why})"
    recs, _ = read_lines(avant["txlog"]) if os.path.isfile(avant["txlog"]) else ([], 0)
    start = next((r for _, r in recs if r.get("type") == "start"), None)
    a = st.ff1_anchor([r for _, r in recs], start or {}, clock) if start else None
    if a is None:
        return False, "ancre d'horloge du journal absente"
    a_t, a_u, _, _ = a
    f1 = win[1]
    after = [r for _, r in recs if r.get("type") == "state" and isinstance(r.get("t_first_ns"), int)
             and a_u + (r["t_first_ns"] - a_t) >= f1 + MARGE_FIN_S * 1e9]
    if not after:
        return False, ("aucun état du journal sur disque au-delà de la fin de la prise (émetteur mort pendant la "
                       "prise, ou tampon de 64 Kio perdu à sa mort : continuité NON établie)")
    return True, f"état n° {after[0].get('seq')} présenté après la fin de la prise (journal sur disque)"


def cmd_apres(o):
    run = o["run"]
    session = o["session"]
    pj = os.path.join(run, "emission_prise.json")
    avant = load_json(os.path.join(run, "emission_avant.json"))
    eid = avant["id"]
    cur = current_id(session)
    em = load_em(session, eid) or {}
    raisons = []
    if o.get("differe"):
        return apres_differe(o, run, session, pj, avant, eid, cur)
    pi = proc_info(avant.get("pid"))
    vivant = bool(pi and pi[0] and pi[1] == avant.get("process_creation"))
    if not vivant:
        raisons.append(f"émetteur MORT pendant la prise (pid {avant.get('pid')} " +
                       ("absent" if not pi else ("terminé" if not pi[0] else "réutilisé")) + ")")
    if cur != eid:
        raisons.append(f"émission en cours changée pendant la prise ({eid} → {cur or 'aucune'})")
    if first_line_sha(avant["txlog"]) != avant.get("start_sha256"):
        raisons.append("journal réécrit (ligne start changée : émetteur relancé)")
    js = journal_summary(avant["txlog"])
    if js.get("end") is not None:
        raisons.append(f"journal clos pendant la prise (ligne end : {js['end'].get('stopped_by')})")
    if not vivant and em.get("etat") == "vivante":
        em["etat"] = "morte"
        em["mort_constatee"] = time.strftime("%Y-%m-%dT%H:%M:%S") + f" (après la prise {os.path.basename(run)})"
        save_em(session, em)
    rec = {"format": PRISE_FORMAT, "emission_id": eid, "avant": avant,
           "apres": {"unix": round(time.time(), 3), "processus_vivant": vivant, "emission_courante": cur,
                     "start_sha256": first_line_sha(avant["txlog"]), "journal_octets": js["octets"],
                     "journal_dernier_seq": (js.get("dernier_etat") or {}).get("seq"), "ligne_end": js.get("end") is not None},
           "identite": "même émission, émetteur vivant avant et après la prise" if not raisons else "ROMPUE : " + " ; ".join(raisons),
           "identite_ok": not raisons, "couverture": None}
    dump_json(pj, rec)
    if raisons:
        out(f"emission apres : ÉMISSION ROMPUE pendant la prise : {' ; '.join(raisons)} - prise en ÉCHEC (point 1 du "
            "critère de G) ; code 23")
        # Portion du journal quand même versée (ce qui est sur disque), sans attente.
        o2 = dict(o, **{"wait-max": "0"})
        cmd_couverture(o2, quiet=True)
        return 23
    out(f"emission apres : même émission {eid}, émetteur vivant avant et après la prise")
    return cmd_couverture(o)


def apres_differe(o, run, session, pj, avant, eid, cur):
    """`apres --differe` (lab-run.sh --finish, relecture du lot G0) : prise sortie « À VÉRIFIER » APRÈS l'envoi
    de CAPTURE (adb hors ligne, délai dépassé…), donc sans contrôle « après » : la continuité de l'émission est
    jugée a posteriori. Établie si la ligne start est intacte ET (même processus encore vivant, ou état du
    journal présenté au-delà de la fin de la prise). Sinon ÉCHEC (code 23), jamais « couvert » à tort."""
    raisons, preuve = [], None
    pi = proc_info(avant.get("pid"))
    vivant = bool(pi and pi[0] and pi[1] == avant.get("process_creation"))
    if first_line_sha(avant["txlog"]) != avant.get("start_sha256"):
        raisons.append("journal réécrit (ligne start changée : émetteur relancé)")
    elif vivant:
        preuve = "même processus vivant au --finish (numéro et instant de création)"
    else:
        ok, detail = etats_au_dela(run, avant)
        if ok:
            preuve = "émetteur arrêté depuis ; " + detail
        else:
            raisons.append("émetteur arrêté depuis la prise ; " + detail)
    js = journal_summary(avant["txlog"])
    rec = {"format": PRISE_FORMAT, "emission_id": eid, "avant": avant, "jugement": "a posteriori (lab-run.sh --finish)",
           "apres": {"unix": round(time.time(), 3), "processus_vivant": vivant, "emission_courante": cur,
                     "start_sha256": first_line_sha(avant["txlog"]), "journal_octets": js["octets"],
                     "journal_dernier_seq": (js.get("dernier_etat") or {}).get("seq"), "ligne_end": js.get("end") is not None},
           "identite": (f"même émission, continuité établie a posteriori : {preuve}" if not raisons
                        else "NON ÉTABLIE a posteriori : " + " ; ".join(raisons)),
           "identite_ok": not raisons, "couverture": None}
    dump_json(pj, rec)
    o2 = dict(o, **{"wait-max": "0"})
    rc = cmd_couverture(o2, quiet=bool(raisons))
    if raisons:
        out(f"emission apres : prise « à vérifier » : continuité de l'émission NON ÉTABLIE ({' ; '.join(raisons)}) - prise "
            "en ÉCHEC (point 1 du critère de G) ; code 23")
        return 23
    out(f"emission apres : prise « à vérifier » : même émission {eid}, continuité établie a posteriori ({preuve})")
    return rc


def cmd_couverture(o, quiet=False):
    run = o["run"]
    pj = os.path.join(run, "emission_prise.json")
    rec = load_json(pj)
    avant = rec["avant"]
    clock = load_json(os.path.join(run, "clock.json")) if os.path.isfile(os.path.join(run, "clock.json")) else {}
    win, why = capture_window(run, clock)
    wait_max = float(o.get("wait-max") if o.get("wait-max") is not None else os.environ.get("VQ_G_LOG_WAIT", "30"))
    t0 = time.time()
    state = None
    sel_states, a, size = [], None, 0
    while True:
        recs, size = read_lines(avant["txlog"]) if os.path.isfile(avant["txlog"]) else ([], 0)
        start = next((r for _, r in recs if r.get("type") == "start"), None)
        fp = next((r for _, r in recs if r.get("type") == "first_present"), None)
        ended = any(r.get("type") == "end" for _, r in recs)
        a = st.ff1_anchor([r for _, r in recs], start or {}, clock) if start else None
        if win is None or a is None:
            state = "INDÉTERMINÉE : " + (why or "ancre d'horloge absente")
            sel = [(p, r) for p, r in recs if r.get("type") != "state"]
            covered = False
        else:
            a_t, a_u, _, _ = a
            f0, f1 = win
            lo, hi = f0 - MARGE_EXTRAIT_S * 1e9, f1 + MARGE_EXTRAIT_S * 1e9

            def u(t):
                return a_u + (int(t) - a_t)
            states = [(p, r) for p, r in recs if r.get("type") == "state" and isinstance(r.get("t_first_ns"), int)
                      and isinstance(r.get("t_last_ns"), int)]
            sel_states = [(p, r) for p, r in states if u(r["t_last_ns"]) >= lo and u(r["t_first_ns"]) <= hi]
            covered = any(u(r["t_first_ns"]) >= f1 + MARGE_FIN_S * 1e9 for _, r in states) or ended
            sel = [(p, r) for p, r in recs if r.get("type") in ("start", "first_present")] + sel_states
            if ended:
                sel += [(p, r) for p, r in recs if r.get("type") == "end"]
        alive = same_process_alive({"pid": avant.get("pid"), "process_creation": avant.get("process_creation")})
        if covered or not alive or time.time() - t0 >= wait_max:
            break
        time.sleep(0.5)
    with open(os.path.join(run, "tx_log.jsonl"), "w", encoding="utf-8", newline="\n") as fh:
        for _, r in sel:
            fh.write(json.dumps(r, ensure_ascii=False, separators=(",", ":")) + "\n")
        # Marque d'extrait (ignorée par les lecteurs du format ; sessiontool.py txcheck la signale).
        fh.write(json.dumps({"type": "extrait", "emission": avant["id"], "journal": avant["txlog"],
                             "marge_s": MARGE_EXTRAIT_S, "complet": bool(covered)}, ensure_ascii=False,
                            separators=(",", ":")) + "\n")
    sts = [r for _, r in sel if r.get("type") == "state"]
    if state is None:
        state = ("journal complet pour la prise" if covered else
                 ("émetteur arrêté : portion du journal sur disque seulement" if not alive else
                  f"JOURNAL EN RETARD : rien sur disque au-delà de la fin de la prise après {wait_max:g} s "
                  "(tampon de 64 Kio) ; refait par lab-run.sh --finish"))
    rec["couverture"] = {"etat": state, "complet": bool(covered), "attente_s": round(time.time() - t0, 1),
                         "journal": avant["txlog"], "journal_octets": size,
                         "octets_portion": [sel_states[0][0], sel_states[-1][0]] if win and a and sel_states else None,
                         "seq": [sts[0].get("seq"), sts[-1].get("seq")] if sts else None,
                         "etats": len(sts), "extrait": "tx_log.jsonl (start, first_present, états de la prise ± 3 s)",
                         "date": time.strftime("%Y-%m-%dT%H:%M:%S")}
    dump_json(pj, rec)
    if not quiet:
        out(f"emission couverture : {state} ; {len(sts)} états extraits"
            + (f" (n° {sts[0].get('seq')} à {sts[-1].get('seq')})" if sts else "") + f" ; code {0 if covered else 2}")
    return 0 if covered else 2


# ------------------------------------------------------------------------------ stop
def cmd_stop(o):
    session = o["session"]
    eid = current_id(session)
    if not eid:
        out("emission stop : aucune émission en cours ; code 2")
        return 2
    em = load_em(session, eid)
    if not em:
        os.remove(pointer(session))
        out(f"emission stop : {eid} sans emission.json : pointeur retiré ; code 2")
        return 2
    grace = float(o.get("grace") or 20)
    t0 = time.time()
    how, rc = None, 0
    if same_process_alive(em):
        how = request_close(em["pid"])
        while time.time() - t0 < grace and same_process_alive(em):
            time.sleep(0.3)
        if same_process_alive(em):
            kill_tree(em["pid"])
            time.sleep(0.5)
            how += f" sans effet en {grace:g} s, puis taskkill /F /T"
            rc = 1
    else:
        how = "émetteur déjà arrêté"
        rc = 1
    js = journal_summary(em["txlog"])
    end = js.get("end")
    # Émetteur arrêté SEUL avant la commande (--duration atteinte : ligne end de SON journal, ligne start
    # intacte) : arrêt propre, code 0 (relecture du lot G0 ; un journal réécrit par une relance hors des
    # outils ne compte pas).
    if how == "émetteur déjà arrêté" and end is not None and first_line_sha(em["txlog"]) == em.get("start_sha256"):
        how = f"émetteur déjà arrêté seul ({end.get('stopped_by')})"
        rc = 0
    pres = (end or {}).get("presents") or {}
    if end is not None and rc == 0:
        etat = "arrêtée" if "seul" not in how else "arrêtée (fin constatée)"
    elif end is not None:
        etat = "arrêtée (fin constatée)"
    else:
        etat = "arrêtée de force" if how and "/F" in how else "morte"
        rc = 1
    em["etat"] = etat
    em["arret"] = {"date": time.strftime("%Y-%m-%dT%H:%M:%S"), "comment": how, "ligne_end": end is not None,
                   "stopped_by": (end or {}).get("stopped_by"), "etats_presentes": pres.get("states_presented"),
                   "duree_s": pres.get("span_s"), "dernier_etat_journal": (js.get("dernier_etat") or {}).get("seq")}
    save_em(session, em)
    if os.environ.get("VQ_G_CLOSE_FILE"):      # doublure des tests : fichier d'arrêt consommé
        try:
            os.remove(os.environ["VQ_G_CLOSE_FILE"])
        except OSError:
            pass
    try:
        os.remove(pointer(session))
    except OSError:
        pass
    out(f"emission stop : {eid} {etat} ({how}) ; "
        + (f"{pres.get('states_presented')} états en {pres.get('span_s')} s, arrêt : {end.get('stopped_by')}" if end else
           "journal SANS ligne end (lignes tamponnées perdues : jusqu'à 64 Kio)") + f" ; code {rc}")
    return rc


# ------------------------------------------------------------------------------ main
def parse(argv):
    flags = {"--go", "--differe", "--a-refaire"}
    o, i = {}, 0
    while i < len(argv):
        a = argv[i]
        if a in flags:
            o[a[2:]] = True
            i += 1
        elif a.startswith("--") and i + 1 < len(argv):
            o[a[2:]] = argv[i + 1]
            i += 2
        else:
            raise SystemExit(f"argument inattendu : {a}")
    return o


def main():
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(encoding="utf-8", newline="\n")
    if len(sys.argv) < 2 or sys.argv[1] in ("-h", "--help"):
        print(__doc__)
        return 2
    cmd = sys.argv[1]
    o = parse(sys.argv[2:])
    if not o.get("session"):
        print("--session DOSSIER requis")
        return 2
    o["session"] = os.path.abspath(o["session"]).replace("\\", "/")
    table = {"start": cmd_start, "etat": cmd_etat, "liste": cmd_liste, "autres": cmd_autres, "check": cmd_check,
             "apres": cmd_apres,
             "couverture": cmd_couverture, "stop": cmd_stop, "prises": cmd_prises}
    if cmd not in table:
        print(__doc__)
        return 2
    if cmd in ("apres", "couverture") and not o.get("run"):
        print("--run ÉTAPE requis")
        return 2
    return table[cmd](o)


if __name__ == "__main__":
    sys.exit(main())
